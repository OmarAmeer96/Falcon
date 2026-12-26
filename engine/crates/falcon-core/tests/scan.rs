//! Virus scan after a download (a stand-in scanner on Linux; Microsoft Defender on Windows CI).

use falcon_core::scan::ScanConfig;
use falcon_core::{AddRequest, Engine, EngineConfig, State};
use falcon_testserver::TestServer;

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn scan_after_download_flags_a_threat() {
    use std::os::unix::fs::PermissionsExt;
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("av.sh");
    // "finds a threat" in files whose name contains "bad"
    std::fs::write(&script, "#!/bin/sh\ncase \"$1\" in *bad*) exit 2;; esac\nexit 0\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let engine = Engine::open(EngineConfig::default()).await.unwrap();
    engine.set_scan(ScanConfig { enabled: true, program: Some(script), args: "{file}".into() });
    let ok = engine.add(AddRequest { url: srv.url("/file?size=100000&name=good.zip"), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(ok).await.unwrap(), State::Completed);
    let bad = engine.add(AddRequest { url: srv.url("/file?size=100000&name=bad.exe"), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(bad).await.unwrap(), State::Failed);
    assert!(engine.progress(bad).unwrap().error.unwrap().contains("reported a problem"));
}

/// On Windows: Microsoft Defender scans a clean download (skipped where Defender isn't available).
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn defender_scans_a_clean_download() {
    if falcon_core::scan::defender().is_none() {
        eprintln!("Defender not found: skipping");
        return;
    }
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig::default()).await.unwrap();
    engine.set_scan(ScanConfig { enabled: true, program: None, args: String::new() });
    let id = engine.add(AddRequest { url: srv.url("/file?size=200000&name=clean.bin"), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    let st = engine.wait(id).await.unwrap();
    // a runner with Defender turned off reports the scan as failed to run; that still completes
    assert_eq!(st, State::Completed, "{:?}", engine.progress(id).unwrap().error);
}
