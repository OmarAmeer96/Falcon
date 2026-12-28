//! Windows sign-in for downloads (NTLM, Negotiate / Kerberos) through WinHTTP, which does the
//! handshake on its own connection and signs in as you (or with the login saved for the site).
//! Used only for sites that ask for Windows sign-in; everything else goes through reqwest.

#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

use crate::error::{Error, Result};
use crate::source::{check_part, range_headers, read_probe, ByteStream, RemoteInfo, Validator};
use bytes::Bytes;
use std::time::Duration;
use url::Url;

#[derive(Clone)]
pub struct WinHttpSource {
    pub url: String,
    pub secrets: crate::web::Secrets,
    pub proxies: crate::net::ProxyResolver,
    pub user_agent: String,
    pub connect_timeout: Duration,
    pub read_timeout: Duration,
}

/// May Falcon sign in to this site with the Windows account by itself? Only on this computer, on
/// the local network (names without a dot) and in the computer's own domain, like a browser: any
/// other site that asks could be collecting sign-ins. For those, a login saved for the site is used.
fn windows_account_ok(site: &Url, own_domain: Option<&str>) -> bool {
    match site.host() {
        Some(url::Host::Domain(d)) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            let ours = own_domain.map(|o| o.trim_matches('.').to_ascii_lowercase()).filter(|o| o.contains('.'));
            !d.contains('.') || ours.is_some_and(|o| d == o || d.ends_with(&format!(".{o}")))
        }
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// Header lines for WinHTTP, which takes them as one text: a line break inside a value would
/// become a header of its own.
fn header_lines(headers: &[(String, String)]) -> String {
    let clean = |s: &str| !s.is_empty() && !s.contains(['\r', '\n', '\0']);
    headers.iter().filter(|(k, v)| clean(k) && clean(v) && !k.contains(':') && !k.eq_ignore_ascii_case("user-agent")).map(|(k, v)| format!("{k}: {v}\r\n")).collect()
}

struct Head {
    status: u16,
    url: Url,
    headers: Vec<(String, String)>,
}

impl Head {
    fn get(&self, name: reqwest::header::HeaderName) -> Option<String> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name.as_str())).map(|(_, v)| v.clone())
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
        let head = tokio::task::spawn_blocking(move || win::send(&me, Some("bytes=0-0".into()), None).map(|r| r.1)).await.map_err(|e| Error::Io(e.to_string()))??;
        read_probe(head.status, head.url.to_string(), |k| head.get(k))
    }

    pub async fn open(&self, start: u64, end: Option<u64>, v: &Validator, want_range: bool) -> Result<(ByteStream, bool)> {
        let (range, if_range) = match want_range.then(|| range_headers(start, end, v)) {
            Some((r, same)) => (Some(r), same),
            None => (None, None),
        };
        let (tx, rx) = tokio::sync::mpsc::channel::<Result<Bytes>>(8);
        let me = self.clone();
        let (head_tx, head_rx) = tokio::sync::oneshot::channel();
        tokio::task::spawn_blocking(move || win::request_stream(&me, range, if_range, head_tx, tx));
        let head = head_rx.await.map_err(|_| Error::Network("the connection closed".into()))??;
        let whole = check_part(head.status, start, v, want_range, |k| head.get(k))?;
        let s = futures_util::stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|item| (item, rx)) });
        Ok((Box::pin(s), whole))
    }
}

#[cfg(windows)]
mod win {
    use super::{Head, WinHttpSource};
    use crate::creds::Login;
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

    /// Closed from the inside out: the request first, the session last.
    pub struct Req {
        request: H,
        _connect: H,
        _session: H,
    }

    enum Answer {
        Final(Req, Head),
        Redirect(url::Url),
    }

