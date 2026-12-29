//! Sending and serving requests. Everything a client controls has a limit: size, time and number.

use crate::{Envelope, Reply, Request};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::watch;

/// Largest request.
pub const MAX_REQUEST: usize = 16 << 20;
/// Largest reply (browsers take at most 1 MiB).
const MAX_REPLY: u64 = 1 << 20;
/// Requests answered at the same time.
const MAX_CONNECTIONS: usize = 16;
/// A client must send its request within this time, and take the reply within it.
const CLIENT_TIME: Duration = Duration::from_secs(5);
/// How many answered request ids are remembered.
const REMEMBERED: usize = 1000;

#[derive(Debug)]
pub enum SendError {
    /// Nobody listens there. Nothing was sent.
    NotRunning,
    /// Something else is listening there. Nothing was sent.
    Untrusted(String),
    /// Falcon has no free connection. Nothing was sent.
    Busy,
    /// The request may have reached Falcon, but no reply came. Don't send it again.
    NoAnswer(String),
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SendError::NotRunning => f.write_str("Falcon isn't running"),
            SendError::Untrusted(w) => write!(f, "Another program answers in Falcon's place ({w})"),
            SendError::Busy => f.write_str("Falcon is busy"),
            SendError::NoAnswer(w) => write!(f, "Falcon didn't answer ({w})"),
        }
    }
}

/// Sends one request to the running app and waits for its reply, once.
pub async fn send(endpoint: &str, req: &Envelope, timeout: Duration) -> Result<Reply, SendError> {
    let mut line = serde_json::to_vec(req).map_err(|e| SendError::NoAnswer(e.to_string()))?;
    line.push(b'\n');
    let stream = tokio::time::timeout(timeout.min(Duration::from_secs(1)), connect(endpoint)).await.unwrap_or(Err(SendError::Busy))?;
    let talk = async {
        let (r, mut w) = tokio::io::split(stream);
        w.write_all(&line).await?;
        w.flush().await?;
        let mut resp = String::new();
        BufReader::new(r.take(MAX_REPLY)).read_line(&mut resp).await?;
        serde_json::from_str::<Reply>(resp.trim()).map_err(std::io::Error::other)
    };
    match tokio::time::timeout(timeout, talk).await {
        Ok(Ok(r)) => Ok(r),
        Ok(Err(e)) => Err(SendError::NoAnswer(e.to_string())),
        Err(_) => Err(SendError::NoAnswer("no reply in time".into())),
    }
}

#[cfg(windows)]
async fn connect(endpoint: &str) -> Result<tokio::net::windows::named_pipe::NamedPipeClient, SendError> {
    use tokio::net::windows::named_pipe::ClientOptions;
    const ERROR_FILE_NOT_FOUND: i32 = 2;
    const ERROR_PIPE_BUSY: i32 = 231;
    loop {
        match ClientOptions::new().open(endpoint) {
            Ok(c) => {
                crate::win::check_server(&c).map_err(SendError::Untrusted)?;
                return Ok(c);
            }
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) => tokio::time::sleep(Duration::from_millis(50)).await,
            Err(e) if e.raw_os_error() == Some(ERROR_FILE_NOT_FOUND) => return Err(SendError::NotRunning),
            Err(e) => return Err(SendError::Untrusted(e.to_string())),
        }
    }
}

#[cfg(not(windows))]
async fn connect(endpoint: &str) -> Result<tokio::net::UnixStream, SendError> {
    tokio::net::UnixStream::connect(endpoint).await.map_err(|_| SendError::NotRunning)
}

/// Replies by request id, so a request that arrives twice is done once and gets the same reply.
#[derive(Default)]
struct Answered {
    replies: HashMap<String, watch::Receiver<Option<Reply>>>,
    order: VecDeque<String>,
}

enum Turn {
    First(watch::Sender<Option<Reply>>),
    Again(watch::Receiver<Option<Reply>>),
}

