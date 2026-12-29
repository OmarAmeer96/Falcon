//! What a client can and can't do to the connection.

use falcon_ipc::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn plain(request: Request) -> Envelope {
    Envelope { id: None, request }
}

fn download(id: &str) -> Envelope {
    Envelope { id: Some(id.into()), request: Request::Download { item: BrowserItem { url: "https://a.test/x.zip".into(), ..Default::default() } } }
}

/// Serves at `ep`; counts the requests it handled and the most at one time.
async fn server(ep: &str, work: Duration) -> (Arc<AtomicUsize>, Arc<AtomicUsize>) {
    let (done, most, now) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (d, m, ep) = (done.clone(), most.clone(), ep.to_string());
    let (tx, rx) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let ready = move || {
            let _ = tx.send(());
            Ok(())
        };
        serve_when_ready(ep, ready, move |req| {
            let (d, m, now) = (d.clone(), m.clone(), now.clone());
            async move {
                m.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                tokio::time::sleep(work).await;
                now.fetch_sub(1, Ordering::SeqCst);
                let n = d.fetch_add(1, Ordering::SeqCst);
                match req {
                    Request::Links { items, .. } => Reply::ok(serde_json::json!({"count": items.len()})),
                    _ => Reply::ok(serde_json::json!({"n": n})),
                }
            }
        })
        .await
        .unwrap();
    });
    rx.await.unwrap();
    (done, most)
}