    /// Sends the request and follows redirects. Each site is asked on its own: it gets the
    /// headers meant for it, and only its own login.
    pub fn send(src: &WinHttpSource, range: Option<String>, if_range: Option<String>) -> Result<(Req, Head)> {
        let (mut at, typed) = crate::web::split_login(&src.url)?;
        let mut typed = typed.map(|(user, password)| Login { host: String::new(), user, password });
        let mut downgraded = false;
        for _ in 0..=10 {
            let login = if downgraded { None } else { typed.take().or_else(|| crate::creds::find(&at)) };
            match ask(src, &at, login, !downgraded, &range, &if_range)? {
                Answer::Final(r, h) => return Ok((r, h)),
                Answer::Redirect(next) => {
                    downgraded |= at.scheme() == "https" && next.scheme() == "http";
                    at = next;
                }
            }
        }
        Err(Error::Invalid("the site keeps sending Falcon on to other addresses".into()))
    }

    /// One request to one site, answering its sign-in challenges (Negotiate, NTLM, Digest, Basic)
    /// with `login`, or with the Windows account where that is safe.
    fn ask(src: &WinHttpSource, at: &url::Url, login: Option<Login>, may_sign_in: bool, range: &Option<String>, if_range: &Option<String>) -> Result<Answer> {
        let host = at.host_str().unwrap_or("").to_string();
        let needs_login = || Error::NeedsLogin(crate::web::site_name(at));
        let port = at.port_or_known_default().unwrap_or(80);
        let secure = at.scheme() == "https";
        let mut object = at.path().to_string();
        if let Some(q) = at.query() {
            object.push('?');
            object.push_str(q);
        }
        let account = may_sign_in && super::windows_account_ok(at, std::env::var("USERDNSDOMAIN").ok().as_deref());
        let proxy = src
            .proxies
            .proxy_for(at)
            .and_then(|p| url::Url::parse(&p).ok())
            .filter(|p| p.scheme().starts_with("http"))
            .map(|p| format!("{}:{}", p.host_str().unwrap_or(""), p.port_or_known_default().unwrap_or(8080)));
        let ms = |d: std::time::Duration| d.as_millis().clamp(1, i32::MAX as u128) as i32;
        unsafe {
            let agent = wide(&src.user_agent);
            let session = match &proxy {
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
            // without these a silent server keeps the thread for as long as it likes
            let (c, r) = (ms(src.connect_timeout), ms(src.read_timeout));
            if WinHttpSetTimeouts(session.0, c, c, r, r) == 0 {
                return Err(last_err("WinHttpSetTimeouts"));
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
            let set = |option: u32, value: u32| WinHttpSetOption(request.0, option, &value as *const u32 as *const c_void, 4) != 0;
            // redirects are followed above, one site at a time
            if !set(WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER) {
                return Err(last_err("WinHttpSetOption"));
            }
            let policy = if account { WINHTTP_AUTOLOGON_SECURITY_LEVEL_LOW } else { WINHTTP_AUTOLOGON_SECURITY_LEVEL_PROXY_ONLY };
            // older Windows has no "only the proxy": then nobody
            if !set(WINHTTP_OPTION_AUTOLOGON_POLICY, policy) && !set(WINHTTP_OPTION_AUTOLOGON_POLICY, WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH) {
                return Err(last_err("WinHttpSetOption"));
            }
            let mut headers = src.secrets.pairs(at);
            headers.retain(|(k, _)| !k.eq_ignore_ascii_case("range") && !k.eq_ignore_ascii_case("if-range"));
            headers.extend(range.clone().map(|r| ("Range".to_string(), r)));
            headers.extend(if_range.clone().map(|r| ("If-Range".to_string(), r)));
            let extra = super::header_lines(&headers);
            if !extra.is_empty() {
                let h = wide(&extra);
                if WinHttpAddRequestHeaders(request.0, h.as_ptr(), u32::MAX, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE) == 0 {
                    return Err(last_err("WinHttpAddRequestHeaders"));
                }
            }
            let mut login = login;
            let mut own_tries = 0;
            for _round in 0..6 {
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
                        return Err(needs_login());
                    }
                    let scheme = [WINHTTP_AUTH_SCHEME_NEGOTIATE, WINHTTP_AUTH_SCHEME_NTLM, WINHTTP_AUTH_SCHEME_DIGEST, WINHTTP_AUTH_SCHEME_BASIC]
                        .into_iter()
                        .find(|s| supported & s != 0)
                        .ok_or_else(needs_login)?;
                    let windows = scheme == WINHTTP_AUTH_SCHEME_NEGOTIATE || scheme == WINHTTP_AUTH_SCHEME_NTLM;
                    // the site's login is never offered to the proxy; the proxy is one the user or
                    // Windows chose, so the Windows account may sign in there
                    let proxy_asks = target == WINHTTP_AUTH_TARGET_PROXY;
                    if let Some(l) = login.take_if(|_| !proxy_asks) {
                        let (uw, pw) = (wide(&l.user), wide(&l.password));
                        if WinHttpSetCredentials(request.0, target, scheme, uw.as_ptr(), pw.as_ptr(), std::ptr::null_mut()) == 0 {
                            return Err(last_err("signing in"));
                        }
                        own_tries = 9; // that was the answer: no other one follows
                    } else if windows && (proxy_asks || account) && own_tries < 2 {
                        own_tries += 1;
                        WinHttpSetCredentials(request.0, target, scheme, std::ptr::null(), std::ptr::null(), std::ptr::null_mut());
                    } else {
                        return Err(needs_login());
                    }
                    continue;
                }
                let raw = query_string(request.0, WINHTTP_QUERY_RAW_HEADERS_CRLF)?;
                let headers: Vec<(String, String)> = raw
                    .lines()
                    .skip(1)
                    .filter_map(|l| l.split_once(':'))
                    .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                    .collect();
                let head = Head { status: status as u16, url: at.clone(), headers };
                if matches!(status, 301 | 302 | 303 | 307 | 308) {
                    if let Some(l) = head.get(reqwest::header::LOCATION) {
                        return Ok(Answer::Redirect(crate::web::next_address(at, l.as_bytes())?));
                    }
                }
                return Ok(Answer::Final(Req { request, _connect: connect, _session: session }, head));
            }
            Err(needs_login())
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

    pub fn request_stream(
        src: &WinHttpSource,
        range: Option<String>,
        if_range: Option<String>,
        head_tx: tokio::sync::oneshot::Sender<Result<Head>>,
        tx: tokio::sync::mpsc::Sender<Result<Bytes>>,
    ) {
        let (req, head) = match send(src, range, if_range) {
            Ok(v) => v,
            Err(e) => {
                let _ = head_tx.send(Err(e));
                return;
            }
        };
        if head_tx.send(Ok(head)).is_err() {
            return;
        }
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let mut read = 0u32;
            let ok = unsafe { WinHttpReadData(req.request.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read) };
            if ok == 0 {
                let _ = tx.blocking_send(Err(last_err("reading data")));
                return;
            }
            if read == 0 {
                return; // end of the body
            }
            if tx.blocking_send(Ok(Bytes::copy_from_slice(&buf[..read as usize]))).is_err() {
                return; // the download stopped listening (paused)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_account_stays_in_the_neighbourhood() {
        let ok = |u: &str, d: Option<&str>| windows_account_ok(&Url::parse(u).unwrap(), d);
        for u in ["http://intranet/x", "http://localhost:1/", "http://127.0.0.1:80/", "http://[::1]/"] {
            assert!(ok(u, None), "{u}");
        }
        for u in ["https://files.example.com/", "http://10.0.0.1/", "http://192.168.1.4/", "http://corp.example/"] {
            assert!(!ok(u, None), "{u}");
        }
        assert!(ok("https://files.corp.example/", Some("CORP.EXAMPLE")));
        assert!(!ok("https://corp.example.evil.test/", Some("CORP.EXAMPLE")));
        assert!(!ok("https://notcorp.example/", Some("CORP.EXAMPLE")));
        assert!(!ok("https://a.com/", Some("COM")));
    }

    #[test]
    fn no_header_can_smuggle_another() {
        let h = |k: &str, v: &str| (k.to_string(), v.to_string());
        let lines = header_lines(&[h("Referer", "https://a.test/"), h("X", "1\r\nCookie: stolen"), h("A\nB", "2"), h("User-Agent", "ua"), h("Range", "bytes=0-")]);
        assert_eq!(lines, "Referer: https://a.test/\r\nRange: bytes=0-\r\n");
    }
}
