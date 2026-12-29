//! Nothing may stay in memory after a download has finished and left the list. This file has one test only:
//! it counts the memory of the whole process.
use falcon_core::{AddRequest, Engine, EngineConfig, State};
use falcon_testserver::TestServer;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicI64, Ordering};

struct Counting;
static LIVE: AtomicI64 = AtomicI64::new(0);

// SAFETY: passes everything on to the system's allocator and only counts
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(l.size() as i64, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as i64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}

#[global_allocator]
static A: Counting = Counting;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn finished_downloads_leave_nothing_in_memory() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let open = || async {
        let ms = std::time::Duration::from_millis;
        let cfg = EngineConfig { db_path: Some(dir.path().join("f.db")), max_active_total: 8, adaptive: false, default_connections: 2, retry_base: ms(5), retry_max: ms(20), ..Default::default() };
        Engine::open(cfg).await.unwrap()
    };
    let mut engine = open().await;
    let faults = ["", "&drop_after=30000&drop_first=2", "&ranges=0", "&nolength=1", "&rate=200000"];
    let mut live = vec![];
    for round in 0..6u64 {
        for batch in 0..10u64 {
            let mut ids = vec![];
            for i in 0..10u64 {
                let n = round * 1000 + batch * 10 + i;
                let url = srv.url(&format!("/file/g{n}.bin?size=60000&seed={n}{}", faults[i as usize % faults.len()]));
                ids.push(engine.add(AddRequest { url, dir: dir.path().into(), start: true, defer_probe: true, ..Default::default() }).await.unwrap());
            }
            for &id in &ids {
                if id % 5 == 0 {
                    let _ = engine.pause(id).await;
                    engine.start(id).unwrap();
                }
            }
            for id in ids {
                assert_eq!(engine.wait(id).await.unwrap(), State::Completed, "{:?}", engine.progress(id));
                engine.remove(id, true).await.unwrap();
            }
            assert!(engine.list().is_empty());
        }
        engine.shutdown().await;
        drop(engine);
        engine = open().await;
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        srv.stats.forget_seen();
        live.push(LIVE.load(Ordering::Relaxed));
    }
    println!("{live:?}");
    // the first rounds fill caches; after that, neither downloads nor opening the engine again may cost anything
    let per_file = (live[5] - live[2]) / 300;
    assert!(per_file < 100, "{per_file} bytes stay for each download: {live:?}");
}
