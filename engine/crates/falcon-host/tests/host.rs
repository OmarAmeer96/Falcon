//! Runs the real falcon-host binary the way a browser does, against a fake Falcon on a local socket.

use falcon_ipc::{native, Reply, Request};
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

#[tokio::test(flavor = "multi_thread")]
async fn host_forwards_messages_to_falcon() {
    let ep = falcon_ipc::test_endpoint("host");
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Request>();
    let ep2 = ep.clone();
    tokio::spawn(async move {
        falcon_ipc::serve(ep2, move |req| {
            let tx = tx.clone();
            async move {
                let reply = match &req {
                    Request::GetConfig => Reply::ok(serde_json::json!({"minSizeKB": 100})),
                    _ => Reply::ok(serde_json::Value::Null),
                };
                let _ = tx.send(req);
                reply
            }
        })
        .await
        .unwrap();
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let run = tempfile::tempdir().unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_falcon-host"))
        .arg("chrome-extension://abc/")
        .env("FALCON_IPC", &ep)
        .env("FALCON_RUN_DIR", run.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        native::write_message(stdin, br#"{"type":"get_config","id":"q1"}"#).unwrap();
        native::write_message(stdin, br#"{"type":"download","item":{"url":"https://a.test/f.zip","referrer":"https://a.test/","cookies":"sid=1"}}"#).unwrap();
        stdin.flush().unwrap();
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    let mut r = std::io::Cursor::new(out.stdout);
    let first = native::read_message(&mut r).unwrap().unwrap();
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&first).unwrap()["id"], "q1", "the reply names the message it answers");
    let first: Reply = serde_json::from_slice(&first).unwrap();
    assert!(first.ok);
    assert_eq!(first.data["minSizeKB"], 100);
    let second: Reply = serde_json::from_slice(&native::read_message(&mut r).unwrap().unwrap()).unwrap();
    assert!(second.ok);
    assert_eq!(rx.recv().await.unwrap(), Request::GetConfig);
    match rx.recv().await.unwrap() {
        Request::Download { item, .. } => {
            assert_eq!(item.cookies.as_deref(), Some("sid=1"));
            assert_eq!(item.referrer.as_deref(), Some("https://a.test/"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn ping_without_falcon_says_not_running() {
    let run = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_falcon-host"))
        .env("FALCON_IPC", falcon_ipc::test_endpoint("nobody-listens"))
        .env("FALCON_EXE", "/nonexistent/falcon")
        .env("FALCON_RUN_DIR", run.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    native::write_message(child.stdin.as_mut().unwrap(), br#"{"type":"ping"}"#).unwrap();
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    let r: Reply = serde_json::from_slice(&native::read_message(&mut std::io::Cursor::new(out.stdout)).unwrap().unwrap()).unwrap();
    assert!(r.ok);
    assert_eq!(r.data["running"], false);
}

#[cfg(unix)]
/// Runs the host with one message and returns its reply and how long it took.
fn ask(envs: &[(&str, &str)], msg: &[u8]) -> (Option<Reply>, Duration) {
    let t = std::time::Instant::now();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_falcon-host"));
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped());
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    native::write_message(child.stdin.as_mut().unwrap(), msg).unwrap();
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    let r = native::read_message(&mut std::io::Cursor::new(out.stdout)).ok().flatten().and_then(|m| serde_json::from_slice(&m).ok());
    (r, t.elapsed())
}

/// A stand-in for falcon.exe that notes each start in a file.
#[cfg(unix)]
fn fake_falcon(dir: &std::path::Path) -> (String, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let (exe, starts) = (dir.join("falcon"), dir.join("starts"));
    std::fs::write(&exe, format!("#!/bin/sh\necho started >> '{}'\n", starts.display())).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    (exe.to_string_lossy().into_owned(), starts)
}

#[cfg(unix)]
fn count(p: &std::path::Path) -> usize {
    std::fs::read_to_string(p).map(|s| s.lines().count()).unwrap_or(0)
}

#[cfg(unix)]
const DOWNLOAD: &[u8] = br#"{"type":"download","item":{"url":"https://a.test/f.zip"}}"#;

/// Falcon is there but hangs: the request may have reached it, so it is never sent again, and no
/// second Falcon is started.
#[cfg(unix)]
#[test]
fn a_hung_falcon_gets_the_request_once_and_no_second_start() {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("s.sock");
    let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
    let got = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let g = got.clone();
    std::thread::spawn(move || {
        let mut open = vec![];
        for c in listener.incoming() {
            g.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            open.push(c); // never answered
        }
    });
    let (exe, starts) = fake_falcon(dir.path());
    let home = dir.path().to_string_lossy().into_owned();
    let (r, took) = ask(&[("FALCON_IPC", sock.to_str().unwrap()), ("FALCON_EXE", &exe), ("HOME", &home), ("FALCON_RUN_DIR", &home), ("FALCON_ANSWER_MS", "1000")], DOWNLOAD);
    assert_eq!(got.load(std::sync::atomic::Ordering::SeqCst), 1, "the same request was sent more than once");
    assert_eq!(count(&starts), 0, "started a second Falcon");
    assert!(!r.expect("a reply").ok);
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

/// Many helpers at the same moment with Falcon not running: one start.
#[cfg(unix)]
#[test]
fn many_helpers_start_falcon_once() {
    let dir = tempfile::tempdir().unwrap();
    let (exe, starts) = fake_falcon(dir.path());
    let home = dir.path().to_string_lossy().into_owned();
    let sock = dir.path().join("nobody.sock").to_string_lossy().into_owned();
    let gate = std::sync::Arc::new(std::sync::Barrier::new(40));
    let ts: Vec<_> = (0..40)
        .map(|_| {
            let (exe, home, sock, gate) = (exe.clone(), home.clone(), sock.clone(), gate.clone());
            std::thread::spawn(move || {
                gate.wait();
                ask(&[("FALCON_IPC", &sock), ("FALCON_EXE", &exe), ("HOME", &home), ("FALCON_RUN_DIR", &home), ("FALCON_START_MS", "1500")], DOWNLOAD)
            })
        })
        .collect();
    for t in ts {
        let (r, took) = t.join().unwrap();
        assert!(!r.expect("a reply").ok);
        assert!(took < Duration::from_secs(25), "took {took:?}");
    }
    assert_eq!(count(&starts), 1, "Falcon was started more than once");
}

/// Only a few helpers work at once; the others say so quickly instead of piling up.
#[cfg(unix)]
#[test]
fn a_crowd_of_helpers_doesnt_pile_up() {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("s.sock");
    let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
    let got = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let g = got.clone();
    std::thread::spawn(move || {
        let mut open = vec![];
        for c in listener.incoming() {
            g.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            open.push(c); // hangs
        }
    });
    let home = dir.path().to_string_lossy().into_owned();
    let sock = sock.to_string_lossy().into_owned();
    let t = std::time::Instant::now();
    let ts: Vec<_> = (0..50)
        .map(|_| {
            let (home, sock) = (home.clone(), sock.clone());
            std::thread::spawn(move || ask(&[("FALCON_IPC", &sock), ("FALCON_RUN_DIR", &home), ("FALCON_ANSWER_MS", "3000")], DOWNLOAD).0.map(|r| (r, t.elapsed())).expect("a reply"))
        })
        .collect();
    let replies: Vec<(Reply, Duration)> = ts.into_iter().map(|t| t.join().unwrap()).collect();
    assert!(replies.iter().all(|(r, _)| !r.ok));
    assert_eq!(got.load(std::sync::atomic::Ordering::SeqCst), 8, "helpers that reached Falcon");
    let refused: Vec<_> = replies.iter().filter(|(r, _)| r.error.as_deref() == Some("too many downloads at once")).collect();
    assert_eq!(refused.len(), 42);
    // a few wait for a place, the rest end at once
    assert!(refused.iter().filter(|(_, t)| *t < Duration::from_millis(1500)).count() >= 34, "{:?}", refused.iter().map(|r| r.1).collect::<Vec<_>>());
    assert!(t.elapsed() < Duration::from_secs(10));
}
