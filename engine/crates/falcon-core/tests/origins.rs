//! Secrets (saved logins, cookies, Authorization) go only to the site they belong to.

use falcon_core::media::{MediaKind, MediaSpec};
use falcon_core::{AddRequest, Engine, EngineConfig, HashAlgo, State};
use falcon_testserver::{expected_sha256, TestServer};
use std::path::Path;
use std::time::Duration;

const COOKIE: &str = "session=top-secret";

fn cfg() -> EngineConfig {
    EngineConfig { retry_base: Duration::from_millis(20), retry_max: Duration::from_millis(100), max_retries: 2, ..Default::default() }
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn headers() -> Vec<(String, String)> {
    vec![("Cookie".into(), COOKIE.into()), ("Referer".into(), "https://page.example/private?token=1".into())]
}

/// No request to `srv` carried the cookie or any login.
fn assert_clean(srv: &TestServer, what: &str) {
    for s in srv.stats.seen() {
        assert_eq!((&s.cookie, &s.authorization), (&None, &None), "{what} got a secret on {}", s.path);
        assert!(!s.headers.iter().any(|(_, v)| v.contains("private?token") || v.contains("/redirect?")), "{what} got another site's whole address on {}: {:?}", s.path, s.headers);
    }
}

async fn finish(engine: &Engine, id: i64) -> State {
    tokio::time::timeout(Duration::from_secs(60), engine.wait(id)).await.expect("timed out").unwrap()
}

/// Site A sends the download on to site B, and B asks for a login: only B gets B's password.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_login_goes_only_to_the_site_that_asked() {
    let a = TestServer::start().await.unwrap();
    let b = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    falcon_core::creds::save("localhost", "omar", "hunter2").unwrap();
    let file = format!("http://localhost:{}/file?size=3000000&seed=51&basic_user=omar&basic_pass=hunter2", b.addr.port());
    let url = a.url(&format!("/redirect?to={}", enc(&file)));
    let id = engine.add(AddRequest { url, dir: dir.path().into(), start: true, connections: Some(4), headers: headers(), ..Default::default() }).await.unwrap();
    assert_eq!(finish(&engine, id).await, State::Completed, "{:?}", engine.progress(id).unwrap().error);
    let p = engine.progress(id).unwrap();
    assert_eq!(falcon_core::checksum::hash_file(Path::new(&p.file_path), HashAlgo::Sha256).unwrap(), expected_sha256(3000000, 51));
    falcon_core::creds::remove("localhost").unwrap();

    let to_a = a.stats.seen();
    assert!(to_a.len() >= 2, "every part starts at A");
    assert!(to_a.iter().all(|s| s.authorization.is_none()), "A was sent B's login: {to_a:?}");
    assert!(to_a.iter().all(|s| s.cookie.as_deref() == Some(COOKIE)), "A gets its own cookie");
    assert!(b.stats.seen().iter().all(|s| s.cookie.is_none()), "B was sent A's cookie");
}

/// A login saved for one port of a computer isn't offered to another server on it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_login_for_one_port_stays_there() {
    let good = TestServer::start().await.unwrap();
    let bad = TestServer::start().await.unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let site = format!("127.0.0.1:{}", good.addr.port());
    falcon_core::creds::save(&site, "omar", "hunter2").unwrap();
    let r = engine.probe(&format!("http://127.0.0.1:{}/file?size=10&basic_user=omar&basic_pass=hunter2", bad.addr.port()), &[]).await;
    assert!(r.unwrap_err().to_string().contains("Settings > Logins"));
    assert_clean(&bad, "the other port");
    falcon_core::creds::remove(&site).unwrap();
}

/// A login in the address itself is for that address, not for where it leads.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_login_in_the_address_stays_there() {
    let a = TestServer::start().await.unwrap();
    let b = TestServer::start().await.unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let to = enc(&b.url("/file?size=1000"));
    let info = engine.probe(&format!("http://me:pw@{}/redirect?to={to}", a.addr), &[]).await.unwrap();
    assert!(a.stats.seen()[0].authorization.is_some());
    assert_clean(&b, "the second site");
    assert!(!info.final_url.contains("pw"));
}

