use serde_json::{json, Value};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, Thread32First, Thread32Next, PROCESSENTRY32W, TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::Threading::{
    GetProcessHandleCount, GetProcessIoCounters, GetProcessTimes, OpenProcess, OpenThread, ResumeThread, SuspendThread, IO_COUNTERS, PROCESS_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible, SendMessageTimeoutW, SMTO_NORMAL, WM_NULL};

/// The runner itself must survive: never more helpers than this at once.
const MAX_HELPERS: usize = 400;

pub fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}

fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

/// (id, threads) of every process with this file name.
pub fn processes(exe: &str) -> Vec<(u32, u32)> {
    let mut out = vec![];
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(exe) {
                out.push((e.th32ProcessID, e.cntThreads));
            }
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    out
}

#[derive(Clone, Copy, Default)]
pub struct Usage {
    pub private_mb: f64,
    pub handles: u32,
    cpu_secs: f64,
    written: u64,
    writes: u64,
}

pub fn usage(pid: u32) -> Usage {
    let mut u = Usage::default();
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return u;
        }
        let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        m.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        if K32GetProcessMemoryInfo(h, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, m.cb) != 0 {
            u.private_mb = m.PrivateUsage as f64 / 1048576.0;
        }
        GetProcessHandleCount(h, &mut u.handles);
        let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut a, mut b, mut k, mut us) = (z, z, z, z);
        if GetProcessTimes(h, &mut a, &mut b, &mut k, &mut us) != 0 {
            let t = |f: FILETIME| (((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64) as f64 / 1e7;
            u.cpu_secs = t(k) + t(us);
        }
        let mut io: IO_COUNTERS = std::mem::zeroed();
        if GetProcessIoCounters(h, &mut io) != 0 {
            u.written = io.WriteTransferCount;
            u.writes = io.WriteOperationCount;
        }
        CloseHandle(h);
    }
    u
}

struct Windows {
    pids: Vec<u32>,
    visible: usize,
    main: Vec<HWND>,
}

unsafe extern "system" fn on_window(h: HWND, l: LPARAM) -> i32 {
    let w = &mut *(l as *mut Windows);
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if w.pids.contains(&pid) {
        let mut name = [0u16; 64];
        let n = GetClassNameW(h, name.as_mut_ptr(), 64).max(0) as usize;
        if String::from_utf16_lossy(&name[..n]) == "FLUTTER_RUNNER_WIN32_WINDOW" {
            w.main.push(h);
            if IsWindowVisible(h) != 0 {
                w.visible += 1;
            }
        }
    }
    1
}

fn windows(pids: Vec<u32>) -> Windows {
    let mut w = Windows { pids, visible: 0, main: vec![] };
    unsafe { EnumWindows(Some(on_window), &mut w as *mut _ as LPARAM) };
    w
}

/// How long the window takes to answer, in ms (3000 = it didn't).
fn answer_ms(h: HWND) -> u64 {
    let t = Instant::now();
    let mut r = 0usize;
    let ok = unsafe { SendMessageTimeoutW(h, WM_NULL, 0, 0, SMTO_NORMAL, 3000, &mut r) };
    if ok == 0 {
        3000
    } else {
        t.elapsed().as_millis() as u64
    }
}

#[derive(Default, Clone)]
struct Peaks {
    falcons: usize,
    hosts: usize,
    windows: usize,
    falcon_mb: f64,
    hosts_mb: f64,
    handles: u32,
    threads: u32,
    answers: Vec<u64>,
}

struct Monitor {
    stop: Arc<AtomicBool>,
    peaks: Arc<Mutex<Peaks>>,
    t: std::thread::JoinHandle<()>,
}

impl Monitor {
    fn start() -> Monitor {
        let stop = Arc::new(AtomicBool::new(false));
        let peaks = Arc::new(Mutex::new(Peaks::default()));
        let (s, p) = (stop.clone(), peaks.clone());
        let t = std::thread::spawn(move || {
            while !s.load(Ordering::SeqCst) {
                let f = processes("falcon.exe");
                let h = processes("falcon-host.exe");
                let w = windows(f.iter().map(|x| x.0).collect());
                let fu: Vec<Usage> = f.iter().map(|x| usage(x.0)).collect();
                let hu: f64 = h.iter().map(|x| usage(x.0).private_mb).sum();
                let ans = w.main.first().map(|h| answer_ms(*h));
                let mut p = p.lock().unwrap();
                p.falcons = p.falcons.max(f.len());
                p.hosts = p.hosts.max(h.len());
                p.windows = p.windows.max(w.visible);
                p.falcon_mb = p.falcon_mb.max(fu.iter().map(|u| u.private_mb).sum());
                p.hosts_mb = p.hosts_mb.max(hu);
                p.handles = p.handles.max(fu.iter().map(|u| u.handles).max().unwrap_or(0));
                p.threads = p.threads.max(f.iter().map(|x| x.1).max().unwrap_or(0));
                p.answers.extend(ans);
                drop(p);
                std::thread::sleep(Duration::from_millis(150));
            }
        });
        Monitor { stop, peaks, t }
    }

