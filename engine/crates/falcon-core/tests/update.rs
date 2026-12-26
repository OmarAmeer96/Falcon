//! Updates from a stand-in for GitHub's releases API: token, newer-version check, checksum.

use falcon_core::update::{check, download, UpdateSource};
use falcon_testserver::{GhConfig, TestServer};

fn src(srv: &TestServer, token: Option<&str>) -> UpdateSource {
    UpdateSource { repo: "me/repo".into(), token: token.map(Into::into), prereleases: true, api_base: srv.url("/gh") }
}

#[tokio::test]
async fn private_repo_needs_the_token_and_checksum_is_checked() {
    let srv = TestServer::start().await.unwrap();
    let client = reqwest::Client::new();
    srv.stats.set_github(GhConfig { token: Some("secret".into()), digest: true, corrupt: false });
    // no token: looks missing
    assert!(check(&client, &src(&srv, None), "0.4.0").await.unwrap_err().to_string().contains("token"));
    // wrong token
    assert!(check(&client, &src(&srv, Some("nope")), "0.4.0").await.unwrap_err().to_string().contains("token"));
    // newer release found
    let info = check(&client, &src(&srv, Some("secret")), "0.4.0").await.unwrap().expect("update");
    assert_eq!(info.version, "9.9.0");
    assert!(info.sha256.is_some());
    // already up to date
    assert!(check(&client, &src(&srv, Some("secret")), "v9.9.0-m9").await.unwrap().is_none());
    let dir = tempfile::tempdir().unwrap();
    let path = download(&client, &src(&srv, Some("secret")), &info, dir.path()).await.unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().len(), falcon_testserver::GH_ASSET_SIZE);
    // a damaged installer is refused and removed
    srv.stats.set_github(GhConfig { token: Some("secret".into()), digest: true, corrupt: true });
    std::fs::remove_file(&path).unwrap();
    assert!(download(&client, &src(&srv, Some("secret")), &info, dir.path()).await.is_err());
    assert!(std::fs::read_dir(dir.path()).unwrap().next().is_none());
}

#[tokio::test]
async fn checksum_list_is_used_without_a_digest() {
    let srv = TestServer::start().await.unwrap();
    let client = reqwest::Client::new();
    srv.stats.set_github(GhConfig { token: None, digest: false, corrupt: false });
    let info = check(&client, &src(&srv, None), "0.4.0").await.unwrap().unwrap();
    assert!(info.sha256.is_none() && info.sums_url.is_some());
    let dir = tempfile::tempdir().unwrap();
    download(&client, &src(&srv, None), &info, dir.path()).await.unwrap();
}