/// A video's playlist, qualities and segments on other sites don't get the page's cookie.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn video_cookies_stay_on_their_site() {
    let site = TestServer::start().await.unwrap();
    let cdn = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    engine.set_ffmpeg_path(Some("-".into()));
    // the playlist is on the site, the segments elsewhere
    let list = site.url(&format!("/hls/360p/index.m3u8?segs=4&seg_size=50000&base={}", enc(&cdn.url(""))));
    let spec = MediaSpec { kind: MediaKind::Hls, manifest_url: list.clone(), video: list.clone(), audio: None };
    engine.probe_media(&list, &headers()).await.unwrap();
    let req = AddRequest { url: list, dir: dir.path().into(), filename: Some("a.mp4".into()), start: true, headers: headers(), media: Some(spec), ..Default::default() };
    let id = engine.add(req).await.unwrap();
    assert_eq!(finish(&engine, id).await, State::Completed, "{:?}", engine.progress(id).unwrap().error);
    assert!(site.stats.seen().iter().all(|s| s.cookie.as_deref() == Some(COOKIE)), "the site gets its own cookie");
    assert_eq!(cdn.stats.seen().len(), 4);
    assert_clean(&cdn, "the segments' site");

    // the qualities are elsewhere too, and their segments back on the site
    let cdn2 = TestServer::start().await.unwrap();
    let master = site.url(&format!("/hls/master.m3u8?segs=3&seg_size=50000&base={}", enc(&cdn2.url(""))));
    let quality = cdn2.url(&format!("/hls/720p/index.m3u8?segs=3&seg_size=50000&base={}&extra=need_cookie%3Dtop-secret", enc(&site.url(""))));
    let spec = MediaSpec { kind: MediaKind::Hls, manifest_url: master.clone(), video: quality, audio: None };
    let req = AddRequest { url: master, dir: dir.path().into(), filename: Some("b.mp4".into()), start: true, headers: headers(), media: Some(spec), ..Default::default() };
    let id = engine.add(req).await.unwrap();
    assert_eq!(finish(&engine, id).await, State::Completed, "{:?}", engine.progress(id).unwrap().error);
    assert_clean(&cdn2, "the qualities' site");
}

/// A fresh address on another site doesn't get the old site's cookie, now or on later starts.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_address_elsewhere_gets_no_old_cookie() {
    let old = TestServer::start().await.unwrap();
    let new = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let id = engine
        .add(AddRequest { url: old.url("/file?size=3000000&seed=61&token=x&expire_after=1"), dir: dir.path().into(), start: true, headers: headers(), ..Default::default() })
        .await
        .unwrap();
    assert_eq!(finish(&engine, id).await, State::NeedsNewAddress);
    engine.refresh_url(id, &new.url("/file?size=3000000&seed=61")).await.unwrap();
    assert_eq!(finish(&engine, id).await, State::Completed, "{:?}", engine.progress(id).unwrap().error);
    assert!(new.stats.seen().len() >= 2);
    assert_clean(&new, "the new site");
    let rec = engine.records().unwrap().into_iter().find(|r| r.id == id).unwrap();
    assert!(!format!("{:?}", rec.headers).contains("top-secret"), "the old cookie is still stored with the new address");
}

/// ZIP preview: the cookie stays with the site of the ZIP's address.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn zip_preview_keeps_cookies_home() {
    let a = TestServer::start().await.unwrap();
    let b = TestServer::start().await.unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let url = a.url(&format!("/redirect?to={}", enc(&b.url("/file?size=100000"))));
    assert!(engine.zip_list(&url, &headers()).await.is_err(), "not a ZIP");
    assert!(!b.stats.seen().is_empty());
    assert_clean(&b, "the second site");
}

/// Windows sign-in through a redirect (WinHTTP on Windows): the first site sees nothing of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn windows_sign_in_only_where_it_is_asked() {
    let a = TestServer::start().await.unwrap();
    let b = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let url = a.url(&format!("/redirect?to={}", enc(&b.url("/file?size=3000000&seed=71&auth=negotiate"))));
    if cfg!(windows) {
        let id = engine.add(AddRequest { url, dir: dir.path().into(), start: true, connections: Some(3), headers: headers(), ..Default::default() }).await.unwrap();
        assert_eq!(finish(&engine, id).await, State::Completed, "{:?}", engine.progress(id).unwrap().error);
        let p = engine.progress(id).unwrap();
        assert_eq!(falcon_core::checksum::hash_file(Path::new(&p.file_path), HashAlgo::Sha256).unwrap(), expected_sha256(3000000, 71));
        assert!(b.stats.seen().iter().any(|s| s.authorization.is_some()));
    } else {
        assert!(engine.probe(&url, &headers()).await.unwrap_err().to_string().contains("Windows"));
    }
    assert!(a.stats.seen().iter().all(|s| s.authorization.is_none() && s.cookie.as_deref() == Some(COOKIE)));
    assert!(b.stats.seen().iter().all(|s| s.cookie.is_none()), "B was sent A's cookie");
}

/// What the browser hands over is enough for a server that checks both the cookie and the page.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_browser_download_brings_its_cookie_and_page() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let url = srv.url(&format!("/file/report.zip?size=300000&seed=8&need_cookie=sid%3D42&need_referer={}", enc("http://example.test/")));
    let headers = vec![("Referer".into(), "http://example.test/files".into()), ("Cookie".into(), "theme=dark; sid=42".into())];
    assert_eq!(engine.probe(&url, &headers).await.unwrap().total, Some(300000));
    let id = engine.add(AddRequest { url, dir: dir.path().into(), start: true, headers, ..Default::default() }).await.unwrap();
    assert_eq!(finish(&engine, id).await, State::Completed, "{:?}", engine.progress(id).unwrap().error);
}
