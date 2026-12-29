//! The download engine: dynamic segmentation, adaptive connections, crash-safe resume.

use crate::checksum;
use crate::error::{Error, Result};
use crate::filename;
use crate::categories;
use crate::limiter::{Quota, QuotaStatus, RateLimiter};
use crate::platform;
use crate::source::{ByteStream, HttpSource, RemoteInfo, Source, Validator};
use crate::store::{done_bytes, now_secs, DownloadRecord, HashAlgo, QueueRecord, SegRecord, State, Store};
use futures_util::StreamExt;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, watch};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

mod grabber_run;
pub use grabber_run::GrabberEvent;
mod media_run;
mod scheduler;
mod slots;
mod zip_preview;
use slots::{Names, Slots, HARD_MAX_RUNNING, NEW_JOB};

/// Engine settings. Defaults follow the plan in docs/ARCHITECTURE.md.
#[derive(Clone, Debug)]
pub struct EngineConfig {
    /// SQLite file; `None` keeps state in memory (tests).
    pub db_path: Option<PathBuf>,
    /// Connections per download when a request doesn't say (1–32).
    pub default_connections: u32,
    /// Add connections only while they raise the speed.
    pub adaptive: bool,
    /// Never split a segment into pieces smaller than this.
    pub min_split: u64,
    /// Bytes buffered per connection before a positioned write.
    pub write_buffer: usize,
    /// How often written data is flushed to disk and progress saved.
    pub checkpoint_interval: Duration,
    /// Progress events are sent at most this often (5 per second = 200 ms).
    pub progress_interval: Duration,
    pub read_timeout: Duration,
    pub connect_timeout: Duration,
    pub max_retries: u32,
    pub retry_base: Duration,
    pub retry_max: Duration,
    pub user_agent: String,
    /// Global speed limit in bytes/s (0 = none).
    pub speed_limit: u64,
    /// Bytes allowed per hour across all downloads (0 = no quota).
    pub hourly_quota: u64,
    /// Most downloads running at once across all queues (0 = only the queues' own limits).
    pub max_active_total: u32,
    /// Most connections open at once, across all downloads.
    pub max_connections_total: u32,
    /// Run the scheduler clock (tests drive it by hand with `scheduler_tick`).
    pub scheduler: bool,
    /// After repeated crashes: nothing starts by itself, not even what was waiting.
    pub start_paused: bool,
    /// Nothing runs until `begin()`: the app first passes on the user's limits and proxy.
    pub hold: bool,
    /// Proxies (default: Windows' settings).
    pub proxy: crate::net::ProxyMode,
}