#[cfg(windows)]
async fn raw(ep: &str) -> tokio::net::windows::named_pipe::NamedPipeClient {
    loop {
        match tokio::net::windows::named_pipe::ClientOptions::new().open(ep) {
            Ok(c) => return c,
            Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
        }
    }
}
#[cfg(not(windows))]
async fn raw(ep: &str) -> tokio::net::UnixStream {
    tokio::net::UnixStream::connect(ep).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn serve_and_send() {
    let ep = test_endpoint("ipc");
    let _ = server(&ep, Duration::ZERO).await;
    assert!(send(&ep, &plain(Request::Ping), Duration::from_secs(2)).await.unwrap().ok);
    let items = (0..2000).map(|i| BrowserItem { url: format!("https://a.test/{i}.zip"), ..Default::default() }).collect();
    let r = send(&ep, &plain(Request::Links { page: None, items }), Duration::from_secs(2)).await.unwrap();
    assert_eq!(r.data["count"], 2000);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_same_request_twice_is_done_once() {
    let ep = test_endpoint("twice");
    let (done, _) = server(&ep, Duration::from_millis(300)).await;
    let (a, b) = (download("same"), download("same"));
    // the second arrives while the first is still being worked on
    let (a, b) = tokio::join!(send(&ep, &a, Duration::from_secs(3)), send(&ep, &b, Duration::from_secs(3)));
    assert_eq!(a.unwrap(), b.unwrap());
    // and once more after it's done
    assert_eq!(send(&ep, &download("same"), Duration::from_secs(3)).await.unwrap().data["n"], 0);
    assert_eq!(done.load(Ordering::SeqCst), 1);
    assert_eq!(send(&ep, &download("other"), Duration::from_secs(3)).await.unwrap().data["n"], 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn errors_say_whether_the_request_may_have_arrived() {
    assert!(matches!(send(&test_endpoint("nobody"), &download("x"), Duration::from_secs(1)).await, Err(SendError::NotRunning)));
    let ep = test_endpoint("slow");
    let _ = server(&ep, Duration::from_secs(30)).await;
    let t = Instant::now();
    assert!(matches!(send(&ep, &download("x"), Duration::from_millis(500)).await, Err(SendError::NoAnswer(_))));
    assert!(t.elapsed() < Duration::from_secs(3));
}

#[tokio::test(flavor = "multi_thread")]
async fn garbage_and_silent_clients_dont_block_others() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let ep = test_endpoint("garbage");
    let (done, _) = server(&ep, Duration::ZERO).await;
    // clients that connect and say nothing, or leave at once
    let mut silent = vec![];
    for _ in 0..10 {
        silent.push(raw(&ep).await);
        drop(raw(&ep).await);
    }
    for bad in [&b"\n"[..], b"{\n", b"\xff\xfe\n", b"{\"type\":\"nope\"}\n", b"[1,2,3]\n", b"{\"type\":\"download\"}\n"] {
        let mut c = raw(&ep).await;
        c.write_all(bad).await.unwrap();
        let mut out = vec![];
        let _ = tokio::time::timeout(Duration::from_secs(3), c.read_to_end(&mut out)).await.expect("no reply to garbage");
        assert!(String::from_utf8_lossy(&out).contains("\"ok\":false"), "{:?} for {bad:?}", String::from_utf8_lossy(&out));
    }
    // too large: refused without keeping it all
    let mut c = raw(&ep).await;
    let chunk = vec![b'a'; 1 << 20];
    let mut sent = 0;
    while sent <= MAX_REQUEST + (4 << 20) {
        if c.write_all(&chunk).await.is_err() {
            break;
        }
        sent += chunk.len();
    }
    assert!(sent <= MAX_REQUEST + (4 << 20), "took {sent} bytes");
    assert_eq!(done.load(Ordering::SeqCst), 0);
    assert!(send(&ep, &plain(Request::Ping), Duration::from_secs(2)).await.unwrap().ok);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_crowd_is_served_a_few_at_a_time() {
    let ep = test_endpoint("crowd");
    let (done, most) = server(&ep, Duration::from_millis(20)).await;
    let mut set = tokio::task::JoinSet::new();
    for i in 0..200 {
        let ep = ep.clone();
        set.spawn(async move {
            // "busy" and "not running" mean nothing was sent: those may try again
            for _ in 0..200 {
                match send(&ep, &download(&i.to_string()), Duration::from_secs(5)).await {
                    Ok(r) => return r.ok,
                    Err(SendError::Busy | SendError::NotRunning) => tokio::time::sleep(Duration::from_millis(20)).await,
                    Err(e) => panic!("{e}"),
                }
            }
            false
        });
    }
    while let Some(r) = set.join_next().await {
        assert!(r.unwrap());
    }
    assert_eq!(done.load(Ordering::SeqCst), 200);
    let most = most.load(Ordering::SeqCst);
    assert!(most <= 16, "{most} at once");
}

/// Another process that takes the pipe's name first is noticed, not used.
#[cfg(windows)]
#[tokio::test]
async fn a_taken_name_is_an_error() {
    let ep = test_endpoint("taken");
    let _first = tokio::net::windows::named_pipe::ServerOptions::new().create(&ep).unwrap();
    assert!(serve(ep, |_| async { Reply::err("") }).await.is_err());
}

/// The pipe's access list has this user and nobody else.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
async fn only_this_user_can_open_the_pipe() {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Security::Authorization::{ConvertSecurityDescriptorToStringSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1, SE_KERNEL_OBJECT};
    use windows_sys::Win32::Security::DACL_SECURITY_INFORMATION;
    let ep = test_endpoint("acl");
    let _ = server(&ep, Duration::ZERO).await;
    let c = raw(&ep).await;
    let text = unsafe {
        let mut sd = std::ptr::null_mut();
        let r = GetSecurityInfo(c.as_raw_handle() as _, SE_KERNEL_OBJECT, DACL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut sd);
        assert_eq!(r, 0);
        let mut p: *mut u16 = std::ptr::null_mut();
        let mut n = 0u32;
        assert_ne!(ConvertSecurityDescriptorToStringSecurityDescriptorW(sd, SDDL_REVISION_1, DACL_SECURITY_INFORMATION, &mut p, &mut n), 0);
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n as usize)).trim_end_matches('\0').to_string()
    };
    assert!(text.starts_with("D:P(A;"), "{text}");
    assert_eq!(text.matches('(').count(), 1, "someone else has access: {text}");
    assert!(!text.contains(";;;WD)") && !text.contains(";;;AN)") && !text.contains(";;;BU)"), "{text}");
}
