//! Streaming video: HLS (`.m3u8`) and DASH (`.mpd`) playlists, without encryption.
//!
//! Falcon lists the qualities, downloads the chosen one segment by segment (several at once,
//! resumable), joins the segments, and merges video and audio with FFmpeg when it's available.
//! Encrypted or DRM-protected streams are refused: no DRM bypass.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Hls,
    Dash,
}

impl MediaKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            MediaKind::Hls => "hls",
            MediaKind::Dash => "dash",
        }
    }
    pub fn parse(s: &str) -> Option<MediaKind> {
        match s {
            "hls" => Some(MediaKind::Hls),
            "dash" => Some(MediaKind::Dash),
            _ => None,
        }
    }
}

/// One quality (HLS variant or DASH video representation), or an audio track.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    pub id: String,
    pub bandwidth: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub codecs: Option<String>,
    /// HLS: the playlist address. DASH: unused (segments come from the manifest).
    pub uri: String,
    /// HLS: the audio group this variant plays with.
    pub audio_group: Option<String>,
    /// Audio tracks: language / name.
    pub name: Option<String>,
}

impl Variant {
    /// "1080p · 5.2 Mbit/s"
    pub fn label(&self) -> String {
        let mbit = self.bandwidth as f64 / 1_000_000.0;
        match self.height {
            Some(h) => format!("{h}p · {mbit:.1} Mbit/s"),
            None => format!("{mbit:.1} Mbit/s"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MediaInfo {
    pub kind: MediaKind,
    /// Video qualities, best first.
    pub variants: Vec<Variant>,
    /// Separate audio tracks (DASH, or HLS audio groups with their own playlist).
    pub audio: Vec<Variant>,
    pub duration_secs: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SegmentSpec {
    pub url: String,
    /// (offset, length) for byte-range segments.
    pub range: Option<(u64, u64)>,
}

/// Everything needed to download one track.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackPlan {
    pub init: Option<SegmentSpec>,
    pub segments: Vec<SegmentSpec>,
    /// "ts" for MPEG-TS segments, "mp4" for fragmented MP4.
    pub container: String,
}

/// What to download for a streaming video, stored with the download.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MediaSpec {
    pub kind: MediaKind,
    /// The master playlist / manifest address.
    pub manifest_url: String,
    /// HLS: the chosen variant's playlist address (or the manifest itself for a media playlist).
    /// DASH: the video representation id.
    pub video: String,
    /// HLS: an audio playlist address; DASH: the audio representation id.
    pub audio: Option<String>,
}

/// Where FFmpeg is: the configured path, next to Falcon, or on PATH. A configured path of "-"
/// turns joining off (tests use it).
pub fn find_ffmpeg(configured: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    let exe = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    if configured == Some(std::path::Path::new("-")) {
        return None;
    }
    if let Some(p) = configured {
        if p.is_file() {
            return Some(p.to_path_buf());
        }
        let inside = p.join(exe);
        if inside.is_file() {
            return Some(inside);
        }
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())) {
        for p in [dir.join(exe), dir.join("ffmpeg").join(exe)] {
            if p.is_file() {
                return Some(p);
            }
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let p = std::path::PathBuf::from(local).join("Falcon").join("ffmpeg").join(exe);
        if p.is_file() {
            return Some(p);
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(exe)).find(|p| p.is_file())
}

pub fn resolve(base: &str, rel: &str) -> String {
    match url::Url::parse(base).and_then(|b| b.join(rel.trim())) {
        Ok(u) => u.to_string(),
        Err(_) => rel.trim().to_string(),
    }
}

// ---------------------------------------------------------------------------------- HLS

/// Parses `KEY=VALUE,KEY="quoted, value"` attribute lists.
fn attrs(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        let Some(eq) = rest.find('=') else { break };
        let key = rest[..eq].trim().trim_start_matches(',').trim().to_string();
        rest = &rest[eq + 1..];
        let value;
        if let Some(r) = rest.strip_prefix('"') {
            let end = r.find('"').unwrap_or(r.len());
            value = r[..end].to_string();
            rest = r.get(end + 1..).unwrap_or("");
        } else {
            let end = rest.find(',').unwrap_or(rest.len());
            value = rest[..end].to_string();
            rest = &rest[end..];
        }
        rest = rest.trim_start_matches(',');
        out.push((key.to_ascii_uppercase(), value));
    }
    out
}

fn attr<'a>(a: &'a [(String, String)], k: &str) -> Option<&'a str> {
    a.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str())
}