impl Answered {
    fn turn(&mut self, id: &str) -> Turn {
        if let Some(rx) = self.replies.get(id) {
            return Turn::Again(rx.clone());
        }
        let (tx, rx) = watch::channel(None);
        self.replies.insert(id.to_string(), rx);
        self.order.push_back(id.to_string());
        if self.order.len() > REMEMBERED {
            if let Some(old) = self.order.pop_front() {
                self.replies.remove(&old);
            }
        }
        Turn::First(tx)
    }
}

/// Serves requests at `endpoint` until the process ends. `handle` gets each request and returns the reply.
pub async fn serve<F, Fut>(endpoint: String, handle: F) -> std::io::Result<()>
where
    F: Fn(Request) -> Fut + Send + Sync + Clone + 'static,
    Fut: std::future::Future<Output = Reply> + Send,
{
    serve_when_ready(endpoint, || Ok(()), handle).await
}

/// Like [`serve`]; calls `ready` once clients can connect.
pub async fn serve_when_ready<F, Fut>(endpoint: String, ready: impl FnOnce() -> std::io::Result<()>, handle: F) -> std::io::Result<()>
where
    F: Fn(Request) -> Fut + Send + Sync + Clone + 'static,
    Fut: std::future::Future<Output = Reply> + Send,
{
    let answered = Arc::new(Mutex::new(Answered::default()));
    let slots = Arc::new(tokio::sync::Semaphore::new(MAX_CONNECTIONS));
    #[cfg(windows)]
    let mut listener = crate::win::Listener::new(&endpoint)?;
    #[cfg(not(windows))]
    let listener = {
        let _ = std::fs::remove_file(&endpoint);
        tokio::net::UnixListener::bind(&endpoint)?
    };
    ready()?;
    loop {
        // take a slot first: when all are busy, further clients wait to connect
        let Ok(slot) = slots.clone().acquire_owned().await else { return Ok(()) };
        #[cfg(windows)]
        let conn = listener.accept().await;
        #[cfg(not(windows))]
        let conn = listener.accept().await.map(|c| c.0);
        let conn = match conn {
            Ok(c) => c,
            Err(_) => {
                // one client's trouble never ends the connection for the others
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let (h, a) = (handle.clone(), answered.clone());
        tokio::spawn(async move {
            let _slot = slot;
            let _ = serve_one(conn, h, a).await;
        });
    }
}

fn too_slow() -> std::io::Error {
    std::io::ErrorKind::TimedOut.into()
}

async fn serve_one<S, F, Fut>(stream: S, handle: F, answered: Arc<Mutex<Answered>>) -> std::io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
    F: Fn(Request) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Reply> + Send,
{
    let (r, mut w) = tokio::io::split(stream);
    let mut line = Vec::new();
    let mut reader = BufReader::new(r.take(MAX_REQUEST as u64 + 1));
    tokio::time::timeout(CLIENT_TIME, reader.read_until(b'\n', &mut line)).await.map_err(|_| too_slow())??;
    let reply = if line.last() != Some(&b'\n') {
        Reply::err(if line.len() > MAX_REQUEST { "the request is too large" } else { "the request is incomplete" })
    } else {
        match serde_json::from_slice::<Envelope>(&line) {
            Err(_) => Reply::err("bad request"),
            Ok(Envelope { id: Some(id), request }) if id.len() <= 64 && request.is_action() => {
                let turn = answered.lock().unwrap_or_else(|e| e.into_inner()).turn(&id);
                match turn {
                    Turn::First(tx) => {
                        let r = handle(request).await;
                        tx.send_replace(Some(r.clone()));
                        r
                    }
                    Turn::Again(mut rx) => match rx.wait_for(Option::is_some).await {
                        Ok(r) => r.clone().unwrap_or_else(|| Reply::err("no reply")),
                        Err(_) => Reply::err("no reply"),
                    },
                }
            }
            Ok(e) => handle(e.request).await,
        }
    };
    let mut out = serde_json::to_vec(&reply).map_err(std::io::Error::other)?;
    out.push(b'\n');
    tokio::time::timeout(CLIENT_TIME, async {
        w.write_all(&out).await?;
        w.flush().await?;
        w.shutdown().await
    })
    .await
    .map_err(|_| too_slow())?
}