impl Default for EngineConfig {
    fn default() -> Self {
        EngineConfig {
            db_path: None,
            default_connections: 16,
            adaptive: true,
            min_split: 1 << 20,
            write_buffer: 256 * 1024,
            checkpoint_interval: Duration::from_secs(3),
            progress_interval: Duration::from_millis(200),
            read_timeout: Duration::from_secs(30),
            connect_timeout: Duration::from_secs(15),
            max_retries: 10,
            retry_base: Duration::from_millis(1000),
            retry_max: Duration::from_secs(30),
            user_agent: format!("Falcon/{}", env!("CARGO_PKG_VERSION")),
            speed_limit: 0,
            hourly_quota: 0,
            max_active_total: 0,
            max_connections_total: 96,
            scheduler: true,
            start_paused: false,
            hold: false,
            proxy: crate::net::ProxyMode::System,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct AddRequest {
    pub url: String,
    pub dir: PathBuf,
    pub filename: Option<String>,
    pub connections: Option<u32>,
    pub checksum: Option<(HashAlgo, String)>,
    pub headers: Vec<(String, String)>,
    /// Start right away. Otherwise it waits in its queue, which starts it when a slot is free
    /// (if the queue is running).
    pub start: bool,
    /// Category key; picked from the file type when `None`.
    pub category: Option<String>,
    /// Queue to wait in (default: the main queue, id 1).
    pub queue_id: Option<i64>,
    /// Per-download speed limit in bytes/s (0 = none).
    pub speed_limit: u64,
    /// Add without contacting the server (batch and imported lists): the name comes from the
    /// address, and the size and resume support are checked when the download starts.
    pub defer_probe: bool,
    /// Streaming video (HLS/DASH) instead of a plain file.
    pub media: Option<crate::media::MediaSpec>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Progress {
    pub id: i64,
    pub state: State,
    pub file_path: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub speed: u64,
    pub eta_secs: Option<u64>,
    pub connections: u32,
    pub segments: Vec<SegRecord>,
    /// Live speed of each connection's segment, in the same order as `segments` (0 when idle).
    pub segment_speeds: Vec<u64>,
    pub error: Option<String>,
    /// True while waiting because the hourly quota is used up.
    pub waiting_for_quota: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProgressBatch {
    pub items: Vec<Progress>,
}

/// Sent once when a download stops (finished, failed, paused...). Cheap: no timer behind it,
/// so the app can keep listening while its window is hidden (notifications, tray).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct JobEvent {
    pub id: i64,
    pub state: State,
    pub file_path: String,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug)]
struct Seg {
    start: u64,
    end: u64,
    pos: u64,
    active: bool,
    /// For per-connection speed: position at the last speed sample.
    sample_pos: u64,
    speed: u64,
}

impl Seg {
    fn remaining(&self) -> u64 {
        self.end.saturating_sub(self.pos)
    }
}

const UNKNOWN_END: u64 = u64::MAX;
/// Also save progress after this much new data, so a crash on a fast link loses little (but never so
/// often that the drive is busy with it: see `flush_rest`).
const CHECKPOINT_BYTES: u64 = 32 << 20;
/// Between those, a note of the progress that costs no flush (see `Store::note_progress`): this often, and
/// after this much new data.
const NOTE_INTERVAL: Duration = Duration::from_secs(1);
const NOTE_BYTES: u64 = 16 << 20;
/// On drives without sparse files, a new part starts at most this far beyond the data written so far.
const MAX_GAP: u64 = 256 << 20;
/// Disk flushes at once, across all downloads (each one makes the drive write everything it holds).
const MAX_FLUSHES: usize = 2;

struct Job {
    id: i64,
    segs: Mutex<Vec<Seg>>,
    downloaded: AtomicU64,
    total: Mutex<Option<u64>>,
    state: Mutex<State>,
    error: Mutex<Option<String>>,
    cancel: Mutex<CancellationToken>,
    running: AtomicBool,
    speed: AtomicU64,
    connections: AtomicU64,
    file_path: Mutex<String>,
    finished: watch::Sender<Option<State>>,
    dirty: AtomicBool,
    /// Held while deciding to start, stop or remove this download, so those never overlap.
    life: Mutex<()>,
    removed: AtomicBool,
    /// Asked for by hand while no slot was free: its place in that line (0 = an ordinary queue item).
    wanted: AtomicU64,
    queue_id: AtomicI64,
    queue_pos: AtomicI64,
    limiter: Arc<RateLimiter>,
    quota_wait: AtomicBool,
}

impl Job {
    fn new(rec: &DownloadRecord, segs: Vec<SegRecord>) -> Job {
        let (tx, _) = watch::channel(None);
        Job {
            id: rec.id,
            segs: Mutex::new(segs.into_iter().map(|s| Seg { start: s.start, end: s.end, pos: s.pos, active: false, sample_pos: s.pos, speed: 0 }).collect()),
            downloaded: AtomicU64::new(rec.downloaded),
            total: Mutex::new(rec.total),
            state: Mutex::new(rec.state),
            error: Mutex::new(rec.error.clone()),
            cancel: Mutex::new(CancellationToken::new()),
            running: AtomicBool::new(false),
            speed: AtomicU64::new(0),
            connections: AtomicU64::new(0),
            file_path: Mutex::new(rec.file_path.clone()),
            finished: tx,
            dirty: AtomicBool::new(true),
            life: Mutex::new(()),
            removed: AtomicBool::new(false),
            wanted: AtomicU64::new(0),
            queue_id: AtomicI64::new(rec.queue_id),
            queue_pos: AtomicI64::new(rec.queue_pos),
            limiter: Arc::new(RateLimiter::new(rec.speed_limit)),
            quota_wait: AtomicBool::new(false),
        }
    }

    fn set_state(&self, s: State, err: Option<String>) {
        *self.state.lock().unwrap() = s;
        *self.error.lock().unwrap() = err;
        self.dirty.store(true, Ordering::Relaxed);
    }

    fn snapshot(&self) -> Vec<SegRecord> {
        self.segs.lock().unwrap().iter().map(|s| SegRecord { start: s.start, end: s.end, pos: s.pos }).collect()
    }

    fn progress(&self) -> Progress {
        let total = *self.total.lock().unwrap();
        let downloaded = self.downloaded.load(Ordering::Relaxed);
        let speed = self.speed.load(Ordering::Relaxed);
        let state = *self.state.lock().unwrap();
        let segs: Vec<Seg> = self.segs.lock().unwrap().iter().filter(|s| s.end != UNKNOWN_END).copied().collect();
        Progress {
            id: self.id,
            state,
            file_path: self.file_path.lock().unwrap().clone(),
            downloaded,
            total,
            speed: if state == State::Downloading { speed } else { 0 },
            eta_secs: match (total, speed) {
                (Some(t), s) if s > 0 && state == State::Downloading => Some(t.saturating_sub(downloaded) / s),
                _ => None,
            },
            connections: self.connections.load(Ordering::Relaxed) as u32,
            segments: segs.iter().map(|s| SegRecord { start: s.start, end: s.end, pos: s.pos }).collect(),
            segment_speeds: segs.iter().map(|s| if s.active && state == State::Downloading { s.speed } else { 0 }).collect(),
            error: self.error.lock().unwrap().clone(),
            waiting_for_quota: state == State::Downloading && self.quota_wait.load(Ordering::Relaxed),
        }
    }
}

struct Inner {
    cfg: EngineConfig,
    store: Store,
    web: crate::web::Web,
    waiting_room: Arc<tokio::sync::Semaphore>,
    limiter: Arc<RateLimiter>,
    jobs: Mutex<HashMap<i64, Arc<Job>>>,
    progress_tx: broadcast::Sender<ProgressBatch>,
    events_tx: broadcast::Sender<JobEvent>,
    shutdown: CancellationToken,
    quota: Arc<Quota>,
    max_active_total: AtomicU32,
    adaptive: AtomicBool,
    slots: Mutex<Slots>,
    names: Mutex<Names>,
    pump_wake: Arc<tokio::sync::Notify>,
    wanted_seq: AtomicU64,
    /// Connections beyond each download's first one (which is always allowed).
    extra_conns: Arc<tokio::sync::Semaphore>,
    flushes: Arc<tokio::sync::Semaphore>,
    /// FFmpeg for joining video and audio (None = look next to Falcon and on PATH).
    ffmpeg_path: Mutex<Option<PathBuf>>,
    proxies: crate::net::ProxyResolver,
    scan: Mutex<crate::scan::ScanConfig>,
    schedule_tx: broadcast::Sender<crate::schedule::ScheduleEvent>,
    grabber_tx: broadcast::Sender<grabber_run::GrabberEvent>,
    grabbing: Mutex<HashMap<i64, CancellationToken>>,
    /// Schedules that started their queue and haven't seen it finish yet.
    armed: Mutex<std::collections::HashSet<i64>>,
    /// Schedules whose finished files are being checked for changes right now.
    syncing: Mutex<std::collections::HashSet<i64>>,
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
}

/// Is the finished file of this download where it belongs?
fn is_in_place(store: &Store, rec: &DownloadRecord) -> bool {
    store.in_place(rec.id).unwrap_or(false)
        && rec.total.is_some()
        && !platform::long_path(&filename::part_path(Path::new(&rec.file_path))).exists()
        && std::fs::metadata(platform::long_path(Path::new(&rec.file_path))).is_ok_and(|m| m.is_file() && Some(m.len()) == rec.total)
}

/// Deletes what a removed download left: its partial file, and its finished file if it has one.
fn delete_files(path: &Path, finished: bool) -> Result<()> {
    let gone = |r: std::io::Result<()>| match r {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::Io(format!("Removed from the list, but the file couldn't be deleted: {e}"))),
        _ => Ok(()),
    };
    let part = gone(std::fs::remove_file(platform::long_path(&filename::part_path(path))));
    let work = gone(std::fs::remove_dir_all(platform::long_path(&media_run::work_dir(path))));
    let file = if finished { gone(std::fs::remove_file(platform::long_path(path))) } else { Ok(()) };
    part.and(work).and(file)
}

impl Engine {
    /// Opens the engine. Downloads that were running when the app last stopped
    /// (crash, power loss) come back as Paused with their saved progress.
    pub async fn open(cfg: EngineConfig) -> Result<Engine> {
        let store = match &cfg.db_path {
            Some(p) => Store::open(p)?,
            None => Store::open_in_memory()?,
        };
        let proxies = crate::net::ProxyResolver::new(cfg.proxy.clone());
        let web = crate::web::Web::new(&cfg.user_agent, cfg.connect_timeout, Some(proxies.clone()));
        let (progress_tx, _) = broadcast::channel(64);
        let (events_tx, _) = broadcast::channel(256);
        let inner = Arc::new(Inner {
            limiter: Arc::new(RateLimiter::new(cfg.speed_limit)),
            quota: Arc::new(Quota::new(cfg.hourly_quota)),
            max_active_total: AtomicU32::new(cfg.max_active_total),
            adaptive: AtomicBool::new(cfg.adaptive),
            slots: Mutex::new(Slots::default()),
            names: Mutex::new(Names::default()),
            pump_wake: Arc::default(),
            wanted_seq: AtomicU64::new(1),
            flushes: Arc::new(tokio::sync::Semaphore::new(MAX_FLUSHES)),
            extra_conns: Arc::new(tokio::sync::Semaphore::new((cfg.max_connections_total as usize).saturating_sub(HARD_MAX_RUNNING))),
            ffmpeg_path: Mutex::new(None),
            proxies,
            scan: Mutex::new(Default::default()),
            schedule_tx: broadcast::channel(64).0,
            grabber_tx: broadcast::channel(64).0,
            grabbing: Mutex::new(HashMap::new()),
            armed: Mutex::new(Default::default()),
            syncing: Mutex::new(Default::default()),
            cfg,
            store,
            web,
            waiting_room: media_run::waiting_room(),
            jobs: Mutex::new(HashMap::new()),
            progress_tx,
            events_tx,
            shutdown: CancellationToken::new(),
        });
        for mut rec in inner.store.all()? {
            if matches!(rec.state, State::Downloading | State::Verifying) || (rec.state == State::Queued && inner.cfg.start_paused) {
                rec.state = State::Paused;
                inner.store.set_state(rec.id, State::Paused, None)?;
            }
            // finished, but Falcon stopped before writing that down
            if !rec.state.is_finished() && rec.checksum.is_none() && is_in_place(&inner.store, &rec) {
                rec.state = State::Completed;
                inner.store.set_state(rec.id, State::Completed, None)?;
            }
            let segs = inner.store.segments(rec.id)?;
            if !rec.state.is_finished() {
                inner.names.lock().unwrap().claim(Path::new(&rec.file_path), rec.id);
            }
            inner.jobs.lock().unwrap().insert(rec.id, Arc::new(Job::new(&rec, segs)));
        }
        let e = Engine { inner };
        e.reload_queues()?;
        e.inner.slots.lock().unwrap().held = e.inner.cfg.hold;
        e.spawn_pump();
        e.spawn_reporter();
        e.spawn_backup();
        if e.inner.cfg.scheduler && !e.inner.cfg.start_paused {
            e.spawn_scheduler();
        }
        e.pump();
        Ok(e)
    }

    /// The settings are in place: what waits may start (after `EngineConfig::hold`).
    pub fn begin(&self) {
        self.inner.slots.lock().unwrap().held = false;
        self.pump();
    }

    /// A copy of the list once a day, a little after the start.
    fn spawn_backup(&self) {
        if self.inner.cfg.db_path.is_none() {
            return;
        }
        let weak = Arc::downgrade(&self.inner);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(120)).await;
            loop {
                let Some(store) = weak.upgrade().filter(|i| !i.shutdown.is_cancelled()).map(|i| i.store.clone()) else { return };
                // without a copy Falcon works as before; the next try is in an hour
                let _ = tokio::task::spawn_blocking(move || store.back_up()).await;
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
        });
    }

