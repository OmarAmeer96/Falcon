//! The API the Flutter app calls. All networking, disk writes and hashing stay in Rust;
//! Dart only shows state.

use crate::frb_generated::StreamSink;
use falcon_core::media::{MediaKind, MediaSpec};
use falcon_core::import_export::{self, ListItem};
use falcon_core::store::{DownloadRecord, Repair};
use falcon_core::{batch, categories, links, platform, startup, AddRequest, Engine, EngineConfig, HashAlgo, Progress, QueueRecord};
use std::collections::HashMap;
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

#[flutter_rust_bridge::frb(ignore)]
pub(crate) fn engine_ref() -> anyhow::Result<&'static Engine> {
    engine()
}

#[flutter_rust_bridge::frb(ignore)]
pub(crate) fn runtime() -> &'static tokio::runtime::Runtime {
    rt()
}

#[flutter_rust_bridge::frb(ignore)]
pub(crate) fn headers_for(referer: Option<String>, cookie: Option<String>, user_agent: Option<String>) -> Vec<(String, String)> {
    headers(referer, cookie, user_agent)
}

#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

pub struct SegmentView {
    pub start: u64,
    pub end: u64,
    pub pos: u64,
    /// This connection's speed in bytes/s (0 when idle).
    pub speed: u64,
}

/// One download: its fixed details (from the database) and its live progress.
pub struct DownloadView {
    pub id: i64,
    pub state: String,
    pub file_name: String,
    pub file_path: String,
    pub url: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub speed: u64,
    pub eta_secs: Option<u64>,
    pub connections: u32,
    pub max_connections: u32,
    pub resumable: bool,
    pub has_validator: bool,
    pub segments: Vec<SegmentView>,
    pub error: Option<String>,
    pub category: String,
    pub queue_id: i64,
    pub queue_pos: i64,
    pub created_at: i64,
    pub completed_at: Option<i64>,
    pub speed_limit: u64,
    pub waiting_for_quota: bool,
    /// Streaming video (HLS/DASH).
    pub is_media: bool,
}

pub struct ProbeView {
    pub file_name: String,
    pub total: Option<u64>,
    pub resumable: bool,
    pub has_etag: bool,
    pub content_type: Option<String>,
    /// Suggested category key for this file.
    pub category: String,
}

pub struct QueueView {
    pub id: i64,
    pub name: String,
    pub max_active: u32,
    pub running: bool,
}

pub struct QuotaView {
    pub limit: u64,
    pub used: u64,
    pub resets_in_secs: u64,
}

/// A download to add. Headers (referer, cookie, user agent) come from the browser or an imported list.
pub struct AddArgs {
    pub url: String,
    pub dir: String,
    pub file_name: Option<String>,
    pub connections: u32,
    /// Expected MD5, SHA-1 or SHA-256 (picked from the length of the hex text).
    pub checksum: Option<String>,
    pub start: bool,
    pub category: Option<String>,
    pub queue_id: Option<i64>,
    pub speed_limit: u64,
    pub referer: Option<String>,
    pub cookie: Option<String>,
    pub user_agent: Option<String>,
    /// Add right away without asking the server first (batch and imported lists).
    pub defer_probe: bool,
    /// Streaming video: "hls" or "dash" (then `url` is the playlist/manifest).
    pub media_kind: Option<String>,
    /// HLS: the quality's playlist address. DASH: the video representation id.
    pub media_video: Option<String>,
    /// HLS: audio playlist address. DASH: audio representation id.
    pub media_audio: Option<String>,
}

pub struct MediaVariantView {
    /// HLS: playlist address. DASH: representation id. Pass back as media_video / media_audio.
    pub id: String,
    pub label: String,
    pub height: Option<u32>,
    pub bandwidth: u64,
    /// HLS: the audio playlist this quality plays with, if separate.
    pub audio: Option<String>,
    pub language: Option<String>,
}

pub struct MediaInfoView {
    pub kind: String,
    /// Best first.
    pub variants: Vec<MediaVariantView>,
    pub audio: Vec<MediaVariantView>,
    pub duration_secs: Option<f64>,
}

