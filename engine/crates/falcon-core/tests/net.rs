//! Proxies: a download through an HTTP proxy, and the bypass list.

use falcon_core::net::ProxyMode;
use falcon_core::{AddRequest, Engine, EngineConfig, HashAlgo, State};
use falcon_testserver::{expected_sha256, TestServer};
use std::path::Path;
use std::sync::atomic::Ordering;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn downloads_through_an_http_proxy() {
    // The "proxy" is a test server: a proxy request arrives with the full address, and the test
    // server answers /file itself, so the origin host never has to exist.
    let proxy = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mode = ProxyMode::Manual { http: Some(format!("{}", proxy.addr)), https: None, socks: None, bypass: vec![] };
    let engine = Engine::open(EngineConfig { proxy: mode, ..Default::default() }).await.unwrap();
    let id = engine
        .add(AddRequest { url: "http://files.origin.invalid/file?size=3000000&seed=21".into(), dir: dir.path().into(), start: true, connections: Some(4), ..Default::default() })
        .await
        .unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed, "{:?}", engine.progress(id).unwrap().error);
    let p = engine.progress(id).unwrap();
    assert_eq!(falcon_core::checksum::hash_file(Path::new(&p.file_path), HashAlgo::Sha256).unwrap(), expected_sha256(3000000, 21));
    assert!(proxy.stats.requests.load(Ordering::SeqCst) >= 2, "requests went through the proxy");
    assert_eq!(engine.proxy_for("http://files.origin.invalid/x").await.as_deref(), Some(format!("http://{}", proxy.addr).as_str()));

    // bypassed hosts connect directly
    engine.set_proxy(ProxyMode::Manual { http: Some(format!("{}", proxy.addr)), https: None, socks: None, bypass: vec!["*.origin.invalid".into()] });
    assert_eq!(engine.proxy_for("http://files.origin.invalid/x").await, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn basic_login_from_saved_logins() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig::default()).await.unwrap();
    let url = srv.url("/file?size=2000000&seed=31&basic_user=omar&basic_pass=s%C3%A9same");
    // no login saved yet: a clear message
    let err = engine.probe(&url, &[]).await.unwrap_err().to_string();
    assert!(err.contains("Settings > Logins"), "{err}");
    falcon_core::creds::save("127.0.0.1", "omar", "sésame").unwrap();
    let id = engine.add(AddRequest { url, dir: dir.path().into(), start: true, connections: Some(4), ..Default::default() }).await.unwrap();
    assert_eq!(engine.wait(id).await.unwrap(), State::Completed, "{:?}", engine.progress(id).unwrap().error);
    let p = engine.progress(id).unwrap();
    assert_eq!(falcon_core::checksum::hash_file(Path::new(&p.file_path), HashAlgo::Sha256).unwrap(), expected_sha256(2000000, 31));
    falcon_core::creds::remove("127.0.0.1").unwrap();
}

/// Windows sign-in: on Windows the download signs in as the current user through WinHTTP against
/// the test server's SSPI (Negotiate falls back to NTLM on a machine without a domain). Elsewhere
/// Falcon says it needs Windows.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn windows_sign_in() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig::default()).await.unwrap();
    let url = srv.url("/file?size=3000000&seed=41&auth=negotiate");
    if cfg!(windows) {
        let info = engine.probe(&url, &[]).await.expect("signed in");
        assert_eq!(info.total, Some(3000000));
        let id = engine.add(AddRequest { url, dir: dir.path().into(), start: true, connections: Some(4), ..Default::default() }).await.unwrap();
        assert_eq!(engine.wait(id).await.unwrap(), State::Completed, "{:?}", engine.progress(id).unwrap().error);
        let p = engine.progress(id).unwrap();
        assert_eq!(falcon_core::checksum::hash_file(Path::new(&p.file_path), HashAlgo::Sha256).unwrap(), expected_sha256(3000000, 41));
    } else {
        let err = engine.probe(&url, &[]).await.unwrap_err().to_string();
        assert!(err.contains("Windows"), "{err}");
    }
}
