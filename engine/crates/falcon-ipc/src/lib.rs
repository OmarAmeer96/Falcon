//! The local connection between the browser's native messaging host (`falcon-host`) and the
//! running Falcon app. One JSON request per line, one JSON reply per line.
//!
//! Windows: a named pipe `\\.\pipe\falcon-ipc-<user>` that only the current user can open
//! (pipes are per session; the name includes the user name).
//! Other systems (tests): a Unix socket in the temp folder.

use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// A file the browser asked Falcon to download.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserItem {
    pub url: String,
    /// Address after the browser followed redirects, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub final_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referrer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cookies: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// "file" (default), "hls" or "dash".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Link text or page title, for "Download all links".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// Is Falcon there? (the extension checks before it takes a download away from the browser)
    Ping,
    /// The rules for taking over downloads (file types, minimum size, sites).
    GetConfig,
    /// A download the browser was about to start. `silent` = don't ask, just start it.
    Download { item: BrowserItem, #[serde(default)] silent: bool },
    /// "Download all links": Falcon shows a list to choose from.
    Links { page: Option<String>, items: Vec<BrowserItem> },
    /// A video or audio stream found on a page (direct file, HLS or DASH).
    Media { page: Option<String>, items: Vec<BrowserItem> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Data for the request (config for GetConfig, app version for Ping).
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub data: serde_json::Value,
}

impl Reply {
    pub fn ok(data: serde_json::Value) -> Reply {
        Reply { ok: true, error: None, data }
    }
    pub fn err(msg: impl Into<String>) -> Reply {
        Reply { ok: false, error: Some(msg.into()), data: serde_json::Value::Null }
    }
}

/// A private connection name for tests (a pipe name on Windows, a socket path elsewhere).
pub fn test_endpoint(tag: &str) -> String {
    #[cfg(windows)]
    {
        format!(r"\\.\pipe\falcon-test-{tag}-{}", std::process::id())
    }
    #[cfg(not(windows))]
    {
        std::env::temp_dir().join(format!("falcon-test-{tag}-{}.sock", std::process::id())).to_string_lossy().into_owned()
    }
}

/// The connection name for this user.
pub fn endpoint() -> String {
    let user = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "user".into());
    let safe: String = user.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if let Ok(over) = std::env::var("FALCON_IPC") {
        return over; // tests and side-by-side builds
    }
    #[cfg(windows)]
    {
        format!(r"\\.\pipe\falcon-ipc-{safe}")
    }
    #[cfg(not(windows))]
    {
        std::env::temp_dir().join(format!("falcon-ipc-{safe}.sock")).to_string_lossy().into_owned()
    }
}

/// Sends one request to the running app and waits for its reply.
pub async fn send(endpoint: &str, req: &Request, timeout: Duration) -> std::io::Result<Reply> {
    let line = serde_json::to_string(req).map_err(std::io::Error::other)? + "\n";
    let fut = async {
        #[cfg(windows)]
        let stream = {
            use tokio::net::windows::named_pipe::ClientOptions;
            let mut tries = 0;
            loop {
                match ClientOptions::new().open(endpoint) {
                    Ok(c) => break c,
                    // all pipe instances busy: wait a little
                    Err(e) if e.raw_os_error() == Some(231) && tries < 20 => {
                        tries += 1;
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                    Err(e) => return Err(e),
                }
            }
        };
        #[cfg(not(windows))]
        let stream = tokio::net::UnixStream::connect(endpoint).await?;
        let (r, mut w) = tokio::io::split(stream);
        w.write_all(line.as_bytes()).await?;
        w.flush().await?;
        let mut reader = BufReader::new(r);
        let mut resp = String::new();
        reader.read_line(&mut resp).await?;
        serde_json::from_str::<Reply>(resp.trim()).map_err(std::io::Error::other)
    };
    tokio::time::timeout(timeout, fut).await.map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "Falcon didn't answer"))?
}

