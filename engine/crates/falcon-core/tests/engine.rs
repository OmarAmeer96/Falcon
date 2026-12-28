//! End-to-end engine tests against the local fault-injecting server.

use falcon_core::{AddRequest, Engine, EngineConfig, HashAlgo, State};
use falcon_testserver::{expected_sha256, TestServer};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

fn cfg(db: Option<PathBuf>) -> EngineConfig {
    EngineConfig {
        db_path: db,
        retry_base: Duration::from_millis(20),
        retry_max: Duration::from_millis(200),
        checkpoint_interval: Duration::from_millis(200),
        read_timeout: Duration::from_secs(5),
        ..Default::default()
    }
}

fn sha256_file(p: &Path) -> String {
    falcon_core::checksum::hash_file(p, HashAlgo::Sha256).unwrap()
}

async fn download(engine: &Engine, url: String, dir: &Path) -> (i64, State) {
    let id = engine.add(AddRequest { url, dir: dir.to_path_buf(), start: true, ..Default::default() }).await.unwrap();
    let st = tokio::time::timeout(Duration::from_secs(120), engine.wait(id)).await.expect("timed out").unwrap();
    (id, st)
}

async fn wait_for_bytes(engine: &Engine, id: i64, at_least: u64) {
    for _ in 0..600 {
        if engine.progress(id).unwrap().downloaded >= at_least {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("download didn't progress");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn adaptive_download_matches_checksum_and_uses_several_connections() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg(None)).await.unwrap();
    let size = 24 << 20;
    // per-connection cap so more connections really are faster
    let (id, st) = download(&engine, srv.url(&format!("/file?size={size}&seed=3&rate=4000000")), dir.path()).await;
    assert_eq!(st, State::Completed);
    let p = engine.progress(id).unwrap();
    assert_eq!(sha256_file(Path::new(&p.file_path)), expected_sha256(size, 3));
    assert!(srv.stats.max_in_flight.load(Ordering::SeqCst) >= 4, "adaptive mode should have added connections");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fixed_connections_open_all_at_once() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { adaptive: false, default_connections: 8, ..cfg(None) }).await.unwrap();
    let size = 16 << 20;
    let (id, st) = download(&engine, srv.url(&format!("/file?size={size}&seed=4&rate=3000000")), dir.path()).await;
    assert_eq!(st, State::Completed);
    assert_eq!(sha256_file(Path::new(&engine.progress(id).unwrap().file_path)), expected_sha256(size, 4));
    assert!(srv.stats.max_in_flight.load(Ordering::SeqCst) >= 7);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_range_support_falls_back_to_one_connection() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { adaptive: false, ..cfg(None) }).await.unwrap();
    let size = 5 << 20;
    let (id, st) = download(&engine, srv.url(&format!("/file?size={size}&seed=5&ranges=0")), dir.path()).await;
    assert_eq!(st, State::Completed);
    // one probe plus one download request: no extra connections were opened
    assert_eq!(srv.stats.requests.load(Ordering::SeqCst), 2);
    assert_eq!(sha256_file(Path::new(&engine.progress(id).unwrap().file_path)), expected_sha256(size, 5));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn survives_repeated_connection_drops() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { adaptive: false, default_connections: 4, ..cfg(None) }).await.unwrap();
    let size = 8 << 20;
    // every response is cut after 700 KB
    let (id, st) = download(&engine, srv.url(&format!("/file?size={size}&seed=6&drop_after=700000")), dir.path()).await;
    assert_eq!(st, State::Completed, "{:?}", engine.progress(id).unwrap().error);
    assert_eq!(sha256_file(Path::new(&engine.progress(id).unwrap().file_path)), expected_sha256(size, 6));
    assert!(srv.stats.requests.load(Ordering::SeqCst) > 12);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pause_reopen_and_resume_without_restarting() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("state.db");
    let size = 12 << 20;
    let url = srv.url(&format!("/file?size={size}&seed=7&rate=2000000"));
    let id;
    {
        let engine = Engine::open(EngineConfig { adaptive: false, default_connections: 4, ..cfg(Some(db.clone())) }).await.unwrap();
        id = engine.add(AddRequest { url, dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
        wait_for_bytes(&engine, id, size / 3).await;
        engine.pause(id).await.unwrap();
        assert_eq!(engine.progress(id).unwrap().state, State::Paused);
        engine.shutdown().await;
    }
    let sent_before = srv.stats.bytes_sent.load(Ordering::SeqCst);
    let engine = Engine::open(EngineConfig { adaptive: false, default_connections: 4, ..cfg(Some(db)) }).await.unwrap();
    let p = engine.progress(id).unwrap();
    assert_eq!(p.state, State::Paused);
    assert!(p.downloaded >= size / 4, "progress must survive a restart");
    engine.start(id).unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
    let p = engine.progress(id).unwrap();
    assert_eq!(sha256_file(Path::new(&p.file_path)), expected_sha256(size, 7));
    let sent_after = srv.stats.bytes_sent.load(Ordering::SeqCst) - sent_before;
    assert!(sent_after < size - size / 5, "resume must not download everything again (sent {sent_after})");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn expired_link_waits_for_a_new_address_then_continues() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { adaptive: false, default_connections: 1, ..cfg(None) }).await.unwrap();
    let size = 6 << 20;
    // the link works for the probe and one connection, then answers 403
    let url = srv.url(&format!("/file?size={size}&seed=8&expire_after=2&token=old&drop_after=1500000"));
    let id = engine.add(AddRequest { url, dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::NeedsNewAddress);
    let got = engine.progress(id).unwrap().downloaded;
    assert!(got > 0);
    // a different file must be refused
    let wrong = srv.url(&format!("/file?size={}&seed=8", size + 1));
    assert!(engine.refresh_url(id, &wrong).await.is_err());
    engine.refresh_url(id, &srv.url(&format!("/file?size={size}&seed=8&token=new"))).await.unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
    assert_eq!(sha256_file(Path::new(&engine.progress(id).unwrap().file_path)), expected_sha256(size, 8));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn changed_file_is_detected_on_resume() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { adaptive: false, default_connections: 1, ..cfg(None) }).await.unwrap();
    let size = 6 << 20;
    // after 2 requests (probe + first connection) the server's file changes
    let url = srv.url(&format!("/file?size={size}&seed=9&change_after=2&token=chg&rate=3000000"));
    let id = engine.add(AddRequest { url, dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    wait_for_bytes(&engine, id, 1 << 20).await;
    engine.pause(id).await.unwrap();
    engine.start(id).unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::RemoteChanged);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unknown_length_stream_downloads() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg(None)).await.unwrap();
    let size = 3 << 20;
    let (id, st) = download(&engine, srv.url(&format!("/file?size={size}&seed=10&nolength=1&ranges=0")), dir.path()).await;
    assert_eq!(st, State::Completed);
    let p = engine.progress(id).unwrap();
    assert_eq!(p.total, Some(size));
    assert_eq!(sha256_file(Path::new(&p.file_path)), expected_sha256(size, 10));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn arabic_filename_and_long_folder_names() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    // nested folders whose full path is well over 260 characters
    let mut deep = dir.path().to_path_buf();
    for i in 0..6 {
        deep.push(format!("مجلد-طويل-جدا-للتجربة-{i}-{}", "x".repeat(30)));
    }
    let engine = Engine::open(cfg(None)).await.unwrap();
    let name = "محاضرة الخوارزميات ٣.pdf";
    let enc: String = url::form_urlencoded::byte_serialize(name.as_bytes()).collect();
    let (id, st) = download(&engine, srv.url(&format!("/file?size=300000&seed=11&name={enc}")), &deep).await;
    assert_eq!(st, State::Completed);
    let p = engine.progress(id).unwrap();
    assert!(p.file_path.len() > 260);
    assert_eq!(Path::new(&p.file_path).file_name().unwrap().to_string_lossy(), name);
    assert_eq!(sha256_file(Path::new(&p.file_path)), expected_sha256(300000, 11));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn checksum_is_verified() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg(None)).await.unwrap();
    let size = 1 << 20;
    let good = expected_sha256(size, 12);
    let id = engine
        .add(AddRequest { url: srv.url(&format!("/file?size={size}&seed=12")), dir: dir.path().into(), checksum: Some((HashAlgo::Sha256, good.to_uppercase())), start: true, ..Default::default() })
        .await
        .unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
    let id = engine
        .add(AddRequest { url: srv.url(&format!("/file?size={size}&seed=12")), dir: dir.path().into(), checksum: Some((HashAlgo::Sha256, "00".repeat(32))), start: true, ..Default::default() })
        .await
        .unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::ChecksumMismatch);
    // the second copy got a unique name instead of overwriting the first
    assert!(engine.progress(id).unwrap().file_path.contains("(1)"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn progress_events_are_batched_at_most_five_per_second() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { adaptive: false, default_connections: 8, ..cfg(None) }).await.unwrap();
    let mut rx = engine.subscribe();
    let size = 24 << 20; // about 2 s at 8 x 1.5 MB/s
    let id = engine.add(AddRequest { url: srv.url(&format!("/file?size={size}&seed=13&rate=1500000")), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    let t0 = std::time::Instant::now();
    let mut batches = 0u32;
    let counter = tokio::spawn(async move {
        let mut n = 0u32;
        while let Ok(_b) = rx.recv().await {
            n += 1;
        }
        n
    });
    engine.wait(id).await.unwrap();
    let secs = t0.elapsed().as_secs_f64();
    engine.shutdown().await;
    drop(engine);
    batches += tokio::time::timeout(Duration::from_secs(2), counter).await.map(|r| r.unwrap()).unwrap_or(0);
    assert!(batches >= 3, "expected progress batches, got {batches}");
    // one more batch may arrive after the end (the final state)
    let rate = (batches.saturating_sub(1)) as f64 / secs;
    assert!(rate <= 5.5, "{batches} batches in {secs:.1}s");
}

/// Disk-full handling needs a small filesystem; the test runner script mounts a tmpfs and sets FALCON_SMALL_FS.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn disk_full_pauses_and_resumes() {
    let Ok(small) = std::env::var("FALCON_SMALL_FS") else {
        eprintln!("skipped: set FALCON_SMALL_FS to an empty ~16 MB filesystem");
        return;
    };
    let small = PathBuf::from(small).join(format!("run-{}", std::process::id()));
    std::fs::create_dir_all(&small).unwrap();
    let srv = TestServer::start().await.unwrap();
    let engine = Engine::open(EngineConfig { adaptive: false, default_connections: 2, ..cfg(None) }).await.unwrap();
    let size = 10 << 20;
    let id = engine.add(AddRequest { url: srv.url(&format!("/file?size={size}&seed=14&rate=2000000")), dir: small.clone(), start: true, ..Default::default() }).await.unwrap();
    wait_for_bytes(&engine, id, 2 << 20).await;
    // something else fills the disk
    let filler = small.join("filler.bin");
    let free = falcon_core::platform::available_space(&small).unwrap();
    let _ = std::fs::write(&filler, vec![1u8; free as usize]);
    assert_eq!(engine.wait(id).await.unwrap(), State::DiskFull);
    std::fs::remove_file(&filler).unwrap();
    engine.start(id).unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
    assert_eq!(sha256_file(Path::new(&engine.progress(id).unwrap().file_path)), expected_sha256(size, 14));
    let _ = std::fs::remove_dir_all(&small);
}

/// A connection that goes silent leaves received bytes that weren't written yet. They must be kept
/// once, not written again by the retry (that gave a wrong file marked Completed).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stalled_connections_never_corrupt_the_file() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { read_timeout: Duration::from_millis(300), ..cfg(None) }).await.unwrap();
    let size = 3 << 20;
    // 100,000 bytes is less than the write buffer, so they are still in memory at the time-out
    let (id, st) = download(&engine, srv.url(&format!("/file?size={size}&seed=51&stall_after=100000&stall_first=6&token=stall")), dir.path()).await;
    let p = engine.progress(id).unwrap();
    assert_eq!(st, State::Completed, "{:?}", p.error);
    assert_eq!(std::fs::metadata(&p.file_path).unwrap().len(), size);
    assert_eq!(sha256_file(Path::new(&p.file_path)), expected_sha256(size, 51));
}

