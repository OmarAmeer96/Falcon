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
