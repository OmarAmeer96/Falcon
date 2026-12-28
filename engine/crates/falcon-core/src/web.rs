//! Every HTTP request of the engine that can carry something secret goes through here.
//!
//! Falcon follows redirects itself, and decides at each step what the next site may see: the
//! cookies and other private headers a download was added with go only to the site they were given
//! for, a saved login only to the site that asked for it, and neither from HTTPS down to HTTP.

use crate::error::{Error, Result};
use crate::net::ProxyResolver;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION, LOCATION};
use std::sync::{Arc, Mutex};
use url::Url;

const MAX_REDIRECTS: usize = 10;

/// Headers any site may see. Everything else a download carries (Cookie, Authorization, API keys)
/// belongs to the site it was given for.
const PUBLIC: [&str; 4] = ["user-agent", "accept", "accept-language", "dnt"];

/// May something given for `home` be sent to `to`? The same scheme, host and port, or the same
/// host after moving from HTTP to HTTPS on the usual ports.
pub fn same_site(home: &Url, to: &Url) -> bool {
    let same_host = home.host_str().is_some() && home.host_str() == to.host_str();
    let upgraded = home.scheme() == "http" && to.scheme() == "https" && home.port().is_none() && to.port().is_none();
    same_host && (upgraded || (home.scheme() == to.scheme() && home.port_or_known_default() == to.port_or_known_default()))
}

/// The page address `to` may see, like a browser's default: in full on the site itself, only the
/// site's name elsewhere, nothing on the way from HTTPS to HTTP.
fn referer_for(value: &str, home: &Url, to: &Url) -> Option<String> {
    let page = Url::parse(value).ok()?;
    if page.scheme() == "https" && to.scheme() != "https" {
        return None;
    }
    if same_site(home, to) || same_site(&page, to) {
        return Some(value.to_string());
    }
    let origin = page.origin();
    origin.is_tuple().then(|| format!("{}/", origin.ascii_serialization()))
}

/// The headers of a download that may go to `to`, when they were given for `home`.
pub fn headers_for(headers: &[(String, String)], home: &Url, to: &Url) -> Vec<(String, String)> {
    let at_home = same_site(home, to);
    headers
        .iter()
        .filter_map(|(k, v)| {
            if k.eq_ignore_ascii_case("referer") {
                return referer_for(v, home, to).map(|r| (k.clone(), r));
            }
            (at_home || PUBLIC.iter().any(|p| k.eq_ignore_ascii_case(p))).then(|| (k.clone(), v.clone()))
        })
        .collect()
}

/// Like `headers_for`, for a download that gets a new address. An address that can't be read
/// keeps nothing private.
pub fn headers_after_move(headers: &[(String, String)], old_url: &str, new_url: &str) -> Vec<(String, String)> {
    match (Url::parse(old_url), Url::parse(new_url)) {
        (Ok(a), Ok(b)) => headers_for(headers, &a, &b),
        _ => vec![],
    }
}

pub fn header_map(pairs: &[(String, String)]) -> HeaderMap {
    let mut h = HeaderMap::new();
    for (k, v) in pairs {
        if let (Ok(k), Ok(mut v)) = (HeaderName::from_bytes(k.as_bytes()), HeaderValue::from_str(v)) {
            v.set_sensitive(!PUBLIC.contains(&k.as_str()));
            h.insert(k, v);
        }
    }
    h
}

/// Reads the address without the user name and password it may hold, and returns those as a login.
pub fn split_login(url: &str) -> Result<(Url, Option<(String, String)>)> {
    let mut u = Url::parse(url).map_err(|e| Error::Invalid(format!("bad address: {e}")))?;
    if u.username().is_empty() && u.password().is_none() {
        return Ok((u, None));
    }
    let text = |s: &str| percent_encoding::percent_decode_str(s).decode_utf8_lossy().into_owned();
    let login = (text(u.username()), text(u.password().unwrap_or("")));
    let _ = u.set_username("");
    let _ = u.set_password(None);
    Ok((u, Some(login)))
}

