//! Local fault-injecting HTTP server used by Falcon's tests and benchmarks.
//!
//! Content is generated from a seed, so files of any size (5 GB and more) can be
//! served without storing them. Behaviour is controlled with query parameters:
//!
//! | Param | Meaning |
//! |---|---|
//! | `size` | File size in bytes (default 1 MiB) |
//! | `seed` | Content seed (default 1) |
//! | `ranges=0` | Ignore `Range` and always send the whole file with 200 |
//! | `rate` | Per-connection speed cap in bytes/s |
//! | `latency_ms` | Delay before sending headers |
//! | `drop_after` | Cut every response after this many bytes (simulates drops) |
//! | `drop_first` | Only cut the first N responses (then serve normally) |
//! | `stall_after` | Send this many bytes, then keep the connection open and silent |
//! | `stall_first` | Only stall the first N responses (then serve normally) |
//! | `expire_after` | After this many requests for the same `token`, answer 403 |
//! | `token` | Key for `expire_after` / `change_after` counters |
//! | `change_after` | After this many requests for the same `token`, the file changes (new ETag, new content) |
//! | `etag=0` | Don't send ETag / Last-Modified |
//! | `nolength=1` | Stream without Content-Length (chunked) |
//! | `name` | Filename for Content-Disposition (UTF-8, sent as RFC 5987 `filename*`) |
//! | `max_conns` | Answer 503 when more than this many responses are in flight for the token |
//! | `need_cookie` | Answer 403 unless the `Cookie` header contains this text (browser hand-off tests) |
//! | `need_referer` | Answer 403 unless the `Referer` header starts with this text |
//! | `basic_user`, `basic_pass` | Ask for this Basic login (401 until the request carries it) |
//! | `/redirect?to=URL` | (a path, not a parameter) Sends the client on to another address |
//! | `auth=negotiate` | Ask for Windows sign-in (Negotiate / NTLM, checked with SSPI on Windows) |
//!
//! Streaming video playlists (segments are `/file/...` addresses, so every option above works on them):
//!
//! | Path | Meaning |
//! |---|---|
//! | `/hls/master.m3u8?segs=N&seg_size=B` | Master playlist with two qualities (360p, 720p) |
//! | `/hls/<q>/index.m3u8?segs=N&seg_size=B` | Media playlist; `enc=1` adds AES-128 encryption, `live=1` leaves out the end tag, `extra=` is appended to segment queries, `base=` puts another address before the segments (in master playlists also before the qualities) |
//! | `/dash/manifest.mpd?segs=N&seg_size=B` | DASH manifest with video (720p, 360p) and audio; `drm=1` adds ContentProtection |

pub mod ftp;
pub mod sspi;

use bytes::Bytes;
use futures_util::stream;
use http_body_util::{combinators::BoxBody, BodyExt, Full, StreamBody};
use hyper::body::Frame;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpListener;

/// Shared counters a test can inspect.
#[derive(Default)]
pub struct Stats {
    pub requests: AtomicU64,
    pub in_flight: AtomicUsize,
    pub max_in_flight: AtomicUsize,
    pub bytes_sent: AtomicU64,
    tokens: Mutex<HashMap<String, u64>>,
    token_in_flight: Mutex<HashMap<String, usize>>,
    static_root: Mutex<Option<std::path::PathBuf>>,
    gh: Mutex<GhConfig>,
    seen: Mutex<Vec<Seen>>,
}

/// The parts of a request that can carry secrets.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub path: String,
    pub cookie: Option<String>,
    pub authorization: Option<String>,
    pub referer: Option<String>,
    /// Every header, in lower case.
    pub headers: Vec<(String, String)>,
}

/// A stand-in for GitHub's releases API (update tests).
#[derive(Clone, Debug, Default)]
pub struct GhConfig {
    /// Token the API wants ("Authorization: Bearer ..."); None = public.
    pub token: Option<String>,
    /// Serve a damaged installer.
    pub corrupt: bool,
    /// Leave out the signature, as before 0.4.2.
    pub unsigned: bool,
    /// The version in the signed description (9.9.0 when empty).
    pub signed_as: String,
    /// Change the description after signing it.
    pub forged: bool,
    /// Where the release says its installer is (GitHub's stand-in itself when empty).
    pub asset_host: String,
}