pub struct ListItemView {
    pub url: String,
    pub file_name: Option<String>,
    pub referer: Option<String>,
    pub user_agent: Option<String>,
    pub cookie: Option<String>,
    pub category: Option<String>,
    pub sha256: Option<String>,
}

pub struct CategoryView {
    pub key: String,
    pub folder: String,
    pub extensions: Vec<String>,
}

fn file_name_of(path: &str) -> String {
    PathBuf::from(path).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn view(p: Progress, r: Option<&DownloadRecord>) -> DownloadView {
    let speeds = p.segment_speeds;
    DownloadView {
        id: p.id,
        state: p.state.as_str().to_string(),
        file_name: file_name_of(&p.file_path),
        file_path: p.file_path,
        url: r.map(|r| r.url.clone()).unwrap_or_default(),
        downloaded: p.downloaded,
        total: p.total,
        speed: p.speed,
        eta_secs: p.eta_secs,
        connections: p.connections,
        max_connections: r.map(|r| r.max_connections).unwrap_or(0),
        resumable: r.map(|r| r.resumable).unwrap_or(false),
        has_validator: r.map(|r| r.etag.is_some() || r.last_modified.is_some()).unwrap_or(false),
        segments: p.segments.into_iter().enumerate().map(|(i, s)| SegmentView { start: s.start, end: s.end, pos: s.pos, speed: speeds.get(i).copied().unwrap_or(0) }).collect(),
        error: p.error,
        category: r.map(|r| r.category.clone()).unwrap_or_else(|| "general".into()),
        queue_id: r.map(|r| r.queue_id).unwrap_or(1),
        queue_pos: r.map(|r| r.queue_pos).unwrap_or(0),
        created_at: r.map(|r| r.created_at).unwrap_or(0),
        completed_at: r.and_then(|r| r.completed_at),
        speed_limit: r.map(|r| r.speed_limit).unwrap_or(0),
        waiting_for_quota: p.waiting_for_quota,
        is_media: r.map(|r| r.media.is_some()).unwrap_or(false),
    }
}

fn queue_view(q: QueueRecord) -> QueueView {
    QueueView { id: q.id, name: q.name, max_active: q.max_active, running: q.running }
}

fn item_view(i: ListItem) -> ListItemView {
    ListItemView { url: i.url, file_name: i.filename, referer: i.referer, user_agent: i.user_agent, cookie: i.cookie, category: i.category, sha256: i.sha256 }
}

/// What was unusual about this start.
pub struct StartView {
    /// The last starts crashed or hung, so nothing starts by itself this time.
    pub safe: bool,
    /// The saved list was damaged: "backup" (yesterday's copy is used) or "empty" (there was none).
    pub repaired: Option<String>,
}

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Opens the engine with its SQLite file. Safe to call more than once.
pub fn start_engine(db_path: String, connections: u32) -> anyhow::Result<StartView> {
    if ENGINE.get().is_some() {
        return Ok(StartView { safe: false, repaired: None });
    }
    let db_path = PathBuf::from(db_path);
    let dir = db_path.parent().unwrap_or(std::path::Path::new(".")).to_path_buf();
    std::fs::create_dir_all(&dir)?;
    let safe = startup::begin(&dir);
    let _ = DATA_DIR.set(dir);
    let cfg = EngineConfig { db_path: Some(db_path), default_connections: connections.clamp(1, 32), start_paused: safe, hold: true, ..Default::default() };
    let e = rt().block_on(Engine::open(cfg))?;
    let repaired = e.store().repair().map(|r| match r {
        Repair::FromBackup => "backup".to_string(),
        Repair::StartedOver => "empty".to_string(),
    });
    let _ = ENGINE.set(e);
    Ok(StartView { safe, repaired })
}

/// The limits and the proxy are set: downloads that wait may start. Until then none does, so that
/// none runs faster than it should or past the proxy.
pub fn settings_applied() -> anyhow::Result<()> {
    engine()?.begin();
    Ok(())
}

/// Falcon has run well for a while: the next start is an ordinary one.
pub fn start_went_well() {
    if let Some(d) = DATA_DIR.get() {
        startup::went_well(d);
    }
}

/// Opens a file with its program, or a folder.
pub fn open_path(path: String) -> anyhow::Result<()> {
    crate::shell::open_path(&path)
}

/// Shows a file in its folder.
pub fn show_in_folder(path: String) -> anyhow::Result<()> {
    crate::shell::show_in_folder(&path)
}

/// Opens an https page in the browser.
pub fn open_page(url: String) -> anyhow::Result<()> {
    crate::shell::open_page(&url)
}

pub fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn headers(referer: Option<String>, cookie: Option<String>, user_agent: Option<String>) -> Vec<(String, String)> {
    let mut h = Vec::new();
    if let Some(v) = referer.filter(|s| !s.is_empty()) {
        h.push(("Referer".to_string(), v));
    }
    if let Some(v) = cookie.filter(|s| !s.is_empty()) {
        h.push(("Cookie".to_string(), v));
    }
    if let Some(v) = user_agent.filter(|s| !s.is_empty()) {
        h.push(("User-Agent".to_string(), v));
    }
    h
}

pub async fn probe_url(url: String, referer: Option<String>, cookie: Option<String>, user_agent: Option<String>) -> anyhow::Result<ProbeView> {
    let e = engine()?.clone();
    let h = headers(referer, cookie, user_agent);
    let info = rt().spawn(async move { e.probe(&url, &h).await }).await??;
    let category = categories::classify(&info.filename, info.content_type.as_deref(), &[]).to_string();
    Ok(ProbeView { file_name: info.filename, total: info.total, resumable: info.resumable, has_etag: info.etag.is_some(), content_type: info.content_type, category })
}

fn add_request(a: AddArgs) -> anyhow::Result<AddRequest> {
    let checksum = match a.checksum.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
        None => None,
        Some(s) => {
            let algo = match s.len() {
                32 => HashAlgo::Md5,
                40 => HashAlgo::Sha1,
                64 => HashAlgo::Sha256,
                _ => anyhow::bail!("this checksum isn't an MD5, SHA-1 or SHA-256 (32, 40 or 64 characters)"),
            };
            anyhow::ensure!(s.bytes().all(|b| b.is_ascii_hexdigit()), "a checksum has only the characters 0-9 and a-f");
            Some((algo, s))
        }
    };
    Ok(AddRequest {
        url: a.url.trim().to_string(),
        dir: PathBuf::from(a.dir),
        filename: a.file_name.filter(|s| !s.trim().is_empty()),
        connections: Some(a.connections),
        checksum,
        headers: headers(a.referer, a.cookie, a.user_agent),
        start: a.start,
        category: a.category,
        queue_id: a.queue_id,
        speed_limit: a.speed_limit,
        defer_probe: a.defer_probe,
        media: a.media_kind.as_deref().and_then(MediaKind::parse).zip(a.media_video).map(|(kind, video)| MediaSpec {
            kind,
            manifest_url: a.url.trim().to_string(),
            video,
            audio: a.media_audio.filter(|s| !s.is_empty()),
        }),
    })
}

