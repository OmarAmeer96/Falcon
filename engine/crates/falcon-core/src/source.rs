//! Where bytes come from. HTTP(S) now; FTP plugs in as another variant.

use crate::error::{Error, Result};
use crate::filename;
use bytes::Bytes;
use futures_util::{Stream, StreamExt};
use crate::web::{Secrets, Web};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, ETAG, IF_RANGE, LAST_MODIFIED, RANGE};
use std::pin::Pin;
use std::time::Duration;

pub type ByteStream = Pin<Box<dyn Stream<Item = Result<Bytes>> + Send>>;

#[derive(Clone, Debug, PartialEq)]
pub struct RemoteInfo {
    pub final_url: String,
    pub total: Option<u64>,
    pub resumable: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub filename: String,
    pub content_type: Option<String>,
}

/// Values used to make sure we keep downloading the same file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Validator {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub total: Option<u64>,
}

impl Validator {
    /// True if `other` (from a later response) proves the file is different.
    pub fn conflicts_with(&self, etag: Option<&str>, lm: Option<&str>, total: Option<u64>) -> bool {
        let weakless = |s: &str| s.trim_start_matches("W/").to_string();
        if let (Some(a), Some(b)) = (&self.etag, etag) {
            if weakless(a) != weakless(b) {
                return true;
            }
        } else if let (Some(a), Some(b)) = (&self.last_modified, lm) {
            if a != b {
                return true;
            }
        }
        if let (Some(a), Some(b)) = (self.total, total) {
            if a != b {
                return true;
            }
        }
        false
    }
}

#[derive(Clone)]
pub struct HttpSource {
    pub web: Web,
    pub url: String,
    pub secrets: Secrets,
}

/// The schemes in WWW-Authenticate headers, lower case ("basic", "ntlm", "negotiate", "digest").
pub fn auth_schemes(h: &HeaderMap) -> Vec<String> {
    const KNOWN: [&str; 5] = ["basic", "ntlm", "negotiate", "digest", "kerberos"];
    let mut out = Vec::new();
    for v in h.get_all(reqwest::header::WWW_AUTHENTICATE) {
        let Ok(s) = v.to_str() else { continue };
        // one header can hold several challenges: "Negotiate, NTLM" or "Basic realm=\"x\", NTLM"
        for part in s.split(',') {
            let word = part.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
            if KNOWN.contains(&word.as_str()) && !out.contains(&word) {
                out.push(word);
            }
        }
    }
    out
}

pub fn basic_header(user: &str, password: &str) -> HeaderValue {
    use base64::Engine as _;
    let token = base64::engine::general_purpose::STANDARD.encode(format!("{user}:{password}"));
    HeaderValue::from_str(&format!("Basic {token}")).expect("ascii")
}

pub fn build_client(user_agent: &str, connect_timeout: Duration) -> reqwest::Client {
    client_builder(user_agent, connect_timeout, None).redirect(reqwest::redirect::Policy::limited(10)).build().expect("http client")
}

/// Falcon's HTTP settings, with proxies chosen per address by `proxies` (None = the system default).
pub(crate) fn client_builder(user_agent: &str, connect_timeout: Duration, proxies: Option<crate::net::ProxyResolver>) -> reqwest::ClientBuilder {
    let mut b = reqwest::Client::builder();
    if let Some(r) = proxies {
        b = b.proxy(reqwest::Proxy::custom(move |u| r.proxy_for(u).and_then(|p| url::Url::parse(&p).ok())));
    }
    b.user_agent(user_agent)
        .connect_timeout(connect_timeout)
        // one TCP connection per segment, like other download managers; HTTP/2 would multiplex them
        .http1_only()
        .tcp_nodelay(true)
        .pool_idle_timeout(Duration::from_secs(30))
}

fn hdr(h: &HeaderMap, name: reqwest::header::HeaderName) -> Option<String> {
    // not `to_str`: some servers send file names as plain UTF-8
    h.get(name).map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned())
}

/// Parses `bytes a-b/total` (total may be `*`). A range that can't be right is refused.
pub fn parse_content_range(v: &str) -> Option<(u64, u64, Option<u64>)> {
    let v = v.trim().strip_prefix("bytes")?.trim();
    let (range, total) = v.split_once('/')?;
    let (a, b) = range.split_once('-')?;
    let total = if total.trim() == "*" { None } else { total.trim().parse().ok() };
    let (a, b): (u64, u64) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (a <= b && b < u64::MAX && total.is_none_or(|t: u64| b < t)).then_some((a, b, total))
}

/// What a server says about a file, from the answer to a request for its first byte.
pub(crate) fn read_probe(status: u16, final_url: String, get: impl Fn(HeaderName) -> Option<String>) -> Result<RemoteInfo> {
    let (total, resumable) = match status {
        206 => {
            let total = get(CONTENT_RANGE).and_then(|v| parse_content_range(&v)).and_then(|r| r.2);
            (total, total.is_some())
        }
        200 => (get(CONTENT_LENGTH).and_then(|v| v.parse().ok()), false),
        416 => (Some(0), false),
        c => return Err(status_error(c)),
    };
    let u = url::Url::parse(&final_url).map_err(|e| Error::Invalid(e.to_string()))?;
    let filename = filename::pick_filename(get(CONTENT_DISPOSITION).as_deref(), &u);
    Ok(RemoteInfo { final_url, total, resumable, etag: get(ETAG), last_modified: get(LAST_MODIFIED), filename, content_type: get(CONTENT_TYPE) })
}

