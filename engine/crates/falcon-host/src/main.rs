//! falcon-host: the native messaging host the browser extension talks to.
//!
//! The browser starts it, sends one or more messages on stdin (32-bit length + JSON), and reads the
//! replies on stdout. Each message goes to the running Falcon app over its local pipe; when Falcon
//! isn't running, the host starts it (in the tray) and waits for it.
//!
//! Rules that keep the computer usable whatever the browser sends:
//! - a request that may have reached Falcon is never sent again;
//! - Falcon is only started when nothing listens, by one host at a time;
//! - every message gets its reply within a fixed time, counted from when it arrived;
//! - only a few hosts work at once, the others answer "busy" and end.
//!
//! The browser passes the extension's origin as an argument; nothing here trusts message contents
//! beyond passing them on: Falcon itself decides what to do with them.

use falcon_ipc::{native, run_dir, test_override, Envelope, Reply, Request, SendError};
use std::fs::{File, OpenOptions};
use std::io::{stdin, stdout, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Hosts that may work at the same time (all browsers and profiles together).
const MAX_HOSTS: usize = 8;
/// After one host started Falcon, no other host starts it again for this long.
const START_CLAIM: Duration = Duration::from_secs(20);

fn millis(name: &str, default: u64) -> Duration {
    Duration::from_millis(test_override(name).and_then(|v| v.parse().ok()).unwrap_or(default))
}

/// falcon.exe sits next to falcon-host.exe in the install folder.
fn falcon_exe() -> Option<PathBuf> {
    if let Some(p) = test_override("FALCON_EXE") {
        return Some(PathBuf::from(p));
    }
    let me = std::env::current_exe().ok()?;
    let p = me.with_file_name(if cfg!(windows) { "falcon.exe" } else { "falcon" });
    p.exists().then_some(p)
}

fn open_lock(name: &str) -> std::io::Result<File> {
    let dir = run_dir();
    std::fs::create_dir_all(&dir)?;
    OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join(name))
}

/// A place among the working hosts. Windows gives the place back when this process ends, however it ends.
fn take_place() -> Option<File> {
    let end = Instant::now() + millis("FALCON_PLACE_MS", 2000);
    loop {
        for i in 0..MAX_HOSTS {
            match open_lock(&format!("host-{i}.lock")) {
                Ok(f) if f.try_lock().is_ok() => return Some(f),
                _ => {}
            }
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Whether this host is the one that starts Falcon. The time of the last start is read and replaced
/// while holding the file's lock, so only one host can get a yes.
fn start_claimed() -> bool {
    let claim = || -> std::io::Result<bool> {
        let mut f = open_lock("start.lock")?;
        f.lock()?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let mut text = String::new();
        f.read_to_string(&mut text)?;
        if text.trim().parse::<u64>().is_ok_and(|t| now.abs_diff(t) < START_CLAIM.as_secs()) {
            return Ok(false);
        }
        f.seek(SeekFrom::Start(0))?;
        f.set_len(0)?;
        f.write_all(now.to_string().as_bytes())?;
        Ok(true)
    };
    claim().unwrap_or(false)
}

/// Falcon has started but doesn't listen yet (or is closing): starting it again would do nothing.
#[cfg(windows)]
fn falcon_is_there() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    let name: Vec<u16> = "Local\\Falcon.SingleInstance\0".encode_utf16().collect();
    // SAFETY: the name ends with 0; the handle is closed right away.
    unsafe {
        let h = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
        if h.is_null() {
            return false;
        }
        CloseHandle(h);
        true
    }
}

#[cfg(not(windows))]
fn falcon_is_there() -> bool {
    false
}

fn start_falcon() -> bool {
    let Some(exe) = falcon_exe() else { return false };
    if falcon_is_there() || !start_claimed() {
        return true; // it's starting right now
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

fn refused(e: &SendError) -> Reply {
    Reply::err(e.to_string())
}

/// Passes one message to Falcon. The reply comes within the time a start may take, whatever happens.
async fn forward(req: &Envelope, arrived: Instant) -> Reply {
    let answer = millis("FALCON_ANSWER_MS", 6000);
    let end = arrived + millis("FALCON_START_MS", 15000);
    let mut started = false;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Reply::err(if started { "Falcon didn't start in time" } else { "Falcon is busy" });
        }
        let r = match falcon_ipc::endpoint() {
            Some(e) => falcon_ipc::send(&e, req, answer.min(left)).await,
            None => Err(SendError::NotRunning),
        };
        match r {
            Ok(r) => return r,
            Err(SendError::NotRunning) if !req.request.is_action() => {
                // the extension only checks on Falcon or its rules: don't start Falcon for that
                // (it keeps the rules Falcon last gave it)
                return Reply::ok(serde_json::json!({"running": false, "installed": falcon_exe().is_some()}));
            }
            Err(SendError::NotRunning) => {
                if !started && !start_falcon() {
                    return Reply::err("Falcon isn't running and couldn't be started");
                }
                started = true;
            }
            Err(SendError::Busy) => {}
            Err(e) => return refused(&e),
        }
        // nothing was sent so far: look again in a moment
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// An id for requests from an extension that doesn't send one.
fn new_id() -> String {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("host-{}-{t}", std::process::id())
}

/// The reply as the browser gets it: with the message's id, when it had one.
fn answer_json(reply: &Reply, id: Option<&str>) -> Vec<u8> {
    let mut v = serde_json::to_value(reply).unwrap_or_else(|_| serde_json::json!({"ok": false}));
    if let (Some(id), Some(o)) = (id, v.as_object_mut()) {
        o.insert("id".into(), id.into());
    }
    v.to_string().into_bytes()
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
    // Messages are read as they arrive, so that the time they wait here counts.
    let (tx, mut rx) = tokio::sync::mpsc::channel::<(Vec<u8>, Instant)>(64);
    std::thread::spawn(move || {
        let mut input = stdin().lock();
        while let Ok(Some(msg)) = native::read_message(&mut input) {
            if tx.blocking_send((msg, Instant::now())).is_err() {
                break;
            }
        }
    });
    let mut output = stdout().lock();
    let place = take_place();
    while let Some((msg, arrived)) = rx.recv().await {
        // The browser (in front, in use) started this helper, so Windows lets it pass the right to come
        // to the front on to Falcon: the download window then opens in front, with the keyboard.
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
            AllowSetForegroundWindow(ASFW_ANY);
        }
        let json = match serde_json::from_slice::<Envelope>(&msg) {
            Err(_) => answer_json(&Reply::err("bad message"), None),
            Ok(_) if place.is_none() => answer_json(&Reply::err("too many downloads at once"), None),
            Ok(mut req) => {
                let id = req.id.clone();
                if req.id.is_none() && !matches!(req.request, Request::Ping | Request::GetConfig) {
                    req.id = Some(new_id());
                }
                answer_json(&forward(&req, arrived).await, id.as_deref())
            }
        };
        if native::write_message(&mut output, &json).is_err() {
            break;
        }
    }
    // the reading thread may still wait for the browser: don't wait for it
    std::process::exit(0);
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
