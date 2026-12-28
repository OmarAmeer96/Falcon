//! Streaming video downloads (HLS / DASH).
//!
//! Segments download in parallel and are appended to the track file in order as soon as they are
//! contiguous, so there is no slow merge pass at the end. A small state file next to each track
//! records how many segments are safely on disk, so a stopped download resumes where it left off.
//! FFmpeg (when available) then joins video and audio, copying the streams without re-encoding.

use super::*;
use crate::media::{self, MediaKind, MediaSpec, SegmentSpec, TrackPlan};
use crate::source::{parse_content_range, status_error};
use crate::web::{Secrets, Web};
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_RANGE, RANGE};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Default, Debug, Clone)]
struct TrackState {
    init_done: bool,
    appended: usize,
    len: u64,
    total_segments: usize,
}

struct Track {
    plan: TrackPlan,
    out: PathBuf,
    state_path: PathBuf,
}

/// For the size estimate: segments finished so far and their bytes.
#[derive(Default)]
struct Estimate {
    done_bytes: AtomicU64,
    done_count: AtomicU64,
    total_count: AtomicU64,
}

impl Estimate {
    fn total(&self) -> Option<u64> {
        let n = self.done_count.load(Ordering::Relaxed);
        let t = self.total_count.load(Ordering::Relaxed);
        if n == 0 || t == 0 {
            return None;
        }
        Some((self.done_bytes.load(Ordering::Relaxed) / n).saturating_mul(t))
    }
}

/// Segments wait in memory for their turn to be written, in all videos together at most this much;
/// beyond it they wait in files.
const WAITING_BYTES: usize = 64 << 20;

pub(super) fn waiting_room() -> Arc<tokio::sync::Semaphore> {
    Arc::new(tokio::sync::Semaphore::new(WAITING_BYTES))
}

/// A segment that is here but not yet in the track file.
enum Waiting {
    /// With the room it takes, given back when it is written.
    Memory(Vec<u8>, Option<tokio::sync::OwnedSemaphorePermit>),
    Disk { file: Arc<File>, path: PathBuf, len: u64 },
}

impl Waiting {
    fn len(&self) -> u64 {
        match self {
            Waiting::Memory(b, _) => b.len() as u64,
            Waiting::Disk { len, .. } => *len,
        }
    }

    async fn push(&mut self, chunk: &[u8], ctx: &SegCtx, spill: &Path) -> Result<()> {
        if let Waiting::Memory(b, permit) = self {
            if let Ok(more) = ctx.room.clone().try_acquire_many_owned(chunk.len() as u32) {
                match permit {
                    Some(p) => p.merge(more),
                    None => *permit = Some(more),
                }
                b.extend_from_slice(chunk);
                return Ok(());
            }
            // no room left: go on in a file
            let path = spill.to_path_buf();
            let start = std::mem::take(b);
            let len = start.len() as u64;
            let file = on_disk({
                let path = path.clone();
                move || {
                    let f = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(platform::long_path(&path))?;
                    platform::write_all_at(&f, &start, 0)?;
                    Ok(f)
                }
            })
            .await?;
            *self = Waiting::Disk { file: Arc::new(file), path, len };
        }
        if let Waiting::Disk { file, len, .. } = self {
            let (f, at, data) = (file.clone(), *len, chunk.to_vec());
            *len += data.len() as u64;
            on_disk(move || platform::write_all_at(&f, &data, at)).await?;
        }
        Ok(())
    }

    /// Writes the segment into the track at `at`.
    fn write_into(self, track: &File, at: u64) -> std::io::Result<()> {
        match self {
            Waiting::Memory(b, _permit) => platform::write_all_at(track, &b, at),
            Waiting::Disk { file, path, len } => {
                let mut buf = vec![0u8; 1 << 20];
                let mut done = 0u64;
                while done < len {
                    let n = ((len - done) as usize).min(buf.len());
                    platform::read_exact_at(&file, &mut buf[..n], done)?;
                    platform::write_all_at(track, &buf[..n], at + done)?;
                    done += n as u64;
                }
                drop(file);
                let _ = std::fs::remove_file(platform::long_path(&path)); // the work folder goes at the end anyway
                Ok(())
            }
        }
    }
}

