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

#[cfg(not(windows))]
type Place = File;

/// The first of `n` numbered places that is free. The system gives it back when this process ends,
/// however it ends.
#[cfg(not(windows))]
fn free_place(kind: &str, n: usize) -> Option<Place> {
    (0..n).find_map(|i| open_lock(&format!("{kind}-{i}.lock")).ok().filter(|f| f.try_lock().is_ok()))
}

/// A named mutex this thread owns.
#[cfg(windows)]
struct Place(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for Place {
    fn drop(&mut self) {
        // SAFETY: owned by this thread since `free_place`, released and closed once
        unsafe {
            windows_sys::Win32::System::Threading::ReleaseMutex(self.0);
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// The same with names in memory: in a crowd, each helper opening 16 files (which a virus scanner looks
/// at) made the crowd bigger.
#[cfg(windows)]
fn free_place(kind: &str, n: usize) -> Option<Place> {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
    (0..n).find_map(|i| {
        let name: Vec<u16> = format!("Local\\Falcon.Helper.{kind}-{i}").encode_utf16().chain([0]).collect();
        // SAFETY: the name ends with 0; the handle is checked, and closed here or by `Place`
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if h.is_null() {
                return None;
            }
            // "abandoned": the helper that had it has ended
            if matches!(WaitForSingleObject(h, 0), WAIT_OBJECT_0 | WAIT_ABANDONED) {
                return Some(Place(h));
            }
            CloseHandle(h);
            None
        }
    })
}

/// A place among the working hosts. A few more may wait for one; any others end at once, so that a
/// browser that starts hundreds of them doesn't fill the memory.
fn take_place() -> Option<Place> {
    if let Some(place) = free_place("host", MAX_HOSTS) {
        return Some(place);
    }
    let _waiting = free_place("wait", MAX_HOSTS)?;
    let end = Instant::now() + millis("FALCON_PLACE_MS", 2000);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
        if let Some(place) = free_place("host", MAX_HOSTS) {
            return Some(place);
        }
    }
    None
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

/// The browser waits for its end of the pipes to close. A Falcon started from here must not keep them
/// open for as long as it runs.
#[cfg(windows)]
fn keep_pipes_to_myself() {
    use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE_FLAG_INHERIT};
    use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE};
    for h in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: a handle this process may not have is refused by the call, not used
        unsafe { SetHandleInformation(GetStdHandle(h), HANDLE_FLAG_INHERIT, 0) };
    }
}

/// For the installer and the uninstaller: asks the Falcon in `dir` to close properly, and ends what is
/// still running from that folder after 20 seconds. Programs of other makers with the same file name
/// are left alone.
#[cfg(windows)]
fn close_falcon(dir: &std::path::Path) -> usize {
    let running = || win_processes(dir, &["falcon.exe"]).len();
    if falcon_is_there() && running() > 0 {
        let _ = std::process::Command::new(dir.join("falcon.exe")).arg("--quit").spawn();
        let end = Instant::now() + Duration::from_secs(20);
        while running() > 0 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    let left = win_processes(dir, &["falcon.exe", "falcon-host.exe"]);
    for pid in &left {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};
        // SAFETY: the handle is checked and closed once
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, *pid);
            if !h.is_null() {
                TerminateProcess(h, 1);
                WaitForSingleObject(h, 5000);
                CloseHandle(h);
            }
        }
    }
    left.len()
}

/// Processes (other than this one) that run one of `names` from the folder `dir`.
#[cfg(windows)]
fn win_processes(dir: &std::path::Path, names: &[&str]) -> Vec<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    let Ok(dir) = std::fs::canonicalize(dir) else { return vec![] };
    let mut out = vec![];
    // SAFETY: the snapshot and process handles are checked and closed; buffers outlive the calls
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e);
        while more != 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..n]);
            if e.th32ProcessID != std::process::id() && names.iter().any(|x| name.eq_ignore_ascii_case(x)) {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                if !h.is_null() {
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0 {
                        let path = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
                        if path.parent().and_then(|p| std::fs::canonicalize(p).ok()).is_some_and(|p| p == dir) {
                            out.push(e.th32ProcessID);
                        }
                    }
                    CloseHandle(h);
                }
            }
            more = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    out
}

#[cfg(not(windows))]
fn close_falcon(_: &std::path::Path) -> usize {
    0
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    #[cfg(windows)]
    keep_pipes_to_myself();
    let args: Vec<String> = std::env::args().collect();
    if let (Some("--close-falcon"), Some(dir)) = (args.get(1).map(String::as_str), args.get(2)) {
        println!("ended {}", close_falcon(std::path::Path::new(dir)));
        return;
    }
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