/// Is this header harmless to keep readable? (The page's address is.)
pub fn is_public(name: &str) -> bool {
    name.eq_ignore_ascii_case("referer") || PUBLIC.iter().any(|p| name.eq_ignore_ascii_case(p))
}

/// Moves a login out of the address (`ftp://me:pw@site/`) into the download's private headers, so
/// that the address can be shown, compared and stored.
pub fn take_login(url: &str, headers: &mut Vec<(String, String)>) -> Result<String> {
    let (u, login) = split_login(url)?;
    let Some((user, password)) = login else { return Ok(url.to_string()) };
    headers.retain(|(k, _)| !k.eq_ignore_ascii_case("authorization"));
    let value = crate::source::basic_header(&user, &password);
    headers.push(("Authorization".into(), value.to_str().unwrap_or_default().to_string()));
    Ok(u.to_string())
}

/// The user name and password of an `Authorization: Basic` header (FTP signs in with it).
pub fn basic_login(headers: &[(String, String)]) -> Option<(String, String)> {
    use base64::Engine as _;
    let v = &headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("authorization"))?.1;
    let bytes = base64::engine::general_purpose::STANDARD.decode(v.strip_prefix("Basic ")?).ok()?;
    let (u, p) = std::str::from_utf8(&bytes).ok()?.split_once(':')?;
    Some((u.to_string(), p.to_string()))
}

/// The private headers of one download, and the logins learned while it runs.
#[derive(Clone)]
pub struct Secrets {
    home: Option<Url>,
    headers: Arc<Vec<(String, String)>>,
    logins: Arc<Mutex<Vec<(url::Origin, HeaderValue)>>>,
}

impl Secrets {
    /// `headers` were given for the address `home`.
    pub fn new(home: &str, headers: &[(String, String)]) -> Secrets {
        Secrets { home: Url::parse(home).ok(), headers: Arc::new(headers.to_vec()), logins: Default::default() }
    }

    /// Nothing private to send (the site grabber).
    pub fn none() -> Secrets {
        Secrets { home: None, headers: Default::default(), logins: Default::default() }
    }

    /// The headers `to` may get.
    pub(crate) fn pairs(&self, to: &Url) -> Vec<(String, String)> {
        self.home.as_ref().map(|home| headers_for(&self.headers, home, to)).unwrap_or_default()
    }

    fn headers(&self, to: &Url) -> HeaderMap {
        let mut h = header_map(&self.pairs(to));
        if let Some(l) = self.login(to) {
            h.insert(AUTHORIZATION, l);
        }
        h
    }

    fn login(&self, to: &Url) -> Option<HeaderValue> {
        let o = to.origin();
        self.logins.lock().unwrap().iter().find(|(x, _)| *x == o).map(|(_, v)| v.clone())
    }

    fn learn(&self, site: &Url, login: HeaderValue) {
        let o = site.origin();
        let mut l = self.logins.lock().unwrap();
        l.retain(|(x, _)| *x != o);
        l.push((o, login));
    }
}

/// The HTTP client. It never follows a redirect by itself: `get` does, step by step.
#[derive(Clone)]
pub struct Web {
    client: reqwest::Client,
    proxies: Option<ProxyResolver>,
}

/// Where `from`'s redirect leads.
pub(crate) fn next_address(from: &Url, location: &[u8]) -> Result<Url> {
    let text = String::from_utf8_lossy(location);
    let next = from.join(text.trim()).map_err(|_| Error::Invalid("the site sent Falcon on to an address that can't be read".into()))?;
    if !matches!(next.scheme(), "http" | "https") {
        return Err(Error::Invalid(format!("the site sent Falcon on to a {} address, which isn't a download", next.scheme())));
    }
    // a login in there would be the site's own invention
    Ok(split_login(next.as_str())?.0)
}

