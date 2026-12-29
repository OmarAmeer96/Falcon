//! ZIP preview against the test server: list a remote ZIP and download chosen files only.

use falcon_core::{Engine, EngineConfig};
use falcon_testserver::TestServer;
use std::io::Write;
use std::sync::atomic::Ordering;

fn make_zip(path: &std::path::Path, big: usize) {
    let f = std::fs::File::create(path).unwrap();
    let mut z = zip::ZipWriter::new(f);
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    z.start_file("readme.txt", stored).unwrap();
    z.write_all(b"hello from falcon\n").unwrap();
    z.add_directory("docs/", stored).unwrap();
    z.start_file("docs/تقرير.txt", deflated).unwrap(); // Arabic name (UTF-8 flag)
    z.write_all("سطر\n".repeat(2000).as_bytes()).unwrap();
    z.start_file("data/big.bin", deflated).unwrap();
    let mut x: u32 = 7;
    let data: Vec<u8> = (0..big).map(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; (x % 7) as u8 }).collect();
    z.write_all(&data).unwrap();
    z.start_file("../evil.txt", stored).unwrap();
    z.write_all(b"nope").unwrap();
    z.finish().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn list_and_extract_chosen_files() {
    let site = tempfile::tempdir().unwrap();
    make_zip(&site.path().join("pack.zip"), 12 << 20);
    let zip_len = std::fs::metadata(site.path().join("pack.zip")).unwrap().len();
    let srv = TestServer::start().await.unwrap();
    srv.stats.set_static_root(site.path());
    let engine = Engine::open(EngineConfig::default()).await.unwrap();
    let url = srv.url("/static/pack.zip");

    let entries = engine.zip_list(&url, &[]).await.unwrap();
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["readme.txt", "docs/", "docs/تقرير.txt", "data/big.bin", "../evil.txt"]);
    let big = entries.iter().find(|e| e.name == "data/big.bin").unwrap();
    assert_eq!(big.size, 12 << 20);
    assert!(big.compressed < big.size);

    let dest = tempfile::tempdir().unwrap();
    srv.stats.bytes_sent.store(0, Ordering::SeqCst);
    let files = engine.zip_extract(&url, &[], &["readme.txt".into(), "docs/تقرير.txt".into()], dest.path()).await.unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(std::fs::read_to_string(dest.path().join("readme.txt")).unwrap(), "hello from falcon\n");
    assert_eq!(std::fs::read_to_string(dest.path().join("docs").join("تقرير.txt")).unwrap(), "سطر\n".repeat(2000));
    // only the directory and the two small entries were fetched, not the big one
    assert!(srv.stats.bytes_sent.load(Ordering::SeqCst) < zip_len / 4, "fetched {} of {}", srv.stats.bytes_sent.load(Ordering::SeqCst), zip_len);

    let files = engine.zip_extract(&url, &[], &["data/big.bin".into()], dest.path()).await.unwrap();
    assert_eq!(std::fs::metadata(&files[0]).unwrap().len(), 12 << 20);
    // zip-slip names are refused
    assert!(engine.zip_extract(&url, &[], &["../evil.txt".into()], dest.path()).await.is_err());
    assert!(!dest.path().parent().unwrap().join("evil.txt").exists());
}

/// Files taken out of a ZIP come from the internet like any download: Windows is told so, and the
/// virus scanner sees them.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unpacked_files_are_marked_as_downloaded() {
    let site = tempfile::tempdir().unwrap();
    make_zip(&site.path().join("pack.zip"), 1000);
    let srv = TestServer::start().await.unwrap();
    srv.stats.set_static_root(site.path());
    let engine = Engine::open(EngineConfig::default()).await.unwrap();
    let dest = tempfile::tempdir().unwrap();
    let files = engine.zip_extract(&srv.url("/static/pack.zip"), &[], &["readme.txt".into()], dest.path()).await.unwrap();
    let mark = std::fs::read_to_string(format!("{}:Zone.Identifier", files[0].display())).unwrap();
    assert!(mark.contains("ZoneId=3"), "{mark}");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unpacked_files_are_scanned() {
    use std::os::unix::fs::PermissionsExt;
    let site = tempfile::tempdir().unwrap();
    make_zip(&site.path().join("pack.zip"), 1000);
    let srv = TestServer::start().await.unwrap();
    srv.stats.set_static_root(site.path());
    let engine = Engine::open(EngineConfig::default()).await.unwrap();
    let dest = tempfile::tempdir().unwrap();
    let script = site.path().join("av.sh");
    std::fs::write(&script, "#!/bin/sh\ncase \"$1\" in *readme*) exit 2;; esac\nexit 0\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    engine.set_scan(falcon_core::scan::ScanConfig { enabled: true, program: Some(script), args: "{file}".into() });
    let url = srv.url("/static/pack.zip");
    assert_eq!(engine.zip_extract(&url, &[], &["data/big.bin".into()], dest.path()).await.unwrap().len(), 1);
    let e = engine.zip_extract(&url, &[], &["readme.txt".into()], dest.path()).await.unwrap_err();
    assert!(e.to_string().contains("readme.txt"), "{e}");
}
