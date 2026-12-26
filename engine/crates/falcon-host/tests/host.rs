//! Runs the real falcon-host binary the way a browser does, against a fake Falcon on a local socket.

use falcon_ipc::{native, Reply, Request};
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

#[tokio::test(flavor = "multi_thread")]
async fn host_forwards_messages_to_falcon() {
    let ep = std::env::temp_dir().join(format!("falcon-host-test-{}.sock", std::process::id())).to_string_lossy().into_owned();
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

    let mut child = Command::new(env!("CARGO_BIN_EXE_falcon-host"))
        .arg("chrome-extension://abc/")
        .env("FALCON_IPC", &ep)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        native::write_message(stdin, br#"{"type":"get_config"}"#).unwrap();
        native::write_message(stdin, br#"{"type":"download","item":{"url":"https://a.test/f.zip","referrer":"https://a.test/","cookies":"sid=1"}}"#).unwrap();
        stdin.flush().unwrap();
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    let mut r = std::io::Cursor::new(out.stdout);
    let first: Reply = serde_json::from_slice(&native::read_message(&mut r).unwrap().unwrap()).unwrap();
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
    let mut child = Command::new(env!("CARGO_BIN_EXE_falcon-host"))
        .env("FALCON_IPC", "/nonexistent/falcon.sock")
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