    pub fn store(&self) -> &Store {
        &self.inner.store
    }

    /// Receives batched progress (at most every `progress_interval`, only changed downloads).
    pub fn subscribe(&self) -> broadcast::Receiver<ProgressBatch> {
        self.inner.progress_tx.subscribe()
    }

    /// Receives one event each time a download stops (completed, failed, paused...).
    pub fn events(&self) -> broadcast::Receiver<JobEvent> {
        self.inner.events_tx.subscribe()
    }

    pub fn set_speed_limit(&self, bytes_per_sec: u64) {
        self.inner.limiter.set_rate(bytes_per_sec);
    }

    pub fn speed_limit(&self) -> u64 {
        self.inner.limiter.rate()
    }

    /// Sets one download's own speed limit (0 = none). Applies right away.
    pub fn set_download_speed_limit(&self, id: i64, bytes_per_sec: u64) -> Result<()> {
        if let Some(j) = self.job(id) {
            j.limiter.set_rate(bytes_per_sec);
        }
        self.inner.store.set_speed_limit(id, bytes_per_sec)
    }

    /// Sets the "bytes per hour" quota across all downloads (0 = none).
    pub fn set_hourly_quota(&self, bytes_per_hour: u64) {
        self.inner.quota.set_limit(bytes_per_hour);
    }

    pub fn quota_status(&self) -> QuotaStatus {
        self.inner.quota.status()
    }

    /// Adaptive connections on or off (applies to downloads that start after this).
    pub fn set_adaptive(&self, on: bool) {
        self.inner.adaptive.store(on, Ordering::Relaxed);
    }

    /// Most downloads running at once, across all queues (0 = only queue limits).
    pub fn set_max_active_total(&self, n: u32) {
        self.inner.max_active_total.store(n, Ordering::Relaxed);
        self.pump();
    }

    /// All stored downloads with their details (name, address, category, queue...).
    pub fn records(&self) -> Result<Vec<DownloadRecord>> {
        self.inner.store.all()
    }

    pub fn record(&self, id: i64) -> Result<Option<DownloadRecord>> {
        self.inner.store.get(id)
    }

    pub fn records_of(&self, ids: &[i64]) -> Result<Vec<DownloadRecord>> {
        self.inner.store.get_many(ids)
    }

    pub fn set_category(&self, id: i64, category: &str) -> Result<()> {
        self.inner.store.set_category(id, categories::by_key(category).key)
    }

    // ------------------------------------------------------------- queues

    pub fn queues(&self) -> Result<Vec<QueueRecord>> {
        self.inner.store.queues()
    }

    pub fn add_queue(&self, name: &str, max_active: u32) -> Result<i64> {
        let id = self.inner.store.add_queue(name, max_active)?;
        self.reload_queues()?;
        Ok(id)
    }

    /// Renames a queue, changes its limit, or starts/stops it.
    pub fn update_queue(&self, q: &QueueRecord) -> Result<()> {
        self.inner.store.update_queue(q)?;
        self.reload_queues()?;
        self.pump();
        Ok(())
    }

    /// Deletes a queue; its downloads move to the main queue.
    pub fn delete_queue(&self, id: i64) -> Result<()> {
        if id == 1 {
            return Ok(()); // the main queue stays
        }
        self.inner.store.delete_queue(id)?;
        self.reload_queues()?;
        self.reload_order()?;
        self.pump();
        Ok(())
    }

    /// Reads every download's queue and place in it again (after a change to many of them).
    fn reload_order(&self) -> Result<()> {
        for (id, queue, pos) in self.inner.store.queue_order()? {
            if let Some(j) = self.job(id) {
                j.queue_id.store(queue, Ordering::Relaxed);
                j.queue_pos.store(pos, Ordering::Relaxed);
                self.inner.slots.lock().unwrap().moved(id, queue);
            }
        }
        Ok(())
    }

    /// Moves a download to another queue (at its end).
    pub fn set_queue(&self, id: i64, queue_id: i64) -> Result<()> {
        let pos = self.inner.store.set_queue(id, queue_id)?;
        if let Some(j) = self.job(id) {
            j.queue_id.store(queue_id, Ordering::Relaxed);
            j.queue_pos.store(pos, Ordering::Relaxed);
            self.inner.slots.lock().unwrap().moved(id, queue_id);
        }
        self.pump();
        Ok(())
    }

    /// Sets the order of a queue (drag and drop): `ids` first, in that order.
    pub fn reorder_queue(&self, queue_id: i64, ids: &[i64]) -> Result<()> {
        self.inner.store.reorder_queue(queue_id, ids)?;
        self.reload_order()?;
        self.pump();
        Ok(())
    }

    pub fn list(&self) -> Vec<Progress> {
        let mut v: Vec<Progress> = self.inner.jobs.lock().unwrap().values().map(|j| j.progress()).collect();
        v.sort_by_key(|p| p.id);
        v
    }

    pub fn progress(&self, id: i64) -> Option<Progress> {
        self.job(id).map(|j| j.progress())
    }

    fn job(&self, id: i64) -> Option<Arc<Job>> {
        self.inner.jobs.lock().unwrap().get(&id).cloned()
    }

    fn source_for(&self, url: &str, headers: &[(String, String)]) -> Result<Source> {
        let u = url::Url::parse(url).map_err(|e| Error::Invalid(format!("bad address: {e}")))?;
        match u.scheme() {
            "http" | "https" => Ok(Source::Http(HttpSource { web: self.inner.web.clone(), url: url.to_string(), secrets: crate::web::Secrets::new(url, headers) })),
            "ftp" => Ok(Source::Ftp(crate::ftp::FtpSource { url: url.to_string(), login: crate::web::basic_login(headers), connect_timeout: self.inner.cfg.connect_timeout, answer_timeout: self.inner.cfg.read_timeout })),
            s => Err(Error::Invalid(format!("unsupported protocol: {s}"))),
        }
    }

    /// Probes the address without adding anything (for the "New download" dialog).
    pub async fn probe(&self, url: &str, headers: &[(String, String)]) -> Result<RemoteInfo> {
        self.inner.proxies.warm(url).await;
        let never = CancellationToken::new();
        match self.guarded(&never, self.source_for(url, headers)?.probe()).await {
            Err(Error::NeedsWindowsAuth(_)) => self.guarded(&never, self.winhttp_source(url, headers).probe()).await,
            r => r,
        }
    }

    /// The WinHTTP source for a site with Windows sign-in, through the same proxy as reqwest would use.
    fn winhttp_source(&self, url: &str, headers: &[(String, String)]) -> Source {
        Source::WinHttp(crate::winhttp::WinHttpSource {
            url: url.to_string(),
            secrets: crate::web::Secrets::new(url, headers),
            proxies: self.inner.proxies.clone(),
            user_agent: self.inner.cfg.user_agent.clone(),
            connect_timeout: self.inner.cfg.connect_timeout,
            read_timeout: self.inner.cfg.read_timeout,
        })
    }

    /// Virus scan when a download finishes.
    pub fn set_scan(&self, cfg: crate::scan::ScanConfig) {
        *self.inner.scan.lock().unwrap() = cfg;
    }

    /// The HTTP client, with the proxy settings, for things that aren't downloads (updates).
    pub fn web(&self) -> crate::web::Web {
        self.inner.web.clone()
    }

    /// Changes how Falcon connects (no proxy, Windows' settings, or your own proxies).
    pub fn set_proxy(&self, mode: crate::net::ProxyMode) {
        self.inner.proxies.set_mode(mode);
    }