/// The same without byte ranges: the retry can only start over, and must not append.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stall_or_drop_without_ranges_starts_over() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { read_timeout: Duration::from_millis(300), ..cfg(None) }).await.unwrap();
    let size = 2 << 20;
    for (i, q) in ["ranges=0&stall_after=700000&stall_first=2", "ranges=0&nolength=1&stall_after=700000&stall_first=2", "ranges=0&drop_after=700000&drop_first=2"].iter().enumerate() {
        let (id, st) = download(&engine, srv.url(&format!("/file/{i}.bin?size={size}&seed=52&{q}&token=norange{i}")), dir.path()).await;
        let p = engine.progress(id).unwrap();
        assert_eq!(st, State::Completed, "{q}: {:?}", p.error);
        assert_eq!(p.downloaded, size, "{q}");
        assert_eq!(sha256_file(Path::new(&p.file_path)), expected_sha256(size, 52), "{q}");
    }
}

/// The partial file was cut short (disk check, copy, sync tool): the missing part must not be
/// filled with zeros and called complete.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn damaged_partial_file_is_downloaded_again() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg(None)).await.unwrap();
    let size = 8 << 20;
    let id = engine.add(AddRequest { url: srv.url(&format!("/file?size={size}&seed=53&rate=2000000")), dir: dir.path().into(), start: true, connections: Some(2), ..Default::default() }).await.unwrap();
    wait_for_bytes(&engine, id, 3 << 20).await;
    engine.pause(id).await.unwrap();
    let part = falcon_core::filename::part_path(Path::new(&engine.progress(id).unwrap().file_path));
    std::fs::OpenOptions::new().write(true).open(&part).unwrap().set_len(500_000).unwrap();
    engine.start(id).unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
    assert_eq!(sha256_file(Path::new(&engine.progress(id).unwrap().file_path)), expected_sha256(size, 53));
}

