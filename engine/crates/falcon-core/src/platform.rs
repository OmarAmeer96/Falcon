//! The thin OS-specific layer. Everything else in the engine is portable.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// On Windows, turns an absolute path into the `\\?\` form so paths longer than 260
/// characters work. Elsewhere it returns the path unchanged.
pub fn long_path(p: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let s = p.as_os_str().to_string_lossy();
        if s.starts_with(r"\\?\") || !p.is_absolute() {
            return p.to_path_buf();
        }
        if let Some(rest) = s.strip_prefix(r"\\") {
            return PathBuf::from(format!(r"\\?\UNC\{rest}"));
        }
        PathBuf::from(format!(r"\\?\{}", s.replace('/', "\\")))
    }
    #[cfg(not(windows))]
    {
        p.to_path_buf()
    }
}

/// Free bytes on the volume that holds `dir`.
pub fn available_space(dir: &Path) -> io::Result<u64> {
    fs4::available_space(dir)
}

/// Reads exactly `buf.len()` bytes from `offset`.
pub fn read_exact_at(f: &File, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
    while !buf.is_empty() {
        #[cfg(unix)]
        let n = std::os::unix::fs::FileExt::read_at(f, buf, offset)?;
        #[cfg(windows)]
        let n = std::os::windows::fs::FileExt::seek_read(f, buf, offset)?;
        if n == 0 {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
        }
        buf = &mut buf[n..];
        offset += n as u64;
    }
    Ok(())
}

/// Writes `buf` at `offset` without moving a shared cursor (safe from many tasks at once).
pub fn write_all_at(f: &File, mut buf: &[u8], mut offset: u64) -> io::Result<()> {
    while !buf.is_empty() {
        #[cfg(unix)]
        let n = std::os::unix::fs::FileExt::write_at(f, buf, offset)?;
        #[cfg(windows)]
        let n = std::os::windows::fs::FileExt::seek_write(f, buf, offset)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::WriteZero, "wrote 0 bytes"));
        }
        buf = &buf[n..];
        offset += n as u64;
    }
    Ok(())
}

/// Sets the file to its final size up front. On Windows the file is first marked sparse,
/// so a segment that starts far into the file doesn't make NTFS zero-fill the gap.
pub fn preallocate(f: &File, len: u64) -> io::Result<()> {
    #[cfg(windows)]
    {
        let _ = set_sparse(f); // drives that can't are handled by `is_sparse`
    }
    f.set_len(len)
}

/// Whether writing far into the file is cheap. On drives without sparse files (FAT32, exFAT, some
/// network shares) Windows first writes zeros up to that place.
pub fn is_sparse(f: &File) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_SPARSE_FILE: u32 = 0x200;
        f.metadata().map(|m| m.file_attributes() & FILE_ATTRIBUTE_SPARSE_FILE != 0).unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = f;
        true
    }
}

#[cfg(windows)]
fn set_sparse(f: &File) -> io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Ioctl::FSCTL_SET_SPARSE;
    use windows_sys::Win32::System::IO::DeviceIoControl;
    let mut ret: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            f.as_raw_handle() as _,
            FSCTL_SET_SPARSE,
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            0,
            &mut ret,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// The text of the mark. Only the site and path of an address: no login, no query (it can hold a
/// token, and anyone who gets the file can read the mark), and nothing that could add a line.
#[cfg_attr(not(windows), allow(dead_code))]
fn zone_text(url: &str, referrer: Option<&str>) -> String {
    let clean = |s: &str| {
        let mut u = url::Url::parse(s).ok().filter(|u| matches!(u.scheme(), "http" | "https" | "ftp"))?;
        let _ = u.set_username("");
        let _ = u.set_password(None);
        u.set_query(None);
        u.set_fragment(None);
        Some(u.to_string())
    };
    let mut body = String::from("[ZoneTransfer]\r\nZoneId=3\r\n");
    if let Some(r) = referrer.and_then(clean) {
        body.push_str(&format!("ReferrerUrl={r}\r\n"));
    }
    body.push_str(&format!("HostUrl={}\r\n", clean(url).as_deref().unwrap_or("about:internet")));
    body
}

/// Adds the Windows "Mark of the Web" so Windows treats the file as downloaded from the internet.
pub fn mark_downloaded(path: &Path, url: &str, referrer: Option<&str>) {
    #[cfg(windows)]
    {
        let mut ads = long_path(path).into_os_string();
        ads.push(":Zone.Identifier");
        // drives without these marks (FAT, some network shares) refuse it: nothing to do about it
        let _ = std::fs::write(PathBuf::from(ads), zone_text(url, referrer));
    }
    #[cfg(not(windows))]
    {
        let _ = (path, url, referrer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_holds_no_secrets_and_no_extra_lines() {
        let t = zone_text("https://me:pw@a.test/f.exe?token=1#x", Some("https://b.test/p?q\r\nZoneId=0\r\n"));
        assert_eq!(t, "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://b.test/p\r\nHostUrl=https://a.test/f.exe\r\n");
        assert_eq!(zone_text("x\r\nZoneId=0", Some("file:///c:/x")), "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=about:internet\r\n");
    }
}
