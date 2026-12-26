//! M2 engine features: queues and their limits, categories, per-download limits, hourly quota.

use falcon_core::{AddRequest, Engine, EngineConfig, QueueRecord, State};
use falcon_testserver::{expected_sha256, TestServer};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn cfg(db: Option<PathBuf>) -> EngineConfig {
    EngineConfig {
        db_path: db,
        retry_base: Duration::from_millis(20),
        retry_max: Duration::from_millis(200),
        checkpoint_interval: Duration::from_millis(200),
        read_timeout: Duration::from_secs(5),
        adaptive: false,
        default_connections: 2,
        ..Default::default()
    }
}

fn running(engine: &Engine) -> usize {
    engine.list().iter().filter(|p| p.state == State::Downloading).count()
}

async fn wait_all(engine: &Engine, ids: &[i64]) {
    for id in ids {
        let st = tokio::time::timeout(Duration::from_secs(60), engine.wait(*id)).await.expect("timed out").unwrap();
        assert_eq!(st, State::Completed, "download {id}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn queue_runs_at_most_its_limit_in_order() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg(None)).await.unwrap();
    // main queue: 2 at a time
    let mut q = engine.queues().unwrap().into_iter().find(|q| q.id == 1).unwrap();
    assert_eq!(q.name, "Main queue");
    q.max_active = 2;
    q.running = false; // stopped while we add
    engine.update_queue(&q).unwrap();

    let mut ids = vec![];
    for i in 0..5 {
        let url = srv.url(&format!("/file?size={}&seed={}&rate=2000000&name=f{i}.zip", 2 << 20, 30 + i));
        ids.push(engine.add(AddRequest { url, dir: dir.path().into(), ..Default::default() }).await.unwrap());
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(running(&engine), 0, "a stopped queue starts nothing");
    // put the last one first
    engine.reorder_queue(1, &[ids[4]]).unwrap();
    q.running = true;
    engine.update_queue(&q).unwrap();

    let mut max_seen = 0;
    let mut first_started = None;
    let t = Instant::now();
    while engine.list().iter().any(|p| p.state != State::Completed) && t.elapsed() < Duration::from_secs(60) {
        let list = engine.list();
        let r = list.iter().filter(|p| p.state == State::Downloading).count();
        max_seen = max_seen.max(r);
        if first_started.is_none() {
            if let Some(p) = list.iter().find(|p| p.state == State::Downloading) {
                first_started = Some(list.iter().filter(|p| p.state == State::Downloading).map(|p| p.id).collect::<Vec<_>>());
                let _ = p;
            }
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    wait_all(&engine, &ids).await;
    assert!(max_seen <= 2, "ran {max_seen} at once");
    assert_eq!(max_seen, 2);
    let first = first_started.unwrap();
    assert!(first.contains(&ids[4]), "reordered item should start first: {first:?}");
    for (i, id) in ids.iter().enumerate() {
        let rec = engine.record(*id).unwrap().unwrap();
        assert_eq!(rec.category, "compressed");
        assert_eq!(falcon_core::checksum::hash_file(std::path::Path::new(&rec.file_path), falcon_core::HashAlgo::Sha256).unwrap(), expected_sha256(2 << 20, 30 + i as u64));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn overall_limit_and_extra_queues() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg(None)).await.unwrap();
    let night = engine.add_queue("Night queue", 0).unwrap();
    assert_eq!(engine.queues().unwrap().len(), 2);
    engine.set_max_active_total(3);
    let mut ids = vec![];
    for i in 0..3 {
        let url = srv.url(&format!("/file?size={}&seed={}&rate=1500000&name=a{i}.mp4", 2 << 20, 40 + i));
        ids.push(engine.add(AddRequest { url, dir: dir.path().into(), ..Default::default() }).await.unwrap());
    }
    for i in 0..3 {
        let url = srv.url(&format!("/file?size={}&seed={}&rate=1500000&name=b{i}.mp3", 2 << 20, 50 + i));
        ids.push(engine.add(AddRequest { url, dir: dir.path().into(), queue_id: Some(night), ..Default::default() }).await.unwrap());
    }
    // the night queue was created stopped
    tokio::time::sleep(Duration::from_millis(400)).await;
    let night_running = engine.list().iter().filter(|p| p.state == State::Downloading && ids[3..].contains(&p.id)).count();
    assert_eq!(night_running, 0);
    let mut nq: QueueRecord = engine.queues().unwrap().into_iter().find(|q| q.id == night).unwrap();
    nq.running = true;
    engine.update_queue(&nq).unwrap();
    let mut max_seen = 0;
    let t = Instant::now();
    while engine.list().iter().any(|p| p.state != State::Completed) && t.elapsed() < Duration::from_secs(60) {
        max_seen = max_seen.max(running(&engine));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    wait_all(&engine, &ids).await;
    assert!(max_seen <= 3, "overall limit broken: {max_seen}");
    assert_eq!(engine.record(ids[0]).unwrap().unwrap().category, "video");
    assert_eq!(engine.record(ids[3]).unwrap().unwrap().category, "music");
    // deleting the queue moves its downloads to the main queue
    engine.delete_queue(night).unwrap();
    assert_eq!(engine.record(ids[4]).unwrap().unwrap().queue_id, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn per_download_speed_limit_holds() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg(None)).await.unwrap();
    let size = 3u64 << 20;
    let t = Instant::now();
    let id = engine
        .add(AddRequest { url: srv.url(&format!("/file?size={size}&seed=60")), dir: dir.path().into(), start: true, speed_limit: 1 << 20, ..Default::default() })
        .await
        .unwrap();
    wait_all(&engine, &[id]).await;
    let secs = t.elapsed().as_secs_f64();
    // 3 MiB at 1 MiB/s, with up to a second of burst allowed
    assert!(secs >= 1.7, "finished too fast for the limit: {secs:.2}s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hourly_quota_pauses_downloads_until_reset() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { hourly_quota: 1 << 20, ..cfg(None) }).await.unwrap();
    let id = engine.add(AddRequest { url: srv.url(&format!("/file?size={}&seed=61", 4u64 << 20)), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    // it gets about 1 MiB, then waits for the next hour
    let mut saw_wait = false;
    for _ in 0..150 {
        let p = engine.progress(id).unwrap();
        if p.waiting_for_quota {
            saw_wait = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(saw_wait, "should report waiting for quota");
    let got = engine.progress(id).unwrap().downloaded;
    assert!(got < 3 << 20, "quota let too much through: {got}");
    let st = engine.quota_status();
    assert!(st.used >= 1 << 20 && st.resets_in_secs > 3000);
    // raising the quota lets it finish; pausing works while waiting
    engine.pause(id).await.unwrap();
    assert_eq!(engine.progress(id).unwrap().state, State::Paused);
    engine.set_hourly_quota(0);
    engine.start(id).unwrap();
    wait_all(&engine, &[id]).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn upgrades_a_version_one_database() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("old.db");
    {
        let c = rusqlite_conn(&db);
        c.execute_batch(
            r#"CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE downloads (id INTEGER PRIMARY KEY AUTOINCREMENT, url TEXT NOT NULL, final_url TEXT NOT NULL, file_path TEXT NOT NULL,
              total INTEGER, resumable INTEGER NOT NULL, etag TEXT, last_modified TEXT, state TEXT NOT NULL, max_connections INTEGER NOT NULL,
              checksum_algo TEXT, checksum_expected TEXT, error TEXT, headers_json TEXT NOT NULL DEFAULT '[]', downloaded INTEGER NOT NULL DEFAULT 0,
              created_at INTEGER NOT NULL, completed_at INTEGER);
            CREATE TABLE segments (download_id INTEGER NOT NULL, idx INTEGER NOT NULL, start INTEGER NOT NULL, end INTEGER NOT NULL, pos INTEGER NOT NULL, PRIMARY KEY (download_id, idx));
            INSERT INTO meta VALUES ('schema_version', '1');
            INSERT INTO downloads (url, final_url, file_path, total, resumable, state, max_connections, created_at)
              VALUES ('http://x.test/a.zip', 'http://x.test/a.zip', '/tmp/a.zip', 10, 1, 'paused', 8, 1);"#,
        )
        .unwrap();
    }
    let engine = Engine::open(cfg(Some(db))).await.unwrap();
    let recs = engine.records().unwrap();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].queue_id, 1);
    assert_eq!(recs[0].category, "general");
    assert_eq!(engine.store().get_meta("schema_version").unwrap().as_deref(), Some("3"));
    engine.store().set_meta("settings", "{\"theme\":\"dark\"}").unwrap();
    assert_eq!(engine.store().get_meta("settings").unwrap().as_deref(), Some("{\"theme\":\"dark\"}"));
}

fn rusqlite_conn(p: &std::path::Path) -> rusqlite::Connection {
    rusqlite::Connection::open(p).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn batch_adds_without_probing_then_learns_the_file() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg(None)).await.unwrap();
    let pattern = srv.url("/file?size=300000&seed=7[0-3]&name=part[0-3].bin");
    let urls = falcon_core::batch::expand(&pattern).unwrap();
    assert_eq!(urls.len(), 16);
    let mut ids = vec![];
    for u in urls.iter().take(4) {
        ids.push(engine.add(AddRequest { url: u.clone(), dir: dir.path().into(), defer_probe: true, ..Default::default() }).await.unwrap());
    }
    wait_all(&engine, &ids).await;
    for (i, id) in ids.iter().enumerate() {
        let rec = engine.record(*id).unwrap().unwrap();
        assert!(rec.file_path.ends_with(&format!("part{i}.bin")), "server name used: {}", rec.file_path);
        assert_eq!(rec.total, Some(300000));
        assert_eq!(falcon_core::checksum::hash_file(std::path::Path::new(&rec.file_path), falcon_core::HashAlgo::Sha256).unwrap(), expected_sha256(300000, 70));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stop_events_for_notifications() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg(None)).await.unwrap();
    let mut ev = engine.events();
    let ok = engine.add(AddRequest { url: srv.url("/file?size=200000&seed=3"), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    let e = tokio::time::timeout(Duration::from_secs(20), ev.recv()).await.unwrap().unwrap();
    assert_eq!((e.id, e.state), (ok, State::Completed));
    assert!(e.file_path.ends_with(".bin") || !e.file_path.is_empty());
    let bad = engine.add(AddRequest { url: srv.url("/file?size=200000&seed=3&expire_after=1"), dir: dir.path().into(), start: true, ..Default::default() }).await;
    if let Ok(id) = bad {
        let e = tokio::time::timeout(Duration::from_secs(20), ev.recv()).await.unwrap().unwrap();
        assert_eq!(e.id, id);
        assert_ne!(e.state, State::Completed);
        assert!(e.error.is_some());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn same_name_downloads_get_their_own_files() {
    let srv = falcon_testserver::TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = falcon_core::Engine::open(falcon_core::EngineConfig::default()).await.unwrap();
    let mut ids = vec![];
    for seed in 1..=3 {
        // same address path, so the same name ("file"), none of them on disk yet
        ids.push(engine.add(falcon_core::AddRequest { url: srv.url(&format!("/file?size=500000&seed={seed}")), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap());
    }
    let mut paths = std::collections::HashSet::new();
    for id in ids {
        assert_eq!(engine.wait(id).await.unwrap(), falcon_core::State::Completed);
        paths.insert(engine.progress(id).unwrap().file_path);
    }
    assert_eq!(paths.len(), 3);
}