/// Checks that the answer is the part asked for, of the same file. Returns whether the server
/// sends the whole file instead.
pub(crate) fn check_part(status: u16, start: u64, v: &Validator, want_range: bool, get: impl Fn(HeaderName) -> Option<String>) -> Result<bool> {
    let changed = |total| v.conflicts_with(get(ETAG).as_deref(), get(LAST_MODIFIED).as_deref(), total);
    match status {
        206 => {
            let (a, _, total) = get(CONTENT_RANGE).and_then(|s| parse_content_range(&s)).ok_or(Error::RangeNotHonoured)?;
            if a != start {
                return Err(Error::RangeNotHonoured);
            }
            if changed(total) {
                return Err(Error::RemoteChanged);
            }
            Ok(false)
        }
        200 => {
            if changed(get(CONTENT_LENGTH).and_then(|s| s.parse().ok())) {
                return Err(Error::RemoteChanged);
            }
            if want_range && start > 0 {
                return Err(Error::RangeNotHonoured);
            }
            Ok(true)
        }
        c => Err(status_error(c)),
    }
}

/// The range to ask for, and what must still be true of the file for the server to honour it.
pub(crate) fn range_headers(start: u64, end: Option<u64>, v: &Validator) -> (String, Option<String>) {
    let range = match end {
        Some(e) => format!("bytes={}-{}", start, e.saturating_sub(1)),
        None => format!("bytes={start}-"),
    };
    (range, v.etag.clone().filter(|e| !e.starts_with("W/")).or_else(|| v.last_modified.clone()))
}

pub(crate) fn status_error(code: u16) -> Error {
    match code {
        401 | 403 | 404 | 410 => Error::LinkExpired(code),
        _ => Error::Http(code),
    }
}

impl HttpSource {
    pub async fn probe(&self) -> Result<RemoteInfo> {
        let first = HeaderMap::from_iter([(RANGE, HeaderValue::from_static("bytes=0-0"))]);
        let resp = self.web.get(&self.url, &self.secrets, &first).await?;
        // the body isn't read: dropping the answer closes it
        read_probe(resp.status().as_u16(), resp.url().to_string(), |k| hdr(resp.headers(), k))
    }

    /// Opens `[start, end)` (end `None` = to the end of the file).
    /// Returns the stream and whether the server sent the whole file instead of the range.
    pub async fn open(&self, start: u64, end: Option<u64>, v: &Validator, want_range: bool) -> Result<(ByteStream, bool)> {
        let mut extra = HeaderMap::new();
        if want_range {
            let (range, same) = range_headers(start, end, v);
            extra.insert(RANGE, HeaderValue::from_str(&range).expect("digits"));
            if let Some(v) = same.and_then(|s| HeaderValue::from_bytes(s.as_bytes()).ok()) {
                extra.insert(IF_RANGE, v);
            }
        }
        let resp = self.web.get(&self.url, &self.secrets, &extra).await?;
        let whole = check_part(resp.status().as_u16(), start, v, want_range, |k| hdr(resp.headers(), k))?;
        let s = resp.bytes_stream().map(|r| r.map_err(Error::from));
        Ok((Box::pin(s), whole))
    }
}

#[derive(Clone)]
pub enum Source {
    Http(HttpSource),
    Ftp(crate::ftp::FtpSource),
    /// Sites with Windows sign-in (NTLM, Negotiate / Kerberos).
    WinHttp(crate::winhttp::WinHttpSource),
}

impl Source {
    pub async fn probe(&self) -> Result<RemoteInfo> {
        match self {
            Source::Http(s) => s.probe().await,
            Source::Ftp(s) => s.probe().await,
            Source::WinHttp(s) => s.probe().await,
        }
    }
    pub async fn open(&self, start: u64, end: Option<u64>, v: &Validator, want_range: bool) -> Result<(ByteStream, bool)> {
        match self {
            Source::Http(s) => s.open(start, end, v, want_range).await,
            Source::Ftp(s) => s.open(start, end, v, want_range).await,
            Source::WinHttp(s) => s.open(start, end, v, want_range).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schemes() {
        let mut h = HeaderMap::new();
        h.append(reqwest::header::WWW_AUTHENTICATE, HeaderValue::from_static("Negotiate, NTLM"));
        h.append(reqwest::header::WWW_AUTHENTICATE, HeaderValue::from_static("Basic realm=\"files, inc\""));
        assert_eq!(auth_schemes(&h), vec!["negotiate", "ntlm", "basic"]);
        assert_eq!(basic_header("u", "p").to_str().unwrap(), "Basic dTpw");
    }
    #[test]
    fn content_range() {
        assert_eq!(parse_content_range("bytes 0-0/1234"), Some((0, 0, Some(1234))));
        assert_eq!(parse_content_range("bytes 10-19/*"), Some((10, 19, None)));
        for bad in ["garbage", "", "bytes", "bytes 5-2/10", "bytes 0-10/10", "bytes 0-/5", "bytes -1/5", "bytes 0-18446744073709551615/*", "bytes 0-1"] {
            assert_eq!(parse_content_range(bad), None, "{bad}");
        }
    }
    #[test]
    fn validator() {
        let v = Validator { etag: Some("\"a\"".into()), last_modified: None, total: Some(10) };
        assert!(!v.conflicts_with(Some("W/\"a\""), None, Some(10)));
        assert!(v.conflicts_with(Some("\"b\""), None, Some(10)));
        assert!(v.conflicts_with(None, None, Some(11)));
    }
}
