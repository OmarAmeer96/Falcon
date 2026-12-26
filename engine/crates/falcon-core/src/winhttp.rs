//! Windows sign-in for downloads (NTLM, Negotiate / Kerberos) through WinHTTP, which does the
//! handshake on its own connection and signs in as you (or with the login saved for the site).
//! Used only for sites that ask for Windows sign-in; everything else goes through reqwest.

#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

use crate::error::{Error, Result};
use crate::source::{parse_content_range, ByteStream, RemoteInfo, Validator};
use bytes::Bytes;

#[derive(Clone)]
pub struct WinHttpSource {
    pub url: String,
    pub headers: Vec<(String, String)>,
    /// "host:port" of an HTTP proxy, or None for a direct connection.
    pub proxy: Option<String>,
    pub user_agent: String,
}

struct Head {
    status: u16,
    final_url: String,
    headers: Vec<(String, String)>,
}

impl Head {
    fn get(&self, name: &str) -> Option<String> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone())
    }
}

#[cfg(not(windows))]
impl WinHttpSource {
    pub async fn probe(&self) -> Result<RemoteInfo> {
        Err(Error::Invalid("This site uses Windows sign-in (NTLM or Kerberos), which works only on Windows.".into()))
    }
    pub async fn open(&self, _start: u64, _end: Option<u64>, _v: &Validator, _want_range: bool) -> Result<(ByteStream, bool)> {
        Err(Error::Invalid("This site uses Windows sign-in (NTLM or Kerberos), which works only on Windows.".into()))
    }
}

#[cfg(windows)]
impl WinHttpSource {
    pub async fn probe(&self) -> Result<RemoteInfo> {
        let me = self.clone();
        let (head, _) = tokio::task::spawn_blocking(move || win::request(&me, Some("bytes=0-0".into()), None, false))
            .await
            .map_err(|e| Error::Io(e.to_string()))??;
        let etag = head.get("etag");
        let last_modified = head.get("last-modified");
        let cd = head.get("content-disposition");
        let content_type = head.get("content-type");
        let (total, resumable) = match head.status {
            206 => {
                let total = head.get("content-range").and_then(|v| parse_content_range(&v)).and_then(|r| r.2);
                (total, total.is_some())
            }
            200 => (head.get("content-length").and_then(|v| v.parse().ok()), false),
            416 => (Some(0), false),
            c => return Err(crate::source::status_error(c)),
        };
        let u = url::Url::parse(&head.final_url).map_err(|e| Error::Invalid(e.to_string()))?;
        Ok(RemoteInfo { final_url: head.final_url.clone(), total, resumable, etag, last_modified, filename: crate::filename::pick_filename(cd.as_deref(), &u), content_type })
    }

    pub async fn open(&self, start: u64, end: Option<u64>, v: &Validator, want_range: bool) -> Result<(ByteStream, bool)> {
        let range = want_range.then(|| match end {
            Some(e) => format!("bytes={}-{}", start, e.saturating_sub(1)),
            None => format!("bytes={start}-"),
        });
        let if_range = if want_range { v.etag.clone().filter(|e| !e.starts_with("W/")).or_else(|| v.last_modified.clone()) } else { None };
        let (tx, rx) = tokio::sync::mpsc::channel::<Result<Bytes>>(8);
        let me = self.clone();
        let (head_tx, head_rx) = tokio::sync::oneshot::channel();
        tokio::task::spawn_blocking(move || {
            let _ = win::request_stream(&me, range, if_range, head_tx, tx);
        });
        let head = head_rx.await.map_err(|_| Error::Network("the connection closed".into()))??;
        let etag = head.get("etag");
        let lm = head.get("last-modified");
        let whole = match head.status {
            206 => {
                let (a, _b, total) = head.get("content-range").and_then(|s| parse_content_range(&s)).ok_or(Error::RangeNotHonoured)?;
                if a != start {
                    return Err(Error::RangeNotHonoured);
                }
                if v.conflicts_with(etag.as_deref(), lm.as_deref(), total) {
                    return Err(Error::RemoteChanged);
                }
                false
            }
            200 => {
                let total = head.get("content-length").and_then(|s| s.parse().ok());
                if v.conflicts_with(etag.as_deref(), lm.as_deref(), total) {
                    return Err(Error::RemoteChanged);
                }
                if want_range && start > 0 {
                    return Err(Error::RangeNotHonoured);
                }
                true
            }
            c => return Err(crate::source::status_error(c)),
        };
        let s = futures_util::stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|item| (item, rx)) });
        Ok((Box::pin(s), whole))
    }
}