/// A master playlist lists variants; a media playlist lists segments. Returns `None` for media playlists.
pub fn parse_hls_master(base: &str, text: &str) -> Result<Option<MediaInfo>> {
    if !text.trim_start().starts_with("#EXTM3U") {
        return Err(Error::Invalid("not an HLS playlist".into()));
    }
    if !text.contains("#EXT-X-STREAM-INF") {
        return Ok(None);
    }
    if text.lines().filter_map(|l| l.trim().strip_prefix("#EXT-X-SESSION-KEY:")).any(|l| attr(&attrs(l), "METHOD").is_some_and(|m| m != "NONE")) {
        return Err(Error::Encrypted);
    }
    let mut variants = Vec::new();
    let mut audio = Vec::new();
    let mut pending: Option<Vec<(String, String)>> = None;
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            pending = Some(attrs(rest));
        } else if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA:") {
            let a = attrs(rest);
            if attr(&a, "TYPE") == Some("AUDIO") {
                if let Some(uri) = attr(&a, "URI") {
                    audio.push(Variant {
                        id: format!("{}:{}", attr(&a, "GROUP-ID").unwrap_or(""), attr(&a, "NAME").unwrap_or("")),
                        bandwidth: 0,
                        width: None,
                        height: None,
                        codecs: None,
                        uri: resolve(base, uri),
                        audio_group: attr(&a, "GROUP-ID").map(String::from),
                        name: attr(&a, "LANGUAGE").or(attr(&a, "NAME")).map(String::from),
                    });
                }
            }
        } else if !line.is_empty() && !line.starts_with('#') {
            if let Some(a) = pending.take() {
                let (w, h) = attr(&a, "RESOLUTION")
                    .and_then(|r| r.split_once('x'))
                    .map(|(w, h)| (w.parse().ok(), h.parse().ok()))
                    .unwrap_or((None, None));
                variants.push(Variant {
                    id: format!("v{}", variants.len()),
                    bandwidth: attr(&a, "BANDWIDTH").and_then(|b| b.parse().ok()).unwrap_or(0),
                    width: w,
                    height: h,
                    codecs: attr(&a, "CODECS").map(String::from),
                    uri: resolve(base, line),
                    audio_group: attr(&a, "AUDIO").map(String::from),
                    name: None,
                });
            }
        }
    }
    variants.sort_by(|a, b| b.height.unwrap_or(0).cmp(&a.height.unwrap_or(0)).then(b.bandwidth.cmp(&a.bandwidth)));
    Ok(Some(MediaInfo { kind: MediaKind::Hls, variants, audio, duration_secs: None }))
}

/// More segments than any real video has (about 9 days of 4-second segments).
const MAX_SEGMENTS: usize = 200_000;

fn too_many() -> Error {
    Error::Invalid("the video has too many segments".into())
}

