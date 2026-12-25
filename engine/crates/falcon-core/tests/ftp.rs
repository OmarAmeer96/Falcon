//! FTP downloads against the local test FTP server.

use falcon_core::{AddRequest, Engine, EngineConfig, HashAlgo, State};
use falcon_testserver::{expected_sha256, ftp::FtpServer};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

fn cfg() -> EngineConfig {
    EngineConfig { retry_base: Duration::from_millis(20), retry_max: Duration::from_millis(200), checkpoint_interval: Duration::from_millis(200), adaptive: false, default_connections: 4, ..Default::default() }
}

fn sha(p: &str) -> String {
    falcon_core::checksum::hash_file(Path::new(p), HashAlgo::Sha256).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ftp_segmented_download() {
    let srv = FtpServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let size = 12u64 << 20;
    let id = engine.add(AddRequest { url: srv.url(&format!("/file/{size}/21/rate3000000")), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed, "{:?}", engine.progress(id).unwrap().error);
    assert_eq!(sha(&engine.progress(id).unwrap().file_path), expected_sha256(size, 21));
    assert!(srv.stats.max_data_in_flight.load(Ordering::SeqCst) >= 3, "should use several FTP connections");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ftp_drops_are_retried_with_rest() {
    let srv = FtpServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let size = 6u64 << 20;
    let id = engine.add(AddRequest { url: srv.url(&format!("/file/{size}/22/drop900000")), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed, "{:?}", engine.progress(id).unwrap().error);
    assert_eq!(sha(&engine.progress(id).unwrap().file_path), expected_sha256(size, 22));
    assert!(srv.stats.retr.load(Ordering::SeqCst) > 6);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ftp_pause_and_resume() {
    let srv = FtpServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let size = 8u64 << 20;
    let id = engine.add(AddRequest { url: srv.url(&format!("/file/{size}/23/rate1500000")), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    for _ in 0..500 {
        if engine.progress(id).unwrap().downloaded > size / 3 { break; }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    engine.pause(id).await.unwrap();
    let sent = srv.stats.bytes_sent.load(Ordering::SeqCst);
    engine.start(id).unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
    assert_eq!(sha(&engine.progress(id).unwrap().file_path), expected_sha256(size, 23));
    let resent = srv.stats.bytes_sent.load(Ordering::SeqCst) - sent;
    assert!(resent < size - size / 4, "resumed from the saved position (sent {resent})");
}