    /// The proxy Falcon would use for an address (for the settings page), or None for direct.
    pub async fn proxy_for(&self, url: &str) -> Option<String> {
        self.inner.proxies.warm(url).await;
        url::Url::parse(url).ok().and_then(|u| self.inner.proxies.proxy_for(&u))
    }

    /// Where FFmpeg is (for joining video and audio); `None` = look next to Falcon and on PATH.
    pub fn set_ffmpeg_path(&self, p: Option<PathBuf>) {
        *self.inner.ffmpeg_path.lock().unwrap() = p;
    }

    pub fn ffmpeg(&self) -> Option<PathBuf> {
        crate::media::find_ffmpeg(self.inner.ffmpeg_path.lock().unwrap().as_deref())
    }

    pub async fn add(&self, mut req: AddRequest) -> Result<i64> {
        req.url = crate::web::take_login(&req.url, &mut req.headers)?;
        self.inner.proxies.warm(&req.url).await;
        let src = self.source_for(&req.url, &req.headers)?;
        let mut windows_auth = false;
        let info = if req.media.is_some() {
            let u = url::Url::parse(&req.url).map_err(|e| Error::Invalid(format!("bad address: {e}")))?;
            let mut name = filename::pick_filename(None, &u);
            if let Some(stem) = Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()) {
                name = format!("{stem}.mp4");
            }
            RemoteInfo { final_url: req.url.clone(), total: None, resumable: true, etag: None, last_modified: None, filename: name, content_type: Some("video/mp4".into()) }
        } else if req.defer_probe {
            let u = url::Url::parse(&req.url).map_err(|e| Error::Invalid(format!("bad address: {e}")))?;
            RemoteInfo { final_url: String::new(), total: None, resumable: false, etag: None, last_modified: None, filename: filename::pick_filename(None, &u), content_type: None }
        } else {
            let never = CancellationToken::new();
            match self.guarded(&never, src.probe()).await {
                Err(Error::NeedsWindowsAuth(_)) => {
                    windows_auth = true;
                    self.guarded(&never, self.winhttp_source(&req.url, &req.headers).probe()).await?
                }
                r => r?,
            }
        };
        let name = req.filename.as_deref().map(filename::sanitize).unwrap_or(info.filename.clone());
        let path = self.reserve_name(&req.dir, &name, NEW_JOB, true).await?;
        let conns = req.connections.unwrap_or(self.inner.cfg.default_connections).clamp(1, 32);
        let category = match &req.category {
            Some(c) => categories::by_key(c).key.to_string(),
            None => categories::classify(&name, info.content_type.as_deref(), &[]).to_string(),
        };
        let mut rec = DownloadRecord {
            id: 0,
            url: req.url.clone(),
            final_url: info.final_url.clone(),
            file_path: path.to_string_lossy().into_owned(),
            total: info.total,
            resumable: info.resumable,
            etag: info.etag.clone(),
            last_modified: info.last_modified.clone(),
            state: State::Queued,
            max_connections: conns,
            checksum: req.checksum.clone(),
            error: None,
            headers: req.headers.clone(),
            downloaded: 0,
            created_at: now_secs(),
            completed_at: None,
            category,
            queue_id: req.queue_id.unwrap_or(1),
            queue_pos: 0,
            speed_limit: req.speed_limit,
            media: req.media.as_ref().and_then(|m| serde_json::to_string(m).ok()),
        };
        rec.id = match self.inner.store.insert(&rec) {
            Ok((id, pos)) => {
                rec.queue_pos = pos;
                self.inner.names.lock().unwrap().claim(&path, id);
                id
            }
            Err(e) => {
                self.inner.names.lock().unwrap().release(&path, NEW_JOB);
                return Err(e);
            }
        };
        if windows_auth {
            self.inner.store.set_windows_auth(rec.id)?;
        }
        let job = Arc::new(Job::new(&rec, vec![]));
        self.inner.jobs.lock().unwrap().insert(rec.id, job);
        if req.start {
            self.start(rec.id)?;
        } else {
            self.pump();
        }
        Ok(rec.id)
    }

    /// A file name in `dir` that no file and no other download uses, reserved for download `id`.
    async fn reserve_name(&self, dir: &Path, name: &str, id: i64, create_dir: bool) -> Result<PathBuf> {
        let (inner, dir, name) = (self.inner.clone(), dir.to_path_buf(), name.to_string());
        // on a blocking thread: the folder may be on a slow or missing drive
        tokio::task::spawn_blocking(move || {
            if create_dir {
                std::fs::create_dir_all(platform::long_path(&dir)).map_err(Error::from_io)?;
            }
            Ok(inner.names.lock().unwrap().reserve(&dir, &name, id))
        })
        .await
        .map_err(|e| Error::Io(e.to_string()))?
    }

    /// Gives a download another file path, and frees the old name.
    fn set_path(&self, job: &Job, new: &Path) -> Result<()> {
        self.inner.store.set_file_path(job.id, &new.to_string_lossy())?;
        let old = std::mem::replace(&mut *job.file_path.lock().unwrap(), new.to_string_lossy().into_owned());
        if Path::new(&old) != new {
            self.inner.names.lock().unwrap().release(Path::new(&old), job.id);
        }
        Ok(())
    }

    /// Waits for `f`, but not longer than a server may stay silent, and not after a pause.
    async fn guarded<T>(&self, cancel: &CancellationToken, f: impl std::future::Future<Output = Result<T>>) -> Result<T> {
        let limit = self.inner.cfg.read_timeout + self.inner.cfg.connect_timeout;
        tokio::select! {
            _ = cancel.cancelled() => Err(Error::Cancelled),
            r = tokio::time::timeout(limit, f) => r.unwrap_or(Err(Error::Timeout)),
        }
    }

    async fn run_and_scan(&self, job: Arc<Job>, cancel: CancellationToken) -> Result<State> {
        let done = self.run(job.clone(), cancel).await?;
        let scan = self.inner.scan.lock().unwrap().clone();
        if done == State::Completed && scan.enabled {
            job.set_state(State::Verifying, None);
            let path = PathBuf::from(job.file_path.lock().unwrap().clone());
            let found = tokio::select! {
                _ = self.inner.shutdown.cancelled() => return Ok(done), // quitting: the file is complete
                r = crate::scan::scan(&scan, &path) => r,
            };
            if let crate::scan::ScanResult::Threat(msg) = found {
                return Err(Error::Invalid(msg));
            }
        }
        Ok(done)
    }

    /// Waits until the download stops and returns how it ended.
    pub async fn wait(&self, id: i64) -> Result<State> {
        let job = self.job(id).ok_or_else(|| Error::Invalid("no such download".into()))?;
        let mut rx = job.finished.subscribe();
        loop {
            if let Some(s) = *rx.borrow() {
                return Ok(s);
            }
            // A download waiting in its queue isn't finished: keep waiting until it runs and stops.
            let st = *job.state.lock().unwrap();
            if !job.running.load(Ordering::SeqCst) && st != State::Queued {
                return Ok(st);
            }
            if rx.changed().await.is_err() {
                return Ok(*job.state.lock().unwrap());
            }
        }
    }

    /// Removes a download, optionally deleting its file.
    pub async fn remove(&self, id: i64, delete_file: bool) -> Result<()> {
        if let Some(job) = self.job(id) {
            {
                let _life = job.life.lock().unwrap();
                job.removed.store(true, Ordering::SeqCst); // nothing can start it any more
            }
            self.pause(id).await?;
            self.inner.jobs.lock().unwrap().remove(&id);
            let p = PathBuf::from(job.file_path.lock().unwrap().clone());
            // only a file that Falcon put there: something else may have that name by now
            let ours = self.inner.store.in_place(id)?;
            self.inner.store.delete(id)?;
            let deleted = if delete_file {
                let p = p.clone();
                tokio::task::spawn_blocking(move || delete_files(&p, ours)).await.map_err(|e| Error::Io(e.to_string()))?
            } else {
                Ok(())
            };
            self.inner.names.lock().unwrap().release(&p, id);
            return deleted;
        }
        self.inner.store.delete(id)
    }

    /// Gives a stopped download a fresh address (expired links). The new address must
    /// serve the same file; then the download continues with the same parts.
    pub async fn refresh_url(&self, id: i64, new_url: &str) -> Result<()> {
        let rec = self.inner.store.get(id)?.ok_or_else(|| Error::Invalid("no such download".into()))?;
        self.pause(id).await?;
        // cookies and the like were given for the old address: they stay there
        let mut headers = crate::web::headers_after_move(&rec.headers, &rec.url, new_url);
        let new_url = &crate::web::take_login(new_url, &mut headers)?;
        let info = self.probe(new_url, &headers).await?;
        let v = Validator { etag: rec.etag.clone(), last_modified: rec.last_modified.clone(), total: rec.total };
        if v.conflicts_with(info.etag.as_deref(), info.last_modified.as_deref(), info.total) {
            return Err(Error::Invalid("That address serves a different file (size or version doesn't match).".into()));
        }
        self.inner.store.set_url(id, new_url, &headers)?;
        self.inner.store.update_remote(id, &info.final_url, rec.total.or(info.total), info.resumable, rec.etag.as_deref().or(info.etag.as_deref()), rec.last_modified.as_deref().or(info.last_modified.as_deref()))?;
        self.start(id)
    }

    fn spawn_reporter(&self) {
        let inner = Arc::downgrade(&self.inner);
        let interval = self.inner.cfg.progress_interval;
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(interval);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tick.tick().await;
                let Some(inner) = inner.upgrade() else { break };
                if inner.shutdown.is_cancelled() {
                    break;
                }
                if inner.progress_tx.receiver_count() == 0 {
                    continue; // nobody listening (e.g. window hidden in the tray): do no work
                }
                let items: Vec<Progress> = inner
                    .jobs
                    .lock()
                    .unwrap()
                    .values()
                    .filter(|j| j.running.load(Ordering::Relaxed) || j.dirty.swap(false, Ordering::Relaxed))
                    .map(|j| j.progress())
                    .collect();
                if !items.is_empty() {
                    let _ = inner.progress_tx.send(ProgressBatch { items });
                }
            }
        });
    }

    // ---------------------------------------------------------------- the job

    async fn run(&self, job: Arc<Job>, cancel: CancellationToken) -> Result<State> {
        let inner = &self.inner;
        let cfg = &inner.cfg;
        let mut rec = inner.store.get(job.id)?.ok_or_else(|| Error::Invalid("missing record".into()))?;
        if is_in_place(&inner.store, &rec) {
            // the file is complete already: Falcon stopped (or was paused) while finishing it
            job.downloaded.store(rec.total.unwrap_or(0), Ordering::Relaxed);
            if rec.media.is_some() {
                let _ = std::fs::remove_dir_all(platform::long_path(&media_run::work_dir(Path::new(&rec.file_path))));
            }
            return self.verify(&job, &cancel, &rec, PathBuf::from(&rec.file_path)).await;
        }
        inner.proxies.warm(&rec.url).await;
        if let Some(m) = rec.media.as_deref() {
            let spec: crate::media::MediaSpec = serde_json::from_str(m).map_err(|e| Error::Invalid(format!("bad video record: {e}")))?;
            return self.run_media(job, cancel, rec, spec).await;
        }
        let mut src = if inner.store.windows_auth(job.id).unwrap_or(false) { self.winhttp_source(&rec.url, &rec.headers) } else { self.source_for(&rec.url, &rec.headers)? };
        if rec.final_url.is_empty() {
            // added without a probe: find out now whether the site needs Windows sign-in
            if let Err(Error::NeedsWindowsAuth(_)) = self.guarded(&cancel, src.probe()).await {
                inner.store.set_windows_auth(job.id)?;
                src = self.winhttp_source(&rec.url, &rec.headers);
            }
        }
        if rec.final_url.is_empty() {
            // Added without a probe (batch / import): learn the file now, and take the server's name,
            // unless the download was given a name of its own.
            let info = self.guarded(&cancel, src.probe()).await?;
            let old = PathBuf::from(&rec.file_path);
            let dir = old.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
            let name = old.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let from_url = url::Url::parse(&rec.url).is_ok_and(|u| filename::is_numbered(&name, &filename::pick_filename(None, &u)));
            if from_url && !filename::is_numbered(&name, &info.filename) {
                let p = self.reserve_name(&dir, &info.filename, job.id, false).await?;
                self.set_path(&job, &p)?;
            }
            if rec.category == "general" {
                inner.store.set_category(job.id, categories::classify(&info.filename, info.content_type.as_deref(), &[]))?;
            }
            inner.store.update_remote(job.id, &info.final_url, info.total, info.resumable, info.etag.as_deref(), info.last_modified.as_deref())?;
            rec = inner.store.get(job.id)?.ok_or_else(|| Error::Invalid("missing record".into()))?;
            *job.total.lock().unwrap() = rec.total;
        }
        let final_path = PathBuf::from(&rec.file_path);
        let part = filename::part_path(&final_path);
        let mut segs = inner.store.segments(job.id)?;
        let boot = {
            let part = part.clone();
            // a sleeping drive may take seconds to answer
            tokio::task::spawn_blocking(move || platform::boot_id().filter(|_| platform::is_fixed_drive(&part))).await.ok().flatten()
        };
        if let Some(noted) = boot.as_deref().and_then(|b| inner.store.noted_progress(job.id, b).ok().flatten()) {
            // Falcon was ended the hard way, but the computer kept running, so the system has the data. It
            // must be on the drive before the list says so.
            if done_bytes(&noted) > done_bytes(&segs) {
                let path = platform::long_path(&part);
                let flushed = tokio::task::spawn_blocking(move || OpenOptions::new().write(true).open(path)?.sync_data()).await;
                if matches!(flushed, Ok(Ok(()))) {
                    segs = noted;
                }
            }
        }
        let has_progress = segs.iter().any(|s| s.pos > s.start);

        // Re-check the remote file before resuming.
        if has_progress {
            let info = self.guarded(&cancel, src.probe()).await?;
            let v = Validator { etag: rec.etag.clone(), last_modified: rec.last_modified.clone(), total: rec.total };
            if v.conflicts_with(info.etag.as_deref(), info.last_modified.as_deref(), info.total) {
                return Err(Error::RemoteChanged);
            }
            if !info.resumable || !rec.resumable {
                segs.clear(); // can't resume: start over
            }
            // The partial file always has the full size. Missing, cut short or grown: it isn't what the
            // saved progress describes, and filling the gap would put zeros in the finished file.
            if std::fs::metadata(platform::long_path(&part)).ok().map(|m| m.len()) != rec.total {
                segs.clear();
            }
            rec.resumable = info.resumable;
        }

        let resumable = rec.resumable && rec.total.is_some();
        if segs.is_empty() {
            let end = rec.total.unwrap_or(UNKNOWN_END);
            segs = vec![SegRecord { start: 0, end, pos: 0 }];
        }
        let remaining: u64 = segs.iter().map(|s| s.end.saturating_sub(s.pos)).filter(|&r| r != UNKNOWN_END).sum();
        let dir = final_path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        if rec.total.is_some() {
            if let Ok(free) = platform::available_space(&dir) {
                if free < remaining {
                    return Err(Error::DiskFull);
                }
            }
        }

        // Open (or create) the partial file and preallocate it.
        let fresh = segs.iter().all(|s| s.pos == s.start);
        if fresh && has_progress {
            // The list first: if Falcon ended between the two, the next start would take the emptied file
            // for finished parts.
            inner.store.save_segments(job.id, &segs)?;
        }
        let file = {
            let mut oo = OpenOptions::new();
            oo.read(true).write(true).create(true);
            if fresh || !resumable {
                oo.truncate(true);
            }
            oo.open(platform::long_path(&part)).map_err(Error::from_io)?
        };
        if let Some(t) = rec.total {
            if resumable && file.metadata().map(|m| m.len()).unwrap_or(0) != t {
                platform::preallocate(&file, t).map_err(Error::from_io)?;
            }
        }
        let file = Arc::new(file);

        {
            let mut js = job.segs.lock().unwrap();
            *js = segs.iter().map(|s| Seg { start: s.start, end: s.end, pos: s.pos, active: false, sample_pos: s.pos, speed: 0 }).collect();
        }
        job.downloaded.store(segs.iter().map(|s| s.pos - s.start).sum(), Ordering::Relaxed);
        *job.total.lock().unwrap() = rec.total;
        let mut saved = job.snapshot();
        inner.store.save_segments(job.id, &saved)?;
        let sparse = platform::is_sparse(&file);

        let validator = Arc::new(Validator { etag: rec.etag.clone(), last_modified: rec.last_modified.clone(), total: rec.total });
        let max_conns = if resumable { rec.max_connections.max(1) } else { 1 };
        // Adaptive mode starts with a few connections and grows while that raises the speed.
        let adaptive = inner.adaptive.load(Ordering::Relaxed);
        let mut target = if adaptive { max_conns.min(4) } else { max_conns };
        let ctx = Arc::new(WorkerCtx {
            src,
            file: file.clone(),
            job: job.clone(),
            limiter: inner.limiter.clone(),
            quota: inner.quota.clone(),
            validator,
            cancel: cancel.clone(),
            want_range: resumable,
            write_buffer: cfg.write_buffer,
            read_timeout: cfg.read_timeout,
            connect_timeout: cfg.connect_timeout,
            max_retries: cfg.max_retries,
            retry_base: cfg.retry_base,
            retry_max: cfg.retry_max,
        });

        let mut workers: JoinSet<(usize, Result<()>)> = JoinSet::new();
        let mut active = 0u32;
        let mut tick = tokio::time::interval(Duration::from_millis(250));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut last_checkpoint = Instant::now();
        let mut last_checkpoint_bytes = job.downloaded.load(Ordering::Relaxed);
        // a busy drive gets more time: flushing takes at most a tenth of it
        let mut flush_rest = Duration::ZERO;
        // progress being saved in the background, so that a slow drive doesn't hold up the connections
        let mut saving: Option<Saving> = None;
        let mut noting: Option<tokio::task::JoinHandle<()>> = None;
        let mut noted = saved.clone();
        let mut last_note = (last_checkpoint, last_checkpoint_bytes);
        let mut samples: Vec<(Instant, u64)> = vec![(Instant::now(), job.downloaded.load(Ordering::Relaxed))];
        // adaptive state
        let mut saturated = !adaptive;
        let mut level_started = Instant::now();
        let mut prev_level_speed: f64 = 0.0;
        let mut fatal: Option<Error> = None;
        let mut soft_failures = 0u32;
        let mut failed_at = job.downloaded.load(Ordering::Relaxed);

        loop {
            // Fill free connection slots.
            while fatal.is_none() && !cancel.is_cancelled() && active < target {
                // The first connection is always allowed; more only while Falcon's total allows.
                let permit = if active == 0 {
                    None
                } else {
                    match inner.extra_conns.clone().try_acquire_owned() {
                        Ok(p) => Some(p),
                        Err(_) => break,
                    }
                };
                match assign(&job, cfg.min_split, resumable, sparse) {
                    Some(idx) => {
                        let c = ctx.clone();
                        workers.spawn(async move {
                            let _permit = permit;
                            (idx, worker(c, idx).await)
                        });
                        active += 1;
                    }
                    None => break,
                }
            }
            job.connections.store(active as u64, Ordering::Relaxed);
            if active == 0 {
                break;
            }
            tokio::select! {
                Some(res) = workers.join_next() => {
                    active -= 1;
                    let (idx, r) = match res {
                        Ok(v) => v,
                        Err(e) => (usize::MAX, Err(Error::Io(format!("worker crashed: {e}")))),
                    };
                    if idx != usize::MAX {
                        job.segs.lock().unwrap()[idx].active = false;
                    }
                    match r {
                        Ok(()) => {}
                        Err(Error::Cancelled) => {}
                        Err(e @ (Error::LinkExpired(_) | Error::RemoteChanged | Error::DiskFull | Error::RangeNotHonoured | Error::Interrupted | Error::Io(_))) => {
                            if fatal.is_none() { fatal = Some(e); }
                            cancel.cancel();
                        }
                        Err(e) => {
                            // A connection gave up after its retries. If others are still working,
                            // carry on with fewer connections; its part goes back in the pool.
                            let d = job.downloaded.load(Ordering::Relaxed);
                            if d >= failed_at + 1024 * 1024 {
                                soft_failures = 0; // it does get somewhere
                            }
                            failed_at = d;
                            soft_failures += 1;
                            if active == 0 && self.has_work(&job) {
                                if soft_failures >= MAX_ROUNDS {
                                    fatal = Some(e);
                                    cancel.cancel();
                                }
                            } else {
                                target = target.saturating_sub(1).max(active.max(1));
                                saturated = true;
                            }
                        }
                    }
                }
                _ = tick.tick() => {
                    let now = Instant::now();
                    let d = job.downloaded.load(Ordering::Relaxed);
                    samples.push((now, d));
                    samples.retain(|(t, _)| now.duration_since(*t) <= Duration::from_secs(3));
                    let speed = window_speed(&samples, Duration::from_secs(2));
                    job.speed.store(speed as u64, Ordering::Relaxed);
                    {
                        // per-connection speed, smoothed (each tick is 250 ms)
                        let mut segs = job.segs.lock().unwrap();
                        for sg in segs.iter_mut() {
                            let inst = sg.pos.saturating_sub(sg.sample_pos) * 4;
                            sg.speed = if sg.active { (sg.speed * 3 + inst) / 4 } else { 0 };
                            sg.sample_pos = sg.pos;
                        }
                    }
                    job.dirty.store(true, Ordering::Relaxed);

                    // Adaptive connections: double while doubling keeps paying off.
                    // A level lasts 0.45 s; its speed is measured over the last 0.3 s, after new
                    // connections have warmed up. When doubling nearly doubled the speed (servers that
                    // cap each connection), the next step quadruples.
                    if !saturated && active >= target && now.duration_since(level_started) >= Duration::from_millis(450) {
                        let level_speed = window_speed(&samples, Duration::from_millis(300));
                        if target >= max_conns {
                            saturated = true;
                        } else if prev_level_speed <= 0.0 || level_speed >= prev_level_speed * 1.10 {
                            let factor = if prev_level_speed > 0.0 && level_speed >= prev_level_speed * 1.6 { 4 } else { 2 };
                            prev_level_speed = level_speed;
                            target = (target * factor).min(max_conns);
                            level_started = now;
                        } else {
                            saturated = true;
                        }
                    }

                    let since = now.duration_since(last_checkpoint);
                    let d = job.downloaded.load(Ordering::Relaxed);
                    if saving.is_none() && since >= flush_rest && (since >= cfg.checkpoint_interval || d >= last_checkpoint_bytes + CHECKPOINT_BYTES) {
                        last_checkpoint = now;
                        last_checkpoint_bytes = d;
                        saving = self.save_progress(&job, &file, &saved);
                    }
                    let due = now.duration_since(last_note.0) >= NOTE_INTERVAL || d >= last_note.1 + NOTE_BYTES;
                    if let Some(boot) = boot.as_ref().filter(|_| due && resumable && noting.as_ref().is_none_or(|n| n.is_finished())) {
                        last_note = (now, d);
                        let snap = job.snapshot();
                        if snap != noted && snap != saved {
                            noted = snap.clone();
                            let (store, id, boot) = (inner.store.clone(), job.id, boot.clone());
                            // only a shortcut for the next start: without it that one downloads a little more
                            noting = Some(tokio::task::spawn_blocking(move || drop(store.note_progress(id, &boot, &snap))));
                        }
                    }
                }
                r = async { saving.as_mut().expect("checked").await }, if saving.is_some() => {
                    saving = None;
                    match r.unwrap_or_else(|e| Err(Error::Io(e.to_string()))) {
                        Ok((snap, took)) => {
                            saved = snap;
                            flush_rest = (took * 10).min(Duration::from_secs(60));
                        }
                        Err(e) => {
                            if fatal.is_none() { fatal = Some(e); }
                            cancel.cancel();
                        }
                    }
                }
            }
        }

        // Make everything durable before deciding how we ended. The note isn't needed from here on, and must not
        // be there when the drive fails now.
        if let Some(n) = noting {
            let _ = n.await;
        }
        if boot.is_some() {
            let _ = inner.store.forget_progress(job.id);
        }
        if let Some(t) = saving {
            if let Ok(Ok((snap, _))) = t.await {
                saved = snap;
            }
        }
        if let Some(t) = self.save_progress(&job, &file, &saved) {
            let r = t.await.unwrap_or_else(|e| Err(Error::Io(e.to_string())));
            if fatal.is_none() {
                r?;
            }
        }
        if let Some(e) = fatal {
            return Err(e);
        }
        if cancel.is_cancelled() || self.has_work(&job) {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            return Err(Error::Network("connections stopped before the file was complete".into()));
        }

        // Finish: fix the size for unknown-length downloads, then rename into place.
        let written = job.downloaded.load(Ordering::Relaxed);
        if rec.total.is_none() {
            file.set_len(written).map_err(Error::from_io)?;
            *job.total.lock().unwrap() = Some(written);
            inner.store.update_remote(job.id, &rec.final_url, Some(written), false, rec.etag.as_deref(), rec.last_modified.as_deref())?;
        }
        drop(ctx);
        drop(file);
        let replace = inner.store.replace_file(job.id).unwrap_or(false);
        let final_path = if !replace && platform::long_path(&final_path).exists() {
            let p = self.reserve_name(final_path.parent().unwrap_or(Path::new(".")), &final_path.file_name().unwrap_or_default().to_string_lossy(), job.id, false).await?;
            self.set_path(&job, &p)?;
            p
        } else {
            final_path
        };
        self.put_in_place(&job, &part, &final_path, written).await?;
        platform::mark_downloaded(&final_path, &rec.final_url, rec.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("referer")).map(|(_, v)| v.as_str()));
        self.verify(&job, &cancel, &rec, final_path).await
    }

    /// Gives a complete file its real name (over an older one, when that is to be replaced).
    async fn put_in_place(&self, job: &Job, from: &Path, to: &Path, size: u64) -> Result<()> {
        self.inner.store.set_in_place(job.id, &to.to_string_lossy(), size)?;
        let (from, to) = (platform::long_path(from), platform::long_path(to));
        let moved = tokio::task::spawn_blocking(move || {
            // a virus scanner may hold a new file for a moment
            let mut tries = 0;
            loop {
                match std::fs::rename(&from, &to) {
                    Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && tries < 10 => {
                        tries += 1;
                        std::thread::sleep(Duration::from_millis(200));
                    }
                    r => return r,
                }
            }
        })
        .await
        .map_err(|e| Error::Io(e.to_string()))?;
        moved.map_err(|e| {
            let replace = self.inner.store.replace_file(job.id).unwrap_or(false);
            let _ = self.inner.store.start_over(job.id, replace);
            Error::from_io(e)
        })
    }

    async fn verify(&self, job: &Arc<Job>, cancel: &CancellationToken, rec: &DownloadRecord, path: PathBuf) -> Result<State> {
        if let Some((algo, expected)) = rec.checksum.clone() {
            job.set_state(State::Verifying, None);
            self.inner.store.set_state(job.id, State::Verifying, None)?;
            let stop = cancel.clone();
            let actual = tokio::task::spawn_blocking(move || checksum::hash_file_until(&path, algo, || stop.is_cancelled())).await.map_err(|e| Error::Io(e.to_string()))??;
            if !checksum::matches(&expected, &actual) {
                return Err(Error::Checksum { expected, actual });
            }
        }
        Ok(State::Completed)
    }

    fn has_work(&self, job: &Job) -> bool {
        job.segs.lock().unwrap().iter().any(|s| s.remaining() > 0)
    }

    /// Flushes the file, then saves how far it is. Order matters for crash safety: the stored progress
    /// is never ahead of the data. `None` when nothing changed since `saved`.
    fn save_progress(&self, job: &Job, file: &Arc<File>, saved: &[SegRecord]) -> Option<Saving> {
        let snap = job.snapshot();
        if snap == saved {
            return None;
        }
        let (file, store, gate, old, id) = (file.clone(), self.inner.store.clone(), self.inner.flushes.clone(), saved.to_vec(), job.id);
        Some(tokio::spawn(async move {
            let _turn = gate.acquire_owned().await;
            tokio::task::spawn_blocking(move || {
                let t = Instant::now();
                file.sync_data().map_err(Error::from_io)?;
                store.update_segments(id, &old, &snap)?;
                Ok((snap, t.elapsed()))
            })
            .await
            .map_err(|e| Error::Io(e.to_string()))?
        }))
    }
}

