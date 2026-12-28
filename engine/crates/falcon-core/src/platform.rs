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

/// Something that stays the same until the computer (on Windows: the user's session) starts again, also
/// after a power cut. `None` when it can't be told.
pub fn boot_id() -> Option<String> {
    static ID: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    ID.get_or_init(read_boot_id).clone()
}

#[cfg(not(windows))]
fn read_boot_id() -> Option<String> {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// A random number in a volatile registry key: Windows keeps those only in memory, so it is gone after
/// signing out, a restart or a power cut.
#[cfg(windows)]
fn read_boot_id() -> Option<String> {
    use windows_sys::Win32::System::Registry::*;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (path, name) = (wide("Software\\Falcon.Session"), wide("id"));
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: both texts end with a zero, `key` is a valid place for the handle
    let r = unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, std::ptr::null(), REG_OPTION_VOLATILE, KEY_READ | KEY_WRITE, std::ptr::null(), &mut key, std::ptr::null_mut()) };
    if r != 0 {
        return None;
    }
    let read = || {
        let mut v = [0u8; 16];
        let (mut kind, mut size) = (0u32, v.len() as u32);
        // SAFETY: `size` is the size of `v`, and all of them live through the call
        let r = unsafe { RegQueryValueExW(key, name.as_ptr(), std::ptr::null(), &mut kind, v.as_mut_ptr(), &mut size) };
        (r == 0 && kind == REG_BINARY && size == 16).then(|| hex::encode(v))
    };
    let id = read().or_else(|| {
        let v = fastrand::u128(..).to_le_bytes();
        // SAFETY: 16 is the size of `v`
        unsafe { RegSetValueExW(key, name.as_ptr(), 0, REG_BINARY, v.as_ptr(), v.len() as u32) };
        read()
    });
    // SAFETY: opened above, not used after this
    unsafe { RegCloseKey(key) };
    id
}

/// Whether the file is on a drive inside this computer: one that can't be pulled out or lose its
/// connection while the system still holds data for it.
pub fn is_fixed_drive(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumePathNameW};
        const DRIVE_FIXED: u32 = 3;
        let p: Vec<u16> = long_path(path).as_os_str().encode_wide().chain([0]).collect();
        let mut root = vec![0u16; p.len() + 2];
        // SAFETY: `p` ends with a zero, the size of `root` is given, and it holds a text with a zero after success
        if unsafe { GetVolumePathNameW(p.as_ptr(), root.as_mut_ptr(), root.len() as u32) == 0 || GetDriveTypeW(root.as_ptr()) != DRIVE_FIXED } {
            return false;
        }
        // Windows calls a USB hard drive "fixed" too: ask how it is connected. A drive without a letter
        // of its own (a folder that leads to another drive) counts as one that may go.
        let root = String::from_utf16_lossy(&root[..root.iter().position(|c| *c == 0).unwrap_or(0)]);
        match root.strip_prefix(r"\\?\").unwrap_or(&root).as_bytes() {
            [letter, b':', b'\\'] if letter.is_ascii_alphabetic() => is_built_in(*letter),
            _ => false,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        true
    }
}

/// Whether the drive with this letter is connected in a way that isn't meant for pulling it out.
#[cfg(windows)]
fn is_built_in(letter: u8) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::*;
    use windows_sys::Win32::System::Ioctl::{PropertyStandardQuery, StorageDeviceProperty, IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY};
    let path: Vec<u16> = format!(r"\\.\{}:", letter as char).encode_utf16().chain([0]).collect();
    // SAFETY: `path` ends with a zero; no access is asked for, which needs no special rights. The handle is
    // checked and closed once. The structures are plain numbers and their sizes are the ones given.
    unsafe {
        let h = CreateFileW(path.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
        if h == INVALID_HANDLE_VALUE {
            return false;
        }
        let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, AdditionalParameters: [0] };
        let mut d: STORAGE_DEVICE_DESCRIPTOR = std::mem::zeroed();
        let mut got = 0u32;
        let ok = windows_sys::Win32::System::IO::DeviceIoControl(
            h,
            IOCTL_STORAGE_QUERY_PROPERTY,
            std::ptr::from_ref(&q).cast(),
            std::mem::size_of_val(&q) as u32,
            std::ptr::from_mut(&mut d).cast(),
            std::mem::size_of_val(&d) as u32,
            &mut got,
            std::ptr::null_mut(),
        );
        CloseHandle(h);
        let whole = got as usize >= std::mem::offset_of!(STORAGE_DEVICE_DESCRIPTOR, RawPropertiesLength);
        ok != 0 && whole && d.RemovableMedia == 0 && ![BusTypeUsb, BusType1394, BusTypeSd, BusTypeMmc, BusTypeiScsi].contains(&d.BusType)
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
    fn the_session_id_stays_the_same() {
        assert!(boot_id().is_some_and(|b| b.len() >= 32));
        assert_eq!(read_boot_id(), boot_id());
    }

    #[cfg(windows)]
    #[test]
    fn only_built_in_drives_count() {
        let windows = std::env::var("SystemRoot").unwrap();
        assert!(is_fixed_drive(&Path::new(&windows).join("no such file.part")));
        assert!(!is_fixed_drive(Path::new(r"\\localhost\C$\x.part")), "a network folder");
        assert!(!is_built_in(b'!'));
    }

    #[test]
    fn the_mark_holds_no_secrets_and_no_extra_lines() {
        let t = zone_text("https://me:pw@a.test/f.exe?token=1#x", Some("https://b.test/p?q\r\nZoneId=0\r\n"));
        assert_eq!(t, "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://b.test/p\r\nHostUrl=https://a.test/f.exe\r\n");
        assert_eq!(zone_text("x\r\nZoneId=0", Some("file:///c:/x")), "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=about:internet\r\n");
    }
}
