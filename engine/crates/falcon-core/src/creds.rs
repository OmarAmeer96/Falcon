//! Site logins, kept in Windows Credential Manager (generic credentials named "Falcon/<host>").
//! Falcon never writes passwords to its own files. Other systems keep them in memory only (tests).

#[derive(Clone, Debug, PartialEq)]
pub struct Login {
    pub host: String,
    pub user: String,
    pub password: String,
}

#[cfg_attr(not(windows), allow(dead_code))]
const PREFIX: &str = "Falcon/";

/// How an entry is written: "files.example", "files.example:8443" or "*.corp.example" (its
/// subdomains), in lower case, without a scheme or path.
fn norm(site: &str) -> String {
    let s = site.trim();
    let s = s.split_once("://").map(|(_, r)| r).unwrap_or(s);
    let s = s.split(['/', '?', '#']).next().unwrap_or("");
    let s = s.rsplit_once('@').map(|(_, h)| h).unwrap_or(s);
    s.trim_end_matches('.').to_ascii_lowercase()
}

/// The login for the site of an address: one saved for exactly this host and port, then one for
/// the host, then one saved for all subdomains of a parent ("*.corp.example"). A login for a host
/// is never offered to another host by itself, not even a subdomain.
pub fn find(site: &url::Url) -> Option<Login> {
    names_for(site).iter().find_map(|n| imp::read(n))
}

/// The entries that fit an address, best first.
fn names_for(site: &url::Url) -> Vec<String> {
    let Some(host) = site.host_str().map(norm).filter(|h| !h.is_empty()) else { return vec![] };
    let mut names = Vec::new();
    if let Some(p) = site.port_or_known_default() {
        names.push(format!("{host}:{p}"));
    }
    names.push(host.clone());
    if matches!(site.host(), Some(url::Host::Domain(_))) {
        let mut rest = host.as_str();
        while let Some((_, parent)) = rest.split_once('.') {
            if parent.contains('.') {
                names.push(format!("*.{parent}"));
            }
            rest = parent;
        }
    }
    names
}

/// One of Falcon's own secrets.
pub fn secret(name: &str) -> Option<String> {
    imp::read(name).map(|l| l.password)
}

/// Is this a site a login can be saved for?
pub fn valid_site(site: &str) -> bool {
    let n = norm(site);
    let host = n.strip_prefix("*.").unwrap_or(&n);
    // "*.com" would cover everybody's sites
    !host.is_empty() && (host.contains('.') || host == n) && url::Url::parse(&format!("http://{host}/")).is_ok_and(|u| u.host_str().is_some() && !n.starts_with('~'))
}

/// Saves a login for a site (see `norm` for how it may be written) or one of Falcon's own secrets.
pub fn save(host: &str, user: &str, password: &str) -> std::io::Result<()> {
    imp::write(&norm(host), user, password)
}

pub fn remove(host: &str) -> std::io::Result<()> {
    imp::delete(&norm(host))
}

/// Saved logins (host and user name; passwords stay in Credential Manager).
pub fn list() -> Vec<(String, String)> {
    imp::list().into_iter().filter(|(h, _)| !h.starts_with('~')).collect()
}

/// Falcon's own secrets (not site logins) use names starting with "~", which no host can match.
pub const UPDATE_TOKEN: &str = "~updates";