/// The key that signs the stand-in's releases.
fn gh_key() -> ring::signature::Ed25519KeyPair {
    ring::signature::Ed25519KeyPair::from_seed_unchecked(&[7; 32]).expect("test key")
}

fn ssh_strings(parts: &[&[u8]]) -> Vec<u8> {
    parts.iter().flat_map(|p| (p.len() as u32).to_be_bytes().into_iter().chain(p.iter().copied())).collect()
}

/// Its public half, as in `release/update-key.pub`.
pub fn gh_public_key() -> String {
    use base64::Engine as _;
    use ring::signature::KeyPair as _;
    format!("ssh-ed25519 {}", base64::engine::general_purpose::STANDARD.encode(ssh_strings(&[b"ssh-ed25519", gh_key().public_key().as_ref()])))
}

/// Signs like `ssh-keygen -Y sign -n falcon-update`.
fn gh_sign(message: &[u8]) -> String {
    use base64::Engine as _;
    use ring::signature::KeyPair as _;
    let key = gh_key();
    let digest = sha2::Sha512::digest(message);
    let signed = [b"SSHSIG".to_vec(), ssh_strings(&[b"falcon-update", b"", b"sha512", &digest])].concat();
    let public = ssh_strings(&[b"ssh-ed25519", key.public_key().as_ref()]);
    let sig = ssh_strings(&[b"ssh-ed25519", key.sign(&signed).as_ref()]);
    let blob = [b"SSHSIG\0\0\0\x01".to_vec(), ssh_strings(&[&public, b"falcon-update", b"", b"sha512", &sig])].concat();
    format!("-----BEGIN SSH SIGNATURE-----\n{}\n-----END SSH SIGNATURE-----\n", base64::engine::general_purpose::STANDARD.encode(blob))
}

pub const GH_ASSET_SIZE: u64 = 300_000;

impl Stats {
    fn bump_token(&self, token: &str) -> u64 {
        let mut m = self.tokens.lock().unwrap();
        let e = m.entry(token.to_string()).or_insert(0);
        *e += 1;
        *e
    }
    pub fn set_github(&self, cfg: GhConfig) {
        *self.gh.lock().unwrap() = cfg;
    }

    /// Serves files under `dir` at `/static/...` (real media files for FFmpeg tests).
    pub fn set_static_root(&self, dir: &std::path::Path) {
        *self.static_root.lock().unwrap() = Some(dir.to_path_buf());
    }

    /// The requests so far (at most 10,000 are kept).
    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    /// Drops that list and its memory.
    pub fn forget_seen(&self) {
        *self.seen.lock().unwrap() = Vec::new();
    }

    fn note(&self, req: &Request<hyper::body::Incoming>) {
        let text = |v: &hyper::header::HeaderValue| String::from_utf8_lossy(v.as_bytes()).into_owned();
        let get = |k: hyper::header::HeaderName| req.headers().get(k).map(text);
        let mut seen = self.seen.lock().unwrap();
        if seen.len() < 10_000 {
            seen.push(Seen {
                path: req.uri().path().to_string(),
                cookie: get(hyper::header::COOKIE),
                authorization: get(hyper::header::AUTHORIZATION),
                referer: get(hyper::header::REFERER),
                headers: req.headers().iter().map(|(k, v)| (k.to_string(), text(v))).collect(),
            });
        }
    }

    pub fn token_count(&self, token: &str) -> u64 {
        *self.tokens.lock().unwrap().get(token).unwrap_or(&0)
    }
}

pub struct TestServer {
    pub addr: SocketAddr,
    pub stats: Arc<Stats>,
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
}

impl TestServer {
    /// Starts the server on 127.0.0.1 with a random port.
    pub async fn start() -> std::io::Result<TestServer> {
        Self::start_on("127.0.0.1:0").await
    }