/// Segments of an HLS media playlist. Refuses encrypted and live playlists.
pub fn parse_hls_media(base: &str, text: &str) -> Result<(TrackPlan, f64)> {
    if !text.trim_start().starts_with("#EXTM3U") {
        return Err(Error::Invalid("not an HLS playlist".into()));
    }
    let mut segs = Vec::new();
    let mut init = None;
    let mut duration = 0.0;
    let mut next_range: Option<(Option<u64>, u64)> = None;
    let mut last_end: u64 = 0;
    let mut ended = false;
    let mut container = "ts".to_string();
    let bad_range = || Error::Invalid("the playlist has a byte range that can't be right".into());
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("#EXT-X-KEY:") {
            let method = attr(&attrs(rest), "METHOD").unwrap_or("NONE").to_string();
            if method != "NONE" {
                return Err(Error::Encrypted);
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-MAP:") {
            let a = attrs(rest);
            if let Some(uri) = attr(&a, "URI") {
                let range = attr(&a, "BYTERANGE").and_then(parse_byterange).map(|(o, l)| (o.unwrap_or(0), l));
                if range.is_some_and(|(o, l)| l == 0 || o.checked_add(l).is_none()) {
                    return Err(bad_range());
                }
                init = Some(SegmentSpec { url: resolve(base, uri), range });
                container = "mp4".into();
            }
        } else if let Some(rest) = line.strip_prefix("#EXTINF:") {
            duration += rest.split(',').next().and_then(|d| d.trim().parse::<f64>().ok()).unwrap_or(0.0);
        } else if let Some(rest) = line.strip_prefix("#EXT-X-BYTERANGE:") {
            next_range = Some(parse_byterange(rest).ok_or_else(bad_range)?);
        } else if line == "#EXT-X-ENDLIST" || line.starts_with("#EXT-X-PLAYLIST-TYPE:VOD") {
            ended = true;
        } else if !line.is_empty() && !line.starts_with('#') {
            let range = match next_range.take() {
                Some((off, len)) => {
                    let o = off.unwrap_or(last_end);
                    last_end = o.checked_add(len).filter(|_| len > 0).ok_or_else(bad_range)?;
                    Some((o, len))
                }
                None => None,
            };
            if segs.len() >= MAX_SEGMENTS {
                return Err(too_many());
            }
            segs.push(SegmentSpec { url: resolve(base, line), range });
        }
    }
    if !ended {
        return Err(Error::Invalid("This is a live stream; Falcon downloads only finished videos.".into()));
    }
    if segs.is_empty() {
        return Err(Error::Invalid("the playlist has no segments".into()));
    }
    if init.is_none() && segs.iter().any(|s| s.url.split('?').next().unwrap_or("").ends_with(".m4s") || s.url.split('?').next().unwrap_or("").ends_with(".mp4")) {
        container = "mp4".into();
    }
    Ok((TrackPlan { init, segments: segs, container }, duration))
}

fn parse_byterange(s: &str) -> Option<(Option<u64>, u64)> {
    let (len, off) = match s.trim().split_once('@') {
        Some((l, o)) => (l, Some(o)),
        None => (s.trim(), None),
    };
    Some((off.and_then(|o| o.parse().ok()), len.parse().ok()?))
}

// --------------------------------------------------------------------------------- DASH

/// ISO 8601 durations like PT1H2M3.5S.
pub fn parse_iso_duration(s: &str) -> Option<f64> {
    let s = s.trim().strip_prefix('P')?;
    let (date, time) = s.split_once('T').unwrap_or((s, ""));
    let mut total = 0.0;
    let mut num = String::new();
    for c in date.chars() {
        if c.is_ascii_digit() || c == '.' {
            num.push(c);
        } else {
            let v: f64 = num.parse().ok()?;
            num.clear();
            total += match c {
                'Y' => v * 365.0 * 86400.0,
                'M' => v * 30.0 * 86400.0,
                'W' => v * 7.0 * 86400.0,
                'D' => v * 86400.0,
                _ => return None,
            };
        }
    }
    for c in time.chars() {
        if c.is_ascii_digit() || c == '.' {
            num.push(c);
        } else {
            let v: f64 = num.parse().ok()?;
            num.clear();
            total += match c {
                'H' => v * 3600.0,
                'M' => v * 60.0,
                'S' => v,
                _ => return None,
            };
        }
    }
    Some(total)
}

fn child<'a, 'i>(n: roxmltree::Node<'a, 'i>, name: &str) -> Option<roxmltree::Node<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == name)
}

