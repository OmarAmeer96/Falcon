//! Streaming video downloads (HLS / DASH).
//!
//! Segments download in parallel and are appended to the track file in order as soon as they are
//! contiguous, so there is no slow merge pass at the end. A small state file next to each track
//! records how many segments are safely on disk, so a stopped download resumes where it left off.
//! FFmpeg (when available) then joins video and audio, copying the streams without re-encoding.

use super::*;
use crate::media::{self, MediaKind, MediaSpec, SegmentSpec, TrackPlan};
use crate::source::status_error;
use reqwest::header::{HeaderMap, RANGE};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Default, Debug)]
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
        Some(self.done_bytes.load(Ordering::Relaxed) / n * t)
    }
}

struct SegCtx {
    client: reqwest::Client,
    headers: HeaderMap,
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

async fn fetch_text(client: &reqwest::Client, url: &str, headers: &HeaderMap) -> Result<String> {
    let resp = client.get(url).headers(headers.clone()).send().await?;
    let code = resp.status().as_u16();
    if !resp.status().is_success() {
        return Err(status_error(code));
    }
    let bytes = resp.bytes().await?;
    if bytes.len() > 32 << 20 {
        return Err(Error::Invalid("the playlist is too large".into()));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// One segment, with retries. Bytes are counted in the job's progress as they arrive.
async fn fetch_segment(ctx: Arc<SegCtx>, seg: SegmentSpec) -> Result<Vec<u8>> {
    let mut attempt = 0u32;
    loop {
        let mut counted = 0u64;
        let r: Result<Vec<u8>> = async {
            let mut rb = ctx.client.get(&seg.url).headers(ctx.headers.clone());
            if let Some((o, l)) = seg.range {
                rb = rb.header(RANGE, format!("bytes={}-{}", o, o + l.max(1) - 1));
            }
            let resp = tokio::select! {
                _ = ctx.cancel.cancelled() => return Err(Error::Cancelled),
                r = rb.send() => r?,
            };
            let status = resp.status().as_u16();
            if !(200..300).contains(&status) {
                return Err(status_error(status));
            }
            // A server that ignores the range sends the whole file: keep only our part.
            let slice = match (seg.range, status) {
                (Some((o, l)), 200) => Some((o as usize, l as usize)),
                _ => None,
            };
            let mut buf = Vec::with_capacity(resp.content_length().unwrap_or(0).min(64 << 20) as usize);
            let mut stream = resp.bytes_stream();
            loop {
                let next = tokio::select! {
                    _ = ctx.cancel.cancelled() => return Err(Error::Cancelled),
                    n = tokio::time::timeout(ctx.read_timeout, stream.next()) => n,
                };
                match next {
                    Err(_) => return Err(Error::Timeout),
                    Ok(None) => break,
                    Ok(Some(Err(e))) => return Err(Error::from(e)),
                    Ok(Some(Ok(chunk))) => {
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
                        buf.extend_from_slice(&chunk);
                        if slice.is_none() {
                            counted += chunk.len() as u64;
                            ctx.job.downloaded.fetch_add(chunk.len() as u64, Ordering::Relaxed);
                        }
                        if buf.len() > 512 << 20 {
                            return Err(Error::Invalid("a video segment is unexpectedly large".into()));
                        }
                    }
                }
            }
            if let Some((o, l)) = slice {
                if buf.len() < o + l {
                    return Err(Error::Network("the segment ended early".into()));
                }
                buf = buf[o..o + l].to_vec();
                counted += l as u64;
                ctx.job.downloaded.fetch_add(l as u64, Ordering::Relaxed);
            } else if let Some((_, l)) = seg.range {
                if (buf.len() as u64) < l {
                    return Err(Error::Network("the segment ended early".into()));
                }
            }
            Ok(buf)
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

fn write_state(p: &Path, st: &TrackState) -> Result<()> {
    let tmp = p.with_extension("json.tmp");
    std::fs::write(platform::long_path(&tmp), serde_json::to_vec(st).unwrap_or_default()).map_err(Error::from_io)?;
    std::fs::rename(platform::long_path(&tmp), platform::long_path(p)).map_err(Error::from_io)
}

async fn download_track(ctx: Arc<SegCtx>, t: &Track, parallel: usize, est: &Estimate) -> Result<()> {
    let n = t.plan.segments.len();
    let mut st = read_state(&t.state_path);
    if st.total_segments != n {
        st = TrackState::default(); // the playlist changed: start the track over
    }
    st.total_segments = n;
    let file = Arc::new(OpenOptions::new().read(true).write(true).create(true).truncate(false).open(platform::long_path(&t.out)).map_err(Error::from_io)?);
    // drop anything past the last segment we recorded (a segment half-appended before a crash)
    file.set_len(st.len).map_err(Error::from_io)?;

    let append = |file: &Arc<File>, data: Vec<u8>, at: u64| {
        let f = file.clone();
        async move { tokio::task::spawn_blocking(move || platform::write_all_at(&f, &data, at)).await.map_err(|e| Error::Io(e.to_string()))?.map_err(Error::from_io) }
    };

    if !st.init_done {
        if let Some(init) = t.plan.init.clone() {
            let data = fetch_segment(ctx.clone(), init).await?;
            let len = data.len() as u64;
            append(&file, data, st.len).await?;
            st.len += len;
        }
        st.init_done = true;
        write_state(&t.state_path, &st)?;
    }

    let mut next = st.appended;
    let mut pending: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    let mut set: JoinSet<(usize, Result<Vec<u8>>)> = JoinSet::new();
    let window = parallel * 3; // don't run too far ahead of the next segment to append
    loop {
        while set.len() < parallel && next < n && next < st.appended + window {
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
            set.spawn(async move {
                let _permit = permit;
                (i, fetch_segment(c, seg).await)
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
        let data = match data {
            Ok(d) => d,
            Err(e) => {
                set.abort_all();
                return Err(e);
            }
        };
        pending.insert(i, data);
        let mut wrote = false;
        while let Some(d) = pending.remove(&st.appended) {
            let len = d.len() as u64;
            append(&file, d, st.len).await?;
            st.len += len;
            st.appended += 1;
            est.done_bytes.fetch_add(len, Ordering::Relaxed);
            est.done_count.fetch_add(1, Ordering::Relaxed);
            wrote = true;
        }
        if wrote {
            let f = file.clone();
            tokio::task::spawn_blocking(move || f.sync_data()).await.map_err(|e| Error::Io(e.to_string()))?.map_err(Error::from_io)?;
            write_state(&t.state_path, &st)?;
        }
    }
    if st.appended < n {
        return Err(Error::Network("segments stopped before the video was complete".into()));
    }
    Ok(())
}

fn work_dir(final_path: &Path) -> PathBuf {
    let name = final_path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "video".into());
    final_path.with_file_name(format!("{name}.falcon-media"))
}

/// Runs FFmpeg to copy the streams into one file (no re-encoding).
async fn ffmpeg_join(ffmpeg: &Path, inputs: &[&Path], any_ts: bool, out: &Path) -> Result<()> {
    let mut cmd = tokio::process::Command::new(ffmpeg);
    cmd.arg("-hide_banner").arg("-loglevel").arg("error").arg("-y");
    for i in inputs {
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
    let output = cmd.output().await.map_err(|e| Error::Io(format!("couldn't run FFmpeg: {e}")))?;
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
        let headers = header_map(&rec.headers);
        let client = &inner.client;

        // What to download
        let (video, audio) = match spec.kind {
            MediaKind::Hls => {
                let text = self.guarded(&cancel, fetch_text(client, &spec.video, &headers)).await?;
                let (v, _) = media::parse_hls_media(&spec.video, &text)?;
                let a = match &spec.audio {
                    Some(u) => Some(media::parse_hls_media(u, &self.guarded(&cancel, fetch_text(client, u, &headers)).await?)?.0),
                    None => None,
                };
                (v, a)
            }
            MediaKind::Dash => {
                let text = self.guarded(&cancel, fetch_text(client, &spec.manifest_url, &headers)).await?;
                let v = media::dash_plan(&spec.manifest_url, &text, &spec.video)?;
                let a = match &spec.audio {
                    Some(id) => Some(media::dash_plan(&spec.manifest_url, &text, id)?),
                    None => None,
                };
                (v, a)
            }
        };

        let final_path = PathBuf::from(&rec.file_path);
        let work = work_dir(&final_path);
        std::fs::create_dir_all(platform::long_path(&work)).map_err(Error::from_io)?;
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
            if st.total_segments == t.plan.segments.len() {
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
            client: client.clone(),
            headers,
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
                    if ticks.is_multiple_of(4) {
                        let _ = inner.store.set_downloaded(job.id, est.done_bytes.load(Ordering::Relaxed), total);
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
            final_path = self.free_path(&job, final_path).await?;
            std::fs::rename(platform::long_path(&tracks[0].out), platform::long_path(&final_path)).map_err(Error::from_io)?;
        } else {
            let Some(ffmpeg) = ffmpeg else {
                return Err(Error::NeedsFfmpeg("The video and its sound are downloaded. Add FFmpeg in Settings > Browser, then resume to join them.".into()));
            };
            final_path.set_extension("mp4");
            final_path = self.free_path(&job, final_path).await?;
            let tmp = work.join("joined.mp4");
            let inputs: Vec<&Path> = tracks.iter().map(|t| t.out.as_path()).collect();
            ffmpeg_join(&ffmpeg, &inputs, any_ts, &tmp).await?;
            std::fs::rename(platform::long_path(&tmp), platform::long_path(&final_path)).map_err(Error::from_io)?;
        }
        let size = std::fs::metadata(platform::long_path(&final_path)).map(|m| m.len()).unwrap_or(on_disk);
        *job.total.lock().unwrap() = Some(size);
        job.downloaded.store(size, Ordering::Relaxed);
        inner.store.set_downloaded(job.id, size, Some(size))?;
        let _ = std::fs::remove_dir_all(platform::long_path(&work));
        platform::mark_downloaded(&final_path, &spec.manifest_url, rec.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("referer")).map(|(_, v)| v.as_str()));
        Ok(State::Completed)
    }

    /// The path itself if it's free, otherwise "name (2).ext"; reserved and recorded.
    async fn free_path(&self, job: &Job, p: PathBuf) -> Result<PathBuf> {
        let p = self.reserve_name(p.parent().unwrap_or(Path::new(".")), &p.file_name().unwrap_or_default().to_string_lossy(), job.id, false).await?;
        self.set_path(job, &p)?;
        Ok(p)
    }
}

impl Engine {
    /// Reads a playlist or manifest and lists its qualities (for the video dialog). A plain HLS
    /// media playlist comes back as one quality.
    pub async fn probe_media(&self, url: &str, headers: &[(String, String)]) -> Result<media::MediaInfo> {
        let h = header_map(headers);
        let text = self.guarded(&CancellationToken::new(), fetch_text(&self.inner.client, url, &h)).await?;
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
