//! Updates from a stand-in for GitHub's releases API: token, newer version, signature.

use falcon_core::update::{check, download, parse_key, UpdateSource};
use falcon_core::web::Web;
use falcon_testserver::{gh_public_key, GhConfig, TestServer};
use std::path::Path;
use std::time::Duration;

fn src(srv: &TestServer, token: Option<&str>) -> UpdateSource {
    UpdateSource { repo: "me/repo".into(), token: token.map(Into::into), prereleases: true, api_base: srv.url("/gh"), key: parse_key(&gh_public_key()) }
}

fn web() -> Web {
    Web::new("Falcon/test", Duration::from_secs(5), None)
}

fn empty(dir: &Path) -> bool {
    std::fs::read_dir(dir).map(|mut d| d.next().is_none()).unwrap_or(true)
}

#[tokio::test]
async fn private_repo_needs_the_token_and_it_stays_there() {
    let srv = TestServer::start().await.unwrap();
    let gh = GhConfig { token: Some("secret".into()), ..Default::default() };
    srv.stats.set_github(gh.clone());
    assert!(check(&web(), &src(&srv, None), "0.4.0").await.unwrap_err().to_string().contains("token"));
    assert!(check(&web(), &src(&srv, Some("nope")), "0.4.0").await.unwrap_err().to_string().contains("token"));
    let info = check(&web(), &src(&srv, Some("secret")), "0.4.0").await.unwrap().expect("update");
    assert_eq!(info.version, "9.9.0");
    assert!(info.installable);
    assert!(check(&web(), &src(&srv, Some("secret")), "v9.9.0-m9").await.unwrap().is_none(), "already up to date");
    let dir = tempfile::tempdir().unwrap();
    let got = download(&web(), &src(&srv, Some("secret")), &info, "0.4.0", dir.path()).await.unwrap();
    assert_eq!(std::fs::metadata(&got.path).unwrap().len(), falcon_testserver::GH_ASSET_SIZE);

    // a release that says its files are on another server doesn't get the token there
    let other = TestServer::start().await.unwrap();
    srv.stats.set_github(GhConfig { asset_host: other.url("/gh").replace("127.0.0.1", "localhost"), ..gh });
    let info = check(&web(), &src(&srv, Some("secret")), "0.4.0").await.unwrap().unwrap();
    assert!(download(&web(), &src(&srv, Some("secret")), &info, "0.4.0", dir.path()).await.is_err());
    assert!(other.stats.seen().is_empty());
}

/// Someone who can change the release, but doesn't have the key.
#[tokio::test]
async fn only_what_the_key_signed_is_installed() {
    let srv = TestServer::start().await.unwrap();
    let try_one = |gh: GhConfig, src: UpdateSource, current: &'static str| {
        srv.stats.set_github(gh);
        async move {
            let dir = tempfile::tempdir().unwrap();
            let info = check(&web(), &src, "0.4.0").await.unwrap().unwrap();
            let r = download(&web(), &src, &info, current, dir.path()).await.map(|_| ()).map_err(|e| e.to_string());
            assert!(r.is_ok() || empty(dir.path()), "nothing stays behind");
            r
        }
    };
    let ok = GhConfig::default;
    assert!(try_one(ok(), src(&srv, None), "0.4.0").await.is_ok());
    for (what, gh) in [
        ("another installer", GhConfig { corrupt: true, ..ok() }),
        ("another description", GhConfig { forged: true, ..ok() }),
        ("no signature", GhConfig { unsigned: true, ..ok() }),
        ("an older version under a new name", GhConfig { signed_as: "0.3.0".into(), ..ok() }),
    ] {
        assert!(try_one(gh, src(&srv, None), "0.4.0").await.is_err(), "{what}");
    }
    assert!(try_one(ok(), src(&srv, None), "9.9.0").await.is_err(), "not newer");
    let other_key = UpdateSource { key: Some([3; 32]), ..src(&srv, None) };
    assert!(try_one(ok(), other_key, "0.4.0").await.unwrap_err().contains("signed"));
    let no_key = UpdateSource { key: None, ..src(&srv, None) };
    assert!(!check(&web(), &no_key, "0.4.0").await.unwrap().unwrap().installable);
    assert!(try_one(ok(), no_key, "0.4.0").await.is_err());
}