type Saving = tokio::task::JoinHandle<Result<(Vec<SegRecord>, Duration)>>;

/// Picks work for a free connection: an idle unfinished segment first, otherwise
/// split the largest remaining segment in half (dynamic segmentation).
fn assign(job: &Job, min_split: u64, resumable: bool, sparse: bool) -> Option<usize> {
    let mut segs = job.segs.lock().unwrap();
    if let Some((i, _)) = segs.iter().enumerate().filter(|(_, s)| !s.active && s.remaining() > 0).max_by_key(|(_, s)| s.remaining()) {
        segs[i].active = true;
        return Some(i);
    }
    if !resumable {
        return None;
    }
    let (i, s) = segs.iter().enumerate().filter(|(_, s)| s.active && s.end != UNKNOWN_END).max_by_key(|(_, s)| s.remaining())?;
    if s.remaining() < min_split.max(1) * 2 {
        return None;
    }
    let mut mid = s.pos + s.remaining() / 2;
    if !sparse {
        let written = segs.iter().map(|s| s.pos).max().unwrap_or(0);
        mid = mid.min(written.max(s.pos) + MAX_GAP);
    }
    let mid = mid - (mid % (64 * 1024)).min(mid - s.pos - 1); // align to 64 KiB when possible
    let old_end = s.end;
    segs[i].end = mid;
    segs.push(Seg { start: mid, end: old_end, pos: mid, active: true, sample_pos: mid, speed: 0 });
    Some(segs.len() - 1)
}

