//! Kill the downloader process mid-download (like a crash), resume, and check the checksum.
//! Size comes from FALCON_KILL_SIZE (default 300 MB; CI's big run uses 5 GB).

use falcon_core::HashAlgo;
use falcon_testserver::{expected_sha256, TestServer};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::Instant;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn kill_mid_download_then_resume_gives_matching_checksum() {
    let size: u64 = std::env::var("FALCON_KILL_SIZE").ok().and_then(|v| v.parse().ok()).unwrap_or(300 << 20);
    let rate = std::env::var("FALCON_KILL_RATE").ok().unwrap_or_else(|| "8000000".into());
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("state.db");
    let mut q = format!("/file?size={size}&seed=42");
    if rate != "0" {
        q.push_str(&format!("&rate={rate}"));
    }
    let url = srv.url(&q);
    let bin = env!("CARGO_BIN_EXE_falcon-cli");

    let t0 = Instant::now();
    let mut child = Command::new(bin)
        .args(["add", &url, "--dir", dir.path().to_str().unwrap(), "--db", db.to_str().unwrap(), "--connections", "8", "--fixed"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    let kill_at = size * 2 / 5;
    let mut seen = 0u64;
    for line in out.lines() {
        let line = line.unwrap();
        let v: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
        if let Some(d) = v.get("downloaded").and_then(|d| d.as_u64()) {
            seen = d;
            if d >= kill_at {
                break;
            }
        }
        if v.get("event").and_then(|e| e.as_str()) == Some("done") {
            panic!("finished before we could kill it; use a bigger size or FALCON_KILL_RATE");
        }
    }
    child.kill().unwrap(); // SIGKILL / TerminateProcess: no chance to save anything
    let _ = child.wait();
    eprintln!("killed at {} MB of {} MB after {:.1}s", seen >> 20, size >> 20, t0.elapsed().as_secs_f64());
    let sent_before_resume = srv.stats.bytes_sent.load(Ordering::SeqCst);

    let out = Command::new(bin).args(["resume", "--db", db.to_str().unwrap(), "--quiet", "--connections", "8", "--fixed"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "resume failed: {stdout}");
    let done: serde_json::Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    assert_eq!(done["state"], "Completed");
    let file = done["file"].as_str().unwrap().to_string();
    let resent = srv.stats.bytes_sent.load(Ordering::SeqCst) - sent_before_resume;
    eprintln!("resume fetched {} MB", resent >> 20);
    assert!(resent < size - size / 4, "resume re-downloaded too much: {resent}");

    let actual = tokio::task::spawn_blocking(move || falcon_core::checksum::hash_file(std::path::Path::new(&file), HashAlgo::Sha256).unwrap()).await.unwrap();
    let expected = tokio::task::spawn_blocking(move || expected_sha256(size, 42)).await.unwrap();
    assert_eq!(actual, expected);
    eprintln!("checksum OK ({expected}), total {:.1}s", t0.elapsed().as_secs_f64());
}
