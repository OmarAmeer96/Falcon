//! Proxies: none, Windows' own settings (including automatic configuration scripts, through
//! WinHTTP), or proxies you enter (HTTP, HTTPS, SOCKS5).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum ProxyMode {
    /// Connect directly.
    None,
    /// Windows' proxy settings (Settings > Network > Proxy), including setup scripts (PAC) and
    /// automatic detection. On other systems: the HTTP(S)_PROXY variables.
    #[default]
    System,
    /// Proxies you enter. `http` is used for http:// addresses, `https` for https:// (falls back
    /// to `http`), `socks` (socks5://host:port) for everything when set. Addresses may carry
    /// user:password@. `bypass`: hosts that connect directly ("*.corp", "<local>").
    Manual { http: Option<String>, https: Option<String>, socks: Option<String>, bypass: Vec<String> },
}

/// Does `host` match a bypass entry? Entries: exact host, "*.suffix" / ".suffix", "<local>"
/// (names without a dot), or an IP prefix like "10.*".
pub fn bypassed(host: &str, bypass: &[String]) -> bool {
    let host = host.to_ascii_lowercase();
    bypass.iter().map(|b| b.trim().to_ascii_lowercase()).filter(|b| !b.is_empty()).any(|b| {
        if b == "<local>" {
            return !host.contains('.') || host == "127.0.0.1" || host == "::1";
        }
        if let Some(suffix) = b.strip_prefix("*.").or_else(|| b.strip_prefix('.')) {
            return host == suffix || host.ends_with(&format!(".{suffix}"));
        }
        if b.contains('*') {
            let re = format!("^{}$", regex_escape(&b).replace("\\*", ".*"));
            return simple_match(&re, &host);
        }
        host == b
    })
}