/// Saving progress must cost little: nothing while no data arrives, and only the parts that moved.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn progress_is_saved_with_few_writes() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { checkpoint_interval: Duration::from_millis(100), read_timeout: Duration::from_secs(30), adaptive: false, ..cfg(None) }).await.unwrap();
    // 8 connections that go silent after 100 KB each
    let id = engine
        .add(AddRequest { url: srv.url("/file?size=20000000&seed=61&stall_after=300000"), dir: dir.path().into(), start: true, connections: Some(8), ..Default::default() })
        .await
        .unwrap();
    wait_for_bytes(&engine, id, 1_000_000).await;
    // until all that came is saved: a busy drive gets more time for that
    let end = std::time::Instant::now() + Duration::from_secs(60);
    loop {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let saved: u64 = engine.store().segments(id).unwrap().iter().map(|s| s.pos - s.start).sum();
        if saved == engine.progress(id).unwrap().downloaded && saved >= 1_000_000 {
            break;
        }
        assert!(std::time::Instant::now() < end, "the progress is never saved");
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let before = engine.store().rows_written();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(engine.store().rows_written() - before, 0, "wrote to the database while nothing changed");
    engine.pause(id).await.unwrap();

    // one slow connection out of 8 parts: only its row and the total change
    let segs: Vec<_> = (0..8).map(|i| falcon_core::store::SegRecord { start: i * 100, end: (i + 1) * 100, pos: i * 100 }).collect();
    engine.store().save_segments(id, &segs).unwrap();
    let mut moved = segs.clone();
    moved[3].pos += 10;
    let before = engine.store().rows_written();
    engine.store().update_segments(id, &segs, &moved).unwrap();
    assert_eq!(engine.store().rows_written() - before, 2);
    assert_eq!(engine.store().segments(id).unwrap(), moved);
}