    pub async fn start_on(bind: &str) -> std::io::Result<TestServer> {
        let listener = TcpListener::bind(bind).await?;
        let addr = listener.local_addr()?;
        let stats = Arc::new(Stats::default());
        let (tx, mut rx) = tokio::sync::oneshot::channel::<()>();
        let st = stats.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    acc = listener.accept() => {
                        let Ok((sock, _)) = acc else { continue };
                        let _ = sock.set_nodelay(true);
                        let st = st.clone();
                        tokio::spawn(async move {
                            let auth = Arc::new(Mutex::new(sspi::ConnAuth::default()));
                            let svc = service_fn(move |req| handle(req, st.clone(), auth.clone()));
                            let _ = http1::Builder::new().serve_connection(TokioIo::new(sock), svc).await;
                        });
                    }
                }
            }
        });
        Ok(TestServer { addr, stats, shutdown: Some(tx) })
    }

    pub fn url(&self, path_and_query: &str) -> String {
        format!("http://{}{}", self.addr, path_and_query)
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

/// Fast deterministic content: 8-byte words from splitmix64(seed, word index).
#[inline]
fn word(seed: u64, idx: u64) -> u64 {
    let mut z = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ idx.wrapping_add(0x632B_E59B_D9B4_E019);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Fills `buf` with the content bytes starting at `offset`.
pub fn fill_content(seed: u64, offset: u64, buf: &mut [u8]) {
    let mut i = 0usize;
    let mut off = offset;
    while i < buf.len() {
        let w = word(seed, off / 8).to_le_bytes();
        let start = (off % 8) as usize;
        let n = (8 - start).min(buf.len() - i);
        buf[i..i + n].copy_from_slice(&w[start..start + n]);
        i += n;
        off += n as u64;
    }
}

/// SHA-256 of the whole generated file (what a correct download must hash to).
pub fn expected_sha256(size: u64, seed: u64) -> String {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut off = 0u64;
    while off < size {
        let n = ((size - off) as usize).min(buf.len());
        fill_content(seed, off, &mut buf[..n]);
        h.update(&buf[..n]);
        off += n as u64;
    }
    hex::encode(h.finalize())
}

struct Params {
    size: u64,
    seed: u64,
    ranges: bool,
    rate: Option<u64>,
    latency: Option<Duration>,
    drop_after: Option<u64>,
    drop_first: Option<u64>,
    stall_after: Option<u64>,
    stall_first: Option<u64>,
    expire_after: Option<u64>,
    change_after: Option<u64>,
    token: String,
    etag: bool,
    nolength: bool,
    name: Option<String>,
    need_cookie: Option<String>,
    need_referer: Option<String>,
    basic: Option<(String, String)>,
    windows_auth: bool,
    max_conns: Option<usize>,
}

fn parse(q: Option<&str>) -> Params {
    let mut m: HashMap<String, String> = HashMap::new();
    if let Some(q) = q {
        for (k, v) in url::form_urlencoded::parse(q.as_bytes()) {
            m.insert(k.into_owned(), v.into_owned());
        }
    }
    let num = |k: &str| m.get(k).and_then(|v| v.parse::<u64>().ok());
    Params {
        size: num("size").unwrap_or(1 << 20),
        seed: num("seed").unwrap_or(1),
        ranges: m.get("ranges").map(|v| v != "0").unwrap_or(true),
        rate: num("rate"),
        latency: num("latency_ms").map(Duration::from_millis),
        drop_after: num("drop_after"),
        drop_first: num("drop_first"),
        stall_after: num("stall_after"),
        stall_first: num("stall_first"),
        expire_after: num("expire_after"),
        change_after: num("change_after"),
        token: m.get("token").cloned().unwrap_or_else(|| "default".into()),
        etag: m.get("etag").map(|v| v != "0").unwrap_or(true),
        nolength: m.get("nolength").map(|v| v == "1").unwrap_or(false),
        name: m.get("name").cloned(),
        need_cookie: m.get("need_cookie").cloned(),
        need_referer: m.get("need_referer").cloned(),
        basic: m.get("basic_user").cloned().map(|u| (u, m.get("basic_pass").cloned().unwrap_or_default())),
        windows_auth: m.get("auth").map(|v| v == "negotiate").unwrap_or(false),
        max_conns: num("max_conns").map(|v| v as usize),
    }
}

type Body = BoxBody<Bytes, Infallible>;

fn empty(status: StatusCode) -> Response<Body> {
    Response::builder().status(status).body(Full::new(Bytes::new()).boxed()).unwrap()
}

struct InFlightGuard {
    stats: Arc<Stats>,
    token: String,
}
impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.stats.in_flight.fetch_sub(1, Ordering::SeqCst);
        let mut m = self.stats.token_in_flight.lock().unwrap();
        if let Some(v) = m.get_mut(&self.token) {
            *v = v.saturating_sub(1);
        }
    }
}

