//! Secrets kept in Falcon's database (cookies, logins given with an address), encrypted for the
//! Windows account that saved them. Copying the database to another account or computer makes them
//! unreadable, and the downloads then go on without them.

use base64::Engine as _;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// `None` when Windows can't encrypt it: then the secret isn't stored at all.
pub fn seal(text: &str) -> Option<String> {
    imp::protect(text.as_bytes()).map(|b| format!("{}:{}", imp::KIND, B64.encode(b)))
}

pub fn open(sealed: &str) -> Option<String> {
    let (kind, data) = sealed.split_once(':')?;
    if kind != imp::KIND {
        return None;
    }
    String::from_utf8(imp::unprotect(&B64.decode(data).ok()?)?).ok()
}

/// Other systems have no such service: only encoded there (development and tests).
#[cfg(not(windows))]
mod imp {
    pub const KIND: &str = "plain";
    pub fn protect(b: &[u8]) -> Option<Vec<u8>> {
        Some(b.to_vec())
    }
    pub fn unprotect(b: &[u8]) -> Option<Vec<u8>> {
        Some(b.to_vec())
    }
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    pub const KIND: &str = "dpapi";

    fn run(input: &[u8], f: impl FnOnce(*const CRYPT_INTEGER_BLOB, *mut CRYPT_INTEGER_BLOB) -> i32) -> Option<Vec<u8>> {
        let data = CRYPT_INTEGER_BLOB { cbData: u32::try_from(input.len()).ok()?, pbData: input.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        if f(&data, &mut out) == 0 || out.pbData.is_null() {
            return None;
        }
        // SAFETY: on success Windows gives a buffer of `cbData` bytes that we free
        unsafe {
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(out.pbData as _);
            Some(v)
        }
    }

    pub fn protect(b: &[u8]) -> Option<Vec<u8>> {
        // SAFETY: both blobs live for the whole call; the optional pointers may be null
        run(b, |i, o| unsafe { CryptProtectData(i, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, o) })
    }

    pub fn unprotect(b: &[u8]) -> Option<Vec<u8>> {
        // SAFETY: as above
        run(b, |i, o| unsafe { CryptUnprotectData(i, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, o) })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn seals_and_opens() {
        let s = super::seal("session=ملف").unwrap();
        assert!(!s.contains("session"));
        assert_eq!(super::open(&s).as_deref(), Some("session=ملف"));
        for bad in ["", "x", "dpapi:", "dpapi:AAAA", "other:c2Vzc2lvbg==", "plain:%%%"] {
            assert_ne!(super::open(bad).as_deref(), Some("session"), "{bad}");
        }
    }
}