/// `falcon.exe <url> --name N --silent`, or a name the browser found: the server's name doesn't
/// replace it. A name that only came from the address does get replaced.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_chosen_name_stays() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig::default()).await.unwrap();
    let mut names = vec![];
    for name in [Some("mine.bin"), Some("mine.bin"), None, None] {
        let url = srv.url("/file/get.php?size=1000&name=server.bin");
        let id = engine.add(AddRequest { url, dir: dir.path().into(), filename: name.map(Into::into), start: true, defer_probe: true, ..Default::default() }).await.unwrap();
        assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
        names.push(Path::new(&engine.progress(id).unwrap().file_path).file_name().unwrap().to_string_lossy().into_owned());
    }
    assert_eq!(names, ["mine.bin", "mine (1).bin", "server.bin", "server (1).bin"]);
}

/// Falcon is ended the hard way between two flushes to the drive. The system still has what was written, so
/// next to nothing is downloaded again. After a power cut it may not: then only what was flushed counts.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_killed_falcon_goes_on_where_it_was() {
    let srv = TestServer::start().await.unwrap();
    let size = 16 << 20;
    for restarted in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        // it never comes to a flush by itself
        let c = |db: PathBuf| EngineConfig { checkpoint_interval: Duration::from_secs(3600), adaptive: false, default_connections: 4, ..cfg(Some(db)) };
        let old = Engine::open(c(dir.path().join("state.db"))).await.unwrap();
        let id = old.add(AddRequest { url: srv.url(&format!("/file?size={size}&seed=54&rate=1000000")), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
        wait_for_bytes(&old, id, size / 2).await;
        tokio::time::sleep(Duration::from_millis(1300)).await;
        // the list as a killed Falcon leaves it
        let left = dir.path().join("left");
        std::fs::create_dir(&left).unwrap();
        for f in ["state.db", "state.db-wal"] {
            std::fs::copy(dir.path().join(f), left.join(f)).unwrap();
        }
        old.shutdown().await;
        if restarted {
            let db = rusqlite::Connection::open(left.join("state.db")).unwrap();
            assert_eq!(db.execute("UPDATE meta SET value=replace(value, '\"boot\":\"', '\"boot\":\"x') WHERE key LIKE 'progress:%'", []).unwrap(), 1);
        }
        let before = srv.stats.bytes_sent.load(Ordering::SeqCst);
        let new = Engine::open(c(left.join("state.db"))).await.unwrap();
        new.start(id).unwrap();
        assert_eq!(new.wait(id).await.unwrap(), State::Completed, "{:?}", new.progress(id).unwrap().error);
        let again = srv.stats.bytes_sent.load(Ordering::SeqCst) - before;
        if restarted {
            assert!(again >= size, "trusted what may not be on the drive ({again} bytes)");
        } else {
            assert!(again < size * 3 / 4, "downloaded {again} of {size} bytes again");
        }
        assert_eq!(sha256_file(Path::new(&new.progress(id).unwrap().file_path)), expected_sha256(size, 54));
        assert_eq!(new.store().get_meta(&format!("progress:{id}")).unwrap(), None, "the note is gone once it isn't needed");
    }
}

/// The old progress must be gone from the list before the partial file is emptied: if Falcon ends between the
/// two, the next start would take a file of zeros for finished parts. (Here the step in between fails because
/// a folder has the partial file's name.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn starting_over_clears_the_progress_before_the_file() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { adaptive: false, default_connections: 4, ..cfg(None) }).await.unwrap();
    let size = 4 << 20;
    let id = engine.add(AddRequest { url: srv.url(&format!("/file?size={size}&seed=61&rate=400000")), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    wait_for_bytes(&engine, id, size / 4).await;
    engine.pause(id).await.unwrap();
    engine.wait(id).await.unwrap();
    assert!(engine.store().segments(id).unwrap().iter().any(|s| s.pos > s.start));
    let part = falcon_core::filename::part_path(Path::new(&engine.progress(id).unwrap().file_path));
    std::fs::remove_file(&part).unwrap();
    std::fs::create_dir(&part).unwrap();
    engine.start(id).unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Failed);
    assert!(engine.store().segments(id).unwrap().iter().all(|s| s.pos == s.start), "progress of a file that is gone");
}
