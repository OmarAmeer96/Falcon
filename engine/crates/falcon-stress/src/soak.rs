//! An hour of downloads from a server that stalls, drops and refuses ranges, with pauses, restarts and
//! kills in between. Every finished file is hashed; memory, handles and threads must not grow.

use crate::win::{arg, processes, usage};
use falcon_core::{AddRequest, Engine, EngineConfig, State};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// What the server does wrong, in turn.
const FAULTS: [&str; 8] = [
    "",
    "&drop_after=2500000",
    "&stall_after=1500000&stall_first=3",
    "&drop_after=700000&drop_first=6",
    "&latency_ms=400",
    "&ranges=0",
    "&ranges=0&stall_after=2000000&stall_first=1",
    "&nolength=1",
];
const AT_ONCE: usize = 16;

fn hash(p: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(p)?;
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(hex::encode(h.finalize()));
        }
        h.update(&buf[..n]);
    }
}

async fn open(dir: &Path) -> Engine {
    let cfg = EngineConfig { db_path: Some(dir.join("soak.db")), max_active_total: 6, read_timeout: Duration::from_secs(4), ..Default::default() };
    Engine::open(cfg).await.expect("open engine")
}

/// Runs until it is killed, or for `--secs`.
pub fn child() {
    let (dir, base) = (PathBuf::from(arg("--dir").expect("--dir")), arg("--url").expect("--url"));
    let secs: u64 = arg("--secs").and_then(|v| v.parse().ok()).unwrap_or(60);
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    rt.block_on(async move {
        let mut log = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("soak.log")).expect("log");
        let mut engine = open(&dir).await;
        let end = Instant::now() + Duration::from_secs(secs);
        let (mut paused, mut reopened) = (Instant::now(), Instant::now());
        loop {
            let ending = Instant::now() >= end;
            let list = engine.list();
            let mut open_ones = 0;
            for p in &list {
                match p.state {
                    State::Completed => {
                        let path = PathBuf::from(&p.file_path);
                        // the name says what must be in it: s<seed>-<size>.bin
                        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                        let (seed, size) = name[1..].split_once('-').expect("name");
                        let (seed, size): (u64, u64) = (seed.parse().unwrap(), size.parse().unwrap());
                        let right = tokio::task::spawn_blocking(move || hash(&path).is_ok_and(|h| h == falcon_testserver::expected_sha256(size, seed))).await.unwrap();
                        writeln!(log, "{} {name}", if right { "ok" } else { "WRONG" }).unwrap();
                        engine.remove(p.id, true).await.expect("remove");
                    }
                    State::Failed | State::RemoteChanged | State::NeedsNewAddress | State::DiskFull | State::ChecksumMismatch => {
                        writeln!(log, "FAILED {} {}", p.file_path, p.error.clone().unwrap_or_default()).unwrap();
                        engine.remove(p.id, true).await.expect("remove");
                    }
                    State::Paused => {
                        open_ones += 1;
                        engine.start(p.id).expect("start");
                    }
                    _ => open_ones += 1,
                }
            }
            if ending && open_ones == 0 {
                break;
            }
            for _ in open_ones..if ending { 0 } else { AT_ONCE } {
                let (seed, size) = (fastrand::u64(1..1_000_000), fastrand::u64(200_000..12_000_000));
                let fault = FAULTS[fastrand::usize(..FAULTS.len())];
                let url = format!("{base}/file/s{seed}-{size}.bin?size={size}&seed={seed}&rate=3000000{fault}");
                engine.add(AddRequest { url, dir: dir.join("files"), filename: Some(format!("s{seed}-{size}.bin")), start: true, defer_probe: true, ..Default::default() }).await.expect("add");
            }
            if paused.elapsed() > Duration::from_secs(45) {
                engine.list().iter().filter(|p| !p.state.is_finished()).for_each(|p| drop(engine.pause(p.id)));
                paused = Instant::now();
            }
            if reopened.elapsed() > Duration::from_secs(300) {
                engine.shutdown().await;
                engine = open(&dir).await;
                reopened = Instant::now();
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        engine.shutdown().await;
    });
}

pub fn parent() -> Value {
    let minutes: u64 = arg("--minutes").and_then(|v| v.parse().ok()).unwrap_or(60);
    let (dir, base) = (PathBuf::from(arg("--dir").expect("--dir")), arg("--url").expect("--url"));
    std::fs::create_dir_all(dir.join("files")).expect("folder");
    let me = std::env::current_exe().expect("exe");
    let start = |secs: u64| Command::new(&me).args(["soak-run", "--url", &base, "--secs", &secs.to_string(), "--dir"]).arg(&dir).spawn().expect("child");
    // a quarter of the time: killed in the middle of everything, again and again
    let kills_until = Instant::now() + Duration::from_secs(minutes * 15);
    let mut kills = 0;
    while Instant::now() < kills_until {
        let mut c = start(3600);
        std::thread::sleep(Duration::from_secs(fastrand::u64(10..50)));
        let _ = c.kill();
        let _ = c.wait();
        kills += 1;
    }
    // the rest in one go, to see whether anything grows
    let mut c = start(minutes * 45);
    let mut samples = vec![];
    let end = Instant::now() + Duration::from_secs(minutes * 45 + 240);
    let ended = loop {
        std::thread::sleep(Duration::from_secs(10));
        if let Ok(Some(s)) = c.try_wait() {
            break s.success();
        }
        if Instant::now() > end {
            let _ = c.kill();
            let _ = c.wait();
            break false;
        }
        let u = usage(c.id());
        let threads = processes("falcon-stress.exe").iter().find(|p| p.0 == c.id()).map(|p| p.1).unwrap_or(0);
        samples.push([u.private_mb, u.handles as f64, threads as f64]);
    };
    let average = |s: &[[f64; 3]]| [0, 1, 2].map(|i| (s.iter().map(|x| x[i]).sum::<f64>() / s.len().max(1) as f64 * 10.0).round() / 10.0);
    // the first minute (starting up) and the last two (finishing) don't count
    let steady = samples.get(6..samples.len().saturating_sub(18).max(6)).unwrap_or(&[]);
    let q = steady.len() / 4;
    let log = std::fs::read_to_string(dir.join("soak.log")).unwrap_or_default();
    let count = |w: &str| log.lines().filter(|l| l.starts_with(w)).count();
    // one number for every five minutes: a cache that fills up levels off, a leak goes on
    let over_time: Vec<f64> = samples.chunks(30).map(|c| average(c)[0]).collect();
    let left = std::fs::read_dir(dir.join("files")).map(|d| d.count()).unwrap_or(0);
    json!({"minutes": minutes, "kills": kills, "ended_by_itself": ended, "files_right": count("ok "), "files_wrong": count("WRONG "), "files_failed": count("FAILED "),
        "failed": log.lines().filter(|l| !l.starts_with("ok ")).take(10).collect::<Vec<_>>(), "files_left_behind": left, "mb_every_5_minutes": over_time,
        "first_quarter_mb_handles_threads": average(&steady[..q]), "last_quarter_mb_handles_threads": average(&steady[steady.len() - q..])})
}