/// Lists the qualities of a video playlist (HLS .m3u8 or DASH .mpd). Fails for protected (DRM) or live video.
pub async fn probe_media(url: String, referer: Option<String>, cookie: Option<String>, user_agent: Option<String>) -> anyhow::Result<MediaInfoView> {
    let e = engine()?.clone();
    let h = headers(referer, cookie, user_agent);
    let info = rt().spawn(async move { e.probe_media(&url, &h).await }).await??;
    let audio_for = |group: &Option<String>| group.as_ref().and_then(|g| info.audio.iter().find(|a| a.audio_group.as_ref() == Some(g)).map(|a| a.uri.clone()));
    let is_hls = info.kind == MediaKind::Hls;
    let variants = info
        .variants
        .iter()
        .map(|v| MediaVariantView {
            id: if is_hls { v.uri.clone() } else { v.id.clone() },
            label: if v.bandwidth == 0 && v.height.is_none() { "Original".into() } else { v.label() },
            height: v.height,
            bandwidth: v.bandwidth,
            audio: if is_hls { audio_for(&v.audio_group) } else { None },
            language: None,
        })
        .collect();
    let audio = info
        .audio
        .iter()
        .map(|a| MediaVariantView {
            id: if is_hls { a.uri.clone() } else { a.id.clone() },
            label: format!("{}{}", a.name.clone().unwrap_or_else(|| "Audio".into()), if a.bandwidth > 0 { format!(" · {} kbit/s", a.bandwidth / 1000) } else { String::new() }),
            height: None,
            bandwidth: a.bandwidth,
            audio: None,
            language: a.name.clone(),
        })
        .collect();
    Ok(MediaInfoView { kind: info.kind.as_str().to_string(), variants, audio, duration_secs: info.duration_secs })
}

