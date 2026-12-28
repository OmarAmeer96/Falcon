//! Opening files, folders and pages with Windows itself, never through a command line.

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows_sys::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain([0]).collect()
    }

    /// Windows' shell needs COM, on a thread that isn't one of the async ones.
    fn with_com<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> anyhow::Result<T> {
        std::thread::spawn(move || {
            // SAFETY: undone below when it succeeded; `f` uses COM only in between
            let hr = unsafe { CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32) };
            let r = f();
            if hr >= 0 {
                unsafe { CoUninitialize() };
            }
            r
        })
        .join()
        .map_err(|_| anyhow::anyhow!("Windows couldn't open it"))
    }

    pub fn open(target: &std::ffi::OsStr) -> anyhow::Result<()> {
        let t = wide(target);
        // SAFETY: `t` ends with a 0 and lives for the call; the other pointers may be null
        let r = with_com(move || unsafe { ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), t.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) } as isize)?;
        anyhow::ensure!(r > 32, "Windows couldn't open it (code {r})");
        Ok(())
    }

    pub fn reveal(path: &Path) -> anyhow::Result<()> {
        let p = wide(path.as_os_str());
        let hr = with_com(move || unsafe {
            // SAFETY: `p` ends with a 0; the list Windows makes from it is freed here
            let id = ILCreateFromPathW(p.as_ptr());
            if id.is_null() {
                return -1;
            }
            let hr = SHOpenFolderAndSelectItems(id, 0, std::ptr::null(), 0);
            ILFree(id);
            hr
        })?;
        anyhow::ensure!(hr >= 0, "Windows couldn't show the file (code {hr:#x})");
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn open(_: &std::ffi::OsStr) -> anyhow::Result<()> {
        anyhow::bail!("only on Windows")
    }
    pub fn reveal(_: &std::path::Path) -> anyhow::Result<()> {
        anyhow::bail!("only on Windows")
    }
}

/// Opens a file with its program, or a folder.
pub fn open_path(path: &str) -> anyhow::Result<()> {
    // a full path: anything else could mean another file, or a Windows command
    let p = std::path::Path::new(path);
    anyhow::ensure!(p.is_absolute() && p.exists(), "The file or folder isn't there any more: {path}");
    imp::open(p.as_os_str())
}

/// Shows a file in its folder.
pub fn show_in_folder(path: &str) -> anyhow::Result<()> {
    let p = std::path::Path::new(path);
    if p.is_absolute() && p.exists() {
        return imp::reveal(p);
    }
    open_path(&p.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())
}

/// Opens a web page in the browser.
pub fn open_page(url: &str) -> anyhow::Result<()> {
    anyhow::ensure!(url.starts_with("https://") && !url.contains(['"', ' ', '\r', '\n']), "not a web page: {url}");
    imp::open(url.as_ref())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_real_paths_and_web_pages() {
        for bad in ["calc.exe", "", "relative/file", "/no/such/file", "shell:startup", "ms-settings:x"] {
            assert!(super::open_path(bad).unwrap_err().to_string().contains("isn't there"), "{bad}");
        }
        for bad in ["http://a.test", "file:///c:/x.exe", "calc", "https://a.test/\" x"] {
            assert!(super::open_page(bad).unwrap_err().to_string().contains("not a web page"), "{bad}");
        }
    }
}