    fn finish(self) -> Value {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.t.join();
        let mut p = self.peaks.lock().unwrap().clone();
        p.answers.sort_unstable();
        let at = |q: f64| p.answers.get(((p.answers.len() as f64 * q) as usize).min(p.answers.len().saturating_sub(1))).copied().unwrap_or(0);
        json!({
            "most_falcon_processes": p.falcons, "most_host_processes": p.hosts, "most_visible_windows": p.windows,
            "falcon_private_mb": p.falcon_mb.round(), "hosts_private_mb": p.hosts_mb.round(),
            "handles": p.handles, "threads": p.threads,
            "window_answer_ms": {"median": at(0.5), "p95": at(0.95), "worst": at(1.0), "samples": p.answers.len()},
        })
    }
}

fn now_state() -> Value {
    let f = processes("falcon.exe");
    let w = windows(f.iter().map(|x| x.0).collect());
    let mb: f64 = f.iter().map(|x| usage(x.0).private_mb).sum();
    json!({"falcon_processes": f.len(), "host_processes": processes("falcon-host.exe").len(), "visible_windows": w.visible, "falcon_private_mb": mb.round()})
}

/// Starts Falcon in the tray and returns its process id.
fn start_app(app: &str) -> u32 {
    let mut c = Command::new(app).arg("--minimized").spawn().expect("start Falcon");
    let pid = c.id();
    std::thread::spawn(move || c.wait());
    std::thread::sleep(Duration::from_secs(8));
    pid
}

fn kill_all(name: &str) {
    let _ = Command::new("taskkill").args(["/F", "/IM", name]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Sends one message through a host of its own, as `runtime.sendNativeMessage` does.
fn via_host(host: &str, msg: &Value) -> Option<Value> {
    let mut c = Command::new(host)
        .arg("chrome-extension://leejehnkfakjpcfhdhlapdooegecfcaf/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let body = serde_json::to_vec(msg).ok()?;
    {
        let mut i = c.stdin.take()?;
        i.write_all(&(body.len() as u32).to_le_bytes()).ok()?;
        i.write_all(&body).ok()?;
    }
    let mut out = vec![];
    let mut o = c.stdout.take()?;
    // Read like the browser: one length and that many bytes. (Older helpers let the Falcon they started
    // keep this pipe open, so waiting for its end could take forever.)
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut n = [0u8; 4];
        let r = o.read_exact(&mut n).and_then(|_| {
            out.resize(u32::from_le_bytes(n).min(1 << 20) as usize, 0);
            o.read_exact(&mut out)
        });
        let _ = tx.send(r.map(|_| out));
    });
    // the browser gives up when the extension's worker ends; 60 s is generous
    let r = rx.recv_timeout(Duration::from_secs(60)).ok().and_then(|r| r.ok());
    let _ = c.kill();
    let _ = c.wait();
    serde_json::from_slice(&r?).ok()
}

fn flood() -> Value {
    let (app, host) = (arg("--app").expect("--app"), arg("--host").expect("--host"));
    let count: usize = arg("--count").and_then(|v| v.parse().ok()).unwrap_or(3000);
    let secs: f64 = arg("--secs").and_then(|v| v.parse().ok()).unwrap_or(10.0);
    let base = arg("--url").unwrap_or_else(|| "http://127.0.0.1:8099".into());
    if !flag("--not-running") {
        start_app(&app);
    }
    let before = now_state();
    let mon = Monitor::start();
    let (ok, refused, silent_n, live, skipped) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let slowest = Arc::new(Mutex::new(0f64));
    let no_times = Arc::new(Mutex::new(vec![]));
    let t0 = Instant::now();
    let mut threads = vec![];
    for i in 0..count {
        let due = Duration::from_secs_f64(secs * i as f64 / count as f64);
        if let Some(d) = due.checked_sub(t0.elapsed()) {
            std::thread::sleep(d);
        }
        // a machine that can't start helpers fast enough falls behind here instead of dying
        while live.load(Ordering::SeqCst) >= MAX_HELPERS {
            skipped.fetch_add(1, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(20));
            if t0.elapsed() > Duration::from_secs(150) {
                break;
            }
        }
        if t0.elapsed() > Duration::from_secs(150) {
            break;
        }
        live.fetch_add(1, Ordering::SeqCst);
        let msg = json!({"type": "download", "silent": flag("--silent"), "item": {"url": format!("{base}/file/flood{i}.zip?size=200000&seed={i}"), "filename": format!("flood{i}.zip"), "cookies": "a=1"}});
        let (host, ok, refused, none, live, slowest, no_times) = (host.clone(), ok.clone(), refused.clone(), silent_n.clone(), live.clone(), slowest.clone(), no_times.clone());
        threads.push(std::thread::spawn(move || {
            let t = Instant::now();
            match via_host(&host, &msg) {
                Some(r) if r["ok"] == true && r["data"]["accepted"] != false => ok.fetch_add(1, Ordering::Relaxed),
                Some(_) => {
                    no_times.lock().unwrap().push(t.elapsed().as_millis() as u64);
                    refused.fetch_add(1, Ordering::Relaxed)
                }
                None => none.fetch_add(1, Ordering::Relaxed),
            };
            let mut s = slowest.lock().unwrap();
            *s = s.max(t.elapsed().as_secs_f64());
            live.fetch_sub(1, Ordering::SeqCst);
        }));
    }
    let sent = threads.len();
    let send_secs = t0.elapsed().as_secs_f64();
    for t in threads {
        let _ = t.join();
    }
    let all_secs = t0.elapsed().as_secs_f64();
    std::thread::sleep(Duration::from_secs(5));
    let mut v = mon.finish();
    let mut no_times = no_times.lock().unwrap().clone();
    no_times.sort_unstable();
    v["requests"] = json!({"wanted": count, "sent": sent, "accepted": ok.load(Ordering::Relaxed), "refused": refused.load(Ordering::Relaxed), "no_answer": silent_n.load(Ordering::Relaxed),
        "a_refusal_takes_ms": no_times.get(no_times.len() / 2), "waits_for_a_free_helper": skipped.load(Ordering::Relaxed), "sending_secs": send_secs.round(), "until_last_answer_secs": all_secs.round(), "slowest_answer_secs": slowest.lock().unwrap().round()});
    v["before"] = before;
    v["after"] = now_state();
    v
}

/// Suspends or resumes every thread of a process (a stand-in for a hung Falcon).
fn freeze(pid: u32, on: bool) {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        let mut e: THREADENTRY32 = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut ok = Thread32First(snap, &mut e);
        while ok != 0 {
            if e.th32OwnerProcessID == pid {
                let h = OpenThread(THREAD_SUSPEND_RESUME, 0, e.th32ThreadID);
                if !h.is_null() {
                    if on {
                        SuspendThread(h);
                    } else {
                        ResumeThread(h);
                    }
                    CloseHandle(h);
                }
            }
            ok = Thread32Next(snap, &mut e);
        }
        CloseHandle(snap);
    }
}

