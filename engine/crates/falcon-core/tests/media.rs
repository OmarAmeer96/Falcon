//! Streaming video downloads against the local test server's HLS and DASH playlists.

use falcon_core::media::{self, MediaKind, MediaSpec};
use falcon_core::{AddRequest, Engine, EngineConfig, State};
use falcon_testserver::{content, segment_seed, TestServer};
use std::path::Path;
use std::time::Duration;

fn cfg() -> EngineConfig {
    EngineConfig {
        retry_base: Duration::from_millis(20),
        retry_max: Duration::from_millis(200),
        read_timeout: Duration::from_secs(5),
        ..Default::default()
    }
}

fn expected_hls(q: &str, segs: u64, size: u64) -> Vec<u8> {
    (0..segs).flat_map(|i| content(size, segment_seed(q, i))).collect()
}

async fn add_and_wait(engine: &Engine, url: String, spec: MediaSpec, dir: &Path, name: &str) -> (i64, State) {
    let id = engine
        .add(AddRequest { url, dir: dir.to_path_buf(), filename: Some(name.into()), start: true, connections: Some(4), media: Some(spec), ..Default::default() })
        .await
        .unwrap();
    let st = tokio::time::timeout(Duration::from_secs(60), engine.wait(id)).await.expect("timed out").unwrap();
    (id, st)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hls_variant_downloads_in_order_with_drops() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    engine.set_ffmpeg_path(Some("-".into()));
    // every segment's first response is cut short: the retries must still give the right bytes in order
    let master = srv.url("/hls/master.m3u8?segs=12&seg_size=150000&extra=drop_after%3D40000%26drop_first%3D1000000");
    let text = reqwest::get(&master).await.unwrap().text().await.unwrap();
    let info = media::parse_hls_master(&master, &text).unwrap().unwrap();
    assert_eq!(info.variants[0].height, Some(720));
    // drops only for the first attempts: give each segment its own token so drop_first counts per segment
    let spec = MediaSpec { kind: MediaKind::Hls, manifest_url: master.clone(), video: info.variants[1].uri.replace("drop_first%3D1000000", "drop_first%3D0"), audio: None };
    let (id, st) = add_and_wait(&engine, master, spec, dir.path(), "clip.mp4").await;
    assert_eq!(st, State::Completed, "{:?}", engine.progress(id).unwrap().error);
    let p = engine.progress(id).unwrap();
    // no FFmpeg: the MPEG-TS track is kept as .ts
    assert!(p.file_path.ends_with("clip.ts"), "{}", p.file_path);
    assert_eq!(std::fs::read(&p.file_path).unwrap(), expected_hls("360p", 12, 150000));
    assert!(!dir.path().join("clip.mp4.falcon-media").exists(), "work folder removed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hls_pause_and_resume_keeps_appended_segments() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    engine.set_ffmpeg_path(Some("-".into()));
    let url = srv.url("/hls/720p/index.m3u8?segs=20&seg_size=200000&extra=rate%3D400000");
    let spec = MediaSpec { kind: MediaKind::Hls, manifest_url: url.clone(), video: url.clone(), audio: None };
    let id = engine.add(AddRequest { url, dir: dir.path().to_path_buf(), start: true, connections: Some(4), media: Some(spec), ..Default::default() }).await.unwrap();
    for _ in 0..500 {
        if engine.progress(id).unwrap().downloaded >= 1_000_000 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    engine.pause(id).await.unwrap();
    let saved = engine.record(id).unwrap().unwrap().downloaded;
    assert!(saved > 0 && saved < 4_000_000, "saved {saved}");
    let before = srv.stats.requests.load(std::sync::atomic::Ordering::SeqCst);
    engine.start(id).unwrap();
    let st = tokio::time::timeout(Duration::from_secs(60), engine.wait(id)).await.unwrap().unwrap();
    assert_eq!(st, State::Completed);
    let p = engine.progress(id).unwrap();
    assert_eq!(std::fs::read(&p.file_path).unwrap(), expected_hls("720p", 20, 200000));
    let after = srv.stats.requests.load(std::sync::atomic::Ordering::SeqCst);
    // resumed: fewer than all 20 segments (+ the playlist) fetched again
    assert!(after - before < 21, "fetched {} again", after - before);
    assert_eq!(p.total, Some(20 * 200000));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn refuses_encrypted_and_live_hls() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    for q in ["enc=1", "live=1"] {
        let url = srv.url(&format!("/hls/720p/index.m3u8?segs=3&{q}"));
        let spec = MediaSpec { kind: MediaKind::Hls, manifest_url: url.clone(), video: url.clone(), audio: None };
        let (id, st) = add_and_wait(&engine, url, spec, dir.path(), "x.mp4").await;
        assert_eq!(st, State::Failed);
        let err = engine.progress(id).unwrap().error.unwrap();
        assert!(err.contains("protected") || err.contains("live"), "{err}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dash_video_and_audio_without_ffmpeg_waits_for_it() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    engine.set_ffmpeg_path(Some("-".into()));
    let url = srv.url("/dash/manifest.mpd?segs=6&seg_size=80000");
    let text = reqwest::get(&url).await.unwrap().text().await.unwrap();
    let info = media::parse_dash(&url, &text).unwrap();
    assert_eq!(info.variants[0].id, "v720");
    let spec = MediaSpec { kind: MediaKind::Dash, manifest_url: url.clone(), video: "v720".into(), audio: Some("a128".into()) };
    let (id, st) = add_and_wait(&engine, url.clone(), spec, dir.path(), "movie.mp4").await;
    assert_eq!(st, State::Failed);
    assert!(engine.progress(id).unwrap().error.unwrap().contains("FFmpeg"));
    let work = dir.path().join("movie.mp4.falcon-media");
    let mut want: Vec<u8> = content(1000, 900);
    for i in 1..=6 {
        want.extend(content(80000, i));
    }
    assert_eq!(std::fs::read(work.join("video.mp4")).unwrap(), want);
    let mut want_a: Vec<u8> = content(500, 901);
    for i in 1..=6 {
        want_a.extend(content(20000, i));
    }
    assert_eq!(std::fs::read(work.join("audio.mp4")).unwrap(), want_a);

    // DRM is refused before anything is downloaded
    let drm = srv.url("/dash/manifest.mpd?segs=2&drm=1");
    let spec = MediaSpec { kind: MediaKind::Dash, manifest_url: drm.clone(), video: "v720".into(), audio: None };
    let (id, st) = add_and_wait(&engine, drm, spec, dir.path(), "drm.mp4").await;
    assert_eq!(st, State::Failed);
    assert!(engine.progress(id).unwrap().error.unwrap().contains("protected"));
}

/// Real video through real FFmpeg: an HLS stream that FFmpeg itself made (MPEG-TS video + AAC
/// sound) comes back as one playable MP4. Skipped where FFmpeg isn't installed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn real_hls_is_joined_into_mp4_by_ffmpeg() {
    let Some(ffmpeg) = media::find_ffmpeg(None) else {
        eprintln!("FFmpeg not found: skipping");
        return;
    };
    let src = tempfile::tempdir().unwrap();
    let ok = std::process::Command::new(&ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=duration=6:size=320x240:rate=25", "-f", "lavfi", "-i", "sine=frequency=440:duration=6"])
        .args(["-c:v", "libx264", "-preset", "ultrafast", "-g", "25", "-c:a", "aac", "-shortest", "-f", "hls", "-hls_time", "2", "-hls_playlist_type", "vod"])
        .arg(src.path().join("index.m3u8"))
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        eprintln!("FFmpeg couldn't make the test stream (no libx264?): skipping");
        return;
    }
    let srv = TestServer::start().await.unwrap();
    srv.stats.set_static_root(src.path());
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let url = srv.url("/static/index.m3u8");
    let spec = MediaSpec { kind: MediaKind::Hls, manifest_url: url.clone(), video: url.clone(), audio: None };
    let (id, st) = add_and_wait(&engine, url, spec, dir.path(), "test pattern.mp4").await;
    assert_eq!(st, State::Completed, "{:?}", engine.progress(id).unwrap().error);
    let p = engine.progress(id).unwrap();
    assert!(p.file_path.ends_with("test pattern.mp4"));
    // FFmpeg can read it back: about 6 seconds, with video and sound
    let probe = std::process::Command::new(&ffmpeg).args(["-hide_banner", "-i"]).arg(&p.file_path).output().unwrap();
    let info = String::from_utf8_lossy(&probe.stderr);
    assert!(info.contains("Video: h264") && info.contains("Audio: aac"), "{info}");
    assert!(info.contains("Duration: 00:00:0"), "{info}");
}

/// A track file cut short (or emptied) since the last run isn't filled up with zeros.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_damaged_track_starts_over() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    engine.set_ffmpeg_path(Some("-".into()));
    let url = srv.url("/hls/360p/index.m3u8?segs=10&seg_size=100000&extra=rate%3D200000");
    let spec = MediaSpec { kind: MediaKind::Hls, manifest_url: url.clone(), video: url.clone(), audio: None };
    let id = engine.add(AddRequest { url, dir: dir.path().into(), filename: Some("cut.mp4".into()), start: true, connections: Some(2), media: Some(spec), ..Default::default() }).await.unwrap();
    let track = dir.path().join("cut.mp4.falcon-media").join("video.ts");
    let t0 = std::time::Instant::now();
    while engine.progress(id).unwrap().downloaded < 500_000 {
        assert!(t0.elapsed() < Duration::from_secs(20));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    engine.pause(id).await.unwrap();
    let have = std::fs::metadata(&track).unwrap().len();
    assert!(have >= 100_000, "{have}");
    std::fs::OpenOptions::new().write(true).open(&track).unwrap().set_len(1234).unwrap();
    engine.start(id).unwrap();
    assert_eq!(tokio::time::timeout(Duration::from_secs(60), engine.wait(id)).await.unwrap().unwrap(), State::Completed);
    let p = engine.progress(id).unwrap();
    assert!(std::fs::read(&p.file_path).unwrap() == expected_hls("360p", 10, 100_000), "the video is damaged");
}

/// Large segments that finish out of order wait in files, not in memory.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn large_segments_join_correctly() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    engine.set_ffmpeg_path(Some("-".into()));
    // the first segment is slow, so the others (8 x 12 MB) pile up behind it
    let list = std::fs::canonicalize(dir.path()).unwrap().join("www");
    std::fs::create_dir(&list).unwrap();
    let mut text = String::from("#EXTM3U\n#EXTINF:4,\n");
    text += &format!("{}\n", srv.url("/file/0.ts?size=300000&seed=100&rate=300000"));
    for i in 1..=8 {
        text += &format!("#EXTINF:4,\n{}\n", srv.url(&format!("/file/{i}.ts?size=12000000&seed={}", 100 + i)));
    }
    std::fs::write(list.join("big.m3u8"), text + "#EXT-X-ENDLIST\n").unwrap();
    srv.stats.set_static_root(&list);
    let url = srv.url("/static/big.m3u8");
    let spec = MediaSpec { kind: MediaKind::Hls, manifest_url: url.clone(), video: url.clone(), audio: None };
    let id = engine.add(AddRequest { url, dir: dir.path().into(), filename: Some("big.mp4".into()), start: true, connections: Some(6), media: Some(spec), ..Default::default() }).await.unwrap();
    let work = dir.path().join("big.mp4.falcon-media");
    let mut waited_on_disk = false;
    let t0 = std::time::Instant::now();
    while engine.progress(id).unwrap().state != State::Completed {
        assert!(t0.elapsed() < Duration::from_secs(60), "{:?}", engine.progress(id).unwrap());
        waited_on_disk |= std::fs::read_dir(&work).is_ok_and(|d| d.flatten().any(|f| f.path().extension().is_some_and(|e| e == "waiting")));
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let mut want = content(300_000, 100);
    for i in 1..=8 {
        want.extend(content(12_000_000, 100 + i));
    }
    assert!(std::fs::read(&engine.progress(id).unwrap().file_path).unwrap() == want, "the video is damaged");
    assert!(waited_on_disk, "96 MB of segments stayed in memory");
}

/// The name was taken meanwhile, so the video gets another one, and then FFmpeg fails: the next try
/// still finds what was downloaded.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_failed_join_keeps_the_segments_under_a_new_name() {
    let srv = TestServer::start().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(cfg()).await.unwrap();
    let broken = dir.path().join("ffmpeg.exe");
    std::fs::write(&broken, "not a program").unwrap();
    engine.set_ffmpeg_path(Some(broken));
    let url = srv.url("/hls/720p/index.m3u8?segs=8&seg_size=50000");
    let spec = MediaSpec { kind: MediaKind::Hls, manifest_url: url.clone(), video: url.clone(), audio: None };
    let id = engine.add(AddRequest { url, dir: dir.path().to_path_buf(), filename: Some("clip.mp4".into()), media: Some(spec), ..Default::default() }).await.unwrap();
    std::fs::write(dir.path().join("clip.mp4"), "somebody else's").unwrap();
    engine.start(id).unwrap();
    assert_eq!(tokio::time::timeout(Duration::from_secs(60), engine.wait(id)).await.unwrap().unwrap(), State::Failed);
    let before = srv.stats.requests.load(std::sync::atomic::Ordering::SeqCst);
    engine.set_ffmpeg_path(Some("-".into()));
    engine.start(id).unwrap();
    assert_eq!(tokio::time::timeout(Duration::from_secs(60), engine.wait(id)).await.unwrap().unwrap(), State::Completed);
    assert_eq!(srv.stats.requests.load(std::sync::atomic::Ordering::SeqCst) - before, 1, "only the playlist is asked for again");
    assert_eq!(std::fs::read(engine.progress(id).unwrap().file_path).unwrap(), expected_hls("720p", 8, 50000));
    assert_eq!(std::fs::read_to_string(dir.path().join("clip.mp4")).unwrap(), "somebody else's");
    let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().map(|f| f.file_name()).filter(|n| n.to_string_lossy().ends_with("falcon-media")).collect();
    assert!(left.is_empty(), "{left:?}");
}
