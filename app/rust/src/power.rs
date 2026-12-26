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
            let st = std::process::Command::new("shutdown.exe").args(["/s", "/t", "0"]).creation_flags(CREATE_NO_WINDOW).status()?;
            anyhow::ensure!(st.success(), "Windows didn't start the shutdown");
            Ok(())
        }
        other => anyhow::bail!("unknown action {other}"),
    }
}

#[cfg(not(windows))]
pub fn run(action: &str) -> anyhow::Result<()> {
    anyhow::bail!("{action} is only available on Windows")
}