/// Seed of segment `i` of quality `q` (so every segment has distinct content).
pub fn segment_seed(q: &str, i: u64) -> u64 {
    let base: u64 = q.bytes().fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
    base.wrapping_mul(1000).wrapping_add(i)
}

/// The bytes the server generates for `size` bytes of `seed`.
pub fn content(size: u64, seed: u64) -> Vec<u8> {
    let mut v = vec![0u8; size as usize];
    fill_content(seed, 0, &mut v);
    v
}

fn text(status: StatusCode, ctype: &str, body: String) -> Response<Body> {
    Response::builder().status(status).header("content-type", ctype).body(Full::new(Bytes::from(body)).boxed()).unwrap()
}

fn playlist(req: &Request<hyper::body::Incoming>) -> Option<Response<Body>> {
    let path = req.uri().path();
    let mut m: HashMap<String, String> = HashMap::new();
    if let Some(q) = req.uri().query() {
        for (k, v) in url::form_urlencoded::parse(q.as_bytes()) {
            m.insert(k.into_owned(), v.into_owned());
        }
    }
    let segs: u64 = m.get("segs").and_then(|v| v.parse().ok()).unwrap_or(5);
    let seg_size: u64 = m.get("seg_size").and_then(|v| v.parse().ok()).unwrap_or(100_000);
    let extra = m.get("extra").map(|e| format!("&{e}")).unwrap_or_default();
    let base = m.get("base").cloned().unwrap_or_default();
    if path == "/hls/master.m3u8" {
        let q = format!("?segs={segs}&seg_size={seg_size}{}", m.get("extra").map(|e| format!("&extra={}", url::form_urlencoded::byte_serialize(e.as_bytes()).collect::<String>())).unwrap_or_default());
        let variants = if base.is_empty() { String::new() } else { format!("{base}/hls/") };
        let body = format!(
            "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360\n{variants}360p/index.m3u8{q}\n#EXT-X-STREAM-INF:BANDWIDTH=2500000,RESOLUTION=1280x720\n{variants}720p/index.m3u8{q}\n"
        );
        return Some(text(StatusCode::OK, "application/vnd.apple.mpegurl", body));
    }
    if let Some(rest) = path.strip_prefix("/hls/") {
        let (q, file) = rest.split_once('/')?;
        if file != "index.m3u8" {
            return Some(empty(StatusCode::NOT_FOUND));
        }
        let mut body = String::from("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:4\n#EXT-X-MEDIA-SEQUENCE:0\n");
        if m.get("enc").map(|v| v == "1").unwrap_or(false) {
            body.push_str("#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\"\n");
        }
        for i in 0..segs {
            body.push_str(&format!("#EXTINF:4.000,\n{base}/file/{q}-{i}.ts?size={seg_size}&seed={}{extra}\n", segment_seed(q, i)));
        }
        if !m.get("live").map(|v| v == "1").unwrap_or(false) {
            body.push_str("#EXT-X-ENDLIST\n");
        }
        return Some(text(StatusCode::OK, "application/vnd.apple.mpegurl", body));
    }
    if path == "/dash/manifest.mpd" {
        let drm = if m.get("drm").map(|v| v == "1").unwrap_or(false) { "<ContentProtection schemeIdUri=\"urn:mpeg:dash:mp4protection:2011\" value=\"cenc\"/>" } else { "" };
        let dur = segs * 4;
        let a_size = (seg_size / 4).max(1);
        // $Number$ starts at 1; the seed is the number plus a per-track offset
        let body = format!(r#"<?xml version="1.0"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT{dur}S" minBufferTime="PT2S">
  <Period>
    <AdaptationSet contentType="video" mimeType="video/mp4">{drm}
      <SegmentTemplate timescale="1" duration="4" startNumber="1" initialization="/file/$RepresentationID$-init.mp4?size=1000&amp;seed=900{extra_x}" media="/file/$RepresentationID$-$Number$.m4s?size={seg_size}&amp;seed=$Number${extra_x}"/>
      <Representation id="v720" bandwidth="2500000" width="1280" height="720" codecs="avc1.64001f"/>
      <Representation id="v360" bandwidth="800000" width="640" height="360" codecs="avc1.4d401e"/>
    </AdaptationSet>
    <AdaptationSet contentType="audio" mimeType="audio/mp4" lang="en">
      <SegmentTemplate timescale="1" duration="4" startNumber="1" initialization="/file/a-init.mp4?size=500&amp;seed=901{extra_x}" media="/file/a-$Number$.m4s?size={a_size}&amp;seed=$Number${extra_x}"/>
      <Representation id="a128" bandwidth="128000" codecs="mp4a.40.2"/>
    </AdaptationSet>
  </Period>
</MPD>"#, extra_x = extra.replace('&', "&amp;"));
        return Some(text(StatusCode::OK, "application/dash+xml", body));
    }
    None
}

async fn handle(req: Request<hyper::body::Incoming>, stats: Arc<Stats>, conn_auth: Arc<Mutex<sspi::ConnAuth>>) -> Result<Response<Body>, Infallible> {
    stats.note(&req);
    if req.uri().path() == "/redirect" {
        let to = url::form_urlencoded::parse(req.uri().query().unwrap_or("").as_bytes()).find(|(k, _)| k == "to").map(|(_, v)| v.into_owned()).unwrap_or_default();
        let mut r = empty(StatusCode::FOUND);
        r.headers_mut().insert(hyper::header::LOCATION, to.parse().unwrap());
        return Ok(r);
    }
    let static_rest = if req.uri().path() == "/robots.txt" { Some("robots.txt") } else { req.uri().path().strip_prefix("/static/") };
    if let Some(rest) = static_rest {
        let root = stats.static_root.lock().unwrap().clone();
        let resp = match root {
            Some(root) if !rest.split('/').any(|p| p == ".." || p.is_empty()) => match std::fs::read(root.join(rest)) {
                Ok(b) => {
                    let ctype = match rest.rsplit('.').next().unwrap_or("") {
                        "html" => "text/html; charset=utf-8",
                        "js" => "text/javascript",
                        "m3u8" => "application/vnd.apple.mpegurl",
                        "mpd" => "application/dash+xml",
                        "ts" => "video/mp2t",
                        "mp4" => "video/mp4",
                        "zip" => "application/zip",
                        _ => "application/octet-stream",
                    };
                    // byte ranges, for ZIP preview tests
                    let range = req.headers().get(hyper::header::RANGE).and_then(|v| v.to_str().ok()).and_then(|r| r.strip_prefix("bytes=")).and_then(|r| {
                        let (a, z) = r.split_once('-')?;
                        let len = b.len() as u64;
                        let (a, z) = if a.is_empty() { (len.saturating_sub(z.parse().ok()?), len - 1) } else { (a.parse().ok()?, z.parse::<u64>().map(|z| z.min(len - 1)).unwrap_or(len - 1)) };
                        (a <= z && a < len).then_some((a, z))
                    });
                    stats.bytes_sent.fetch_add(range.map(|(a, z)| z - a + 1).unwrap_or(b.len() as u64), Ordering::Relaxed);
                    match range {
                        Some((a, z)) => Response::builder()
                            .status(StatusCode::PARTIAL_CONTENT)
                            .header("content-type", ctype)
                            .header("accept-ranges", "bytes")
                            .header("content-range", format!("bytes {a}-{z}/{}", b.len()))
                            .header("content-length", (z - a + 1).to_string())
                            .body(Full::new(Bytes::copy_from_slice(&b[a as usize..=z as usize])).boxed())
                            .unwrap(),
                        None => Response::builder().status(StatusCode::OK).header("content-type", ctype).header("accept-ranges", "bytes").header("content-length", b.len().to_string()).body(Full::new(Bytes::from(b)).boxed()).unwrap(),
                    }
                }
                Err(_) => empty(StatusCode::NOT_FOUND),
            },
            _ => empty(StatusCode::NOT_FOUND),
        };
        return Ok(resp);
    }
    if req.uri().path().starts_with("/gh/") {
        return Ok(github(&req, &stats));
    }
    if let Some(resp) = playlist(&req) {
        stats.requests.fetch_add(1, Ordering::SeqCst);
        return Ok(resp);
    }
    if req.uri().path() != "/file" && !req.uri().path().starts_with("/file/") {
        return Ok(empty(StatusCode::NOT_FOUND));
    }
    let p = parse(req.uri().query());
    stats.requests.fetch_add(1, Ordering::SeqCst);
    if let Some(c) = &p.need_cookie {
        let ok = req.headers().get(hyper::header::COOKIE).and_then(|v| v.to_str().ok()).map(|v| v.contains(c.as_str())).unwrap_or(false);
        if !ok {
            return Ok(empty(StatusCode::FORBIDDEN));
        }
    }
    if p.windows_auth {
        let header = req.headers().get(hyper::header::AUTHORIZATION).and_then(|v| v.to_str().ok()).map(|s| s.to_string());
        let step = conn_auth.lock().unwrap().step(header.as_deref());
        match step {
            sspi::Step::Done => {}
            sspi::Step::Challenge(v) => {
                let mut r = empty(StatusCode::UNAUTHORIZED);
                if v.is_empty() {
                    r.headers_mut().append(hyper::header::WWW_AUTHENTICATE, "Negotiate".parse().unwrap());
                    r.headers_mut().append(hyper::header::WWW_AUTHENTICATE, "NTLM".parse().unwrap());
                } else {
                    r.headers_mut().insert(hyper::header::WWW_AUTHENTICATE, v.parse().unwrap());
                }
                return Ok(r);
            }
            sspi::Step::Fail => {
                let mut r = empty(StatusCode::UNAUTHORIZED);
                r.headers_mut().append(hyper::header::WWW_AUTHENTICATE, "Negotiate".parse().unwrap());
                r.headers_mut().append(hyper::header::WWW_AUTHENTICATE, "NTLM".parse().unwrap());
                return Ok(r);
            }
        }
    }
    if let Some((u, pw)) = &p.basic {
        use base64::Engine as _;
        let want = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{u}:{pw}")));
        let ok = req.headers().get(hyper::header::AUTHORIZATION).and_then(|v| v.to_str().ok()) == Some(want.as_str());
        if !ok {
            let mut r = empty(StatusCode::UNAUTHORIZED);
            r.headers_mut().insert(hyper::header::WWW_AUTHENTICATE, "Basic realm=\"Falcon test\"".parse().unwrap());
            return Ok(r);
        }
    }
    if let Some(r) = &p.need_referer {
        let ok = req.headers().get(hyper::header::REFERER).and_then(|v| v.to_str().ok()).map(|v| v.starts_with(r.as_str())).unwrap_or(false);
        if !ok {
            return Ok(empty(StatusCode::FORBIDDEN));
        }
    }
    let n = stats.bump_token(&p.token);
    if let Some(l) = p.latency {
        tokio::time::sleep(l).await;
    }
    if let Some(e) = p.expire_after {
        if n > e {
            return Ok(empty(StatusCode::FORBIDDEN));
        }
    }
    if let Some(mc) = p.max_conns {
        let cur = *stats.token_in_flight.lock().unwrap().get(&p.token).unwrap_or(&0);
        if cur >= mc {
            return Ok(empty(StatusCode::SERVICE_UNAVAILABLE));
        }
    }
    let changed = p.change_after.map(|c| n > c).unwrap_or(false);
    let seed = if changed { p.seed.wrapping_add(7777) } else { p.seed };
    let etag = format!("\"{:x}-{:x}\"", p.size, seed);
    let last_modified = if changed { "Thu, 24 Dec 2026 10:00:00 GMT" } else { "Wed, 23 Dec 2026 10:00:00 GMT" };

    // Range handling
    let mut start = 0u64;
    let mut end = p.size; // exclusive
    let mut partial = false;
    if p.ranges {
        if let Some(r) = req.headers().get(hyper::header::RANGE).and_then(|v| v.to_str().ok()) {
            if let Some(spec) = r.strip_prefix("bytes=") {
                let mut it = spec.splitn(2, '-');
                let a = it.next().unwrap_or("");
                let b = it.next().unwrap_or("");
                if let Ok(a) = a.parse::<u64>() {
                    // If-Range: only honour the range if the validator still matches
                    let if_range_ok = match req.headers().get(hyper::header::IF_RANGE).and_then(|v| v.to_str().ok()) {
                        Some(v) => v == etag || v == last_modified,
                        None => true,
                    };
                    if if_range_ok {
                        if a >= p.size {
                            let mut resp = empty(StatusCode::RANGE_NOT_SATISFIABLE);
                            resp.headers_mut().insert("content-range", format!("bytes */{}", p.size).parse().unwrap());
                            return Ok(resp);
                        }
                        start = a;
                        end = b.parse::<u64>().map(|b| (b + 1).min(p.size)).unwrap_or(p.size);
                        partial = true;
                    }
                }
            }
        }
    }

    let mut builder = Response::builder().status(if partial { StatusCode::PARTIAL_CONTENT } else { StatusCode::OK });
    if p.ranges {
        builder = builder.header("accept-ranges", "bytes");
    }
    if p.etag {
        builder = builder.header("etag", etag.as_str()).header("last-modified", last_modified);
    }
    if partial {
        builder = builder.header("content-range", format!("bytes {}-{}/{}", start, end - 1, p.size));
    }
    if !p.nolength {
        builder = builder.header("content-length", (end - start).to_string());
    }
    builder = builder.header("content-type", "application/octet-stream");
    if let Some(name) = &p.name {
        let enc = percent_encoding::utf8_percent_encode(name, percent_encoding::NON_ALPHANUMERIC).to_string();
        builder = builder.header("content-disposition", format!("attachment; filename=\"download.bin\"; filename*=UTF-8''{}", enc));
    }
    if req.method() == hyper::Method::HEAD {
        return Ok(builder.body(Full::new(Bytes::new()).boxed()).unwrap());
    }

    stats.in_flight.fetch_add(1, Ordering::SeqCst);
    {
        let mut m = stats.token_in_flight.lock().unwrap();
        *m.entry(p.token.clone()).or_insert(0) += 1;
    }
    let cur = stats.in_flight.load(Ordering::SeqCst);
    stats.max_in_flight.fetch_max(cur, Ordering::SeqCst);
    let guard = Arc::new(InFlightGuard { stats: stats.clone(), token: p.token.clone() });

    let drop_after = match (p.drop_after, p.drop_first) {
        (Some(d), Some(f)) if n <= f => Some(d),
        (_, Some(_)) => None,
        (d, None) => d,
    };
    let stall_after = match (p.stall_after, p.stall_first) {
        (_, Some(f)) if n > f => None,
        (d, _) => d,
    };
    let rate = p.rate;
    let chunk = 64 * 1024usize;
    let st2 = stats.clone();
    // state: (offset, sent_in_this_response, started)
    let s = stream::unfold((start, 0u64, tokio::time::Instant::now(), guard), move |(off, sent, t0, g)| {
        let st2 = st2.clone();
        async move {
            if off >= end {
                return None;
            }
            if let Some(d) = drop_after {
                if sent >= d {
                    return None; // abrupt end (client sees a short body)
                }
            }
            if stall_after.is_some_and(|d| sent >= d) {
                std::future::pending::<()>().await; // silent until the client gives up
            }
            let mut n = ((end - off) as usize).min(chunk);
            if let Some(d) = drop_after {
                n = n.min((d - sent) as usize).max(1);
            }
            if let Some(d) = stall_after {
                n = n.min((d - sent) as usize).max(1);
            }
            if let Some(r) = rate {
                // pace: by the time we have sent `sent + n` bytes, at least (sent+n)/r seconds must have passed
                let due = Duration::from_secs_f64((sent + n as u64) as f64 / r as f64);
                let el = t0.elapsed();
                if due > el {
                    tokio::time::sleep(due - el).await;
                }
            }
            let mut buf = vec![0u8; n];
            fill_content(seed, off, &mut buf);
            st2.bytes_sent.fetch_add(n as u64, Ordering::Relaxed);
            Some((Ok::<_, Infallible>(Frame::data(Bytes::from(buf))), (off + n as u64, sent + n as u64, t0, g)))
        }
    });
    Ok(builder.body(BodyExt::boxed(StreamBody::new(s))).unwrap())
}

fn github(req: &Request<hyper::body::Incoming>, stats: &Stats) -> Response<Body> {
    let cfg = stats.gh.lock().unwrap().clone();
    let path = req.uri().path();
    let authed = match &cfg.token {
        None => true,
        Some(t) => req.headers().get(hyper::header::AUTHORIZATION).and_then(|v| v.to_str().ok()) == Some(format!("Bearer {t}").as_str()),
    };
    let host = req.headers().get(hyper::header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("127.0.0.1").to_string();
    let base = format!("http://{host}/gh");
    let blob = || {
        let mut b = content(GH_ASSET_SIZE, 77);
        if cfg.corrupt {
            b[1000] ^= 0xff;
        }
        b
    };
    let good_hash = hex::encode(Sha256::digest(content(GH_ASSET_SIZE, 77)));
    if path.starts_with("/gh/blob/") {
        // the download host (like GitHub's storage) needs no token
        return Response::builder().status(StatusCode::OK).header("content-type", "application/octet-stream").body(Full::new(Bytes::from(blob())).boxed()).unwrap();
    }
    if !authed {
        // private repositories look missing without a token
        return empty(if req.headers().contains_key(hyper::header::AUTHORIZATION) { StatusCode::UNAUTHORIZED } else { StatusCode::NOT_FOUND });
    }
    if path.ends_with("/releases") {
        let signed = if cfg.unsigned { String::new() } else { format!(r#",{{"name":"Falcon-update.json","url":"{base}/assets/9"}},{{"name":"Falcon-update.json.sig","url":"{base}/assets/10"}}"#) };
        let at = if cfg.asset_host.is_empty() { &base } else { &cfg.asset_host };
        let body = format!(
            r#"[{{"tag_name":"v9.9.0-m9","html_url":"https://github.com/me/repo/releases/v9.9.0-m9","body":"Test notes","prerelease":true,"draft":false,"assets":[{{"name":"Falcon-9.9.0-setup.exe","url":"{at}/assets/7","size":{GH_ASSET_SIZE}}}{signed}]}},{{"tag_name":"v0.1.0-m1","prerelease":true,"assets":[]}}]"#
        );
        return Response::builder().status(StatusCode::OK).header("content-type", "application/json").body(Full::new(Bytes::from(body)).boxed()).unwrap();
    }
    let wants_file = req.headers().get(hyper::header::ACCEPT).and_then(|v| v.to_str().ok()) == Some("application/octet-stream");
    match path {
        "/gh/assets/7" if wants_file => Response::builder().status(StatusCode::FOUND).header("location", format!("{base}/blob/7")).body(Full::new(Bytes::new()).boxed()).unwrap(),
        "/gh/assets/9" | "/gh/assets/10" if wants_file => {
            let version = if cfg.signed_as.is_empty() { "9.9.0" } else { &cfg.signed_as };
            let mut manifest = format!(r#"{{"version":"{version}","file":"Falcon-9.9.0-setup.exe","size":{GH_ASSET_SIZE},"sha256":"{good_hash}"}}"#);
            let body = if path.ends_with("/10") {
                gh_sign(manifest.as_bytes())
            } else {
                if cfg.forged {
                    manifest.push(' ');
                }
                manifest
            };
            Response::builder().status(StatusCode::OK).body(Full::new(Bytes::from(body)).boxed()).unwrap()
        }
        _ => empty(StatusCode::NOT_FOUND),
    }
}
