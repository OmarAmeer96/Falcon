//! The saved list: private data in it, damage, and files that were just finished.

use falcon_core::store::Repair;
use falcon_core::{AddRequest, Engine, EngineConfig, HashAlgo, State};
use falcon_testserver::{expected_sha256, TestServer};
use std::path::Path;
use std::time::Duration;

fn cfg(db: &Path) -> EngineConfig {
    EngineConfig { db_path: Some(db.into()), retry_base: Duration::from_millis(20), checkpoint_interval: Duration::from_millis(100), adaptive: false, ..Default::default() }
}

fn private() -> Vec<(String, String)> {
    vec![("Cookie".into(), "sid=TOPSECRET".into()), ("Referer".into(), "https://page.test/".into()), ("User-Agent".into(), "Test/1".into())]
}

/// Everything the database left on the disk.
fn on_disk(dir: &Path) -> String {
    let mut all = String::new();
    for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().is_file()) {
        all.push_str(&String::from_utf8_lossy(&std::fs::read(f.path()).unwrap()));
    }
    all
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cookies_and_logins_are_not_readable_and_go_when_done() {
    let srv = TestServer::start().await.unwrap();
    let (dbs, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let db = dbs.path().join("falcon.db");
    let engine = Engine::open(cfg(&db)).await.unwrap();
    let url = srv.url("/file?size=200000&seed=5").replace("http://", "http://me:PASSWORD1@");
    let id = engine.add(AddRequest { url: url.clone(), dir: dir.path().into(), headers: private(), ..Default::default() }).await.unwrap();
    let rec = engine.record(id).unwrap().unwrap();
    assert!(rec.headers.iter().any(|(_, v)| v == "sid=TOPSECRET"), "needed for the download");
    assert!(!rec.url.contains("PASSWORD1"), "{}", rec.url);
    let listed = &engine.records().unwrap()[0];
    assert_eq!(listed.headers.iter().map(|h| h.0.as_str()).collect::<Vec<_>>(), ["Referer", "User-Agent"], "lists hold no secrets");
    let text = on_disk(dbs.path());
    assert!(text.contains("page.test") && !text.contains("TOPSECRET") && !text.contains("PASSWORD1"));

    engine.start(id).unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
    assert!(!engine.record(id).unwrap().unwrap().headers.iter().any(|(k, _)| k == "Cookie" || k == "Authorization"), "forgotten when done");
}

/// A list saved by 0.4.0 or 0.4.1.
const V4: &str = r#"
    CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    CREATE TABLE downloads (id INTEGER PRIMARY KEY AUTOINCREMENT, url TEXT NOT NULL, final_url TEXT NOT NULL, file_path TEXT NOT NULL,
      total INTEGER, resumable INTEGER NOT NULL, etag TEXT, last_modified TEXT, state TEXT NOT NULL, max_connections INTEGER NOT NULL,
      checksum_algo TEXT, checksum_expected TEXT, error TEXT, headers_json TEXT NOT NULL DEFAULT '[]', downloaded INTEGER NOT NULL DEFAULT 0,
      created_at INTEGER NOT NULL, completed_at INTEGER, category TEXT NOT NULL DEFAULT 'general', queue_id INTEGER NOT NULL DEFAULT 1,
      queue_pos INTEGER NOT NULL DEFAULT 0, speed_limit INTEGER NOT NULL DEFAULT 0, media TEXT, replace_file INTEGER NOT NULL DEFAULT 0, windows_auth INTEGER NOT NULL DEFAULT 0);
    CREATE TABLE segments (download_id INTEGER NOT NULL, idx INTEGER NOT NULL, start INTEGER NOT NULL, end INTEGER NOT NULL, pos INTEGER NOT NULL, PRIMARY KEY (download_id, idx));
    CREATE TABLE queues (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, max_active INTEGER NOT NULL DEFAULT 3, running INTEGER NOT NULL DEFAULT 1, position INTEGER NOT NULL DEFAULT 0);
    INSERT INTO queues VALUES (1, 'Main queue', 3, 1, 0), (2, 'Synced', 3, 1, 1);
    CREATE TABLE schedules (id INTEGER PRIMARY KEY AUTOINCREMENT, queue_id INTEGER NOT NULL, enabled INTEGER NOT NULL DEFAULT 1, start_min INTEGER, stop_min INTEGER,
      days INTEGER NOT NULL DEFAULT 127, once_date TEXT, after_done TEXT NOT NULL DEFAULT 'nothing', sync_minutes INTEGER NOT NULL DEFAULT 0,
      last_start INTEGER NOT NULL DEFAULT 0, last_stop INTEGER NOT NULL DEFAULT 0, last_sync INTEGER NOT NULL DEFAULT 0);
    INSERT INTO schedules (queue_id, sync_minutes, last_sync) VALUES (2, 60, 99999999999);
    CREATE TABLE grabber_projects (id INTEGER PRIMARY KEY AUTOINCREMENT, json TEXT NOT NULL);
    INSERT INTO meta VALUES ('schema_version', '4'), ('app.theme', 'dark');
    INSERT INTO downloads (url, final_url, file_path, resumable, state, max_connections, created_at, queue_id, headers_json) VALUES
      ('https://a.test/1', '', '/tmp/1', 1, 'paused', 8, 1, 1, '[["Cookie","sid=TOPSECRET1"],["Referer","https://p.test/"]]'),
      ('ftp://u:TOPSECRET2@a.test/2', 'ftp://u:TOPSECRET2@a.test/2', '/tmp/2', 1, 'paused', 8, 1, 1, '[]'),
      ('https://a.test/3', '', '/tmp/3', 1, 'completed', 8, 1, 1, '[["Cookie","sid=TOPSECRET3"]]'),
      ('https://a.test/4', '', '/tmp/4', 1, 'completed', 8, 1, 2, '[["Cookie","sid=TOPSECRET4"]]');"#;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_old_list_is_kept_and_its_secrets_wiped() {
    let dbs = tempfile::tempdir().unwrap();
    let db = dbs.path().join("falcon.db");
    rusqlite::Connection::open(&db).unwrap().execute_batch(V4).unwrap();
    assert!(on_disk(dbs.path()).contains("TOPSECRET"));
    let engine = Engine::open(cfg(&db)).await.unwrap();
    assert!(!on_disk(dbs.path()).contains("TOPSECRET"), "nothing readable stays behind, not even in free pages");
    let cookie = |id: i64| engine.record(id).unwrap().unwrap().headers.iter().find(|h| h.0 == "Cookie").map(|h| h.1.clone());
    assert_eq!(cookie(1).as_deref(), Some("sid=TOPSECRET1"));
    let two = engine.record(2).unwrap().unwrap();
    assert_eq!((two.url.as_str(), two.final_url.as_str()), ("ftp://a.test/2", "ftp://a.test/2"));
    assert_eq!(two.headers[0].0, "Authorization");
    assert_eq!(cookie(3), None, "finished");
    assert_eq!(cookie(4).as_deref(), Some("sid=TOPSECRET4"), "its queue checks for newer versions");
    assert_eq!(engine.store().get_meta("app.theme").unwrap().as_deref(), Some("dark"));
    assert_eq!(engine.store().repair(), None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_damaged_list_comes_back_from_its_copy() {
    let srv = TestServer::start().await.unwrap();
    let (dbs, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let db = dbs.path().join("falcon.db");
    {
        let engine = Engine::open(cfg(&db)).await.unwrap();
        for i in 0..300 {
            engine.add(AddRequest { url: srv.url(&format!("/file?size=1000&seed={i}")), dir: dir.path().into(), defer_probe: true, queue_id: Some(9), ..Default::default() }).await.unwrap();
        }
        assert!(engine.store().back_up().unwrap());
        assert!(!engine.store().back_up().unwrap(), "once a day");
        engine.shutdown().await;
    }
    let damage = |from: usize, to: usize| {
        for end in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(dbs.path().join(format!("falcon.db{end}")));
        }
        let mut b = std::fs::read(&db).unwrap();
        let to = to.min(b.len());
        b[from..to].fill(0x5A);
        std::fs::write(&db, b).unwrap();
    };
    for (from, to) in [(0, 100), (8192, 40000)] {
        damage(from, to);
        let engine = Engine::open(cfg(&db)).await.unwrap();
        assert_eq!(engine.store().repair(), Some(Repair::FromBackup));
        assert_eq!(engine.records().unwrap().len(), 300);
        engine.shutdown().await;
        tokio::time::sleep(Duration::from_millis(1100)).await; // the next one gets another name
    }
    let aside = std::fs::read_dir(dbs.path()).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().contains(".broken-")).count();
    assert!(aside >= 2, "the damaged ones are kept");
    // and without a usable copy
    std::fs::write(dbs.path().join("falcon.db.backup"), b"not a database, but quite long enough to look at").unwrap();
    damage(0, 100);
    let engine = Engine::open(cfg(&db)).await.unwrap();
    assert_eq!(engine.store().repair(), Some(Repair::StartedOver));
    assert!(engine.records().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_newer_list_is_left_alone() {
    let dbs = tempfile::tempdir().unwrap();
    let db = dbs.path().join("falcon.db");
    Engine::open(cfg(&db)).await.unwrap().store().set_meta("schema_version", "6").unwrap();
    let e = Engine::open(cfg(&db)).await.err().unwrap().to_string();
    assert!(e.contains("newer version"), "{e}");
}

/// Falcon was killed right after the finished file got its name.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_finished_file_is_not_downloaded_again() {
    let srv = TestServer::start().await.unwrap();
    for checksum in [false, true] {
        let (dbs, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let db = dbs.path().join("falcon.db");
        let size = 300_000;
        let sum = checksum.then(|| (HashAlgo::Sha256, expected_sha256(size, 8)));
        let engine = Engine::open(cfg(&db)).await.unwrap();
        let id = engine.add(AddRequest { url: srv.url(&format!("/file?size={size}&seed=8&name=a.bin")), dir: dir.path().into(), start: true, checksum: sum, ..Default::default() }).await.unwrap();
        assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
        engine.shutdown().await;
        drop(engine);
        rusqlite::Connection::open(&db).unwrap().execute("UPDATE downloads SET state='downloading', completed_at=NULL", []).unwrap();
        let engine = Engine::open(cfg(&db)).await.unwrap();
        engine.start(id).unwrap();
        assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "no second copy");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn removing_an_unfinished_download_spares_other_files() {
    let srv = TestServer::start().await.unwrap();
    let (dbs, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let engine = Engine::open(cfg(&dbs.path().join("falcon.db"))).await.unwrap();
    let id = engine.add(AddRequest { url: srv.url("/file?size=9000000&seed=8&rate=500000&name=a.bin"), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    while engine.progress(id).unwrap().downloaded == 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    std::fs::write(dir.path().join("a.bin"), "the user's own file").unwrap();
    engine.remove(id, true).await.unwrap();
    let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().map(|f| f.file_name()).collect();
    assert_eq!(left, ["a.bin"]);
    // and a finished one goes
    let id = engine.add(AddRequest { url: srv.url("/file?size=9000&seed=8&name=b.bin"), dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
    engine.remove(id, true).await.unwrap();
    assert!(!dir.path().join("b.bin").exists());
}

/// After two crashes in a row nothing starts by itself, also not what waited in a queue.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_safe_start_starts_nothing() {
    let srv = TestServer::start().await.unwrap();
    let (dbs, dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let db = dbs.path().join("falcon.db");
    {
        let engine = Engine::open(cfg(&db)).await.unwrap();
        for i in 0..6 {
            engine.add(AddRequest { url: srv.url(&format!("/file?size=9000000&seed={i}&rate=100000&name=f{i}.bin")), dir: dir.path().into(), start: true, defer_probe: true, ..Default::default() }).await.unwrap();
        }
        rusqlite::Connection::open(&db).unwrap().execute("UPDATE downloads SET state='queued' WHERE id>3", []).unwrap();
        // no shutdown: it crashed
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let engine = Engine::open(EngineConfig { start_paused: true, ..cfg(&db) }).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(engine.list().iter().all(|p| p.state == State::Paused), "{:?}", engine.list().iter().map(|p| p.state).collect::<Vec<_>>());
    engine.start(1).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(engine.progress(1).unwrap().state, State::Downloading, "what the user starts does start");
}