/// File work, off the threads that serve connections.
async fn on_disk<T: Send + 'static>(f: impl FnOnce() -> std::io::Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| Error::Io(e.to_string()))?.map_err(Error::from_io)
}

struct SegCtx {
    room: Arc<tokio::sync::Semaphore>,
    web: Web,
    secrets: Secrets,
    job: Arc<Job>,
    limiter: Arc<RateLimiter>,
    quota: Arc<Quota>,
    extra_conns: Arc<tokio::sync::Semaphore>,
    cancel: CancellationToken,
    read_timeout: Duration,
    max_retries: u32,
    retry_base: Duration,
    retry_max: Duration,
}

/// Playlists are text: anything longer than this isn't one.
const MAX_PLAYLIST: usize = 32 << 20;

/// One segment, with retries. Bytes are counted in the job's progress as they arrive.
async fn fetch_segment(ctx: Arc<SegCtx>, seg: SegmentSpec, spill: PathBuf) -> Result<Waiting> {
    let mut attempt = 0u32;
    loop {
        let mut counted = 0u64;
        let r: Result<Waiting> = async {
            let mut extra = HeaderMap::new();
            // the bytes wanted, as [from, to) in what the server sends
            let (mut from, mut to) = (0u64, u64::MAX);
            if let Some((o, l)) = seg.range {
                let last = o.checked_add(l).and_then(|e| e.checked_sub(1)).ok_or_else(|| Error::Invalid("the video has a byte range that can't be right".into()))?;
                extra.insert(RANGE, HeaderValue::from_str(&format!("bytes={o}-{last}")).expect("digits"));
                (from, to) = (0, l);
            }
            let resp = tokio::select! {
                _ = ctx.cancel.cancelled() => return Err(Error::Cancelled),
                r = tokio::time::timeout(ctx.read_timeout, ctx.web.get(&seg.url, &ctx.secrets, &extra)) => r.map_err(|_| Error::Timeout)??,
            };
            let status = resp.status().as_u16();
            if !(200..300).contains(&status) {
                return Err(status_error(status));
            }
            if let Some((o, l)) = seg.range {
                if status == 206 {
                    let sent = resp.headers().get(CONTENT_RANGE).and_then(|v| v.to_str().ok()).and_then(parse_content_range);
                    if sent.map(|s| s.0) != Some(o) {
                        return Err(Error::RangeNotHonoured);
                    }
                } else {
                    // the server ignores ranges and sends the whole file: keep only our part
                    (from, to) = (o, o + l);
                }
            }
            let mut out = Waiting::Memory(Vec::new(), None);
            let mut at = 0u64; // position in what the server sends
            let mut stream = resp.bytes_stream();
            while at < to {
                let next = tokio::select! {
                    _ = ctx.cancel.cancelled() => return Err(Error::Cancelled),
                    n = tokio::time::timeout(ctx.read_timeout, stream.next()) => n,
                };
                let chunk = match next {
                    Err(_) => return Err(Error::Timeout),
                    Ok(None) => break,
                    Ok(Some(c)) => c?,
                };
                if ctx.quota.exhausted() {
                    ctx.job.quota_wait.store(true, Ordering::Relaxed);
                }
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
                let end = at + chunk.len() as u64;
                let (a, b) = (from.clamp(at, end), to.clamp(at, end));
                if a < b {
                    let part = &chunk[(a - at) as usize..(b - at) as usize];
                    out.push(part, &ctx, &spill).await?;
                    counted += part.len() as u64;
                    ctx.job.downloaded.fetch_add(part.len() as u64, Ordering::Relaxed);
                }
                at = end;
            }
            if seg.range.is_some_and(|(_, l)| out.len() != l) {
                return Err(Error::Network("the segment ended early".into()));
            }
            Ok(out)
        }
        .await;
        match r {
            Ok(b) => return Ok(b),
            Err(e) => {
                ctx.job.downloaded.fetch_sub(counted.min(ctx.job.downloaded.load(Ordering::Relaxed)), Ordering::Relaxed);
                if e.is_retryable() && attempt < ctx.max_retries {
                    attempt += 1;
                    let base = ctx.retry_base.as_millis() as u64;
                    let delay = (base.saturating_mul(1u64 << (attempt - 1).min(16))).min(ctx.retry_max.as_millis() as u64);
                    let jitter = fastrand::u64(0..=delay / 4 + 1);
                    tokio::select! {
                        _ = ctx.cancel.cancelled() => return Err(Error::Cancelled),
                        _ = tokio::time::sleep(Duration::from_millis(delay + jitter)) => {}
                    }
                    continue;
                }
                return Err(e);
            }
        }
    }
}