impl Web {
    pub fn new(user_agent: &str, connect_timeout: std::time::Duration, proxies: Option<ProxyResolver>) -> Web {
        let client = crate::source::client_builder(user_agent, connect_timeout, proxies.clone())
            .redirect(reqwest::redirect::Policy::none())
            .referer(false)
            .build()
            .expect("http client");
        Web { client, proxies }
    }

    /// Gets `url`, following redirects and answering a Basic login challenge with the login saved
    /// for the site that asks. `extra` (ranges) goes with every step.
    pub async fn get(&self, url: &str, secrets: &Secrets, extra: &HeaderMap) -> Result<reqwest::Response> {
        self.get_checked(url, secrets, extra, |_| true).await
    }

    /// Like `get`; `allow` is asked about every address a redirect leads to.
    pub async fn get_checked(&self, url: &str, secrets: &Secrets, extra: &HeaderMap, allow: impl Fn(&Url) -> bool) -> Result<reqwest::Response> {
        let (mut at, login) = split_login(url)?;
        if !matches!(at.scheme(), "http" | "https") {
            return Err(Error::Invalid(format!("{} addresses can't be downloaded here", at.scheme())));
        }
        if let Some((user, password)) = login {
            secrets.learn(&at, crate::source::basic_header(&user, &password));
        }
        // after a step from HTTPS down to HTTP, anyone on the way could be the one who asks
        let mut downgraded = false;
        let mut steps = 0;
        let mut asked = false;
        loop {
            if let Some(p) = &self.proxies {
                p.warm(at.as_str()).await;
            }
            let mut headers = secrets.headers(&at);
            headers.extend(extra.clone());
            let resp = self.client.get(at.clone()).headers(headers).send().await?;
            let status = resp.status().as_u16();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let Some(l) = resp.headers().get(LOCATION) else { return Ok(resp) };
                let next = next_address(&at, l.as_bytes())?;
                steps += 1;
                if steps > MAX_REDIRECTS {
                    return Err(Error::Invalid("the site keeps sending Falcon on to other addresses".into()));
                }
                if !allow(&next) {
                    return Err(Error::Invalid("the site sent Falcon on to another site".into()));
                }
                downgraded |= at.scheme() == "https" && next.scheme() == "http";
                asked = false;
                at = next;
                continue;
            }
            if status != 401 {
                return Ok(resp);
            }
            let schemes = crate::source::auth_schemes(resp.headers());
            drop(resp);
            let host = site_name(&at);
            if schemes.iter().any(|s| s == "basic") && !asked && !downgraded {
                if let Some(l) = crate::creds::find(&at) {
                    secrets.learn(&at, crate::source::basic_header(&l.user, &l.password));
                    asked = true;
                    continue;
                }
            }
            if !schemes.iter().any(|s| s == "basic") && schemes.iter().any(|s| s == "ntlm" || s == "negotiate" || s == "kerberos") {
                return Err(Error::NeedsWindowsAuth(schemes.join(", ")));
            }
            return Err(Error::NeedsLogin(host));
        }
    }

    /// Gets a text of at most `max` bytes (playlists, pages).
    pub async fn text(&self, url: &str, secrets: &Secrets, max: usize) -> Result<String> {
        let resp = self.get(url, secrets, &HeaderMap::new()).await?;
        if !resp.status().is_success() {
            return Err(crate::source::status_error(resp.status().as_u16()));
        }
        Ok(String::from_utf8_lossy(&read_at_most(resp, max).await?).into_owned())
    }
}

/// How a site is named when Falcon asks for its login: the host, with the port when it's unusual.
pub fn site_name(u: &Url) -> String {
    match u.port() {
        Some(p) => format!("{}:{p}", u.host_str().unwrap_or("")),
        None => u.host_str().unwrap_or("").to_string(),
    }
}

