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

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ftp_stall_never_corrupts() {
    let srv = FtpServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { read_timeout: Duration::from_millis(300), ..cfg() }).await.unwrap();
    let size = 3u64 << 20;
    let id = engine.add(AddRequest { url: srv.url(&format!("/file/{size}/24/stall100000")), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed, "{:?}", engine.progress(id).unwrap().error);
    assert_eq!(sha(&engine.progress(id).unwrap().file_path), expected_sha256(size, 24));
}

/// Without SIZE the end of the data looks like the end of the file. Only the server's "226 complete"
/// tells a whole file from a cut one.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ftp_cut_transfer_of_unknown_size_is_not_complete() {
    let srv = FtpServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { max_retries: 2, ..cfg() }).await.unwrap();
    let id = engine.add(AddRequest { url: srv.url("/file/3000000/25/nosize/drop900000"), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Failed);
    let id = engine.add(AddRequest { url: srv.url("/file/3000000/25/nosize"), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed, "{:?}", engine.progress(id).unwrap().error);
    assert_eq!(sha(&engine.progress(id).unwrap().file_path), expected_sha256(3000000, 25));
}
