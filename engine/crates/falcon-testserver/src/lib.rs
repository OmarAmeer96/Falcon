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
//! | `expire_after` | After this many requests for the same `token`, answer 403 |
//! | `token` | Key for `expire_after` / `change_after` counters |
//! | `change_after` | After this many requests for the same `token`, the file changes (new ETag, new content) |
//! | `etag=0` | Don't send ETag / Last-Modified |
//! | `nolength=1` | Stream without Content-Length (chunked) |
//! | `name` | Filename for Content-Disposition (UTF-8, sent as RFC 5987 `filename*`) |
//! | `max_conns` | Answer 503 when more than this many responses are in flight for the token |

pub mod ftp;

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
}

impl Stats {
    fn bump_token(&self, token: &str) -> u64 {
        let mut m = self.tokens.lock().unwrap();
        let e = m.entry(token.to_string()).or_insert(0);
        *e += 1;
        *e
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
                            let svc = service_fn(move |req| handle(req, st.clone()));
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
    expire_after: Option<u64>,
    change_after: Option<u64>,
    token: String,
    etag: bool,
    nolength: bool,
    name: Option<String>,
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
        expire_after: num("expire_after"),
        change_after: num("change_after"),
        token: m.get("token").cloned().unwrap_or_else(|| "default".into()),
        etag: m.get("etag").map(|v| v != "0").unwrap_or(true),
        nolength: m.get("nolength").map(|v| v == "1").unwrap_or(false),
        name: m.get("name").cloned(),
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

async fn handle(req: Request<hyper::body::Incoming>, stats: Arc<Stats>) -> Result<Response<Body>, Infallible> {
    if req.uri().path() != "/file" && !req.uri().path().starts_with("/file/") {
        return Ok(empty(StatusCode::NOT_FOUND));
    }
    let p = parse(req.uri().query());
    stats.requests.fetch_add(1, Ordering::SeqCst);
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
            let mut n = ((end - off) as usize).min(chunk);
            if let Some(d) = drop_after {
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
