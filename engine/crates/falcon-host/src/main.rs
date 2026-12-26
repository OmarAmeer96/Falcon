//! falcon-host: the native messaging host the browser extension talks to.
//!
//! The browser starts it, sends one or more messages on stdin (32-bit length + JSON), and reads the
//! replies on stdout. Each message goes to the running Falcon app over its local pipe; when Falcon
//! isn't running, the host starts it (in the tray) and waits for it.
//!
//! The browser passes the extension's origin as an argument; nothing here trusts message contents
//! beyond passing them on: Falcon itself decides what to do with them.


use falcon_ipc::{native, Reply, Request};
use std::io::{stdin, stdout};
use std::path::PathBuf;
use std::time::Duration;

/// falcon.exe sits next to falcon-host.exe in the install folder.
fn falcon_exe() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("FALCON_EXE") {
        return Some(PathBuf::from(p));
    }
    let me = std::env::current_exe().ok()?;
    let name = if cfg!(windows) { "falcon.exe" } else { "falcon" };
    let p = me.parent()?.join(name);
    p.exists().then_some(p)
}

/// Several hosts can ask at once (the browser starts one per message): only the first in 20 seconds
/// starts Falcon; the others wait for that one.
fn start_claimed() -> bool {
    let dir = std::env::var_os(if cfg!(windows) { "LOCALAPPDATA" } else { "HOME" }).map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Falcon");
    let _ = std::fs::create_dir_all(&dir);
    let lock = dir.join("host-start.lock");
    let fresh = std::fs::metadata(&lock).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age < Duration::from_secs(20));
    if fresh {
        return false;
    }
    let _ = std::fs::write(&lock, b"starting");
    true
}

fn start_falcon() -> bool {
    let Some(exe) = falcon_exe() else { return false };
    if !start_claimed() {
        return true; // another host is starting it right now
    }
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--minimized");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        // let Falcon outlive this host (the browser ends the host after the reply)
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    cmd.spawn().is_ok()
}

async fn forward(endpoint: &str, req: &Request) -> Reply {
    let timeout = Duration::from_secs(15);
    match falcon_ipc::send(endpoint, req, timeout).await {
        Ok(r) => r,
        Err(_) => {
            if matches!(req, Request::Ping | Request::GetConfig) {
                // the extension only checks on Falcon or its rules: don't start Falcon for that
                // (it keeps the rules Falcon last gave it)
                return Reply::ok(serde_json::json!({"running": false, "installed": falcon_exe().is_some()}));
            }
            if !start_falcon() {
                return Reply::err("Falcon isn't running and couldn't be started");
            }
            // wait for Falcon to open its pipe
            for _ in 0..60 {
                tokio::time::sleep(Duration::from_millis(250)).await;
                if let Ok(r) = falcon_ipc::send(endpoint, req, timeout).await {
                    return r;
                }
            }
            Reply::err("Falcon didn't start in time")
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if std::env::args().any(|a| a == "--uninstall-cleanup") {
        // run by the uninstaller when you choose to remove your data: saved logins and the
        // update token go from Windows Credential Manager
        let n = remove_saved_logins();
        println!("removed {n} saved logins");
        return;
    }
    let endpoint = falcon_ipc::endpoint();
    let mut input = stdin().lock();
    let mut output = stdout().lock();
    while let Ok(Some(msg)) = native::read_message(&mut input) {
        // The browser (in front, in use) started this helper, so Windows lets it pass the right to come
        // to the front on to Falcon: the download window then opens in front, with the keyboard.
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
            AllowSetForegroundWindow(ASFW_ANY);
        }
        let reply = match serde_json::from_slice::<Request>(&msg) {
            Ok(req) => forward(&endpoint, &req).await,
            Err(e) => Reply::err(format!("bad message: {e}")),
        };
        let json = serde_json::to_vec(&reply).unwrap_or_else(|_| b"{\"ok\":false}".to_vec());
        if native::write_message(&mut output, &json).is_err() {
            break;
        }
    }
}

/// Removes every "Falcon/..." credential from Windows Credential Manager.
#[cfg(windows)]
fn remove_saved_logins() -> usize {
    use windows_sys::Win32::Security::Credentials::{CredDeleteW, CredEnumerateW, CredFree, CREDENTIALW, CRED_TYPE_GENERIC};
    let filter: Vec<u16> = "Falcon/*".encode_utf16().chain(std::iter::once(0)).collect();
    let mut names: Vec<Vec<u16>> = Vec::new();
    unsafe {
        let mut count = 0u32;
        let mut creds: *mut *mut CREDENTIALW = std::ptr::null_mut();
        if CredEnumerateW(filter.as_ptr(), 0, &mut count, &mut creds) != 0 {
            for i in 0..count as usize {
                let c = &**creds.add(i);
                let mut len = 0;
                while *c.TargetName.add(len) != 0 {
                    len += 1;
                }
                let mut name = std::slice::from_raw_parts(c.TargetName, len).to_vec();
                name.push(0);
                names.push(name);
            }
            CredFree(creds as _);
        }
        names.iter().filter(|n| CredDeleteW(n.as_ptr(), CRED_TYPE_GENERIC, 0) != 0).count()
    }
}

#[cfg(not(windows))]
fn remove_saved_logins() -> usize {
    0
}
