//! The limits hold on every path that can start a download, however many arrive at once.

use falcon_core::{AddRequest, Engine, EngineConfig, State};
use falcon_testserver::TestServer;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

fn cfg() -> EngineConfig {
    EngineConfig {
        retry_base: Duration::from_millis(20),
        retry_max: Duration::from_millis(200),
        read_timeout: Duration::from_secs(5),
        adaptive: false,
        default_connections: 16,
        scheduler: false,
        ..Default::default()
    }
}

/// Watches how many downloads run at once until told to stop.
struct Watch {
    max: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
}

fn watch(engine: &Engine) -> Watch {
    let w = Watch { max: Arc::default(), stop: Arc::default() };
    let (e, max, stop) = (engine.clone(), w.max.clone(), w.stop.clone());
    tokio::spawn(async move {
        while !stop.load(Ordering::SeqCst) {
            let n = e.list().iter().filter(|p| matches!(p.state, State::Downloading | State::Verifying)).count();
            max.fetch_max(n, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    });
    w
}

impl Watch {
    fn done(&self) -> usize {
        self.stop.store(true, Ordering::SeqCst);
        self.max.load(Ordering::SeqCst)
    }
}

async fn add(engine: &Engine, url: String, dir: &Path, start: bool) -> i64 {
    engine.add(AddRequest { url, dir: dir.into(), start, defer_probe: true, ..Default::default() }).await.unwrap()
}

async fn finish(engine: &Engine, ids: &[i64]) {
    for id in ids {
        let st = tokio::time::timeout(Duration::from_secs(60), engine.wait(*id)).await.expect("timed out").unwrap();
        assert_eq!(st, State::Completed, "{:?}", engine.progress(*id).unwrap().error);
    }
}

async fn no_queue_limit(engine: &Engine) {
    let mut q = engine.queues().unwrap().remove(0);
    q.max_active = 0;
    engine.update_queue(&q).unwrap();
}

/// 40 silent browser downloads with a limit of 3: they all ran, with 640 connections.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn start_true_respects_the_overall_limit_and_the_connection_cap() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { max_active_total: 3, min_split: 64 * 1024, ..cfg() }).await.unwrap();
    no_queue_limit(&engine).await;
    let w = watch(&engine);
    let mut ids = vec![];
    for i in 0..40 {
        ids.push(add(&engine, srv.url(&format!("/file/{i}.bin?size=2097152&seed={i}&rate=1000000")), dir.path(), true).await);
    }
    finish(&engine, &ids).await;
    let most = w.done();
    assert!(most <= 3, "{most} downloads ran at once with a limit of 3");
    let conns = srv.stats.max_in_flight.load(Ordering::SeqCst);
    assert!(conns <= 3 * 16, "{conns} connections at once");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn resume_respects_the_queue_limit() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let mut q = engine.queues().unwrap().remove(0);
    q.max_active = 2;
    q.running = false;
    engine.update_queue(&q).unwrap();
    let mut ids = vec![];
    for i in 0..12 {
        ids.push(add(&engine, srv.url(&format!("/file/{i}.bin?size=300000&seed={i}&rate=1000000")), dir.path(), false).await);
    }
    for id in &ids {
        engine.pause(*id).await.unwrap();
    }
    let w = watch(&engine);
    // "Resume all", also in a queue that is stopped: every one of them runs, two at a time
    for id in &ids {
        engine.start(*id).unwrap();
    }
    finish(&engine, &ids).await;
    let most = w.done();
    assert!(most <= 2, "{most} downloads ran at once in a queue of 2");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_address_waits_for_a_free_slot() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { max_active_total: 1, ..cfg() }).await.unwrap();
    let a = add(&engine, srv.url("/file/a.bin?size=3000000&seed=1&rate=100000"), dir.path(), true).await;
    let b = add(&engine, srv.url("/file/b.bin?size=300000&seed=2"), dir.path(), false).await;
    engine.pause(b).await.unwrap();
    engine.refresh_url(b, &srv.url("/file/b.bin?size=300000&seed=2&fresh=1")).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(engine.progress(b).unwrap().state, State::Queued);
    engine.pause(a).await.unwrap();
    finish(&engine, &[b]).await;
}