fn window_speed(samples: &[(Instant, u64)], window: Duration) -> f64 {
    let Some(&(t1, b1)) = samples.last() else { return 0.0 };
    let first = samples.iter().find(|(t, _)| t1.duration_since(*t) <= window).copied().unwrap_or((t1, b1));
    let dt = t1.duration_since(first.0).as_secs_f64();
    if dt <= 0.0 {
        0.0
    } else {
        (b1.saturating_sub(first.1)) as f64 / dt
    }
}

struct WorkerCtx {
    src: Source,
    file: Arc<File>,
    job: Arc<Job>,
    limiter: Arc<RateLimiter>,
    quota: Arc<Quota>,
    validator: Arc<Validator>,
    cancel: CancellationToken,
    want_range: bool,
    write_buffer: usize,
    read_timeout: Duration,
    connect_timeout: Duration,
    max_retries: u32,
    retry_base: Duration,
    retry_max: Duration,
}

/// Progress that proves a connection works: only then does the retry counter start over. (Resetting it
/// on any byte let a bad server cause endless retries.)
const MEANINGFUL_BYTES: u64 = 64 * 1024;
/// Connections that may give up in a row (each after its own retries) before the download stops.
const MAX_ROUNDS: u32 = 3;
/// How often a download that can't resume starts over from the beginning.
const MAX_RESTARTS: u32 = 3;

