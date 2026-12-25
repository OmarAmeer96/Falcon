//! The API the Flutter app calls. All networking, disk writes and hashing stay in Rust;
//! Dart only shows state.

use crate::frb_generated::StreamSink;
use falcon_core::{AddRequest, Engine, EngineConfig, Progress, State};
use std::path::PathBuf;
use std::sync::OnceLock;

static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
static ENGINE: OnceLock<Engine> = OnceLock::new();

fn rt() -> &'static tokio::runtime::Runtime {
    RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(4).thread_name("falcon-engine").enable_all().build().expect("tokio runtime"))
}

fn engine() -> anyhow::Result<&'static Engine> {
    ENGINE.get().ok_or_else(|| anyhow::anyhow!("engine not started"))
}

#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

pub struct SegmentView {
    pub start: u64,
    pub end: u64,
    pub pos: u64,
}

pub struct DownloadView {
    pub id: i64,
    pub state: String,
    pub file_name: String,
    pub file_path: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub speed: u64,
    pub eta_secs: Option<u64>,
    pub connections: u32,
    pub segments: Vec<SegmentView>,
    pub error: Option<String>,
}

pub struct ProbeView {
    pub file_name: String,
    pub total: Option<u64>,
    pub resumable: bool,
}

fn state_name(s: State) -> String {
    s.as_str().to_string()
}

fn view(p: Progress) -> DownloadView {
    let file_name = PathBuf::from(&p.file_path).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    DownloadView {
        id: p.id,
        state: state_name(p.state),
        file_name,
        file_path: p.file_path,
        downloaded: p.downloaded,
        total: p.total,
        speed: p.speed,
        eta_secs: p.eta_secs,
        connections: p.connections,
        segments: p.segments.into_iter().map(|s| SegmentView { start: s.start, end: s.end, pos: s.pos }).collect(),
        error: p.error,
    }
}

/// Opens the engine with its SQLite file. Safe to call more than once.
pub fn start_engine(db_path: String, connections: u32) -> anyhow::Result<()> {
    if ENGINE.get().is_some() {
        return Ok(());
    }
    if let Some(parent) = PathBuf::from(&db_path).parent() {
        std::fs::create_dir_all(parent)?;
    }
    let cfg = EngineConfig { db_path: Some(PathBuf::from(db_path)), default_connections: connections.clamp(1, 32), ..Default::default() };
    let e = rt().block_on(Engine::open(cfg))?;
    let _ = ENGINE.set(e);
    Ok(())
}

pub fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

pub async fn probe_url(url: String) -> anyhow::Result<ProbeView> {
    let e = engine()?.clone();
    let info = rt().spawn(async move { e.probe(&url, &[]).await }).await??;
    Ok(ProbeView { file_name: info.filename, total: info.total, resumable: info.resumable })
}

pub async fn add_download(url: String, dir: String, connections: u32, sha256: Option<String>) -> anyhow::Result<i64> {
    let e = engine()?.clone();
    let checksum = sha256.filter(|s| !s.trim().is_empty()).map(|s| (falcon_core::HashAlgo::Sha256, s));
    let id = rt()
        .spawn(async move { e.add(AddRequest { url, dir: PathBuf::from(dir), connections: Some(connections), checksum, start: true, ..Default::default() }).await })
        .await??;
    Ok(id)
}

pub async fn pause_download(id: i64) -> anyhow::Result<()> {
    let e = engine()?.clone();
    rt().spawn(async move { e.pause(id).await }).await??;
    Ok(())
}

pub fn resume_download(id: i64) -> anyhow::Result<()> {
    let e = engine()?;
    let _g = rt().enter();
    e.start(id)?;
    Ok(())
}

pub async fn remove_download(id: i64, delete_file: bool) -> anyhow::Result<()> {
    let e = engine()?.clone();
    rt().spawn(async move { e.remove(id, delete_file).await }).await??;
    Ok(())
}

pub async fn refresh_download_url(id: i64, url: String) -> anyhow::Result<()> {
    let e = engine()?.clone();
    rt().spawn(async move { e.refresh_url(id, &url).await }).await??;
    Ok(())
}

pub fn set_speed_limit(bytes_per_sec: u64) -> anyhow::Result<()> {
    engine()?.set_speed_limit(bytes_per_sec);
    Ok(())
}

pub fn list_downloads() -> anyhow::Result<Vec<DownloadView>> {
    Ok(engine()?.list().into_iter().map(view).collect())
}

/// Streams progress batches (at most 5 a second, only changed downloads).
/// When Dart cancels the subscription (window hidden in the tray), the engine stops building updates.
pub fn watch_progress(sink: StreamSink<Vec<DownloadView>>) -> anyhow::Result<()> {
    let mut rx = engine()?.subscribe();
    rt().spawn(async move {
        loop {
            match rx.recv().await {
                Ok(batch) => {
                    if sink.add(batch.items.into_iter().map(view).collect()).is_err() {
                        break; // Dart side closed
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    });
    Ok(())
}

/// Flushes and stops everything before the app exits.
pub fn shutdown_engine() {
    if let Some(e) = ENGINE.get() {
        rt().block_on(e.shutdown());
    }
}
