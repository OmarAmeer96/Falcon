//! Site grabber against a small local site: depth, file filters, robots.txt and the offline copy.

use falcon_core::grabber::{Crawler, GrabberProject};
use falcon_core::{Engine, EngineConfig};
use falcon_testserver::TestServer;
use tokio_util::sync::CancellationToken;

fn site(dir: &std::path::Path) {
    let w = |p: &str, s: &str| {
        let f = dir.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, s).unwrap();
    };
    w("robots.txt", "User-agent: *\nDisallow: /static/private/\n");
    w("static/index.html", r#"<html><body><a href="a.html">A</a> <a href="private/secret.html">S</a> <a href="docs/report.pdf">R</a> <img src="img/logo.png"> <a href="https://elsewhere.invalid/x.html">X</a></body></html>"#);
    w("static/a.html", r#"<a href="b.html">B</a> <a href="docs/manual.pdf">M</a> <a href="private/hidden.pdf">H</a> <a href="index.html#top">home</a>"#);
    w("static/b.html", r#"<a href="c.html">C</a> <a href="docs/deep.pdf">D</a>"#);
    w("static/c.html", r#"<a href="docs/deeper.pdf">too deep</a>"#);
    w("static/private/secret.html", r#"<a href="docs/secret.pdf">no</a>"#);
    for f in ["docs/report.pdf", "docs/manual.pdf", "docs/deep.pdf", "docs/deeper.pdf", "private/hidden.pdf", "img/logo.png"] {
        w(&format!("static/{f}"), "x");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn grabs_files_to_the_chosen_depth_and_respects_robots() {
    let srv = TestServer::start().await.unwrap();
    let root = tempfile::tempdir().unwrap();
    site(root.path());
    srv.stats.set_static_root(&root.path().join("static"));
    // robots.txt is read from the server root
    std::fs::copy(root.path().join("robots.txt"), root.path().join("static/robots.txt")).unwrap();
    let out = tempfile::tempdir().unwrap();
    let crawler = Crawler { web: falcon_core::web::Web::new("Falcon", std::time::Duration::from_secs(10), None) };
    let p = GrabberProject {
        start_url: srv.url("/static/index.html"),
        max_depth: 2,
        file_types: vec!["pdf".into()],
        offline_copy: true,
        dest_dir: out.path().to_string_lossy().into_owned(),
        delay_ms: 0,
        ..Default::default()
    };
    let r = crawler.crawl(&p, &CancellationToken::new(), |_, _| {}).await.unwrap();
    let mut files: Vec<String> = r.files.iter().map(|(u, _)| u.rsplit('/').next().unwrap().to_string()).collect();
    files.sort();
    // depth 2: index (0) -> a (1) -> b (2); c.html is depth 3 and not read, so deeper.pdf is missing
    assert_eq!(files, vec!["deep.pdf", "manual.pdf", "report.pdf"], "{r:?}");
    assert_eq!(r.pages.len(), 3, "{:?}", r.pages);
    assert!(r.skipped_by_robots >= 2, "secret.html and hidden.pdf are off limits");
    assert!(!r.pages.iter().any(|p| p.contains("elsewhere")));
    // offline copy: links between saved pages point at the local files
    let host = url::Url::parse(&p.start_url).unwrap().host_str().unwrap().to_string();
    let index = std::fs::read_to_string(out.path().join(&host).join("static/index.html")).unwrap();
    assert!(index.contains(r#"href="a.html""#));
    let a = std::fs::read_to_string(out.path().join(&host).join("static/a.html")).unwrap();
    assert!(a.contains(r#"href="b.html""#) && a.contains(r#"href="index.html#top""#), "{a}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn grabber_project_adds_downloads_once() {
    use falcon_core::{Engine, EngineConfig, State};
    let srv = TestServer::start().await.unwrap();
    let root = tempfile::tempdir().unwrap();
    site(root.path());
    srv.stats.set_static_root(&root.path().join("static"));
    std::fs::copy(root.path().join("robots.txt"), root.path().join("static/robots.txt")).unwrap();
    let out = tempfile::tempdir().unwrap();
    let engine = Engine::open(EngineConfig::default()).await.unwrap();
    let mut p = GrabberProject {
        name: "docs".into(),
        start_url: srv.url("/static/index.html"),
        max_depth: 1,
        file_types: vec!["pdf".into(), "png".into()],
        offline_copy: true,
        dest_dir: out.path().to_string_lossy().into_owned(),
        delay_ms: 0,
        ..Default::default()
    };
    p.id = engine.save_grabber_project(&p).unwrap();
    let ev = engine.run_grabber(p.clone(), &CancellationToken::new()).await;
    assert_eq!(ev.state, "done", "{ev:?}");
    // depth 1: report.pdf + logo.png (index), manual.pdf (a.html)
    assert_eq!(ev.added, 3, "{ev:?}");
    let ids: Vec<i64> = engine.list().iter().map(|d| d.id).collect();
    for id in &ids {
        assert_eq!(engine.wait(*id).await.unwrap(), State::Completed);
    }
    let host = url::Url::parse(&p.start_url).unwrap().host_str().unwrap().to_string();
    assert!(out.path().join(&host).join("static/docs/manual.pdf").is_file());
    assert!(out.path().join(&host).join("static/img/logo.png").is_file());
    // a second run finds the same files and adds nothing new
    let ev2 = engine.run_grabber(p, &CancellationToken::new()).await;
    assert_eq!((ev2.state.as_str(), ev2.added), ("done", 0));
    assert!(engine.grabber_projects().unwrap()[0].last_run > 0);
}

/// Stopping and starting again must not run the same project twice at the same time, and an edit made
/// while it runs stays.
#[tokio::test] // one thread: nothing runs between stop and start
async fn one_run_at_a_time_and_edits_stay() {
    let srv = TestServer::start().await.unwrap();
    let root = tempfile::tempdir().unwrap();
    site(root.path());
    srv.stats.set_static_root(&root.path().join("static"));
    let out = tempfile::tempdir().unwrap();
    let e = falcon_core::Engine::open(falcon_core::EngineConfig { scheduler: false, ..Default::default() }).await.unwrap();
    let mut p = GrabberProject {
        start_url: srv.url("/static/index.html"),
        file_types: vec!["pdf".into()],
        dest_dir: out.path().to_string_lossy().into_owned(),
        delay_ms: 60_000, // waits before its second page
        ..Default::default()
    };
    p.id = e.save_grabber_project(&p).unwrap();
    e.start_grabber(p.id).unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    p.name = "edited".into();
    e.save_grabber_project(&p).unwrap();
    let now = e.grabber_projects().unwrap().remove(0);
    assert_eq!(now.name, "edited");
    assert!(now.last_run > 0, "the run is noted, and the edit didn't undo that");
    e.stop_grabber(p.id);
    assert!(e.start_grabber(p.id).is_err(), "the first run hasn't ended yet");
    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while e.grabber_running(p.id) {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await;
    assert!(e.start_grabber(p.id).is_ok(), "it can start again once the first run has ended");
}

/// Stop means now, also while a site doesn't answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stop_does_not_wait_for_a_silent_site() {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let start_url = format!("http://{}/index.html", l.local_addr().unwrap());
    let engine = Engine::open(EngineConfig::default()).await.unwrap();
    let id = engine.save_grabber_project(&GrabberProject { start_url, ..Default::default() }).unwrap();
    engine.start_grabber(id).unwrap();
    let _silent = l.accept().await.unwrap(); // it asked, and gets no answer
    engine.stop_grabber(id);
    for _ in 0..100 {
        if !engine.grabber_running(id) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("still running");
}
