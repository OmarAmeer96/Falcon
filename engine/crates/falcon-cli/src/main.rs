//! falcon-cli: drives the engine from the command line.
//!
//!   falcon-cli add <url> --dir <dir> --db <file> [--connections N] [--fixed] [--sha256 HEX] [--quiet]
//!   falcon-cli resume --db <file> [--fixed] [--quiet]     resume every unfinished download
//!   falcon-cli list --db <file>
//!   falcon-cli seed <count> --db <file> --dir <dir>          add <count> waiting downloads (for UI benchmarks)
//!   falcon-cli setting <key> <value> --db <file>             change a setting of the app
//!   falcon-cli fake-app --log <file> [--config JSON]        stand in for the Falcon app on the browser connection
//!                                                           (browser tests): logs each request as a JSON line
//!
//! Prints one JSON line per progress batch (unless --quiet) and a final JSON line with the result.

use falcon_core::{AddRequest, Engine, EngineConfig, HashAlgo, State};
use std::path::PathBuf;
use std::time::Instant;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).cloned().unwrap_or_default();
    if cmd == "fake-app" {
        fake_app(&args).await;
        return;
    }
    let db = arg(&args, "--db").map(PathBuf::from);
    let quiet = args.iter().any(|a| a == "--quiet");
    let mut cfg = EngineConfig { db_path: db, ..Default::default() };
    if args.iter().any(|a| a == "--fixed") {
        cfg.adaptive = false;
    }
    if let Some(n) = arg(&args, "--connections").and_then(|v| v.parse().ok()) {
        cfg.default_connections = n;
    }
    if let Some(n) = arg(&args, "--limit").and_then(|v| v.parse().ok()) {
        cfg.speed_limit = n;
    }
    let engine = Engine::open(cfg).await.expect("open engine");
    let started = Instant::now();
    let ids: Vec<i64> = match cmd.as_str() {
        "add" => {
            let url = args.get(2).cloned().expect("url");
            let dir = arg(&args, "--dir").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
            let checksum = arg(&args, "--sha256").map(|h| (HashAlgo::Sha256, h));
            let id = engine
                .add(AddRequest { url, dir, checksum, start: true, ..Default::default() })
                .await
                .unwrap_or_else(|e| {
                    println!("{}", serde_json::json!({"event":"error","error":e.to_string()}));
                    std::process::exit(2)
                });
            vec![id]
        }
        "resume" => {
            let ids: Vec<i64> = engine.list().into_iter().filter(|p| !p.state.is_finished()).map(|p| p.id).collect();
            for id in &ids {
                engine.start(*id).expect("start");
            }
            ids
        }
        "seed" => {
            // Waiting downloads in a stopped queue, so nothing starts: for "1,000 downloads" UI checks.
            let n: usize = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(1000);
            let dir = arg(&args, "--dir").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
            let q = engine.add_queue("Benchmark (stopped)", 1).expect("queue");
            let exts = ["zip", "mp4", "pdf", "mp3", "exe", "iso", "bin"];
            for i in 0..n {
                let url = format!("http://127.0.0.1:9/seed/file-{i:05}.{}", exts[i % exts.len()]);
                engine.add(AddRequest { url, dir: dir.clone(), queue_id: Some(q), defer_probe: true, ..Default::default() }).await.expect("add");
            }
            println!("{}", serde_json::json!({"event":"seeded","count":n}));
            return;
        }
        "setting" => {
            // the app's own settings, for tests that need them changed before it starts
            let (k, v) = (args.get(2).expect("key"), args.get(3).expect("value"));
            engine.store().set_meta(k, v).expect("saved");
            return;
        }
        "list" => {
            for p in engine.list() {
                println!("{}", serde_json::to_string(&p).unwrap());
            }
            return;
        }
        _ => {
            eprintln!("usage: falcon-cli add <url> --dir D --db F | resume --db F | list --db F");
            std::process::exit(64);
        }
    };
    if !quiet {
        let mut rx = engine.subscribe();
        tokio::spawn(async move {
            while let Ok(b) = rx.recv().await {
                for p in b.items {
                    println!("{}", serde_json::json!({"event":"progress","id":p.id,"state":p.state,"downloaded":p.downloaded,"total":p.total,"speed":p.speed,"connections":p.connections}));
                }
            }
        });
    }
    let mut code = 0;
    for id in ids {
        let st = engine.wait(id).await.unwrap_or(State::Failed);
        let p = engine.progress(id).unwrap();
        if st != State::Completed {
            code = 1;
        }
        println!(
            "{}",
            serde_json::json!({"event":"done","id":id,"state":st,"file":p.file_path,"downloaded":p.downloaded,"seconds":started.elapsed().as_secs_f64(),"error":p.error})
        );
    }
    engine.shutdown().await;
    std::process::exit(code);
}


/// Answers the browser host like the Falcon app would, and logs every request.
async fn fake_app(args: &[String]) {
    use std::io::Write;
    let log = arg(args, "--log").expect("--log");
    let config: serde_json::Value = arg(args, "--config")
        .and_then(|c| serde_json::from_str(&c).ok())
        .unwrap_or_else(|| serde_json::json!({"enabled": true, "types": ["zip", "exe", "mp4"], "minSize": 0, "skipSites": [], "alwaysSites": [], "videoButton": true}));
    let endpoint = falcon_ipc::new_endpoint().expect("connection name");
    println!("listening on {endpoint}");
    let log = std::sync::Arc::new(std::sync::Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(log).expect("log file")));
    let name = endpoint.clone();
    falcon_ipc::serve_when_ready(endpoint, move || falcon_ipc::publish_endpoint(&name), move |req| {
        let log = log.clone();
        let config = config.clone();
        async move {
            if let Ok(line) = serde_json::to_string(&req) {
                let mut f = log.lock().unwrap();
                let _ = writeln!(f, "{line}");
                let _ = f.flush();
            }
            match req {
                falcon_ipc::Request::Ping => falcon_ipc::Reply::ok(serde_json::json!({"running": true})),
                falcon_ipc::Request::GetConfig => falcon_ipc::Reply::ok(config),
                _ => falcon_ipc::Reply::ok(serde_json::json!({"accepted": true})),
            }
        }
    })
    .await
    .expect("serve");
}
