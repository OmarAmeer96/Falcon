//! Sleep, hibernate and shut down, for "when the queue is done".

#[cfg(windows)]
pub fn run(action: &str) -> anyhow::Result<()> {
    use windows_sys::Win32::System::Power::SetSuspendState;
    match action {
        "sleep" | "hibernate" => {
            let ok = unsafe { SetSuspendState((action == "hibernate") as u8, 0, 0) };
            anyhow::ensure!(ok != 0, "Windows didn't allow {action}: {}", std::io::Error::last_os_error());
            Ok(())
        }
        "shutdown" => {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let st = std::process::Command::new(system_dir()?.join("shutdown.exe")).args(["/s", "/t", "0"]).creation_flags(CREATE_NO_WINDOW).status()?;
            anyhow::ensure!(st.success(), "Windows didn't start the shutdown");
            Ok(())
        }
        other => anyhow::bail!("unknown action {other}"),
    }
}

/// Windows' own folder, as Windows gives it (not from a variable that anyone can set).
#[cfg(windows)]
fn system_dir() -> anyhow::Result<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut b = [0u16; 260];
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(b.as_mut_ptr(), b.len() as u32) } as usize;
    anyhow::ensure!(n > 0 && n < b.len(), "Windows didn't say where its folder is");
    Ok(std::ffi::OsString::from_wide(&b[..n]).into())
}

#[cfg(not(windows))]
pub fn run(action: &str) -> anyhow::Result<()> {
    anyhow::bail!("{action} is only available on Windows")
}