#[cfg(windows)]
mod win {
    use super::{Head, WinHttpSource};
    use crate::error::{Error, Result};
    use bytes::Bytes;
    use std::ffi::c_void;
    use windows_sys::Win32::Networking::WinHttp::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct H(*mut c_void);
    impl Drop for H {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }

    fn last_err(what: &str) -> Error {
        Error::Network(format!("{what}: {}", std::io::Error::last_os_error()))
    }

    struct Req {
        _session: H,
        _connect: H,
        request: H,
    }

    /// Sends the request, answering sign-in challenges (Negotiate, NTLM, Basic) with your Windows
    /// account or the login saved for the site. Returns the response head.
    fn send(src: &WinHttpSource, range: Option<String>, if_range: Option<String>) -> Result<(Req, Head)> {
        let u = url::Url::parse(&src.url).map_err(|e| Error::Invalid(e.to_string()))?;
        let host = u.host_str().unwrap_or("").to_string();
        let port = u.port_or_known_default().unwrap_or(80);
        let secure = u.scheme() == "https";
        let mut object = u.path().to_string();
        if let Some(q) = u.query() {
            object.push('?');
            object.push_str(q);
        }
        unsafe {
            let agent = wide(&src.user_agent);
            let session = match &src.proxy {
                Some(p) => {
                    let pw = wide(p);
                    let bypass = wide("<local>");
                    H(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_NAMED_PROXY, pw.as_ptr(), bypass.as_ptr(), 0))
                }
                None => H(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, std::ptr::null(), std::ptr::null(), 0)),
            };
            if session.0.is_null() {
                return Err(last_err("WinHttpOpen"));
            }
            let host_w = wide(&host);
            let connect = H(WinHttpConnect(session.0, host_w.as_ptr(), port, 0));
            if connect.0.is_null() {
                return Err(last_err("WinHttpConnect"));
            }
            let verb = wide("GET");
            let obj = wide(&object);
            let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
            let request = H(WinHttpOpenRequest(connect.0, verb.as_ptr(), obj.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), flags));
            if request.0.is_null() {
                return Err(last_err("WinHttpOpenRequest"));
            }
            // sign in with the Windows account to any server that asks (like a browser on an intranet)
            let policy: u32 = WINHTTP_AUTOLOGON_SECURITY_LEVEL_LOW;
            WinHttpSetOption(request.0, WINHTTP_OPTION_AUTOLOGON_POLICY, &policy as *const u32 as *const c_void, 4);
            let mut extra = String::new();
            for (k, v) in &src.headers {
                if k.eq_ignore_ascii_case("user-agent") {
                    continue;
                }
                extra.push_str(&format!("{k}: {v}\r\n"));
            }
            if let Some(r) = &range {
                extra.push_str(&format!("Range: {r}\r\n"));
            }
            if let Some(ir) = &if_range {
                extra.push_str(&format!("If-Range: {ir}\r\n"));
            }
            if !extra.is_empty() {
                let h = wide(&extra);
                WinHttpAddRequestHeaders(request.0, h.as_ptr(), u32::MAX, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE);
            }
            let login = crate::creds::find(&host);
            let mut tried_creds = false;
            for _round in 0..4 {
                if WinHttpSendRequest(request.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) == 0 {
                    return Err(last_err("sending the request"));
                }
                if WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0 {
                    return Err(last_err("reading the answer"));
                }
                let status = query_number(request.0, WINHTTP_QUERY_STATUS_CODE)?;
                if status == 401 || status == 407 {
                    let (mut supported, mut first, mut target) = (0u32, 0u32, 0u32);
                    if WinHttpQueryAuthSchemes(request.0, &mut supported, &mut first, &mut target) == 0 {
                        return Err(Error::NeedsLogin(host));
                    }
                    let scheme = [WINHTTP_AUTH_SCHEME_NEGOTIATE, WINHTTP_AUTH_SCHEME_NTLM, WINHTTP_AUTH_SCHEME_DIGEST, WINHTTP_AUTH_SCHEME_BASIC]
                        .into_iter()
                        .find(|s| supported & s != 0)
                        .ok_or_else(|| Error::NeedsLogin(host.clone()))?;
                    match &login {
                        Some(l) if !tried_creds => {
                            tried_creds = true;
                            let (uw, pw) = (wide(&l.user), wide(&l.password));
                            WinHttpSetCredentials(request.0, target, scheme, uw.as_ptr(), pw.as_ptr(), std::ptr::null_mut());
                        }
                        _ if scheme == WINHTTP_AUTH_SCHEME_NEGOTIATE || scheme == WINHTTP_AUTH_SCHEME_NTLM => {
                            if tried_creds || _round >= 2 {
                                return Err(Error::NeedsLogin(host));
                            }
                            // no saved login: sign in as the current Windows user
                            WinHttpSetCredentials(request.0, target, scheme, std::ptr::null(), std::ptr::null(), std::ptr::null_mut());
                        }
                        _ => return Err(Error::NeedsLogin(host)),
                    }
                    continue;
                }
                let raw = query_string(request.0, WINHTTP_QUERY_RAW_HEADERS_CRLF)?;
                let headers = raw
                    .lines()
                    .skip(1)
                    .filter_map(|l| l.split_once(':'))
                    .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                    .collect();
                let final_url = query_url(request.0).unwrap_or_else(|| src.url.clone());
                return Ok((Req { _session: session, _connect: connect, request }, Head { status: status as u16, final_url, headers }));
            }
            Err(Error::NeedsLogin(host))
        }
    }

    unsafe fn query_number(h: *mut c_void, what: u32) -> Result<u32> {
        let mut v = 0u32;
        let mut len = 4u32;
        if WinHttpQueryHeaders(h, what | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null(), &mut v as *mut u32 as *mut c_void, &mut len, std::ptr::null_mut()) == 0 {
            return Err(last_err("reading the status"));
        }
        Ok(v)
    }

    unsafe fn query_string(h: *mut c_void, what: u32) -> Result<String> {
        let mut len = 0u32;
        WinHttpQueryHeaders(h, what, std::ptr::null(), std::ptr::null_mut(), &mut len, std::ptr::null_mut());
        let mut buf = vec![0u16; (len as usize / 2) + 1];
        if WinHttpQueryHeaders(h, what, std::ptr::null(), buf.as_mut_ptr() as *mut c_void, &mut len, std::ptr::null_mut()) == 0 {
            return Err(last_err("reading the headers"));
        }
        Ok(String::from_utf16_lossy(&buf[..len as usize / 2]))
    }

    unsafe fn query_url(h: *mut c_void) -> Option<String> {
        let mut len = 0u32;
        WinHttpQueryOption(h, WINHTTP_OPTION_URL, std::ptr::null_mut(), &mut len);
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u16; len as usize / 2 + 1];
        if WinHttpQueryOption(h, WINHTTP_OPTION_URL, buf.as_mut_ptr() as *mut c_void, &mut len) == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize / 2]).trim_end_matches('\0').to_string())
    }

    pub fn request(src: &WinHttpSource, range: Option<String>, if_range: Option<String>, _body: bool) -> Result<(Head, ())> {
        let (_req, head) = send(src, range, if_range)?;
        Ok((head, ()))
    }

    pub fn request_stream(
        src: &WinHttpSource,
        range: Option<String>,
        if_range: Option<String>,
        head_tx: tokio::sync::oneshot::Sender<Result<Head>>,
        tx: tokio::sync::mpsc::Sender<Result<Bytes>>,
    ) -> Result<()> {
        let (req, head) = match send(src, range, if_range) {
            Ok(v) => v,
            Err(e) => {
                let _ = head_tx.send(Err(e));
                return Ok(());
            }
        };
        if head_tx.send(Ok(head)).is_err() {
            return Ok(());
        }
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let mut read = 0u32;
            let ok = unsafe { WinHttpReadData(req.request.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read) };
            if ok == 0 {
                let _ = tx.blocking_send(Err(last_err("reading data")));
                return Ok(());
            }
            if read == 0 {
                return Ok(()); // end of the body
            }
            if tx.blocking_send(Ok(Bytes::copy_from_slice(&buf[..read as usize]))).is_err() {
                return Ok(()); // the download stopped listening (paused)
            }
        }
    }
}