/// The body, refused as soon as it is longer than `max` bytes.
pub async fn read_at_most(mut resp: reqwest::Response, max: usize) -> Result<Vec<u8>> {
    let too_long = || Error::Invalid("the answer is much longer than expected".into());
    if resp.content_length().is_some_and(|l| l > max as u64) {
        return Err(too_long());
    }
    let mut out = Vec::new();
    while let Some(c) = resp.chunk().await? {
        if out.len() + c.len() > max {
            return Err(too_long());
        }
        out.extend_from_slice(&c);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn what_counts_as_the_same_site() {
        for (a, b, same) in [
            ("https://a.test/x", "https://a.test/y", true),
            ("https://a.test/x", "https://a.test:443/y", true),
            ("http://a.test/x", "https://a.test/y", true),
            ("https://a.test/x", "http://a.test/y", false),
            ("http://a.test:8080/x", "https://a.test/y", false),
            ("http://a.test:8080/x", "http://a.test:8081/y", false),
            ("https://a.test/x", "https://b.a.test/y", false),
            ("https://b.a.test/x", "https://a.test/y", false),
            ("https://a.test/x", "https://a.test.evil.test/y", false),
        ] {
            assert_eq!(same_site(&u(a), &u(b)), same, "{a} -> {b}");
        }
    }

    #[test]
    fn private_headers_stay_home() {
        let h: Vec<(String, String)> = [("Cookie", "s=1"), ("authorization", "Bearer x"), ("X-Api-Key", "k"), ("User-Agent", "UA"), ("Referer", "https://page.test/a?t=1")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let home = u("https://a.test/file");
        assert_eq!(headers_for(&h, &home, &u("https://a.test/other")), h);
        let keep = |to: &str| headers_for(&h, &home, &u(to)).into_iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>();
        assert_eq!(keep("https://cdn.test/f"), ["User-Agent: UA", "Referer: https://page.test/"]);
        assert_eq!(keep("https://page.test/f"), ["User-Agent: UA", "Referer: https://page.test/a?t=1"]);
        assert_eq!(keep("http://a.test/f"), ["User-Agent: UA"], "nothing private from HTTPS to HTTP");
        assert!(headers_after_move(&h, "https://a.test/x", "not an address").is_empty());
    }

    #[test]
    fn logins_belong_to_one_origin() {
        let s = Secrets::new("https://a.test/x", &[]);
        s.learn(&u("https://a.test/x"), crate::source::basic_header("u", "p"));
        assert!(s.login(&u("https://a.test/other")).is_some());
        for other in ["http://a.test/x", "https://a.test:8443/x", "https://b.test/x", "https://sub.a.test/"] {
            assert!(s.login(&u(other)).is_none(), "{other}");
        }
    }

    #[test]
    fn a_login_leaves_the_address() {
        let mut h = vec![("Authorization".to_string(), "old".to_string()), ("Referer".into(), "r".into())];
        assert_eq!(take_login("ftp://me%40x:p%3Aw@s.test/a?b", &mut h).unwrap(), "ftp://s.test/a?b");
        assert_eq!(basic_login(&h), Some(("me@x".into(), "p:w".into())));
        assert_eq!(h.len(), 2);
        assert_eq!(take_login("https://s.test/a", &mut h).unwrap(), "https://s.test/a");
        assert!(basic_login(&h).is_some());
    }

    #[test]
    fn redirects_only_to_web_addresses() {
        let from = u("https://a.test/dir/x");
        let to = |s: &str| next_address(&from, s.as_bytes());
        assert_eq!(to("y?z").unwrap().as_str(), "https://a.test/dir/y?z");
        assert_eq!(to("//b.test/").unwrap().as_str(), "https://b.test/");
        for bad in ["file:///c:/x", "ftp://b.test/x", "javascript:alert(1)", "http://"] {
            assert!(to(bad).is_err(), "{bad}");
        }
    }
}
