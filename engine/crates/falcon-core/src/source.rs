//! Where bytes come from. HTTP(S) now; FTP plugs in as another variant.

use crate::error::{Error, Result};
use crate::filename;
use bytes::Bytes;
use futures_util::{Stream, StreamExt};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, ETAG, IF_RANGE, LAST_MODIFIED, RANGE};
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
    pub client: reqwest::Client,
    pub url: String,
    pub headers: HeaderMap,
}

pub fn build_client(user_agent: &str, connect_timeout: Duration) -> reqwest::Client {
    build_client_with(user_agent, connect_timeout, None)
}

/// The HTTP client, with proxies chosen per address by `proxies` (None = the system default).
pub fn build_client_with(user_agent: &str, connect_timeout: Duration, proxies: Option<crate::net::ProxyResolver>) -> reqwest::Client {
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
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .expect("http client")
}

pub fn header_map(pairs: &[(String, String)]) -> HeaderMap {
    let mut h = HeaderMap::new();
    for (k, v) in pairs {
        if let (Ok(k), Ok(v)) = (HeaderName::from_bytes(k.as_bytes()), HeaderValue::from_str(v)) {
            h.insert(k, v);
        }
    }
    h
}

fn hdr(h: &HeaderMap, name: reqwest::header::HeaderName) -> Option<String> {
    h.get(name).and_then(|v| v.to_str().ok()).map(|s| s.to_string())
}

/// Parses `bytes a-b/total` (total may be `*`).
pub fn parse_content_range(v: &str) -> Option<(u64, u64, Option<u64>)> {
    let v = v.trim().strip_prefix("bytes")?.trim();
    let (range, total) = v.split_once('/')?;
    let (a, b) = range.split_once('-')?;
    let total = if total.trim() == "*" { None } else { total.trim().parse().ok() };
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?, total))
}

pub(crate) fn status_error(code: u16) -> Error {
    match code {
        401 | 403 | 404 | 410 => Error::LinkExpired(code),
        _ => Error::Http(code),
    }
}

impl HttpSource {
    pub async fn probe(&self) -> Result<RemoteInfo> {
        let resp = self.client.get(&self.url).headers(self.headers.clone()).header(RANGE, "bytes=0-0").send().await?;
        let status = resp.status().as_u16();
        let final_url = resp.url().to_string();
        let h = resp.headers().clone();
        drop(resp); // don't read the body
        let etag = hdr(&h, ETAG);
        let last_modified = hdr(&h, LAST_MODIFIED);
        let cd = hdr(&h, CONTENT_DISPOSITION);
        let content_type = hdr(&h, reqwest::header::CONTENT_TYPE);
        let (total, resumable) = match status {
            206 => {
                let total = hdr(&h, CONTENT_RANGE).and_then(|v| parse_content_range(&v)).and_then(|r| r.2);
                (total, total.is_some())
            }
            200 => (hdr(&h, CONTENT_LENGTH).and_then(|v| v.parse().ok()), false),
            416 => (Some(0), false),
            c => return Err(status_error(c)),
        };
        let u = url::Url::parse(&final_url).map_err(|e| Error::Invalid(e.to_string()))?;
        Ok(RemoteInfo { final_url, total, resumable, etag, last_modified, filename: filename::pick_filename(cd.as_deref(), &u), content_type })
    }

    /// Opens `[start, end)` (end `None` = to the end of the file).
    /// Returns the stream and whether the server sent the whole file instead of the range.
    pub async fn open(&self, start: u64, end: Option<u64>, v: &Validator, want_range: bool) -> Result<(ByteStream, bool)> {
        let mut req = self.client.get(&self.url).headers(self.headers.clone());
        if want_range {
            let r = match end {
                Some(e) => format!("bytes={}-{}", start, e.saturating_sub(1)),
                None => format!("bytes={start}-"),
            };
            req = req.header(RANGE, r);
            if let Some(et) = v.etag.as_ref().filter(|e| !e.starts_with("W/")) {
                req = req.header(IF_RANGE, et);
            } else if let Some(lm) = &v.last_modified {
                req = req.header(IF_RANGE, lm);
            }
        }
        let resp = req.send().await?;
        let status = resp.status().as_u16();
        let h = resp.headers();
        let etag = hdr(h, ETAG);
        let lm = hdr(h, LAST_MODIFIED);
        let whole;
        match status {
            206 => {
                let (a, _b, total) = hdr(h, CONTENT_RANGE).and_then(|s| parse_content_range(&s)).ok_or(Error::RangeNotHonoured)?;
                if a != start {
                    return Err(Error::RangeNotHonoured);
                }
                if v.conflicts_with(etag.as_deref(), lm.as_deref(), total) {
                    return Err(Error::RemoteChanged);
                }
                whole = false;
            }
            200 => {
                let total = hdr(h, CONTENT_LENGTH).and_then(|s| s.parse().ok());
                if v.conflicts_with(etag.as_deref(), lm.as_deref(), total) {
                    return Err(Error::RemoteChanged);
                }
                if want_range && start > 0 {
                    return Err(Error::RangeNotHonoured);
                }
                whole = true;
            }
            c => return Err(status_error(c)),
        }
        let s = resp.bytes_stream().map(|r| r.map_err(Error::from));
        Ok((Box::pin(s), whole))
    }
}

#[derive(Clone)]
pub enum Source {
    Http(HttpSource),
    Ftp(crate::ftp::FtpSource),
}

impl Source {
    pub async fn probe(&self) -> Result<RemoteInfo> {
        match self {
            Source::Http(s) => s.probe().await,
            Source::Ftp(s) => s.probe().await,
        }
    }
    pub async fn open(&self, start: u64, end: Option<u64>, v: &Validator, want_range: bool) -> Result<(ByteStream, bool)> {
        match self {
            Source::Http(s) => s.open(start, end, v, want_range).await,
            Source::Ftp(s) => s.open(start, end, v, want_range).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn content_range() {
        assert_eq!(parse_content_range("bytes 0-0/1234"), Some((0, 0, Some(1234))));
        assert_eq!(parse_content_range("bytes 10-19/*"), Some((10, 19, None)));
        assert_eq!(parse_content_range("garbage"), None);
    }
    #[test]
    fn validator() {
        let v = Validator { etag: Some("\"a\"".into()), last_modified: None, total: Some(10) };
        assert!(!v.conflicts_with(Some("W/\"a\""), None, Some(10)));
        assert!(v.conflicts_with(Some("\"b\""), None, Some(10)));
        assert!(v.conflicts_with(None, None, Some(11)));
    }
}