/// Writes `buf` at the segment's position, clamped to the segment's current end
/// (another connection may have taken the upper half meanwhile). Returns true when the segment is done.
/// `buf` is always empty afterwards, whatever happened: its bytes belong at the position they were
/// received for, so they must never survive into the next connection. The write runs on a blocking
/// thread, so a busy disk can't hold up everything else.
async fn commit(ctx: &WorkerCtx, idx: usize, buf: &mut Vec<u8>) -> Result<bool> {
    let (pos, end) = {
        let s = ctx.job.segs.lock().unwrap()[idx];
        (s.pos, s.end)
    };
    let n = (buf.len() as u64).min(end.saturating_sub(pos)) as usize;
    if n == 0 {
        buf.clear();
        return Ok(pos >= end);
    }
    let data = std::mem::take(buf);
    let file = ctx.file.clone();
    let (mut data, written) = tokio::task::spawn_blocking(move || {
        let r = platform::write_all_at(&file, &data[..n], pos);
        (data, r)
    })
    .await
    .map_err(|e| Error::Io(format!("writing failed: {e}")))?;
    data.clear();
    *buf = data;
    written.map_err(Error::from_io)?;
    let mut segs = ctx.job.segs.lock().unwrap();
    let s = &mut segs[idx];
    let new_pos = (pos + n as u64).min(s.end).max(s.pos);
    let added = new_pos - s.pos;
    s.pos = new_pos;
    let done = s.pos >= s.end;
    drop(segs);
    ctx.job.downloaded.fetch_add(added, Ordering::Relaxed);
    Ok(done)
}