/// Serves requests until the process ends. `handle` gets each request and returns the reply.
pub async fn serve<F, Fut>(endpoint: String, handle: F) -> std::io::Result<()>
where
    F: Fn(Request) -> Fut + Send + Sync + Clone + 'static,
    Fut: std::future::Future<Output = Reply> + Send,
{
    #[cfg(windows)]
    {
        use tokio::net::windows::named_pipe::ServerOptions;
        let mut server = ServerOptions::new().first_pipe_instance(true).reject_remote_clients(true).create(&endpoint)?;
        loop {
            server.connect().await?;
            let conn = server;
            server = ServerOptions::new().reject_remote_clients(true).create(&endpoint)?;
            let h = handle.clone();
            tokio::spawn(async move {
                let _ = serve_one(conn, h).await;
            });
        }
    }
    #[cfg(not(windows))]
    {
        let _ = std::fs::remove_file(&endpoint);
        let listener = tokio::net::UnixListener::bind(&endpoint)?;
        loop {
            let (conn, _) = listener.accept().await?;
            let h = handle.clone();
            tokio::spawn(async move {
                let _ = serve_one(conn, h).await;
            });
        }
    }
}

async fn serve_one<S, F, Fut>(stream: S, handle: F) -> std::io::Result<()>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    F: Fn(Request) -> Fut,
    Fut: std::future::Future<Output = Reply>,
{
    let (r, mut w) = tokio::io::split(stream);
    let mut reader = BufReader::new(r);
    let mut line = String::new();
    // one request per connection; a request may be large ("download all links")
    reader.read_line(&mut line).await?;
    let reply = match serde_json::from_str::<Request>(line.trim()) {
        Ok(req) => handle(req).await,
        Err(e) => Reply::err(format!("bad request: {e}")),
    };
    let out = serde_json::to_string(&reply).map_err(std::io::Error::other)? + "\n";
    w.write_all(out.as_bytes()).await?;
    w.flush().await?;
    Ok(())
}

/// Native messaging framing (Chrome, Edge, Firefox): a 32-bit little-endian length, then UTF-8 JSON.
pub mod native {
    use std::io::{Read, Write};

    /// Messages from the browser are limited to 64 MiB by the browsers; replies to 1 MiB.
    pub const MAX_IN: usize = 64 << 20;

    pub fn read_message(r: &mut impl Read) -> std::io::Result<Option<Vec<u8>>> {
        let mut len = [0u8; 4];
        match r.read_exact(&mut len) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e),
        }
        let n = u32::from_le_bytes(len) as usize;
        if n > MAX_IN {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "message too large"));
        }
        let mut buf = vec![0u8; n];
        r.read_exact(&mut buf)?;
        Ok(Some(buf))
    }

    pub fn write_message(w: &mut impl Write, json: &[u8]) -> std::io::Result<()> {
        w.write_all(&(json.len() as u32).to_le_bytes())?;
        w.write_all(json)?;
        w.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framing_roundtrip() {
        let mut buf = Vec::new();
        native::write_message(&mut buf, br#"{"type":"ping"}"#).unwrap();
        native::write_message(&mut buf, "{\"type\":\"get_config\",\"x\":\"عربي\"}".as_bytes()).unwrap();
        let mut r = std::io::Cursor::new(buf);
        assert_eq!(native::read_message(&mut r).unwrap().unwrap(), br#"{"type":"ping"}"#);
        assert!(native::read_message(&mut r).unwrap().unwrap().len() > 10);
        assert!(native::read_message(&mut r).unwrap().is_none());
    }

    #[test]
    fn request_json() {
        let r: Request = serde_json::from_str(r#"{"type":"download","item":{"url":"https://a.test/x.zip","cookies":"a=1"}}"#).unwrap();
        assert_eq!(r, Request::Download { item: BrowserItem { url: "https://a.test/x.zip".into(), cookies: Some("a=1".into()), ..Default::default() }, silent: false });
        let p: Request = serde_json::from_str(r#"{"type":"ping"}"#).unwrap();
        assert_eq!(p, Request::Ping);
    }

    #[tokio::test]
    async fn serve_and_send() {
        let ep = test_endpoint("ipc");
        let ep2 = ep.clone();
        tokio::spawn(async move {
            serve(ep2, |req| async move {
                match req {
                    Request::Ping => Reply::ok(serde_json::json!({"version": "test"})),
                    Request::Links { items, .. } => Reply::ok(serde_json::json!({"count": items.len()})),
                    _ => Reply::err("no"),
                }
            })
            .await
            .unwrap();
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        let r = send(&ep, &Request::Ping, Duration::from_secs(2)).await.unwrap();
        assert!(r.ok);
        let items = (0..2000).map(|i| BrowserItem { url: format!("https://a.test/{i}.zip"), ..Default::default() }).collect();
        let r = send(&ep, &Request::Links { page: None, items }, Duration::from_secs(2)).await.unwrap();
        assert_eq!(r.data["count"], 2000);
    }
}
