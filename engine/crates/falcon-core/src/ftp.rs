//! FTP source: SIZE/MDTM for the probe, REST + RETR for each segment (one control
//! connection per segment, like other download managers).

use crate::error::{Error, Result};
use crate::filename;
use crate::source::{ByteStream, RemoteInfo, Validator};
use bytes::Bytes;
use percent_encoding::percent_decode_str;
use std::time::Duration;
use suppaftp::tokio::AsyncFtpStream;
use suppaftp::types::FileType;
use suppaftp::FtpError;
use tokio::io::AsyncReadExt;

#[derive(Clone, Debug)]
pub struct FtpSource {
    pub url: String,
    /// User name and password; anonymous without.
    pub login: Option<(String, String)>,
    pub connect_timeout: Duration,
    /// How long the server may take to answer a command.
    pub answer_timeout: Duration,
}

struct Target {
    addr: String,
    user: String,
    pass: String,
    path: String,
}

fn target(u: &str, login: &Option<(String, String)>) -> Result<Target> {
    let (url, typed) = crate::web::split_login(u)?;
    if url.scheme() != "ftp" {
        return Err(Error::Invalid("only plain ftp:// is supported in this version".into()));
    }
    let host = url.host_str().ok_or_else(|| Error::Invalid("missing host".into()))?;
    let port = url.port().unwrap_or(21);
    let (user, pass) = login.clone().or(typed).unwrap_or_else(|| ("anonymous".into(), "falcon@".into()));
    let path = percent_decode_str(url.path()).decode_utf8_lossy().into_owned();
    // commands are lines: a line break in here would be a command of its own
    if [&user, &pass, &path].iter().any(|s| s.contains(['\r', '\n', '\0'])) {
        return Err(Error::Invalid("this FTP address has characters that aren't allowed".into()));
    }
    Ok(Target { addr: format!("{host}:{port}"), user, pass, path })
}

fn map_err(e: FtpError) -> Error {
    match e {
        FtpError::ConnectionError(e) => Error::Network(e.to_string()),
        FtpError::UnexpectedResponse(r) => {
            let code = r.status.code();
            // 4xx are temporary in FTP (e.g. 421 too many connections); 5xx are final
            if (400..500).contains(&code) {
                Error::Network(format!("FTP {code}"))
            } else if code == 550 {
                Error::LinkExpired(550)
            } else {
                Error::Invalid(format!("FTP server answered {code}"))
            }
        }
        other => Error::Network(other.to_string()),
    }
}

/// A command the server may not know. A broken connection or silence isn't a "no".
fn optional<T>(r: Result<T>) -> Result<Option<T>> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(Error::Network(e)) if !e.starts_with("FTP ") => Err(Error::Network(e)),
        Err(Error::Timeout) => Err(Error::Timeout),
        Err(_) => Ok(None),
    }
}

impl FtpSource {
    /// Waits for the server's answer, but not for ever.
    async fn ask<T>(&self, f: impl std::future::Future<Output = std::result::Result<T, FtpError>>) -> Result<T> {
        tokio::time::timeout(self.answer_timeout, f).await.map_err(|_| Error::Timeout)?.map_err(map_err)
    }

    async fn connect(&self, t: &Target) -> Result<AsyncFtpStream> {
        let mut ftp = tokio::time::timeout(self.connect_timeout, AsyncFtpStream::connect(t.addr.as_str()))
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(map_err)?;
        // data connections go to the server itself, whatever address it names: a server could
        // otherwise make Falcon connect to other computers on the network
        ftp.set_passive_nat_workaround(true);
        self.ask(ftp.login(t.user.as_str(), t.pass.as_str())).await?;
        self.ask(ftp.transfer_type(FileType::Binary)).await?;
        Ok(ftp)
    }

    pub async fn probe(&self) -> Result<RemoteInfo> {
        let t = target(&self.url, &self.login)?;
        let mut ftp = self.connect(&t).await?;
        let total = optional(self.ask(ftp.size(t.path.as_str())).await)?.map(|s| s as u64);
        let last_modified = optional(self.ask(ftp.mdtm(t.path.as_str())).await)?.map(|d| d.to_string());
        let resumable = match optional(self.ask(ftp.feat()).await)? {
            Some(f) => f.contains_key("REST"),
            None => true, // most servers support REST even without FEAT
        } && total.is_some();
        let _ = tokio::time::timeout(Duration::from_secs(1), ftp.quit()).await; // only politeness
        let u = url::Url::parse(&self.url).map_err(|e| Error::Invalid(e.to_string()))?;
        Ok(RemoteInfo { final_url: self.url.clone(), total, resumable, etag: None, last_modified, filename: filename::pick_filename(None, &u), content_type: None })
    }

    pub async fn open(&self, start: u64, _end: Option<u64>, v: &Validator, want_range: bool) -> Result<(ByteStream, bool)> {
        let t = target(&self.url, &self.login)?;
        let mut ftp = self.connect(&t).await?;
        if let Some(total) = v.total {
            if let Some(s) = optional(self.ask(ftp.size(t.path.as_str())).await)? {
                if s as u64 != total {
                    return Err(Error::RemoteChanged);
                }
            }
        }
        if want_range && start > 0 {
            let from = usize::try_from(start).map_err(|_| Error::RangeNotHonoured)?;
            self.ask(ftp.resume_transfer(from)).await?;
        }
        let ts = self.ask(ftp.retr_as_stream(t.path.as_str())).await?;
        let state = Some((ftp, ts, vec![0u8; 64 * 1024]));
        // Without a size, a cut connection looks like the end of the file: only the server's
        // "226 transfer complete" proves that everything arrived.
        let unknown_size = v.total.is_none();
        let s = futures_util::stream::unfold(state, move |st| async move {
            let (ftp, mut ts, mut buf) = st?;
            match ts.read(&mut buf).await {
                Ok(0) if unknown_size => match ts.finish().await {
                    Ok(_) => None,
                    Err(_) => Some((Err(Error::Network("the FTP transfer was cut off".into())), None)),
                },
                Ok(0) => None,
                Ok(n) => {
                    let b = Bytes::copy_from_slice(&buf[..n]);
                    Some((Ok(b), Some((ftp, ts, buf))))
                }
                Err(e) => Some((Err(Error::Network(e.to_string())), None)),
            }
        });
        Ok((Box::pin(s), !(want_range && start > 0) && start > 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_commands_in_addresses() {
        let t = target("ftp://me:p%20w@s.test:2121/a%20b/%D9%85.bin", &None).unwrap();
        assert_eq!((t.addr.as_str(), t.user.as_str(), t.pass.as_str(), t.path.as_str()), ("s.test:2121", "me", "p w", "/a b/م.bin"));
        for bad in ["ftp://s.test/a%0D%0ADELE%20x", "ftp://a%0Ab@s.test/x", "ftp://a:b%0D@s.test/x", "ftp://s.test/%00", "ftps://s.test/x"] {
            assert!(target(bad, &None).is_err(), "{bad}");
        }
        assert!(target("ftp://s.test/x", &Some(("u\r\nDELE x".into(), "p".into()))).is_err());
        assert_eq!(target("ftp://s.test/x", &Some(("u".into(), "p".into()))).unwrap().user, "u");
    }
}
