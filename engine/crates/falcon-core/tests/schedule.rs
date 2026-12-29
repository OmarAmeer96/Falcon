//! The scheduler against the local test server, driven with a fake clock.

use chrono::NaiveDateTime;
use falcon_core::schedule::{AfterDone, ScheduleRecord};
use falcon_core::{AddRequest, Engine, EngineConfig, State};
use falcon_testserver::{expected_sha256, TestServer};
use std::path::Path;
use std::time::Duration;

fn cfg() -> EngineConfig {
    EngineConfig { scheduler: false, retry_base: Duration::from_millis(20), retry_max: Duration::from_millis(200), ..Default::default() }
}

fn at(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn schedule_starts_stops_and_reports_finished() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let night = engine.add_queue("Night", 2).unwrap(); // created stopped
    let mut ids = vec![];
    for seed in 1..=3 {
        ids.push(engine.add(AddRequest { url: srv.url(&format!("/file?size=2000000&seed={seed}&rate=4000000")), dir: dir.path().into(), queue_id: Some(night), ..Default::default() }).await.unwrap());
    }
    let mut events = engine.schedule_events();
    let id = engine
        .save_schedule(&ScheduleRecord { id: 0, queue_id: night, enabled: true, start_min: Some(2 * 60), stop_min: Some(7 * 60), days: 127, once_date: None, after_done: AfterDone::Shutdown, sync_minutes: 0, last_start: 0, last_stop: 0, last_sync: 0 })
        .unwrap();

    engine.scheduler_tick(at("2026-12-28 01:50")).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(ids.iter().all(|i| engine.progress(*i).unwrap().state == State::Queued), "nothing before 02:00");

    engine.scheduler_tick(at("2026-12-28 02:00")).await;
    let e = events.recv().await.unwrap();
    assert_eq!((e.schedule_id, e.kind.as_str()), (id, "started"));
    for i in &ids {
        assert_eq!(tokio::time::timeout(Duration::from_secs(30), engine.wait(*i)).await.unwrap().unwrap(), State::Completed, "{:?}", engine.progress(*i).unwrap().error);
    }
    // not "finished" in the first 20 s (downloads may still be starting), then finished with the action
    engine.scheduler_tick(at("2026-12-28 02:00")).await;
    engine.scheduler_tick(at("2026-12-28 02:01")).await;
    let e = events.recv().await.unwrap();
    assert_eq!(e.kind, "finished");
    assert_eq!(e.after_done, AfterDone::Shutdown);
    for i in &ids {
        let p = engine.progress(*i).unwrap();
        assert_eq!(falcon_core::checksum::hash_file(Path::new(&p.file_path), falcon_core::HashAlgo::Sha256).unwrap().len(), 64);
    }

    // stop time: the queue stops and running downloads go back to waiting
    let slow = engine.add(AddRequest { url: srv.url("/file?size=50000000&seed=9&rate=500000"), dir: dir.path().into(), queue_id: Some(night), ..Default::default() }).await.unwrap();
    for _ in 0..100 {
        if engine.progress(slow).unwrap().state == State::Downloading {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    engine.scheduler_tick(at("2026-12-28 07:00")).await;
    let e = events.recv().await.unwrap();
    assert_eq!(e.kind, "stopped");
    assert_eq!(engine.progress(slow).unwrap().state, State::Queued);
    assert!(!engine.queues().unwrap().iter().find(|q| q.id == night).unwrap().running);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn periodic_sync_redownloads_changed_files_in_place() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    // the file changes after 3 requests (probe + download + first sync check see the old one)
    let url = srv.url("/file?size=1000000&seed=5&token=sync&change_after=3");
    let id = engine.add(AddRequest { url, dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
    let path = engine.progress(id).unwrap().file_path;
    assert_eq!(falcon_core::checksum::hash_file(Path::new(&path), falcon_core::HashAlgo::Sha256).unwrap(), expected_sha256(1000000, 5));

    let mut events = engine.schedule_events();
    engine.save_schedule(&ScheduleRecord { id: 0, queue_id: 1, enabled: true, start_min: None, stop_min: None, days: 127, once_date: None, after_done: AfterDone::Nothing, sync_minutes: 30, last_start: 0, last_stop: 0, last_sync: 0 }).unwrap();
    let requests_before = srv.stats.token_count("sync");
    engine.scheduler_tick(at("2026-12-28 10:00")).await;
    let e = events.recv().await.unwrap();
    assert_eq!(e.kind, "synced");
    let mut total_changed = e.changed;
    if requests_before < 3 && total_changed == 0 {
        engine.scheduler_tick(at("2026-12-28 10:31")).await;
        total_changed += events.recv().await.unwrap().changed;
    }
    assert_eq!(total_changed, 1, "the changed file is downloading again");
    assert_eq!(tokio::time::timeout(Duration::from_secs(30), engine.wait(id)).await.unwrap().unwrap(), State::Completed);
    let p = engine.progress(id).unwrap();
    assert_eq!(p.file_path, path, "same file, replaced");
    assert_eq!(falcon_core::checksum::hash_file(Path::new(&path), falcon_core::HashAlgo::Sha256).unwrap(), expected_sha256(1000000, 5 + 7777));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "no second copy");
}

/// A server that no longer answers while finished files are checked for changes must not keep the
/// clock from stopping a queue on time.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn checking_for_changes_does_not_hold_up_the_clock() {
    use std::sync::{atomic::{AtomicBool, Ordering}, Arc};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let silent = Arc::new(AtomicBool::new(false));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/a.bin", l.local_addr().unwrap());
    let flag = silent.clone();
    tokio::spawn(async move {
        while let Ok((mut c, _)) = l.accept().await {
            let flag = flag.clone();
            tokio::spawn(async move {
                let _ = c.read(&mut [0u8; 4096]).await;
                if flag.load(Ordering::SeqCst) {
                    std::future::pending::<()>().await;
                }
                let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello").await;
            });
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let id = engine.add(AddRequest { url, dir: dir.path().into(), start: true, ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed);
    silent.store(true, Ordering::SeqCst);
    let night = engine.add_queue("Night", 1).unwrap();
    engine.start_queue(night).unwrap();
    let plan = |queue_id, stop_min, sync_minutes| ScheduleRecord { id: 0, queue_id, enabled: true, start_min: None, stop_min, days: 127, once_date: None, after_done: AfterDone::Nothing, sync_minutes, last_start: 0, last_stop: 0, last_sync: 0 };
    engine.save_schedule(&plan(1, None, 30)).unwrap();
    engine.save_schedule(&plan(night, Some(7 * 60), 0)).unwrap();
    tokio::time::timeout(Duration::from_secs(3), engine.scheduler_tick(at("2026-12-28 07:00"))).await.expect("the clock waits for the server");
    assert!(!engine.queues().unwrap().iter().find(|q| q.id == night).unwrap().running);
}