fn children<'a, 'i>(n: roxmltree::Node<'a, 'i>, name: &'a str) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> + 'a {
    n.children().filter(move |c| c.is_element() && c.tag_name().name() == name)
}

/// Joins the BaseURL chain from the MPD down to this node.
fn base_url(mpd_url: &str, node: roxmltree::Node) -> String {
    let mut chain: Vec<String> = Vec::new();
    let mut cur = Some(node);
    while let Some(n) = cur {
        if let Some(b) = child(n, "BaseURL").and_then(|b| b.text()) {
            chain.push(b.trim().to_string());
        }
        cur = n.parent().filter(|p| p.is_element());
    }
    let mut base = mpd_url.to_string();
    for b in chain.iter().rev() {
        base = resolve(&base, b);
    }
    base
}

fn template_fill(t: &str, rep_id: &str, bandwidth: u64, number: u64, time: u64) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(start) = rest.find('$') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('$') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let token = &after[..end];
        let (name, fmt) = token.split_once('%').map(|(n, f)| (n, Some(f))).unwrap_or((token, None));
        let width = fmt.and_then(|f| f.trim_start_matches('0').trim_end_matches('d').parse::<usize>().ok()).unwrap_or(0).min(32);
        let value = match name {
            "" => "$".to_string(),
            "RepresentationID" => rep_id.to_string(),
            "Number" => format!("{number:0width$}"),
            "Bandwidth" => format!("{bandwidth:0width$}"),
            "Time" => format!("{time:0width$}"),
            other => format!("${other}$"),
        };
        out.push_str(&value);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

struct DashRep<'a, 'i> {
    period: usize,
    /// Seconds, when the manifest says.
    duration: Option<f64>,
    node: roxmltree::Node<'a, 'i>,
    set: roxmltree::Node<'a, 'i>,
    variant: Variant,
    is_audio: bool,
}

fn dash_reps<'a, 'i>(doc: &'a roxmltree::Document<'i>) -> Result<Vec<DashRep<'a, 'i>>> {
    let mpd = doc.root_element();
    if mpd.tag_name().name() != "MPD" {
        return Err(Error::Invalid("not a DASH manifest".into()));
    }
    if mpd.attribute("type") == Some("dynamic") {
        return Err(Error::Invalid("This is a live stream; Falcon downloads only finished videos.".into()));
    }
    if mpd.descendants().any(|n| n.is_element() && n.tag_name().name() == "ContentProtection") {
        return Err(Error::Encrypted);
    }
    // periods without a video or audio track (events, placeholders) don't count
    let periods: Vec<_> = children(mpd, "Period").filter(|p| p.descendants().any(|n| n.tag_name().name() == "Representation")).collect();
    if periods.is_empty() {
        return Err(Error::Invalid("the manifest has no video".into()));
    }
    let time = |n: roxmltree::Node, a: &str| n.attribute(a).and_then(parse_iso_duration);
    let whole = time(mpd, "mediaPresentationDuration");
    let sets = periods.iter().enumerate().flat_map(|(i, &p)| {
        let start = time(p, "start").unwrap_or(0.0);
        let end = periods.get(i + 1).and_then(|n| time(*n, "start")).or(whole);
        let duration = time(p, "duration").or(end.map(|e| (e - start).max(0.0)));
        children(p, "AdaptationSet").map(move |s| (i, duration, s))
    });
    let mut out = Vec::new();
    for (period, duration, set) in sets {
        let set_kind = set.attribute("contentType").or(set.attribute("mimeType")).unwrap_or("");
        for rep in children(set, "Representation") {
            let mime = rep.attribute("mimeType").unwrap_or(set_kind);
            let is_audio = mime.starts_with("audio") || set_kind.starts_with("audio");
            let is_video = mime.starts_with("video") || set_kind.starts_with("video") || rep.attribute("height").is_some();
            if !is_audio && !is_video {
                continue; // subtitles etc.
            }
            let num = |n: roxmltree::Node, a: &str| n.attribute(a).and_then(|v| v.parse::<u32>().ok());
            out.push(DashRep {
                period,
                duration,
                node: rep,
                set,
                is_audio,
                variant: Variant {
                    id: rep.attribute("id").unwrap_or("").to_string(),
                    bandwidth: rep.attribute("bandwidth").and_then(|b| b.parse().ok()).unwrap_or(0),
                    width: num(rep, "width").or(num(set, "width")),
                    height: num(rep, "height").or(num(set, "height")),
                    codecs: rep.attribute("codecs").or(set.attribute("codecs")).map(String::from),
                    uri: String::new(),
                    audio_group: None,
                    name: if is_audio { set.attribute("lang").map(String::from) } else { None },
                },
            });
        }
    }
    Ok(out)
}

pub fn parse_dash(mpd_url: &str, text: &str) -> Result<MediaInfo> {
    let doc = roxmltree::Document::parse(text).map_err(|e| Error::Invalid(format!("bad DASH manifest: {e}")))?;
    let reps = dash_reps(&doc)?;
    let duration = doc.root_element().attribute("mediaPresentationDuration").and_then(parse_iso_duration);
    let mut variants: Vec<Variant> = reps.iter().filter(|r| r.period == 0 && !r.is_audio).map(|r| r.variant.clone()).collect();
    let mut audio: Vec<Variant> = reps.iter().filter(|r| r.period == 0 && r.is_audio).map(|r| r.variant.clone()).collect();
    variants.sort_by(|a, b| b.height.unwrap_or(0).cmp(&a.height.unwrap_or(0)).then(b.bandwidth.cmp(&a.bandwidth)));
    audio.sort_by_key(|a| std::cmp::Reverse(a.bandwidth));
    let _ = mpd_url;
    Ok(MediaInfo { kind: MediaKind::Dash, variants, audio, duration_secs: duration })
}

/// The segments of one DASH representation, through all periods of the video.
pub fn dash_plan(mpd_url: &str, text: &str, rep_id: &str) -> Result<TrackPlan> {
    let doc = roxmltree::Document::parse(text).map_err(|e| Error::Invalid(format!("bad DASH manifest: {e}")))?;
    let reps = dash_reps(&doc)?;
    let last = reps.iter().map(|r| r.period).max().unwrap_or(0);
    let mut plan: Option<TrackPlan> = None;
    for period in 0..=last {
        // leaving a part out would give a shorter video that looks complete
        let in_parts = || Error::Invalid("This video is made of parts that Falcon can't join (like a film with advertisements in between).".into());
        let Some(r) = reps.iter().find(|r| r.period == period && r.variant.id == rep_id) else {
            return Err(if plan.is_none() { Error::Invalid(format!("no representation {rep_id}")) } else { in_parts() });
        };
        let part = rep_plan(mpd_url, r)?;
        match &mut plan {
            None => plan = Some(part),
            // with the same start-up part, or none needed (TS), the parts play as one
            Some(p) if p.init == part.init && p.container == part.container && (p.init.is_some() || p.container == "ts") => {
                p.segments.extend(part.segments);
                if p.segments.len() > MAX_SEGMENTS {
                    return Err(too_many());
                }
            }
            Some(_) => return Err(in_parts()),
        }
    }
    plan.ok_or_else(|| Error::Invalid(format!("no representation {rep_id}")))
}

fn rep_plan(mpd_url: &str, r: &DashRep) -> Result<TrackPlan> {
    let rep_id = r.variant.id.as_str();
    let base = base_url(mpd_url, r.node);
    let bw = r.variant.bandwidth;
    let duration = r.duration.unwrap_or(0.0);
    let container = if r.node.attribute("mimeType").or(r.set.attribute("mimeType")).unwrap_or("").contains("mp2t") { "ts" } else { "mp4" }.to_string();

    // SegmentTemplate on the representation wins over the adaptation set's
    let tmpl = child(r.node, "SegmentTemplate").or_else(|| child(r.set, "SegmentTemplate"));
    if let Some(t) = tmpl {
        let media = t.attribute("media").ok_or_else(|| Error::Invalid("SegmentTemplate without media".into()))?;
        let init = t.attribute("initialization").map(|i| SegmentSpec { url: resolve(&base, &template_fill(i, rep_id, bw, 0, 0)), range: None });
        let timescale: u64 = t.attribute("timescale").and_then(|v| v.parse().ok()).unwrap_or(1);
        let start_number: u64 = t.attribute("startNumber").and_then(|v| v.parse().ok()).unwrap_or(1);
        let mut segs = Vec::new();
        if let Some(tl) = child(t, "SegmentTimeline") {
            let mut time: u64 = 0;
            let mut number = start_number;
            for s in children(tl, "S") {
                if let Some(t0) = s.attribute("t").and_then(|v| v.parse().ok()) {
                    time = t0;
                }
                let d: u64 = s.attribute("d").and_then(|v| v.parse().ok()).ok_or_else(|| Error::Invalid("S without d".into()))?;
                let mut repeat: i64 = s.attribute("r").and_then(|v| v.parse().ok()).unwrap_or(0);
                if repeat < 0 {
                    // repeat until the end of the period
                    let total = (duration * timescale as f64) as u64;
                    repeat = (total.saturating_sub(time) / d.max(1)) as i64 - 1;
                }
                for _ in 0..=repeat {
                    segs.push(SegmentSpec { url: resolve(&base, &template_fill(media, rep_id, bw, number, time)), range: None });
                    time = time.saturating_add(d);
                    number = number.saturating_add(1);
                    if segs.len() > MAX_SEGMENTS {
                        return Err(too_many());
                    }
                }
            }
        } else {
            let d: f64 = t.attribute("duration").and_then(|v| v.parse().ok()).ok_or_else(|| Error::Invalid("SegmentTemplate without duration or timeline".into()))?;
            let count = ((duration * timescale as f64) / d).ceil() as u64;
            if count == 0 || count > MAX_SEGMENTS as u64 {
                return Err(Error::Invalid("can't work out the number of segments".into()));
            }
            for i in 0..count {
                let number = start_number.saturating_add(i);
                segs.push(SegmentSpec { url: resolve(&base, &template_fill(media, rep_id, bw, number, (i as f64 * d) as u64)), range: None });
            }
        }
        return Ok(TrackPlan { init, segments: segs, container });
    }
    if let Some(list) = child(r.node, "SegmentList").or_else(|| child(r.set, "SegmentList")) {
        let spec = |n: roxmltree::Node, url: &str, range: &str| -> Result<SegmentSpec> {
            let range = match n.attribute(range) {
                Some(r) => {
                    let ends = r.split_once('-').and_then(|(s, e)| Some((s.trim().parse::<u64>().ok()?, e.trim().parse::<u64>().ok()?)));
                    let len = ends.and_then(|(s, e)| e.checked_sub(s)?.checked_add(1).map(|l| (s, l)));
                    Some(len.ok_or_else(|| Error::Invalid("the manifest has a byte range that can't be right".into()))?)
                }
                None => None,
            };
            Ok(SegmentSpec { url: n.attribute(url).map(|u| resolve(&base, u)).unwrap_or_else(|| base.clone()), range })
        };
        let init = child(list, "Initialization").map(|i| spec(i, "sourceURL", "range")).transpose()?;
        let segs = children(list, "SegmentURL").take(MAX_SEGMENTS + 1).map(|s| spec(s, "media", "mediaRange")).collect::<Result<Vec<_>>>()?;
        if segs.len() > MAX_SEGMENTS {
            return Err(too_many());
        }
        if segs.is_empty() {
            return Err(Error::Invalid("the manifest has no segments".into()));
        }
        return Ok(TrackPlan { init, segments: segs, container });
    }
    // SegmentBase or just a BaseURL: the whole track is one file
    Ok(TrackPlan { init: None, segments: vec![SegmentSpec { url: base, range: None }], container })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MASTER: &str = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aud\",NAME=\"English\",LANGUAGE=\"en\",URI=\"audio/en.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,CODECS=\"avc1.4d401e,mp4a.40.2\"\nlow/index.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=5000000,RESOLUTION=1920x1080,AUDIO=\"aud\"\nhttps://cdn.test/hi/index.m3u8?token=1\n";

    #[test]
    fn hls_master_variants_best_first() {
        let m = parse_hls_master("https://site.test/v/master.m3u8", MASTER).unwrap().unwrap();
        assert_eq!(m.variants.len(), 2);
        assert_eq!(m.variants[0].height, Some(1080));
        assert_eq!(m.variants[0].uri, "https://cdn.test/hi/index.m3u8?token=1");
        assert_eq!(m.variants[0].audio_group.as_deref(), Some("aud"));
        assert_eq!(m.variants[1].uri, "https://site.test/v/low/index.m3u8");
        assert_eq!(m.variants[1].label(), "360p · 0.8 Mbit/s");
        assert_eq!(m.audio[0].uri, "https://site.test/v/audio/en.m3u8");
        assert!(parse_hls_master("https://x/", "#EXTM3U\n#EXTINF:4,\na.ts\n").unwrap().is_none());
    }

    #[test]
    fn hls_media_segments_and_refusals() {
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4.0,\nseg0.ts\n#EXTINF:3.5,\nseg1.ts\n#EXT-X-ENDLIST\n";
        let (plan, d) = parse_hls_media("https://s.test/a/index.m3u8", text).unwrap();
        assert_eq!(plan.segments.len(), 2);
        assert_eq!(plan.segments[1].url, "https://s.test/a/seg1.ts");
        assert_eq!(plan.container, "ts");
        assert!((d - 7.5).abs() < 1e-9);
        let enc = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\n#EXTINF:4,\na.ts\n#EXT-X-ENDLIST\n";
        assert!(matches!(parse_hls_media("https://s.test/", enc), Err(Error::Encrypted)));
        let live = "#EXTM3U\n#EXTINF:4,\na.ts\n";
        assert!(parse_hls_media("https://s.test/", live).is_err());
        let fmp4 = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXT-X-BYTERANGE:100@0\n#EXTINF:4,\nall.m4s\n#EXT-X-BYTERANGE:50\n#EXTINF:4,\nall.m4s\n#EXT-X-ENDLIST\n";
        let (p, _) = parse_hls_media("https://s.test/x/i.m3u8", fmp4).unwrap();
        assert_eq!(p.container, "mp4");
        assert_eq!(p.init.unwrap().url, "https://s.test/x/init.mp4");
        assert_eq!(p.segments[1].range, Some((100, 50)));
    }

    const MPD: &str = r#"<?xml version="1.0"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT0M10.0S">
  <BaseURL>https://cdn.test/movie/</BaseURL>
  <Period>
    <AdaptationSet contentType="video" mimeType="video/mp4">
      <SegmentTemplate timescale="1000" duration="4000" startNumber="1" initialization="$RepresentationID$/init.mp4" media="$RepresentationID$/seg-$Number%05d$.m4s"/>
      <Representation id="v720" bandwidth="2500000" width="1280" height="720" codecs="avc1.64001f"/>
      <Representation id="v1080" bandwidth="5000000" width="1920" height="1080"/>
    </AdaptationSet>
    <AdaptationSet contentType="audio" mimeType="audio/mp4" lang="ar">
      <Representation id="a1" bandwidth="128000">
        <SegmentTemplate timescale="48000" initialization="a/init.mp4" media="a/$Time$.m4s">
          <SegmentTimeline><S t="0" d="96000" r="2"/><S d="48000"/></SegmentTimeline>
        </SegmentTemplate>
      </Representation>
    </AdaptationSet>
  </Period>
</MPD>"#;

    #[test]
    fn dash_template_and_timeline() {
        let m = parse_dash("https://site.test/m.mpd", MPD).unwrap();
        assert_eq!(m.variants.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), vec!["v1080", "v720"]);
        assert_eq!(m.audio[0].name.as_deref(), Some("ar"));
        assert_eq!(m.duration_secs, Some(10.0));
        let v = dash_plan("https://site.test/m.mpd", MPD, "v720").unwrap();
        assert_eq!(v.init.unwrap().url, "https://cdn.test/movie/v720/init.mp4");
        assert_eq!(v.segments.len(), 3);
        assert_eq!(v.segments[2].url, "https://cdn.test/movie/v720/seg-00003.m4s");
        let a = dash_plan("https://site.test/m.mpd", MPD, "a1").unwrap();
        assert_eq!(a.segments.iter().map(|s| s.url.rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>(), vec!["0.m4s", "96000.m4s", "192000.m4s", "288000.m4s"]);
    }

    #[test]
    fn dash_refuses_drm_and_live() {
        let drm = MPD.replace("<Representation id=\"v720\"", "<ContentProtection schemeIdUri=\"urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed\"/><Representation id=\"v720\"");
        assert!(matches!(parse_dash("https://s.test/m.mpd", &drm), Err(Error::Encrypted)));
        let live = MPD.replace("type=\"static\"", "type=\"dynamic\"");
        assert!(parse_dash("https://s.test/m.mpd", &live).is_err());
        assert_eq!(parse_iso_duration("PT1H2M3.5S"), Some(3723.5));
    }

    /// Numbers a hostile playlist could use to break the arithmetic.
    #[test]
    fn impossible_ranges_are_refused() {
        let max = u64::MAX;
        for r in [format!("5@{max}"), format!("{max}@5"), "0@5".into(), "x@1".into()] {
            let t = format!("#EXTM3U\n#EXT-X-BYTERANGE:{r}\n#EXTINF:4,\na.ts\n#EXT-X-ENDLIST\n");
            assert!(parse_hls_media("https://s.test/", &t).is_err(), "{r}");
            let t = format!("#EXTM3U\n#EXT-X-MAP:URI=\"i\",BYTERANGE=\"{r}\"\n#EXTINF:4,\na.ts\n#EXT-X-ENDLIST\n");
            assert!(r.starts_with('x') || parse_hls_media("https://s.test/", &t).is_err(), "{r}");
        }
        let list = |r: &str| MPD.replace("<SegmentTemplate timescale=\"1000\" duration=\"4000\" startNumber=\"1\" initialization=\"$RepresentationID$/init.mp4\" media=\"$RepresentationID$/seg-$Number%05d$.m4s\"/>", &format!("<SegmentList><SegmentURL media=\"a\" mediaRange=\"{r}\"/></SegmentList>"));
        assert_eq!(dash_plan("https://s.test/", &list("5-9"), "v720").unwrap().segments[0].range, Some((5, 5)));
        for r in ["9-5", &format!("0-{max}"), "x"] {
            assert!(dash_plan("https://s.test/", &list(r), "v720").is_err(), "{r}");
        }
        // a key line with nothing after it, and a number padded to a billion digits
        assert!(parse_hls_master("https://x/", "#EXTM3U\n#EXT-X-SESSION-KEY\n#EXT-X-STREAM-INF:BANDWIDTH=1\na\n").unwrap().is_some());
        assert_eq!(template_fill("$Number%0999999999d$", "", 0, 7, 0).len(), 32);
    }

    #[test]
    fn dash_periods_are_all_there_or_refused() {
        let a = MPD.find("  <Period>").unwrap();
        let b = MPD.find("</MPD>").unwrap();
        let period = &MPD[a..b];
        let two = |second: &str| format!("{}{}{second}</MPD>", &MPD[..a], period.replace("<Period>", "<Period duration=\"PT10S\">"));
        let same = period.replace("<Period>", "<Period duration=\"PT8S\">").replace("startNumber=\"1\"", "startNumber=\"4\"");
        let v = dash_plan("https://s.test/m.mpd", &two(&same), "v720").unwrap();
        let names: Vec<_> = v.segments.iter().map(|s| s.url.rsplit('/').next().unwrap()).collect();
        assert_eq!(names, ["seg-00001.m4s", "seg-00002.m4s", "seg-00003.m4s", "seg-00004.m4s", "seg-00005.m4s"]);
        // an advertisement: another start-up part, or no such quality
        assert!(dash_plan("https://s.test/m.mpd", &two(&period.replace("/init.mp4", "/ad.mp4")), "v720").is_err());
        assert!(dash_plan("https://s.test/m.mpd", &two(&period.replace("v720", "v721")), "v720").is_err());
        // a period without any track changes nothing
        assert_eq!(dash_plan("https://s.test/m.mpd", &two("<Period id=\"end\"/>"), "v720").unwrap().segments.len(), 3);
    }
}
