//! The download engine: dynamic segmentation, adaptive connections, crash-safe resume.

use crate::checksum;
use crate::error::{Error, Result};
use crate::filename;
use crate::categories;
use crate::limiter::{Quota, QuotaStatus, RateLimiter};
use crate::platform;
use crate::source::{header_map, ByteStream, HttpSource, RemoteInfo, Source, Validator};
use crate::store::{now_secs, DownloadRecord, HashAlgo, QueueRecord, SegRecord, State, Store};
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
mod zip_preview;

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
    /// Run the scheduler clock (tests drive it by hand with `scheduler_tick`).
    pub scheduler: bool,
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
            checkpoint_interval: Duration::from_secs(1),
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
            scheduler: true,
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
/// Also checkpoint after this much new data, so a crash on a fast link loses little.
const CHECKPOINT_BYTES: u64 = 16 << 20;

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
    queue_id: AtomicI64,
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
            queue_id: AtomicI64::new(rec.queue_id),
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
    client: reqwest::Client,
    limiter: Arc<RateLimiter>,
    jobs: Mutex<HashMap<i64, Arc<Job>>>,
    progress_tx: broadcast::Sender<ProgressBatch>,
    events_tx: broadcast::Sender<JobEvent>,
    shutdown: CancellationToken,
    quota: Arc<Quota>,
    max_active_total: AtomicU32,
    adaptive: AtomicBool,
    pump_lock: tokio::sync::Mutex<()>,
    /// FFmpeg for joining video and audio (None = look next to Falcon and on PATH).
    ffmpeg_path: Mutex<Option<PathBuf>>,
    proxies: crate::net::ProxyResolver,
    scan: Mutex<crate::scan::ScanConfig>,
    schedule_tx: broadcast::Sender<crate::schedule::ScheduleEvent>,
    grabber_tx: broadcast::Sender<grabber_run::GrabberEvent>,
    grabbing: Mutex<HashMap<i64, CancellationToken>>,
    /// Schedules that started their queue and haven't seen it finish yet.
    armed: Mutex<std::collections::HashSet<i64>>,
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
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
        let client = crate::source::build_client_with(&cfg.user_agent, cfg.connect_timeout, Some(proxies.clone()));
        let (progress_tx, _) = broadcast::channel(64);
        let (events_tx, _) = broadcast::channel(256);
        let inner = Arc::new(Inner {
            limiter: Arc::new(RateLimiter::new(cfg.speed_limit)),
            quota: Arc::new(Quota::new(cfg.hourly_quota)),
            max_active_total: AtomicU32::new(cfg.max_active_total),
            adaptive: AtomicBool::new(cfg.adaptive),
            pump_lock: tokio::sync::Mutex::new(()),
            ffmpeg_path: Mutex::new(None),
            proxies,
            scan: Mutex::new(Default::default()),
            schedule_tx: broadcast::channel(64).0,
            grabber_tx: broadcast::channel(64).0,
            grabbing: Mutex::new(HashMap::new()),
            armed: Mutex::new(Default::default()),
            cfg,
            store,
            client,
            jobs: Mutex::new(HashMap::new()),
            progress_tx,
            events_tx,
            shutdown: CancellationToken::new(),
        });
        for mut rec in inner.store.all()? {
            if matches!(rec.state, State::Downloading | State::Verifying) {
                rec.state = State::Paused;
                inner.store.set_state(rec.id, State::Paused, None)?;
            }
            let segs = inner.store.segments(rec.id)?;
            inner.jobs.lock().unwrap().insert(rec.id, Arc::new(Job::new(&rec, segs)));
        }
        let e = Engine { inner };
        e.spawn_reporter();
        if e.inner.cfg.scheduler {
            e.spawn_scheduler();
        }
        e.pump();
        Ok(e)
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

    pub fn set_category(&self, id: i64, category: &str) -> Result<()> {
        self.inner.store.set_category(id, categories::by_key(category).key)
    }

    // ------------------------------------------------------------- queues

    pub fn queues(&self) -> Result<Vec<QueueRecord>> {
        self.inner.store.queues()
    }

    pub fn add_queue(&self, name: &str, max_active: u32) -> Result<i64> {
        self.inner.store.add_queue(name, max_active)
    }

    /// Renames a queue, changes its limit, or starts/stops it.
    pub fn update_queue(&self, q: &QueueRecord) -> Result<()> {
        self.inner.store.update_queue(q)?;
        self.pump();
        Ok(())
    }

    /// Deletes a queue; its downloads move to the main queue.
    pub fn delete_queue(&self, id: i64) -> Result<()> {
        self.inner.store.delete_queue(id)?;
        for j in self.inner.jobs.lock().unwrap().values() {
            if j.queue_id.load(Ordering::Relaxed) == id {
                j.queue_id.store(1, Ordering::Relaxed);
            }
        }
        self.pump();
        Ok(())
    }

    /// Moves a download to another queue (at its end).
    pub fn set_queue(&self, id: i64, queue_id: i64) -> Result<()> {
        self.inner.store.set_queue(id, queue_id)?;
        if let Some(j) = self.job(id) {
            j.queue_id.store(queue_id, Ordering::Relaxed);
        }
        self.pump();
        Ok(())
    }

    /// Sets the order of a queue (drag and drop): `ids` first, in that order.
    pub fn reorder_queue(&self, queue_id: i64, ids: &[i64]) -> Result<()> {
        self.inner.store.reorder_queue(queue_id, ids)?;
        self.pump();
        Ok(())
    }

    /// Puts a stopped download back in its queue to wait for a free slot.
    pub fn enqueue(&self, id: i64) -> Result<()> {
        let job = self.job(id).ok_or_else(|| Error::Invalid("no such download".into()))?;
        if job.running.load(Ordering::SeqCst) || job.state.lock().unwrap().is_finished() {
            return Ok(());
        }
        job.finished.send_replace(None);
        job.set_state(State::Queued, None);
        self.inner.store.set_state(id, State::Queued, None)?;
        self.pump();
        Ok(())
    }

    /// Starts waiting downloads while their queues (and the overall limit) have free slots.
    pub fn pump(&self) {
        let eng = self.clone();
        tokio::spawn(async move {
            let _g = eng.inner.pump_lock.lock().await;
            if eng.inner.shutdown.is_cancelled() {
                return;
            }
            let Ok(queues) = eng.inner.store.queues() else { return };
            let Ok(records) = eng.inner.store.all() else { return };
            let jobs: Vec<Arc<Job>> = eng.inner.jobs.lock().unwrap().values().cloned().collect();
            let running_in = |qid: i64| jobs.iter().filter(|j| j.running.load(Ordering::SeqCst) && j.queue_id.load(Ordering::Relaxed) == qid).count() as u32;
            let mut total_running = jobs.iter().filter(|j| j.running.load(Ordering::SeqCst)).count() as u32;
            let total_max = eng.inner.max_active_total.load(Ordering::Relaxed);
            let mut waiting: Vec<&DownloadRecord> = records.iter().filter(|r| r.state == State::Queued).collect();
            waiting.sort_by_key(|r| (r.queue_pos, r.id));
            for q in queues.iter().filter(|q| q.running) {
                let mut running = running_in(q.id);
                for r in waiting.iter().filter(|r| r.queue_id == q.id) {
                    if (q.max_active > 0 && running >= q.max_active) || (total_max > 0 && total_running >= total_max) {
                        break;
                    }
                    if eng.start(r.id).is_ok() {
                        running += 1;
                        total_running += 1;
                    }
                }
            }
        });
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
            "http" | "https" => Ok(Source::Http(HttpSource { client: self.inner.client.clone(), url: url.to_string(), headers: header_map(headers), auth: Default::default() })),
            "ftp" => Ok(Source::Ftp(crate::ftp::FtpSource { url: url.to_string(), connect_timeout: self.inner.cfg.connect_timeout })),
            s => Err(Error::Invalid(format!("unsupported protocol: {s}"))),
        }
    }

    /// Probes the address without adding anything (for the "New download" dialog).
    pub async fn probe(&self, url: &str, headers: &[(String, String)]) -> Result<RemoteInfo> {
        self.inner.proxies.warm(url).await;
        match self.source_for(url, headers)?.probe().await {
            Err(Error::NeedsWindowsAuth(_)) => self.winhttp_source(url, headers).probe().await,
            r => r,
        }
    }

    /// The WinHTTP source for a site with Windows sign-in, through the same proxy as reqwest would use.
    fn winhttp_source(&self, url: &str, headers: &[(String, String)]) -> Source {
        let proxy = url::Url::parse(url)
            .ok()
            .and_then(|u| self.inner.proxies.proxy_for(&u))
            .and_then(|p| url::Url::parse(&p).ok())
            .filter(|p| p.scheme().starts_with("http"))
            .map(|p| format!("{}:{}", p.host_str().unwrap_or(""), p.port_or_known_default().unwrap_or(8080)));
        Source::WinHttp(crate::winhttp::WinHttpSource { url: url.to_string(), headers: headers.to_vec(), proxy, user_agent: self.inner.cfg.user_agent.clone() })
    }

    /// Virus scan when a download finishes.
    pub fn set_scan(&self, cfg: crate::scan::ScanConfig) {
        *self.inner.scan.lock().unwrap() = cfg;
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

    pub async fn add(&self, req: AddRequest) -> Result<i64> {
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
            match src.probe().await {
                Err(Error::NeedsWindowsAuth(_)) => {
                    windows_auth = true;
                    self.winhttp_source(&req.url, &req.headers).probe().await?
                }
                r => r?,
            }
        };
        std::fs::create_dir_all(platform::long_path(&req.dir)).map_err(Error::from_io)?;
        let name = req.filename.as_deref().map(filename::sanitize).unwrap_or(info.filename.clone());
        let path = self.free_name(&req.dir, &name, None);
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
        rec.id = self.inner.store.insert(&rec)?;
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

    /// A file name in `dir` that no file and no other download uses.
    fn free_name(&self, dir: &Path, name: &str, except: Option<i64>) -> PathBuf {
        let taken: std::collections::HashSet<PathBuf> = self
            .inner
            .jobs
            .lock()
            .unwrap()
            .values()
            .filter(|j| Some(j.id) != except && !j.state.lock().unwrap().is_finished())
            .map(|j| PathBuf::from(j.file_path.lock().unwrap().as_str()))
            .collect();
        filename::unique_path_avoiding(dir, name, |p| taken.contains(p))
    }

    /// Starts or resumes a download.
    pub fn start(&self, id: i64) -> Result<()> {
        let job = self.job(id).ok_or_else(|| Error::Invalid("no such download".into()))?;
        if job.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        if job.state.lock().unwrap().is_finished() {
            job.running.store(false, Ordering::SeqCst);
            return Ok(());
        }
        let token = self.inner.shutdown.child_token();
        *job.cancel.lock().unwrap() = token.clone();
        job.finished.send_replace(None);
        job.set_state(State::Downloading, None);
        let _ = self.inner.store.set_state(id, State::Downloading, None);
        let inner = self.inner.clone();
        let eng = self.clone();
        tokio::spawn(async move {
            let mut res = eng.run(job.clone(), token.clone()).await;
            if matches!(res, Ok(State::Completed)) {
                let scan = inner.scan.lock().unwrap().clone();
                if scan.enabled {
                    job.set_state(State::Verifying, None);
                    let path = PathBuf::from(job.file_path.lock().unwrap().clone());
                    if let crate::scan::ScanResult::Threat(msg) = crate::scan::scan(&scan, &path).await {
                        res = Err(Error::Invalid(msg));
                    }
                }
            }
            let eng = eng; // keep for the pump below
            let (state, err) = match res {
                Ok(s) => (s, None),
                Err(Error::Cancelled) => (State::Paused, None),
                Err(Error::LinkExpired(c)) => (State::NeedsNewAddress, Some(format!("The link stopped working (HTTP {c}). Give Falcon a fresh link to continue."))),
                Err(Error::RemoteChanged) => (State::RemoteChanged, Some("The file changed on the server since this download started.".into())),
                Err(Error::DiskFull) => (State::DiskFull, Some("The disk is full. Free some space and resume.".into())),
                Err(Error::Checksum { expected, actual }) => (State::ChecksumMismatch, Some(format!("Checksum mismatch: expected {expected}, got {actual}"))),
                Err(Error::NeedsFfmpeg(m)) => (State::Failed, Some(m)),
                Err(e) => (State::Failed, Some(e.to_string())),
            };
            job.speed.store(0, Ordering::Relaxed);
            job.connections.store(0, Ordering::Relaxed);
            job.set_state(state, err.clone());
            let _ = inner.store.set_state(job.id, state, err.as_deref());
            job.quota_wait.store(false, Ordering::Relaxed);
            job.running.store(false, Ordering::SeqCst);
            job.finished.send_replace(Some(state));
            let _ = inner.events_tx.send(JobEvent { id: job.id, state, file_path: job.file_path.lock().unwrap().clone(), error: err });
            eng.pump();
        });
        Ok(())
    }

    /// Pauses a download. Everything received so far is flushed and kept.
    pub async fn pause(&self, id: i64) -> Result<()> {
        if let Some(job) = self.job(id) {
            // a download waiting in a queue just leaves the queue
            if !job.running.load(Ordering::SeqCst) && *job.state.lock().unwrap() == State::Queued {
                job.set_state(State::Paused, None);
                self.inner.store.set_state(id, State::Paused, None)?;
                job.finished.send_replace(Some(State::Paused));
                return Ok(());
            }
            let token = job.cancel.lock().unwrap().clone();
            token.cancel();
            if job.running.load(Ordering::SeqCst) {
                let mut rx = job.finished.subscribe();
                while rx.borrow().is_none() {
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            }
        }
        Ok(())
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
        self.pause(id).await?;
        if let Some(job) = self.inner.jobs.lock().unwrap().remove(&id) {
            if delete_file {
                let p = PathBuf::from(job.file_path.lock().unwrap().clone());
                let _ = std::fs::remove_file(platform::long_path(&filename::part_path(&p)));
                let _ = std::fs::remove_file(platform::long_path(&p));
            }
        }
        self.inner.store.delete(id)
    }

    /// Gives a stopped download a fresh address (expired links). The new address must
    /// serve the same file; then the download continues with the same parts.
    pub async fn refresh_url(&self, id: i64, new_url: &str) -> Result<()> {
        let rec = self.inner.store.get(id)?.ok_or_else(|| Error::Invalid("no such download".into()))?;
        self.pause(id).await?;
        let info = self.source_for(new_url, &rec.headers)?.probe().await?;
        let v = Validator { etag: rec.etag.clone(), last_modified: rec.last_modified.clone(), total: rec.total };
        if v.conflicts_with(info.etag.as_deref(), info.last_modified.as_deref(), info.total) {
            return Err(Error::Invalid("That address serves a different file (size or version doesn't match).".into()));
        }
        self.inner.store.set_url(id, new_url)?;
        self.inner.store.update_remote(id, &info.final_url, rec.total.or(info.total), info.resumable, rec.etag.as_deref().or(info.etag.as_deref()), rec.last_modified.as_deref().or(info.last_modified.as_deref()))?;
        self.start(id)
    }

    /// Stops all downloads (flushing progress) — call before the app exits.
    pub async fn shutdown(&self) {
        let ids: Vec<i64> = self.inner.jobs.lock().unwrap().keys().copied().collect();
        for id in ids {
            let _ = self.pause(id).await;
        }
        self.inner.shutdown.cancel();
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
        inner.proxies.warm(&rec.url).await;
        if let Some(m) = rec.media.as_deref() {
            let spec: crate::media::MediaSpec = serde_json::from_str(m).map_err(|e| Error::Invalid(format!("bad video record: {e}")))?;
            return self.run_media(job, cancel, rec, spec).await;
        }
        let mut src = if inner.store.windows_auth(job.id).unwrap_or(false) { self.winhttp_source(&rec.url, &rec.headers) } else { self.source_for(&rec.url, &rec.headers)? };
        if rec.final_url.is_empty() {
            // added without a probe: find out now whether the site needs Windows sign-in
            if let Err(Error::NeedsWindowsAuth(_)) = src.probe().await {
                inner.store.set_windows_auth(job.id)?;
                src = self.winhttp_source(&rec.url, &rec.headers);
            }
        }
        if rec.final_url.is_empty() {
            // Added without a probe (batch / import): learn the file now, and take the server's name.
            let info = src.probe().await?;
            let old = PathBuf::from(&rec.file_path);
            let dir = old.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
            let from_url = old.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if info.filename != from_url {
                let p = self.free_name(&dir, &info.filename, Some(job.id));
                inner.store.set_file_path(job.id, &p.to_string_lossy())?;
                *job.file_path.lock().unwrap() = p.to_string_lossy().into_owned();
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
        let has_progress = segs.iter().any(|s| s.pos > s.start);

        // Re-check the remote file before resuming.
        if has_progress {
            let info = src.probe().await?;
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
        inner.store.save_segments(job.id, &job.snapshot())?;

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
        let mut samples: Vec<(Instant, u64)> = vec![(Instant::now(), job.downloaded.load(Ordering::Relaxed))];
        // adaptive state
        let mut saturated = !adaptive;
        let mut level_started = Instant::now();
        let mut prev_level_speed: f64 = 0.0;
        let mut fatal: Option<Error> = None;
        let mut soft_failures = 0u32;

        loop {
            // Fill free connection slots.
            while fatal.is_none() && !cancel.is_cancelled() && active < target {
                match self.assign(&job, cfg.min_split, resumable) {
                    Some(idx) => {
                        let c = ctx.clone();
                        workers.spawn(async move { (idx, worker(c, idx).await) });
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
                            soft_failures += 1;
                            if active == 0 && self.has_work(&job) {
                                if soft_failures > cfg.max_retries {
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

                    // Save progress every interval, or sooner when a lot of data arrived (fast links).
                    if now.duration_since(last_checkpoint) >= cfg.checkpoint_interval || d.saturating_sub(last_checkpoint_bytes) >= CHECKPOINT_BYTES {
                        last_checkpoint = now;
                        last_checkpoint_bytes = d;
                        checkpoint(&inner.store, &job, &file).await?;
                    }
                }
            }
        }

        // Make everything durable before deciding how we ended.
        checkpoint(&inner.store, &job, &file).await?;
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
        if inner.store.replace_file(job.id).unwrap_or(false) && platform::long_path(&final_path).exists() {
            // periodic sync: the new copy replaces the old file now that it is complete
            std::fs::remove_file(platform::long_path(&final_path)).map_err(Error::from_io)?;
            inner.store.clear_replace_file(job.id)?;
        }
        let final_path = if platform::long_path(&final_path).exists() {
            let p = filename::unique_path(final_path.parent().unwrap_or(Path::new(".")), &final_path.file_name().unwrap_or_default().to_string_lossy());
            inner.store.set_file_path(job.id, &p.to_string_lossy())?;
            *job.file_path.lock().unwrap() = p.to_string_lossy().into_owned();
            p
        } else {
            final_path
        };
        std::fs::rename(platform::long_path(&part), platform::long_path(&final_path)).map_err(Error::from_io)?;
        platform::mark_downloaded(&final_path, &rec.final_url, rec.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("referer")).map(|(_, v)| v.as_str()));

        if let Some((algo, expected)) = rec.checksum.clone() {
            job.set_state(State::Verifying, None);
            inner.store.set_state(job.id, State::Verifying, None)?;
            let p = final_path.clone();
            let actual = tokio::task::spawn_blocking(move || checksum::hash_file(&p, algo)).await.map_err(|e| Error::Io(e.to_string()))??;
            if !checksum::matches(&expected, &actual) {
                return Err(Error::Checksum { expected, actual });
            }
        }
        Ok(State::Completed)
    }

    fn has_work(&self, job: &Job) -> bool {
        job.segs.lock().unwrap().iter().any(|s| s.remaining() > 0)
    }

    /// Picks work for a free connection: an idle unfinished segment first, otherwise
    /// split the largest remaining segment in half (dynamic segmentation).
    fn assign(&self, job: &Job, min_split: u64, resumable: bool) -> Option<usize> {
        let mut segs = job.segs.lock().unwrap();
        if let Some((i, _)) = segs.iter().enumerate().filter(|(_, s)| !s.active && s.remaining() > 0).max_by_key(|(_, s)| s.remaining()) {
            segs[i].active = true;
            return Some(i);
        }
        if !resumable {
            return None;
        }
        let (i, s) = segs.iter().enumerate().filter(|(_, s)| s.active && s.end != UNKNOWN_END).max_by_key(|(_, s)| s.remaining())?;
        if s.remaining() < min_split * 2 {
            return None;
        }
        let mid = s.pos + s.remaining() / 2;
        let mid = mid - (mid % (64 * 1024)).min(mid - s.pos - 1); // align to 64 KiB when possible
        let old_end = s.end;
        segs[i].end = mid;
        segs.push(Seg { start: mid, end: old_end, pos: mid, active: true, sample_pos: mid, speed: 0 });
        Some(segs.len() - 1)
    }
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

/// Flush data to disk, then save progress. Order matters for crash safety.
async fn checkpoint(store: &Store, job: &Job, file: &Arc<File>) -> Result<()> {
    let snap = job.snapshot();
    let f = file.clone();
    tokio::task::spawn_blocking(move || f.sync_data()).await.map_err(|e| Error::Io(e.to_string()))?.map_err(Error::from_io)?;
    let store = store.clone();
    let id = job.id;
    tokio::task::spawn_blocking(move || store.save_segments(id, &snap)).await.map_err(|e| Error::Io(e.to_string()))??;
    Ok(())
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