/// Reads one connection's data into the file until the segment is done, the connection ends or the
/// download is cancelled. `received` counts the bytes that arrived.
async fn receive(ctx: &WorkerCtx, idx: usize, stream: &mut ByteStream, open_ended: bool, buf: &mut Vec<u8>, received: &mut u64) -> Result<()> {
    loop {
        let next = tokio::select! {
            _ = ctx.cancel.cancelled() => return Err(Error::Cancelled),
            n = tokio::time::timeout(ctx.read_timeout, stream.next()) => n,
        };
        let chunk = match next {
            Err(_) => return Err(Error::Timeout),
            Ok(Some(Err(e))) => return Err(e),
            Ok(Some(Ok(chunk))) => chunk,
            Ok(None) => {
                let done = commit(ctx, idx, buf).await?;
                if open_ended {
                    // unknown length: the stream ending is the end of the file
                    let mut segs = ctx.job.segs.lock().unwrap();
                    segs[idx].end = segs[idx].pos;
                    return Ok(());
                }
                return if done { Ok(()) } else { Err(Error::Network("connection closed early".into())) };
            }
        };
        *received += chunk.len() as u64;
        if ctx.quota.exhausted() {
            ctx.job.quota_wait.store(true, Ordering::Relaxed);
        }
        // these bytes are here already: keep them even when cancelled while pacing
        buf.extend_from_slice(&chunk);
        let paced = async {
            ctx.quota.acquire(chunk.len()).await;
            ctx.job.limiter.acquire(chunk.len()).await;
            ctx.limiter.acquire(chunk.len()).await;
        };
        tokio::select! {
            _ = ctx.cancel.cancelled() => return Err(Error::Cancelled),
            _ = paced => {}
        }
        ctx.job.quota_wait.store(false, Ordering::Relaxed);
        if buf.len() >= ctx.write_buffer && commit(ctx, idx, buf).await? {
            return Ok(());
        }
    }
}

async fn worker(ctx: Arc<WorkerCtx>, idx: usize) -> Result<()> {
    let mut attempt = 0u32;
    let mut restarts = 0u32;
    let mut buf: Vec<u8> = Vec::with_capacity(ctx.write_buffer + 128 * 1024);
    loop {
        if ctx.cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let (mut pos, end) = {
            let s = ctx.job.segs.lock().unwrap()[idx];
            (s.pos, s.end)
        };
        if pos >= end {
            return Ok(());
        }
        if pos > 0 && !ctx.want_range {
            // This server can't continue a file: start over from the first byte.
            restarts += 1;
            if restarts > MAX_RESTARTS {
                return Err(Error::Interrupted);
            }
            let mut segs = ctx.job.segs.lock().unwrap();
            segs[idx].pos = segs[idx].start;
            segs[idx].sample_pos = segs[idx].start;
            pos = segs[idx].pos;
            ctx.job.downloaded.store(0, Ordering::Relaxed);
        }
        let end_opt = if end == UNKNOWN_END { None } else { Some(end) };
        let opened = tokio::select! {
            _ = ctx.cancel.cancelled() => return Err(Error::Cancelled),
            r = tokio::time::timeout(ctx.read_timeout + ctx.connect_timeout, ctx.src.open(pos, end_opt, &ctx.validator, ctx.want_range && (pos > 0 || end_opt.is_some()))) => r.unwrap_or(Err(Error::Timeout)),
        };
        let since = Instant::now();
        let mut received = 0u64;
        let result = match opened {
            Ok((_, whole)) if whole && pos > 0 => Err(Error::RangeNotHonoured),
            Ok((mut stream, _)) => {
                let r = receive(&ctx, idx, &mut stream, end == UNKNOWN_END, &mut buf, &mut received).await;
                drop(stream);
                // However the connection ended, what arrived is written now, at the place it belongs.
                match (commit(&ctx, idx, &mut buf).await, r) {
                    (Err(e), _) => Err(e),
                    (Ok(true), Err(e)) if !matches!(e, Error::Cancelled) && end != UNKNOWN_END => Ok(()), // the last bytes were in the buffer
                    (Ok(_), r) => r,
                }
            }
            Err(e) => Err(e),
        };
        if received >= MEANINGFUL_BYTES || (received > 0 && since.elapsed() >= ctx.read_timeout.max(Duration::from_secs(30))) {
            attempt = 0;
        }
        match result {
            Ok(()) => return Ok(()),
            Err(e) if e.is_retryable() && attempt < ctx.max_retries => {
                attempt += 1;
                let base = ctx.retry_base.as_millis() as u64;
                let delay = (base.saturating_mul(1u64 << (attempt - 1).min(16))).min(ctx.retry_max.as_millis() as u64);
                let jitter = fastrand::u64(0..=delay / 4 + 1);
                tokio::select! {
                    _ = ctx.cancel.cancelled() => return Err(Error::Cancelled),
                    _ = tokio::time::sleep(Duration::from_millis(delay + jitter)) => {}
                }
            }
            Err(e) => return Err(e),
        }
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.shutdown.cancel();
        self.pump_wake.notify_one(); // lets the task that fills the slots end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(total: u64) -> Job {
        let rec = DownloadRecord {
            id: 1,
            url: String::new(),
            final_url: String::new(),
            file_path: String::new(),
            total: Some(total),
            resumable: true,
            etag: None,
            last_modified: None,
            state: State::Downloading,
            max_connections: 8,
            checksum: None,
            error: None,
            headers: vec![],
            downloaded: 0,
            created_at: 0,
            completed_at: None,
            category: String::new(),
            queue_id: 1,
            queue_pos: 1,
            speed_limit: 0,
            media: None,
        };
        Job::new(&rec, vec![SegRecord { start: 0, end: total, pos: 0 }])
    }

    #[test]
    fn parts_stay_close_together_on_drives_without_sparse_files() {
        for (sparse, far) in [(true, true), (false, false)] {
            let j = job(100 << 30);
            for _ in 0..8 {
                assign(&j, 1 << 20, true, sparse).unwrap();
            }
            let segs = j.snapshot();
            assert_eq!(segs.len(), 8);
            let furthest = segs.iter().map(|s| s.start).max().unwrap();
            assert_eq!(furthest > 8 * MAX_GAP, far, "furthest part starts at {furthest}");
            // together they still cover the file exactly once
            let mut sorted = segs.clone();
            sorted.sort_by_key(|s| s.start);
            assert_eq!(sorted[0].start, 0);
            assert_eq!(sorted.last().unwrap().end, 100 << 30);
            assert!(sorted.windows(2).all(|w| w[0].end == w[1].start));
        }
    }
}
