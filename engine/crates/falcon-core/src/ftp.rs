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
    pub connect_timeout: Duration,
}

struct Target {
    addr: String,
    user: String,
    pass: String,
    path: String,
}

fn target(u: &str) -> Result<Target> {
    let url = url::Url::parse(u).map_err(|e| Error::Invalid(e.to_string()))?;
    if url.scheme() != "ftp" {
        return Err(Error::Invalid("only plain ftp:// is supported in this version".into()));
    }
    let host = url.host_str().ok_or_else(|| Error::Invalid("missing host".into()))?;
    let port = url.port().unwrap_or(21);
    let user = if url.username().is_empty() { "anonymous".to_string() } else { percent_decode_str(url.username()).decode_utf8_lossy().into_owned() };
    let pass = url.password().map(|p| percent_decode_str(p).decode_utf8_lossy().into_owned()).unwrap_or_else(|| "falcon@".into());
    let path = percent_decode_str(url.path()).decode_utf8_lossy().into_owned();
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

impl FtpSource {
    async fn connect(&self, t: &Target) -> Result<AsyncFtpStream> {
        let mut ftp = tokio::time::timeout(self.connect_timeout, AsyncFtpStream::connect(t.addr.as_str()))
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(map_err)?;
        ftp.login(t.user.as_str(), t.pass.as_str()).await.map_err(map_err)?;
        ftp.transfer_type(FileType::Binary).await.map_err(map_err)?;
        Ok(ftp)
    }

    pub async fn probe(&self) -> Result<RemoteInfo> {
        let t = target(&self.url)?;
        let mut ftp = self.connect(&t).await?;
        let total = ftp.size(t.path.as_str()).await.ok().map(|s| s as u64);
        let last_modified = ftp.mdtm(t.path.as_str()).await.ok().map(|d| d.to_string());
        let resumable = match ftp.feat().await {
            Ok(f) => f.contains_key("REST"),
            Err(_) => true, // most servers support REST even without FEAT
        } && total.is_some();
        let _ = ftp.quit().await;
        let u = url::Url::parse(&self.url).map_err(|e| Error::Invalid(e.to_string()))?;
        Ok(RemoteInfo { final_url: self.url.clone(), total, resumable, etag: None, last_modified, filename: filename::pick_filename(None, &u), content_type: None })
    }

    pub async fn open(&self, start: u64, _end: Option<u64>, v: &Validator, want_range: bool) -> Result<(ByteStream, bool)> {
        let t = target(&self.url)?;
        let mut ftp = self.connect(&t).await?;
        if let Some(total) = v.total {
            if let Ok(s) = ftp.size(t.path.as_str()).await {
                if s as u64 != total {
                    return Err(Error::RemoteChanged);
                }
            }
        }
        if want_range && start > 0 {
            ftp.resume_transfer(start as usize).await.map_err(map_err)?;
        }
        let ts = ftp.retr_as_stream(t.path.as_str()).await.map_err(map_err)?;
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