fn read_state(p: &Path) -> TrackState {
    std::fs::read(platform::long_path(p)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write_state(p: &Path, st: &TrackState) -> std::io::Result<()> {
    let tmp = p.with_extension("json.tmp");
    std::fs::write(platform::long_path(&tmp), serde_json::to_vec(st)?)?;
    std::fs::rename(platform::long_path(&tmp), platform::long_path(p))
}

/// The track file and how much of it is known to be good.
struct TrackFile {
    file: Arc<File>,
    st: TrackState,
    state_path: PathBuf,
    saved: Instant,
    unsaved: bool,
}

impl TrackFile {
    async fn open(t: &Track) -> Result<TrackFile> {
        let n = t.plan.segments.len();
        let (out, state_path) = (t.out.clone(), t.state_path.clone());
        on_disk(move || {
            let mut st = read_state(&state_path);
            let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(platform::long_path(&out))?;
            // the playlist changed, or the file is shorter than recorded: start the track over
            if st.total_segments != n || st.appended > n || file.metadata()?.len() < st.len {
                st = TrackState::default();
            }
            st.total_segments = n;
            // drop anything past the last segment recorded (one half written before a crash)
            file.set_len(st.len)?;
            Ok(TrackFile { file: Arc::new(file), st, state_path, saved: Instant::now(), unsaved: false })
        })
        .await
    }

    async fn append(&mut self, seg: Waiting) -> Result<u64> {
        let (f, at, len) = (self.file.clone(), self.st.len, seg.len());
        on_disk(move || seg.write_into(&f, at)).await?;
        self.st.len += len;
        self.unsaved = true;
        Ok(len)
    }

    /// Records the progress every few seconds, once the data is really on the disk.
    async fn save(&mut self, now: bool) -> Result<()> {
        if !self.unsaved || (!now && self.saved.elapsed() < Duration::from_secs(5)) {
            return Ok(());
        }
        let (f, p, st) = (self.file.clone(), self.state_path.clone(), self.st.clone());
        on_disk(move || {
            f.sync_data()?;
            write_state(&p, &st)
        })
        .await?;
        self.saved = Instant::now();
        self.unsaved = false;
        Ok(())
    }
}

async fn download_track(ctx: Arc<SegCtx>, t: &Track, parallel: usize, est: &Estimate) -> Result<()> {
    let mut tf = TrackFile::open(t).await?;
    let r = download_segments(ctx, t, parallel, est, &mut tf).await;
    // also when stopped: what is there needn't be downloaded again
    let saved = tf.save(true).await;
    r.and(saved)
}

async fn download_segments(ctx: Arc<SegCtx>, t: &Track, parallel: usize, est: &Estimate, tf: &mut TrackFile) -> Result<()> {
    let n = t.plan.segments.len();
    let spill = |i: usize| t.out.with_extension(format!("{i}.waiting"));
    if !tf.st.init_done {
        if let Some(init) = t.plan.init.clone() {
            let data = fetch_segment(ctx.clone(), init, t.out.with_extension("init.waiting")).await?;
            tf.append(data).await?;
        }
        tf.st.init_done = true;
        tf.unsaved = true;
    }

    let mut next = tf.st.appended;
    let mut pending: BTreeMap<usize, Waiting> = BTreeMap::new();
    let mut set: JoinSet<(usize, Result<Waiting>)> = JoinSet::new();
    let window = parallel * 3; // don't run too far ahead of the next segment to append
    loop {
        while set.len() < parallel && next < n && next < tf.st.appended + window {
            let permit = if set.is_empty() {
                None // one connection is always allowed
            } else {
                match ctx.extra_conns.clone().try_acquire_owned() {
                    Ok(p) => Some(p),
                    Err(_) => break,
                }
            };
            let c = ctx.clone();
            let seg = t.plan.segments[next].clone();
            let i = next;
            let spill = spill(i);
            set.spawn(async move {
                let _permit = permit;
                (i, fetch_segment(c, seg, spill).await)
            });
            next += 1;
        }
        if set.is_empty() {
            break;
        }
        let joined = tokio::select! {
            _ = ctx.cancel.cancelled() => return Err(Error::Cancelled),
            j = set.join_next() => j,
        };
        let Some(joined) = joined else { break };
        let (i, data) = joined.map_err(|e| Error::Io(format!("segment task failed: {e}")))?;
        pending.insert(i, data?); // on an error, dropping `set` stops the other segments
        while let Some(d) = pending.remove(&tf.st.appended) {
            let len = tf.append(d).await?;
            tf.st.appended += 1;
            est.done_bytes.fetch_add(len, Ordering::Relaxed);
            est.done_count.fetch_add(1, Ordering::Relaxed);
        }
        tf.save(false).await?;
    }
    if tf.st.appended < n {
        return Err(Error::Network("segments stopped before the video was complete".into()));
    }
    Ok(())
}

/// Where a track's file is after its work folder got another name.
fn in_folder(work: &Path, t: &Track) -> PathBuf {
    work.join(t.out.file_name().unwrap_or_default())
}

pub(super) fn work_dir(final_path: &Path) -> PathBuf {
    let name = final_path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "video".into());
    final_path.with_file_name(format!("{name}.falcon-media"))
}

/// Copying streams takes minutes even for a long film on a slow disk.
const FFMPEG_LIMIT: Duration = Duration::from_secs(3600);

/// Runs FFmpeg to copy the streams into one file (no re-encoding).
async fn ffmpeg_join(cancel: &CancellationToken, ffmpeg: &Path, inputs: &[&Path], any_ts: bool, out: &Path) -> Result<()> {
    let mut cmd = tokio::process::Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-y"]);
    for i in inputs {
        // the files come from a website: only plain audio and video, never something that makes
        // FFmpeg open other files or addresses (playlists, lists of files)
        cmd.args(["-protocol_whitelist", "file", "-format_whitelist", "mpegts,mov,aac,ac3,eac3,mp3"]);
        cmd.arg("-i").arg(i);
    }
    if inputs.len() == 2 {
        cmd.args(["-map", "0:v:0?", "-map", "1:a:0?"]);
    }
    cmd.args(["-c", "copy"]);
    if any_ts {
        cmd.args(["-bsf:a", "aac_adtstoasc"]);
    }
    cmd.args(["-movflags", "+faststart", "-f", "mp4"]).arg(out);
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.kill_on_drop(true);
    let output = tokio::select! {
        _ = cancel.cancelled() => return Err(Error::Cancelled),
        o = tokio::time::timeout(FFMPEG_LIMIT, cmd.output()) => o.map_err(|_| Error::Io("FFmpeg took too long to join the video".into()))?,
    };
    let output = output.map_err(|e| Error::Io(format!("couldn't run FFmpeg: {e}")))?;
    if !output.status.success() {
        let msg = String::from_utf8_lossy(&output.stderr);
        let line = msg.lines().last().unwrap_or("").trim();
        return Err(Error::Io(format!("FFmpeg couldn't join the video: {line}")));
    }
    Ok(())
}

impl Engine {
    pub(super) async fn run_media(&self, job: Arc<Job>, cancel: CancellationToken, rec: DownloadRecord, spec: MediaSpec) -> Result<State> {
        let inner = &self.inner;
        let cfg = &inner.cfg;
        // the page's cookies are for the address the video was added with, not for wherever its
        // playlists and segments are
        let secrets = Secrets::new(&rec.url, &rec.headers);
        let web = &inner.web;

        // What to download
        let (video, audio) = match spec.kind {
            MediaKind::Hls => {
                let text = self.guarded(&cancel, web.text(&spec.video, &secrets, MAX_PLAYLIST)).await?;
                let (v, _) = media::parse_hls_media(&spec.video, &text)?;
                let a = match &spec.audio {
                    Some(u) => Some(media::parse_hls_media(u, &self.guarded(&cancel, web.text(u, &secrets, MAX_PLAYLIST)).await?)?.0),
                    None => None,
                };
                (v, a)
            }
            MediaKind::Dash => {
                let text = self.guarded(&cancel, web.text(&spec.manifest_url, &secrets, MAX_PLAYLIST)).await?;
                let v = media::dash_plan(&spec.manifest_url, &text, &spec.video)?;
                let a = match &spec.audio {
                    Some(id) => Some(media::dash_plan(&spec.manifest_url, &text, id)?),
                    None => None,
                };
                (v, a)
            }
        };

        let final_path = PathBuf::from(&rec.file_path);
        let mut work = work_dir(&final_path);
        on_disk({
            let work = work.clone();
            move || {
                std::fs::create_dir_all(platform::long_path(&work))?;
                // left by a crash
                for f in std::fs::read_dir(platform::long_path(&work))?.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "waiting")) {
                    let _ = std::fs::remove_file(f.path());
                }
                Ok(())
            }
        })
        .await?;
        let mut tracks = vec![Track { out: work.join(format!("video.{}", video.container)), state_path: work.join("video.json"), plan: video }];
        if let Some(a) = audio {
            tracks.push(Track { out: work.join(format!("audio.{}", a.container)), state_path: work.join("audio.json"), plan: a });
        }

        // Progress so far
        let est = Arc::new(Estimate::default());
        let mut have = 0u64;
        for t in &tracks {
            let st = read_state(&t.state_path);
            est.total_count.fetch_add(t.plan.segments.len() as u64, Ordering::Relaxed);
            if st.total_segments == t.plan.segments.len() && st.appended <= st.total_segments {
                have += st.len;
                est.done_bytes.fetch_add(st.len, Ordering::Relaxed);
                est.done_count.fetch_add(st.appended as u64, Ordering::Relaxed);
            }
        }
        job.downloaded.store(have, Ordering::Relaxed);
        *job.total.lock().unwrap() = est.total();
        job.segs.lock().unwrap().clear();

        let parallel = rec.max_connections.clamp(1, 16) as usize;
        let ctx = Arc::new(SegCtx {
            room: inner.waiting_room.clone(),
            web: web.clone(),
            secrets,
            job: job.clone(),
            limiter: inner.limiter.clone(),
            quota: inner.quota.clone(),
            extra_conns: inner.extra_conns.clone(),
            cancel: cancel.clone(),
            read_timeout: cfg.read_timeout,
            max_retries: cfg.max_retries,
            retry_base: cfg.retry_base,
            retry_max: cfg.retry_max,
        });
        job.connections.store(parallel as u64, Ordering::Relaxed);

        let work_fut = {
            let ctx = ctx.clone();
            let est = est.clone();
            let tracks = &tracks;
            async move {
                for t in tracks {
                    download_track(ctx.clone(), t, parallel, &est).await?;
                }
                Ok::<(), Error>(())
            }
        };
        tokio::pin!(work_fut);
        let mut tick = tokio::time::interval(Duration::from_millis(250));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut samples: Vec<(Instant, u64)> = vec![(Instant::now(), have)];
        let mut ticks = 0u32;
        let mut stored = have;
        let res = loop {
            tokio::select! {
                r = &mut work_fut => break r,
                _ = tick.tick() => {
                    let now = Instant::now();
                    let d = job.downloaded.load(Ordering::Relaxed);
                    samples.push((now, d));
                    samples.retain(|(t, _)| now.duration_since(*t) <= Duration::from_secs(3));
                    job.speed.store(window_speed(&samples, Duration::from_secs(2)) as u64, Ordering::Relaxed);
                    let total = est.total().map(|t| t.max(d));
                    *job.total.lock().unwrap() = total;
                    job.dirty.store(true, Ordering::Relaxed);
                    ticks += 1;
                    // only for the list after a crash: the track's own state file is what counts
                    let safe = est.done_bytes.load(Ordering::Relaxed);
                    if ticks.is_multiple_of(20) && safe != stored {
                        let _ = inner.store.set_downloaded(job.id, safe, total);
                        stored = safe;
                    }
                }
            }
        };
        job.connections.store(0, Ordering::Relaxed);
        // what is safely on disk (in-flight segments are fetched again on resume)
        let on_disk = est.done_bytes.load(Ordering::Relaxed);
        job.downloaded.store(on_disk, Ordering::Relaxed);
        let _ = inner.store.set_downloaded(job.id, on_disk, est.total());
        res?;

        // Join the tracks into the final file.
        job.set_state(State::Verifying, None); // shown as "Finishing"
        let ffmpeg = media::find_ffmpeg(inner.ffmpeg_path.lock().unwrap().as_deref());
        let any_ts = tracks.iter().any(|t| t.plan.container == "ts");
        let single_mp4 = tracks.len() == 1 && !any_ts;
        let mut final_path = final_path;
        if single_mp4 || (tracks.len() == 1 && ffmpeg.is_none()) {
            // one track that plays as it is: just move it into place
            if any_ts {
                final_path.set_extension("ts");
            }
            (final_path, work) = self.free_path(&job, final_path, work).await?;
            self.finish_video(&job, &in_folder(&work, &tracks[0]), &final_path).await?;
        } else {
            let Some(ffmpeg) = ffmpeg else {
                return Err(Error::NeedsFfmpeg("The video and its sound are downloaded. Add FFmpeg in Settings > Browser, then resume to join them.".into()));
            };
            final_path.set_extension("mp4");
            (final_path, work) = self.free_path(&job, final_path, work).await?;
            let tmp = work.join("joined.mp4");
            let outs: Vec<PathBuf> = tracks.iter().map(|t| in_folder(&work, t)).collect();
            let inputs: Vec<&Path> = outs.iter().map(PathBuf::as_path).collect();
            ffmpeg_join(&cancel, &ffmpeg, &inputs, any_ts, &tmp).await?;
            self.finish_video(&job, &tmp, &final_path).await?;
        }
        let _ = std::fs::remove_dir_all(platform::long_path(&work));
        platform::mark_downloaded(&final_path, &spec.manifest_url, rec.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("referer")).map(|(_, v)| v.as_str()));
        Ok(State::Completed)
    }

    async fn finish_video(&self, job: &Job, from: &Path, to: &Path) -> Result<()> {
        let size = std::fs::metadata(platform::long_path(from)).map_err(Error::from_io)?.len();
        *job.total.lock().unwrap() = Some(size);
        job.downloaded.store(size, Ordering::Relaxed);
        self.put_in_place(job, from, to, size).await
    }

    /// The path itself if it's free, otherwise "name (2).ext"; reserved and recorded. The work folder
    /// goes along, so that a next try finds it under the video's new name.
    async fn free_path(&self, job: &Job, p: PathBuf, work: PathBuf) -> Result<(PathBuf, PathBuf)> {
        let p = self.reserve_name(p.parent().unwrap_or(Path::new(".")), &p.file_name().unwrap_or_default().to_string_lossy(), job.id, false).await?;
        let moved = work_dir(&p);
        if moved != work {
            let (from, to) = (platform::long_path(&work), platform::long_path(&moved));
            on_disk(move || {
                let _ = std::fs::remove_dir_all(&to); // left by a crash: the name is ours now
                std::fs::rename(from, to)
            })
            .await?;
        }
        self.set_path(job, &p)?;
        Ok((p, moved))
    }
}

impl Engine {
    /// Reads a playlist or manifest and lists its qualities (for the video dialog). A plain HLS
    /// media playlist comes back as one quality.
    pub async fn probe_media(&self, url: &str, headers: &[(String, String)]) -> Result<media::MediaInfo> {
        let text = self.guarded(&CancellationToken::new(), self.inner.web.text(url, &Secrets::new(url, headers), MAX_PLAYLIST)).await?;
        let t = text.trim_start();
        if t.starts_with("#EXTM3U") {
            if let Some(info) = media::parse_hls_master(url, &text)? {
                return Ok(info);
            }
            let (plan, duration) = media::parse_hls_media(url, &text)?;
            let _ = plan;
            return Ok(media::MediaInfo {
                kind: MediaKind::Hls,
                variants: vec![media::Variant { id: "v0".into(), bandwidth: 0, width: None, height: None, codecs: None, uri: url.to_string(), audio_group: None, name: None }],
                audio: vec![],
                duration_secs: Some(duration),
            });
        }
        if t.contains("<MPD") {
            return media::parse_dash(url, &text);
        }
        Err(Error::Invalid("this address isn't an HLS playlist or a DASH manifest".into()))
    }
}