/// FFmpeg's location (a file or folder); empty = look next to Falcon and on PATH.
pub fn set_ffmpeg_path(path: String) -> anyhow::Result<()> {
    engine()?.set_ffmpeg_path(if path.trim().is_empty() { None } else { Some(PathBuf::from(path.trim())) });
    Ok(())
}

/// The FFmpeg Falcon would use, if any.
pub fn ffmpeg_location() -> anyhow::Result<Option<String>> {
    Ok(engine()?.ffmpeg().map(|p| p.to_string_lossy().into_owned()))
}

pub async fn add_download(args: AddArgs) -> anyhow::Result<i64> {
    let e = engine()?.clone();
    let req = add_request(args)?;
    Ok(rt().spawn(async move { e.add(req).await }).await??)
}

/// Adds several downloads (batch, import, "download all links"). Returns how many were added,
/// and the first error message if some failed.
pub async fn add_many(items: Vec<AddArgs>) -> anyhow::Result<(u32, Option<String>)> {
    let e = engine()?.clone();
    let reqs: Vec<anyhow::Result<AddRequest>> = items.into_iter().map(add_request).collect();
    Ok(rt()
        .spawn(async move {
            let mut ok = 0u32;
            let mut first_err = None;
            for r in reqs {
                let added = match r {
                    Ok(r) => e.add(r).await.map_err(anyhow::Error::from),
                    Err(err) => Err(err),
                };
                match added {
                    Ok(_) => ok += 1,
                    Err(err) => {
                        first_err.get_or_insert(err.to_string());
                    }
                }
            }
            (ok, first_err)
        })
        .await?)
}

pub async fn pause_download(id: i64) -> anyhow::Result<()> {
    let e = engine()?.clone();
    rt().spawn(async move { e.pause(id).await }).await??;
    Ok(())
}

/// Whether this address is in the list already.
pub fn has_url(url: String) -> anyhow::Result<bool> {
    Ok(engine()?.store().has_url(&url)?)
}

pub async fn pause_downloads(ids: Vec<i64>) -> anyhow::Result<()> {
    let e = engine()?.clone();
    rt().spawn(async move { e.pause_many(&ids).await }).await??;
    Ok(())
}

/// Pauses everything that runs or waits.
pub async fn pause_all() -> anyhow::Result<()> {
    let e = engine()?.clone();
    rt().spawn(async move { e.pause_all().await }).await??;
    Ok(())
}

/// Starts these downloads; those over the limits wait for their turn.
pub fn resume_downloads(ids: Vec<i64>) -> anyhow::Result<()> {
    let _g = rt().enter();
    Ok(engine()?.start_many(&ids)?)
}

pub fn resume_download(id: i64) -> anyhow::Result<()> {
    let e = engine()?;
    let _g = rt().enter();
    e.start(id)?;
    Ok(())
}