fn hung() -> Value {
    let (app, host) = (arg("--app").expect("--app"), arg("--host").expect("--host"));
    let first = start_app(&app);
    freeze(first, true);
    let mut more = vec![];
    for _ in 0..30 {
        more.push(Command::new(&app).arg("--minimized").spawn().expect("start Falcon"));
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_secs(8));
    let piled = more.iter_mut().map(|c| matches!(c.try_wait(), Ok(None))).filter(|running| *running).count();
    // and one request from the browser
    let t = Instant::now();
    let r = via_host(&host, &json!({"type": "download", "item": {"url": "http://127.0.0.1:8099/file/hung.zip?size=1000", "filename": "hung.zip"}}));
    let answer = t.elapsed().as_secs_f64();
    let after = now_state();
    freeze(first, false);
    std::thread::sleep(Duration::from_secs(5));
    let recovered = now_state();
    for c in &mut more {
        let _ = c.kill();
        let _ = c.wait();
    }
    json!({"started_while_hung": 30, "still_there_after_8s": piled, "browser_request": {"secs": answer.round(), "reply": r}, "while_hung": after, "after_it_recovered": recovered})
}

fn idle() -> Value {
    let app = arg("--app").expect("--app");
    let secs: u64 = arg("--secs").and_then(|v| v.parse().ok()).unwrap_or(60);
    let pid = start_app(&app);
    std::thread::sleep(Duration::from_secs(10));
    let a = usage(pid);
    std::thread::sleep(Duration::from_secs(secs));
    let b = usage(pid);
    json!({"secs": secs, "cpu_percent_of_one_core": ((b.cpu_secs - a.cpu_secs) / secs as f64 * 10000.0).round() / 100.0, "private_mb": b.private_mb.round(),
        "handles": [a.handles, b.handles], "write_operations": b.writes - a.writes, "bytes_written": b.written - a.written})
}

pub fn main() {
    kill_all("falcon.exe");
    kill_all("falcon-host.exe");
    let cmd = std::env::args().nth(1).unwrap_or_default();
    let v = match cmd.as_str() {
        "flood" => flood(),
        "hung" => hung(),
        "idle" => idle(),
        "soak" => crate::soak::parent(),
        "soak-run" => return crate::soak::child(),
        _ => panic!("flood, hung, idle or soak"),
    };
    println!("STRESS {}", json!({"test": arg("--name").unwrap_or(cmd), "results": v}));
    kill_all("falcon.exe");
    kill_all("falcon-host.exe");
}
