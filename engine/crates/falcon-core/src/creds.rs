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

fn norm(host: &str) -> String {
    host.trim().trim_end_matches('.').to_ascii_lowercase()
}

/// The login for a host: the exact host first, then its parent domains ("files.corp.example"
/// falls back to "corp.example").
pub fn find(host: &str) -> Option<Login> {
    let mut h = norm(host);
    loop {
        if let Some(l) = imp::read(&h) {
            return Some(l);
        }
        match h.split_once('.') {
            Some((_, rest)) if rest.contains('.') => h = rest.to_string(),
            _ => return None,
        }
    }
}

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
            let blob = std::slice::from_raw_parts(c.CredentialBlob as *const u16, c.CredentialBlobSize as usize / 2);
            let login = Login { host: host.into(), user: from_wide(c.UserName), password: String::from_utf16_lossy(blob) };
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
    #[test]
    fn save_find_parent_domain_remove() {
        save("Corp.Example", "omar", "s3cret").unwrap();
        assert_eq!(find("files.corp.example").unwrap().user, "omar");
        assert_eq!(find("corp.example").unwrap().password, "s3cret");
        assert!(find("example").is_none());
        assert!(list().iter().any(|(h, u)| h == "corp.example" && u == "omar"));
        remove("corp.example").unwrap();
        assert!(find("files.corp.example").is_none());
    }
}