/// Puts a stopped download back in its queue.
pub fn enqueue_download(id: i64) -> anyhow::Result<()> {
    let e = engine()?;
    let _g = rt().enter();
    e.enqueue(id)?;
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

pub fn set_download_speed_limit(id: i64, bytes_per_sec: u64) -> anyhow::Result<()> {
    engine()?.set_download_speed_limit(id, bytes_per_sec)?;
    Ok(())
}

pub fn set_hourly_quota(bytes_per_hour: u64) -> anyhow::Result<()> {
    engine()?.set_hourly_quota(bytes_per_hour);
    Ok(())
}

pub fn quota_status() -> anyhow::Result<QuotaView> {
    let s = engine()?.quota_status();
    Ok(QuotaView { limit: s.limit, used: s.used, resets_in_secs: s.resets_in_secs })
}

pub fn set_max_active_total(n: u32) -> anyhow::Result<()> {
    let e = engine()?;
    let _g = rt().enter();
    e.set_max_active_total(n);
    Ok(())
}

pub fn set_adaptive(on: bool) -> anyhow::Result<()> {
    engine()?.set_adaptive(on);
    Ok(())
}

pub fn set_category(id: i64, category: String) -> anyhow::Result<()> {
    engine()?.set_category(id, &category)?;
    Ok(())
}

pub fn classify_file(file_name: String, content_type: Option<String>) -> String {
    categories::classify(&file_name, content_type.as_deref(), &[]).to_string()
}

pub fn list_categories() -> Vec<CategoryView> {
    categories::CATEGORIES
        .iter()
        .map(|c| CategoryView { key: c.key.to_string(), folder: c.folder.to_string(), extensions: c.extensions.iter().map(|e| e.to_string()).collect() })
        .collect()
}

// ------------------------------------------------------------------ queues

pub fn list_queues() -> anyhow::Result<Vec<QueueView>> {
    Ok(engine()?.queues()?.into_iter().map(queue_view).collect())
}

pub fn add_queue(name: String, max_active: u32) -> anyhow::Result<i64> {
    Ok(engine()?.add_queue(&name, max_active)?)
}

pub fn update_queue(id: i64, name: String, max_active: u32, running: bool) -> anyhow::Result<()> {
    let e = engine()?;
    let _g = rt().enter();
    let position = e.queues()?.into_iter().find(|q| q.id == id).map(|q| q.position).unwrap_or(0);
    e.update_queue(&QueueRecord { id, name, max_active, running, position })?;
    Ok(())
}

pub fn delete_queue(id: i64) -> anyhow::Result<()> {
    let e = engine()?;
    let _g = rt().enter();
    e.delete_queue(id)?;
    Ok(())
}

pub fn move_to_queue(id: i64, queue_id: i64) -> anyhow::Result<()> {
    let e = engine()?;
    let _g = rt().enter();
    e.set_queue(id, queue_id)?;
    Ok(())
}

pub fn reorder_queue(queue_id: i64, ids: Vec<i64>) -> anyhow::Result<()> {
    let e = engine()?;
    let _g = rt().enter();
    e.reorder_queue(queue_id, &ids)?;
    Ok(())
}

// ------------------------------------------------------------- batch / lists

pub fn expand_batch(pattern: String) -> anyhow::Result<Vec<String>> {
    Ok(batch::expand(&pattern)?)
}

pub fn expand_wildcard(pattern: String, from: String, to: String, width: u32) -> anyhow::Result<Vec<String>> {
    Ok(batch::expand_wildcard(&pattern, &from, &to, width as usize)?)
}

pub fn find_links(text: String, only_known_types: bool) -> Vec<String> {
    let exts = if only_known_types { links::default_watch_extensions() } else { vec![] };
    links::find_links(&text, &exts)
}

pub fn parse_list(text: String) -> Vec<ListItemView> {
    import_export::parse_list(&text).into_iter().map(item_view).collect()
}

/// Exports downloads as `txt` (addresses), `json` (Falcon) or `ef2`.
pub fn export_list(ids: Vec<i64>, format: String) -> anyhow::Result<String> {
    let recs = engine()?.records()?;
    let ids: std::collections::HashSet<i64> = ids.into_iter().collect();
    let items: Vec<ListItem> = recs
        .into_iter()
        .filter(|r| ids.is_empty() || ids.contains(&r.id))
        .map(|r| {
            let h = |name: &str| r.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone());
            ListItem {
                url: r.url.clone(),
                filename: Some(file_name_of(&r.file_path)),
                referer: h("referer"),
                user_agent: h("user-agent"),
                cookie: None, // cookies are private: never exported
                category: Some(r.category.clone()),
                sha256: r.checksum.as_ref().filter(|c| c.0 == HashAlgo::Sha256).map(|c| c.1.clone()),
            }
        })
        .collect();
    Ok(match format.as_str() {
        "json" => import_export::export_json(&items),
        "ef2" => import_export::export_ef2(&items),
        _ => import_export::export_text(&items),
    })
}