/// Many downloads of the same name added at the same moment each get their own file.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn simultaneous_adds_never_share_a_file_name() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let mut set = tokio::task::JoinSet::new();
    for i in 0..60 {
        let (e, d, url) = (engine.clone(), dir.path().to_path_buf(), srv.url(&format!("/file/same.bin?size=1000&seed={i}")));
        set.spawn(async move { e.add(AddRequest { url, dir: d, defer_probe: true, ..Default::default() }).await.unwrap() });
    }
    while let Some(r) = set.join_next().await {
        r.unwrap();
    }
    let names: std::collections::HashSet<String> = engine.list().into_iter().map(|p| p.file_path).collect();
    assert_eq!(names.len(), 60, "two downloads got the same file");
}

/// Pause right after resume must win: the pause was lost when it met a download that was just starting.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pause_is_never_lost() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { default_connections: 1, ..cfg() }).await.unwrap();
    let id = add(&engine, srv.url("/file/p.bin?size=50000000&seed=1&rate=200000"), dir.path(), true).await;
    for _ in 0..60 {
        let e = engine.clone();
        let starter = tokio::spawn(async move { e.start(id).unwrap() });
        tokio::time::sleep(Duration::from_micros(fastrand_u64())).await;
        starter.await.unwrap();
        tokio::time::timeout(Duration::from_secs(5), engine.pause(id)).await.expect("pause hung").unwrap();
        assert_eq!(engine.progress(id).unwrap().state, State::Paused);
        tokio::time::sleep(Duration::from_millis(2)).await;
        assert_eq!(engine.progress(id).unwrap().state, State::Paused);
    }
}

fn fastrand_u64() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos() as u64 % 1500
}

/// A server that accepts the connection and never answers must not hold up Pause or Quit.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pause_and_quit_dont_wait_for_a_silent_server() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { read_timeout: Duration::from_secs(60), ..cfg() }).await.unwrap();
    let id = add(&engine, srv.url("/file/s.bin?size=1000&latency_ms=60000"), dir.path(), true).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    tokio::time::timeout(Duration::from_secs(2), engine.pause(id)).await.expect("pause hung").unwrap();
    engine.start(id).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    tokio::time::timeout(Duration::from_secs(2), engine.shutdown()).await.expect("quit hung");
}

/// Quit while downloads wait for a slot: none of them starts during the shutdown.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn quitting_starts_nothing_new() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig { max_active_total: 2, default_connections: 1, ..cfg() }).await.unwrap();
    for i in 0..30 {
        add(&engine, srv.url(&format!("/file/{i}.bin?size=5000000&seed={i}&rate=100000&token=t{i}")), dir.path(), true).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    engine.shutdown().await;
    let seen = srv.stats.requests.load(Ordering::SeqCst);
    let started = (0..30).filter(|i| srv.stats.token_count(&format!("t{i}")) > 0).count();
    assert!(started <= 2, "{started} downloads contacted the server");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(srv.stats.requests.load(Ordering::SeqCst), seen);
    assert!(engine.list().iter().all(|p| p.state == State::Paused));
}

/// What was waiting when Falcon closed starts only once the user's limits and proxy are known.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_start_waits_for_the_settings() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("falcon.db");
    {
        let e = Engine::open(EngineConfig { db_path: Some(db.clone()), ..cfg() }).await.unwrap();
        for i in 0..4 {
            e.add(AddRequest { url: srv.url(&format!("/file/w{i}.bin?size=3000000&rate=200000")), dir: dir.path().into(), queue_id: Some(1), defer_probe: true, ..Default::default() }).await.unwrap();
        }
        let mut q = e.queues().unwrap().remove(0);
        q.running = true;
        q.max_active = 4;
        e.update_queue(&q).unwrap();
        e.shutdown().await;
    }
    let e = Engine::open(EngineConfig { db_path: Some(db), hold: true, ..cfg() }).await.unwrap();
    let id = e.list()[0].id;
    e.start(id).unwrap(); // also not when asked for by hand
    let w = watch(&e);
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(w.max.load(Ordering::SeqCst), 0, "nothing runs before the settings are there");
    e.set_max_active_total(1);
    e.begin();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(w.max.load(Ordering::SeqCst), 1);
    assert_eq!(e.progress(id).unwrap().state, State::Downloading, "the one asked for goes first");
    w.stop.store(true, Ordering::SeqCst);
}