/// Removes every Falcon login and secret (used by the uninstaller).
pub fn remove_all() {
    for (h, _) in imp::list() {
        let _ = remove(&h);
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Login;
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    static STORE: Mutex<BTreeMap<String, (String, String)>> = Mutex::new(BTreeMap::new());

    pub fn read(host: &str) -> Option<Login> {
        STORE.lock().unwrap().get(host).map(|(u, p)| Login { host: host.into(), user: u.clone(), password: p.clone() })
    }
    pub fn write(host: &str, user: &str, password: &str) -> std::io::Result<()> {
        STORE.lock().unwrap().insert(host.into(), (user.into(), password.into()));
        Ok(())
    }
    pub fn delete(host: &str) -> std::io::Result<()> {
        STORE.lock().unwrap().remove(host);
        Ok(())
    }
    pub fn list() -> Vec<(String, String)> {
        STORE.lock().unwrap().iter().map(|(h, (u, _))| (h.clone(), u.clone())).collect()
    }
}

#[cfg(windows)]
mod imp {
    use super::{Login, PREFIX};
    use windows_sys::Win32::Security::Credentials::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn from_wide(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }

    pub fn read(host: &str) -> Option<Login> {
        let target = wide(&format!("{PREFIX}{host}"));
        unsafe {
            let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
            if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred) == 0 {
                return None;
            }
            let c = &*cred;
            // read as bytes: Windows promises neither alignment nor that an empty blob has an address
            let blob: Vec<u16> = if c.CredentialBlob.is_null() {
                vec![]
            } else {
                std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect()
            };
            let login = Login { host: host.into(), user: from_wide(c.UserName), password: String::from_utf16_lossy(&blob) };
            CredFree(cred as _);
            Some(login)
        }
    }

    pub fn write(host: &str, user: &str, password: &str) -> std::io::Result<()> {
        let target = wide(&format!("{PREFIX}{host}"));
        let user_w = wide(user);
        let blob: Vec<u16> = password.encode_utf16().collect();
        let comment = wide("Falcon download manager: site login");
        unsafe {
            let mut c: CREDENTIALW = std::mem::zeroed();
            c.Type = CRED_TYPE_GENERIC;
            c.TargetName = target.as_ptr() as _;
            c.UserName = user_w.as_ptr() as _;
            c.Comment = comment.as_ptr() as _;
            c.CredentialBlobSize = (blob.len() * 2) as u32;
            c.CredentialBlob = blob.as_ptr() as _;
            c.Persist = CRED_PERSIST_LOCAL_MACHINE;
            if CredWriteW(&c, 0) == 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn delete(host: &str) -> std::io::Result<()> {
        let target = wide(&format!("{PREFIX}{host}"));
        unsafe {
            if CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) == 0 {
                let e = std::io::Error::last_os_error();
                if e.raw_os_error() != Some(1168) {
                    // 1168 = not found
                    return Err(e);
                }
            }
        }
        Ok(())
    }

    pub fn list() -> Vec<(String, String)> {
        let filter = wide(&format!("{PREFIX}*"));
        let mut out = Vec::new();
        unsafe {
            let mut count = 0u32;
            let mut creds: *mut *mut CREDENTIALW = std::ptr::null_mut();
            if CredEnumerateW(filter.as_ptr(), 0, &mut count, &mut creds) == 0 {
                return out;
            }
            for i in 0..count as usize {
                let c = &**creds.add(i);
                let name = from_wide(c.TargetName);
                if let Some(h) = name.strip_prefix(PREFIX) {
                    out.push((h.to_string(), from_wide(c.UserName)));
                }
            }
            CredFree(creds as _);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn u(s: &str) -> url::Url {
        url::Url::parse(s).unwrap()
    }

    #[test]
    fn a_login_is_for_its_own_site() {
        save("Corp.Example", "omar", "s3cret").unwrap();
        assert_eq!(find(&u("https://corp.example/x")).unwrap().password, "s3cret");
        assert_eq!(find(&u("http://CORP.example:8080/x")).unwrap().user, "omar");
        for other in ["https://files.corp.example/", "https://example/", "https://corp.example.evil.test/", "https://notcorp.example/"] {
            assert!(find(&u(other)).is_none(), "{other}");
        }
        assert!(list().iter().any(|(h, u)| h == "corp.example" && u == "omar"));
        remove("corp.example").unwrap();
        assert!(find(&u("https://corp.example/")).is_none());
    }

    #[test]
    fn subdomains_only_when_asked_for() {
        save("*.team.example", "omar", "wide").unwrap();
        save("a.team.example", "omar", "exact").unwrap();
        save("a.team.example:8443", "omar", "port").unwrap();
        assert_eq!(find(&u("https://x.y.team.example/")).unwrap().password, "wide");
        assert_eq!(find(&u("https://a.team.example/")).unwrap().password, "exact");
        assert_eq!(find(&u("https://a.team.example:8443/")).unwrap().password, "port");
        assert!(find(&u("https://team.example/")).is_none());
        for n in ["*.team.example", "a.team.example", "a.team.example:8443"] {
            remove(n).unwrap();
        }
    }

    #[test]
    fn names_of_an_address() {
        assert_eq!(names_for(&u("https://a.b.c.test/")), ["a.b.c.test:443", "a.b.c.test", "*.b.c.test", "*.c.test"]);
        assert_eq!(names_for(&u("http://10.1.2.3/")), ["10.1.2.3:80", "10.1.2.3"], "no parents for numbers");
        assert_eq!(norm(" HTTPS://u:p@Files.Example:8443/a?b "), "files.example:8443");
        for (s, ok) in [("files.example", true), ("nas", true), ("nas:5000", true), ("*.corp.example", true), ("*.com", false), ("", false), ("~updates", false), ("https://", false), ("[::1]:80", true)] {
            assert_eq!(valid_site(s), ok, "{s}");
        }
    }
}