// ------------------------------------------------------------------ settings

pub fn get_setting(key: String) -> anyhow::Result<Option<String>> {
    Ok(engine()?.store().get_meta(&format!("app.{key}"))?)
}

pub fn set_setting(key: String, value: String) -> anyhow::Result<()> {
    engine()?.store().set_meta(&format!("app.{key}"), &value)?;
    Ok(())
}

/// Free space on the drive that holds `path` (0 if unknown).
pub fn disk_free(path: String) -> u64 {
    let mut p = PathBuf::from(&path);
    while !p.exists() {
        if !p.pop() {
            return 0;
        }
    }
    platform::available_space(&p).unwrap_or(0)
}

// ------------------------------------------------------------------ the list

pub fn list_downloads() -> anyhow::Result<Vec<DownloadView>> {
    let e = engine()?;
    let recs: HashMap<i64, DownloadRecord> = e.records()?.into_iter().map(|r| (r.id, r)).collect();
    Ok(e.list().into_iter().map(|p| {
        let r = recs.get(&p.id);
        view(p, r)
    }).collect())
}

/// Streams progress batches (at most 5 a second, only changed downloads).
/// When Dart cancels the subscription (window hidden in the tray), the engine stops building updates.
pub fn watch_progress(sink: StreamSink<Vec<DownloadView>>) -> anyhow::Result<()> {
    let e = engine()?.clone();
    let mut rx = e.subscribe();
    rt().spawn(async move {
        loop {
            match rx.recv().await {
                Ok(batch) => {
                    let ids: Vec<i64> = batch.items.iter().map(|p| p.id).collect();
                    let recs: HashMap<i64, DownloadRecord> = e.records_of(&ids).unwrap_or_default().into_iter().map(|r| (r.id, r)).collect();
                    let views: Vec<DownloadView> = batch.items.into_iter().map(|p| { let r = recs.get(&p.id); view(p, r) }).collect();
                    if sink.add(views).is_err() {
                        break; // Dart side closed
                    }
                }
                // some messages were missed, perhaps the one that says a download is done: send the whole list
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    if list_downloads().is_ok_and(|all| sink.add(all).is_err()) {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    Ok(())
}

pub struct StopEvent {
    pub id: i64,
    pub state: String,
    pub file_name: String,
    pub file_path: String,
    pub error: Option<String>,
}

/// One event each time a download stops (completed, failed...). Costs nothing while idle,
/// so the app keeps it open even when the window is in the tray (notifications).
pub fn watch_events(sink: StreamSink<StopEvent>) -> anyhow::Result<()> {
    let mut rx = engine()?.events();
    rt().spawn(async move {
        loop {
            match rx.recv().await {
                Ok(e) => {
                    let ev = StopEvent { id: e.id, state: e.state.as_str().to_string(), file_name: file_name_of(&e.file_path), file_path: e.file_path, error: e.error };
                    if sink.add(ev).is_err() {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    });
    Ok(())
}

/// Watches the clipboard for download links (only file types Falcon knows, when `only_known_types`).
/// Sends each new link once. Calling it again replaces the previous watcher.
pub fn watch_clipboard(sink: StreamSink<String>, only_known_types: bool) -> anyhow::Result<()> {
    let exts = if only_known_types { links::default_watch_extensions() } else { vec![] };
    crate::clipboard::watch(move |text| {
        for l in links::find_links(&text, &exts).into_iter().take(20) {
            if sink.add(l).is_err() {
                return false;
            }
        }
        true
    });
    Ok(())
}

pub fn stop_clipboard_watch() {
    crate::clipboard::stop();
}

// ------------------------------------------------------------- browser extension

static BROWSER_CONFIG: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static BROWSER_LAST_SEEN: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// When the browser extension last talked to Falcon (seconds since 1970; 0 = not since Falcon started).
pub fn browser_last_seen() -> i64 {
    BROWSER_LAST_SEEN.load(std::sync::atomic::Ordering::Relaxed)
}

/// A request from the browser extension (via falcon-host). `json` is the request as sent.
/// It waits for [`answer_browser`]: the browser gives up its copy only when Falcon really took it.
pub struct BrowserRequest {
    pub token: i64,
    /// "download", "links" or "media"
    pub kind: String,
    pub json: String,
}

static BROWSER_PENDING: std::sync::LazyLock<falcon_ipc::Pending> = std::sync::LazyLock::new(Default::default);
/// How long the app may take to accept a request (the host waits 6 seconds in all).
const APP_ANSWER: std::time::Duration = std::time::Duration::from_secs(4);
static BRIDGE_PROBLEM: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The app's answer to a [`BrowserRequest`]. `stored`: the download is saved in Falcon's list, so the
/// browser can forget its copy. Returns false when the answer came too late; the browser keeps the
/// download then, and the app must drop it.
pub fn answer_browser(token: i64, accepted: bool, stored: bool, message: Option<String>) -> bool {
    use falcon_ipc::Reply;
    BROWSER_PENDING.answer(
        token,
        if accepted { Reply::ok(serde_json::json!({"accepted": true, "stored": stored})) } else { Reply::err(message.unwrap_or_else(|| "Falcon didn't take this download".into())) },
    )
}

/// Why the browser can't reach Falcon right now, if something is wrong.
pub fn browser_bridge_problem() -> Option<String> {
    BRIDGE_PROBLEM.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The rules the extension uses (file types, minimum size, sites), as JSON. The app sets it at start
/// and whenever the settings change; the extension asks for it through the host.
pub fn set_browser_config(json: String) {
    *BROWSER_CONFIG.lock().unwrap() = json;
}

/// Opens the local pipe the browser host connects to, and streams the browser's requests to the app.
/// Ping and the rules are answered here, without waking the UI.
pub fn start_browser_bridge(sink: StreamSink<BrowserRequest>) -> anyhow::Result<()> {
    let sink = std::sync::Arc::new(sink);
    let handle = move |req: falcon_ipc::Request| {
        let sink = sink.clone();
        async move {
            use falcon_ipc::{Reply, Request};
            BROWSER_LAST_SEEN.store(falcon_core::store::now_secs(), std::sync::atomic::Ordering::Relaxed);
            let kind = match &req {
                Request::Ping => return Reply::ok(serde_json::json!({"running": true, "version": env!("CARGO_PKG_VERSION")})),
                Request::GetConfig => {
                    let cfg = BROWSER_CONFIG.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    return Reply::ok(serde_json::from_str(&cfg).unwrap_or(serde_json::Value::Null));
                }
                Request::Download { .. } => "download",
                Request::Links { .. } => "links",
                Request::Media { .. } => "media",
            };
            let json = match serde_json::to_string(&req) {
                Ok(j) => j,
                Err(e) => return Reply::err(e.to_string()),
            };
            BROWSER_PENDING.ask(APP_ANSWER, |token| sink.add(BrowserRequest { token, kind: kind.to_string(), json }).is_ok()).await
        }
    };
    rt().spawn(async move {
        let mut wait = std::time::Duration::from_secs(1);
        loop {
            let ready = |name: &str| {
                falcon_ipc::publish_endpoint(name)?;
                *BRIDGE_PROBLEM.lock().unwrap_or_else(|e| e.into_inner()) = None;
                Ok(())
            };
            let r = match falcon_ipc::new_endpoint() {
                Ok(name) => falcon_ipc::serve_when_ready(name.clone(), || ready(&name), handle.clone()).await,
                Err(e) => Err(e),
            };
            if let Err(e) = r {
                *BRIDGE_PROBLEM.lock().unwrap_or_else(|e| e.into_inner()) = Some(e.to_string());
            }
            // try again with a new name, more and more slowly
            tokio::time::sleep(wait).await;
            wait = (wait * 2).min(std::time::Duration::from_secs(60));
        }
    });
    Ok(())
}

/// Flushes and stops everything before the app exits.
pub fn shutdown_engine() {
    if let Some(e) = ENGINE.get() {
        rt().block_on(e.shutdown());
        start_went_well();
    }
}