fn regex_escape(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if ".+?()[]{}|^$\\*".contains(c) {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

/// Tiny matcher for the patterns built above (literal text and ".*").
fn simple_match(re: &str, s: &str) -> bool {
    let body = re.trim_start_matches('^').trim_end_matches('$');
    let parts: Vec<String> = body.split(".*").map(|p| p.replace('\\', "")).collect();
    let mut pos = 0usize;
    for (i, p) in parts.iter().enumerate() {
        if i == 0 {
            if !s.starts_with(p.as_str()) {
                return false;
            }
            pos = p.len();
        } else if i == parts.len() - 1 {
            return s.len() >= pos + p.len() && s.ends_with(p.as_str());
        } else if let Some(f) = s[pos..].find(p.as_str()) {
            pos += f + p.len();
        } else {
            return false;
        }
    }
    parts.len() == 1 && s.len() == pos
}

/// Picks the proxy for a scheme from a Windows-style list ("host:port", or
/// "http=host:port;https=host:port;socks=host:port"). Returns a URL string.
pub fn pick_from_list(list: &str, scheme: &str) -> Option<String> {
    let entries: Vec<&str> = list.split([';', ' ']).map(str::trim).filter(|e| !e.is_empty()).collect();
    let mut plain = None;
    let mut socks = None;
    for e in &entries {
        match e.split_once('=') {
            Some((k, v)) if k.eq_ignore_ascii_case(scheme) => return Some(with_scheme(v, "http")),
            Some((k, v)) if k.eq_ignore_ascii_case("socks") => socks = Some(format!("socks4a://{}", v.trim_start_matches("socks://"))),
            Some(_) => {}
            None => {
                if plain.is_none() {
                    plain = Some(with_scheme(e, "http"));
                }
            }
        }
    }
    plain.or(socks)
}

fn with_scheme(v: &str, default: &str) -> String {
    if v.contains("://") {
        v.to_string()
    } else {
        format!("{default}://{v}")
    }
}

/// How long a looked-up proxy is used without asking again.
const FRESH: Duration = Duration::from_secs(300);

type Cache = Arc<Mutex<HashMap<String, (Instant, Option<String>)>>>;

/// Resolves proxies per address, with a small cache (system lookups can be slow the first time).
#[derive(Clone)]
pub struct ProxyResolver {
    mode: Arc<Mutex<ProxyMode>>,
    cache: Cache,
}

impl Default for ProxyResolver {
    fn default() -> Self {
        Self::new(ProxyMode::System)
    }
}

impl ProxyResolver {
    pub fn new(mode: ProxyMode) -> Self {
        ProxyResolver { mode: Arc::new(Mutex::new(mode)), cache: Arc::new(Mutex::new(HashMap::new())) }
    }

    pub fn set_mode(&self, mode: ProxyMode) {
        *self.mode.lock().unwrap() = mode;
        self.cache.lock().unwrap().clear();
    }

    pub fn mode(&self) -> ProxyMode {
        self.mode.lock().unwrap().clone()
    }

    fn key(url: &url::Url) -> String {
        format!("{}://{}:{}", url.scheme(), url.host_str().unwrap_or(""), url.port_or_known_default().unwrap_or(0))
    }

    fn cached(&self, key: &str, max_age: Duration) -> Option<Option<String>> {
        self.cache.lock().unwrap().get(key).filter(|(t, _)| t.elapsed() < max_age).map(|(_, v)| v.clone())
    }

    /// The proxy for `url` (None = direct). May block on Windows the first time for an address
    /// (setup scripts): call `warm` from async code first.
    pub fn proxy_for(&self, url: &url::Url) -> Option<String> {
        let key = Self::key(url);
        // a little older than `warm` accepts, so that a warmed address never blocks here
        if let Some(v) = self.cached(&key, FRESH * 2) {
            return v;
        }
        let mode = self.mode();
        let v = self.compute(&mode, url);
        let mut cache = self.cache.lock().unwrap();
        if self.mode() == mode {
            if cache.len() >= 1000 {
                cache.clear(); // video sites use very many hosts: start over rather than grow for ever
            }
            cache.insert(key, (Instant::now(), v.clone()));
        }
        v
    }

    /// Looks up the proxy for `url` on a blocking thread, so the request path finds it cached.
    pub async fn warm(&self, url: &str) {
        let Ok(u) = url::Url::parse(url) else { return };
        if self.cached(&Self::key(&u), FRESH).is_some() {
            return;
        }
        let me = self.clone();
        let _ = tokio::task::spawn_blocking(move || {
            me.cache.lock().unwrap().remove(&Self::key(&u));
            me.proxy_for(&u)
        })
        .await;
    }

    fn compute(&self, mode: &ProxyMode, url: &url::Url) -> Option<String> {
        let host = url.host_str().unwrap_or("");
        if host == "127.0.0.1" || host == "localhost" || host == "::1" || host == "[::1]" {
            return None;
        }
        match mode.clone() {
            ProxyMode::None => None,
            ProxyMode::Manual { http, https, socks, bypass } => {
                if bypassed(host, &bypass) {
                    return None;
                }
                if let Some(s) = socks.filter(|s| !s.trim().is_empty()) {
                    return Some(with_scheme(s.trim(), "socks5h"));
                }
                let http = http.filter(|s| !s.trim().is_empty());
                let https = https.filter(|s| !s.trim().is_empty());
                match url.scheme() {
                    "https" => https.or(http),
                    _ => http,
                }
                .map(|p| with_scheme(p.trim(), "http"))
            }
            ProxyMode::System => system_proxy(url),
        }
    }
}

#[cfg(not(windows))]
fn system_proxy(url: &url::Url) -> Option<String> {
    let host = url.host_str().unwrap_or("");
    let no_proxy: Vec<String> = std::env::var("NO_PROXY").or_else(|_| std::env::var("no_proxy")).unwrap_or_default().split(',').map(|s| s.trim().to_string()).collect();
    let no: Vec<String> = no_proxy.iter().map(|e| if e.starts_with('.') { format!("*{e}") } else { e.clone() }).collect();
    if no.iter().any(|e| e == "*") || bypassed(host, &no) {
        return None;
    }
    let var = |k: &str| std::env::var(k).or_else(|_| std::env::var(k.to_ascii_lowercase())).ok().filter(|v| !v.is_empty());
    match url.scheme() {
        "https" => var("HTTPS_PROXY").or_else(|| var("ALL_PROXY")),
        _ => var("HTTP_PROXY").or_else(|| var("ALL_PROXY")),
    }
}

#[cfg(windows)]
fn system_proxy(url: &url::Url) -> Option<String> {
    win::proxy_for(url)
}

#[cfg(windows)]
mod win {
    use super::{bypassed, pick_from_list};
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::Networking::WinHttp::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn take(p: *mut u16) -> Option<String> {
        if p.is_null() {
            return None;
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        GlobalFree(p as _);
        Some(s)
    }

    pub fn proxy_for(url: &url::Url) -> Option<String> {
        unsafe {
            let mut ie: WINHTTP_CURRENT_USER_IE_PROXY_CONFIG = std::mem::zeroed();
            if WinHttpGetIEProxyConfigForCurrentUser(&mut ie) == 0 {
                return None;
            }
            let auto_url = take(ie.lpszAutoConfigUrl);
            let static_proxy = take(ie.lpszProxy);
            let bypass = take(ie.lpszProxyBypass);
            let host = url.host_str().unwrap_or("");
            if ie.fAutoDetect != 0 || auto_url.is_some() {
                // setup script or automatic detection: let WinHTTP run it
                let agent = wide("Falcon");
                let session = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, std::ptr::null(), std::ptr::null(), 0);
                if !session.is_null() {
                    let auto_w = auto_url.as_deref().map(wide);
                    let mut opts: WINHTTP_AUTOPROXY_OPTIONS = std::mem::zeroed();
                    if let Some(a) = &auto_w {
                        opts.dwFlags = WINHTTP_AUTOPROXY_CONFIG_URL;
                        opts.lpszAutoConfigUrl = a.as_ptr();
                    } else {
                        opts.dwFlags = WINHTTP_AUTOPROXY_AUTO_DETECT;
                        opts.dwAutoDetectFlags = WINHTTP_AUTO_DETECT_TYPE_DHCP | WINHTTP_AUTO_DETECT_TYPE_DNS_A;
                    }
                    // the script gets the site only, not the whole address
                    let target = wide(&url.origin().ascii_serialization());
                    let mut info: WINHTTP_PROXY_INFO = std::mem::zeroed();
                    let mut ok = WinHttpGetProxyForUrl(session, target.as_ptr(), &mut opts, &mut info) != 0;
                    if !ok && auto_w.is_some() && std::io::Error::last_os_error().raw_os_error() == Some(ERROR_WINHTTP_LOGIN_FAILURE as i32) {
                        // sign in for a script the user or the company chose, never for one that
                        // was merely found on the network
                        opts.fAutoLogonIfChallenged = 1;
                        ok = WinHttpGetProxyForUrl(session, target.as_ptr(), &mut opts, &mut info) != 0;
                    }
                    WinHttpCloseHandle(session);
                    if ok {
                        let list = take(info.lpszProxy);
                        let _ = take(info.lpszProxyBypass);
                        if info.dwAccessType == WINHTTP_ACCESS_TYPE_NAMED_PROXY {
                            return list.and_then(|l| pick_from_list(&l, url.scheme()));
                        }
                        return None; // the script said DIRECT
                    }
                }
            }
            let list = static_proxy?;
            let bypass: Vec<String> = bypass.unwrap_or_default().split([';', ',', ' ']).map(|s| s.to_string()).collect();
            if bypassed(host, &bypass) {
                return None;
            }
            pick_from_list(&list, url.scheme())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_and_bypass() {
        assert_eq!(pick_from_list("proxy.corp:8080", "https").as_deref(), Some("http://proxy.corp:8080"));
        assert_eq!(pick_from_list("http=a:1;https=b:2", "https").as_deref(), Some("http://b:2"));
        assert_eq!(pick_from_list("http=a:1;socks=s:1080", "https").as_deref(), Some("socks4a://s:1080"));
        let b: Vec<String> = ["<local>", "*.corp.example", "10.*", "exact.test"].iter().map(|s| s.to_string()).collect();
        assert!(bypassed("intranet", &b));
        assert!(bypassed("files.corp.example", &b));
        assert!(bypassed("corp.example", &b));
        assert!(bypassed("10.1.2.3", &b));
        assert!(bypassed("EXACT.test", &b));
        assert!(!bypassed("example.com", &b));
        assert!(!bypassed("110.1.2.3", &b));
    }

    #[test]
    fn manual_modes() {
        let r = ProxyResolver::new(ProxyMode::Manual { http: Some("p.test:3128".into()), https: None, socks: None, bypass: vec!["*.local.test".into()] });
        let u = |s: &str| url::Url::parse(s).unwrap();
        assert_eq!(r.proxy_for(&u("https://a.example/x")).as_deref(), Some("http://p.test:3128"));
        assert_eq!(r.proxy_for(&u("http://dl.local.test/x")), None);
        assert_eq!(r.proxy_for(&u("http://127.0.0.1:8080/x")), None, "loopback is always direct");
        r.set_mode(ProxyMode::Manual { http: None, https: None, socks: Some("user:pw@s.test:1080".into()), bypass: vec![] });
        assert_eq!(r.proxy_for(&u("https://a.example/x")).as_deref(), Some("socks5h://user:pw@s.test:1080"));
        r.set_mode(ProxyMode::None);
        assert_eq!(r.proxy_for(&u("https://a.example/x")), None);
    }
}
