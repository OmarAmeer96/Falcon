//! The local connection between the browser's native messaging host (`falcon-host`) and the
//! running Falcon app. One JSON request per line, one JSON reply per line.
//!
//! Windows: a named pipe that only the current user can open. Its name is random and different each
//! time Falcon starts, and is left in a file in the user's profile, so another program can't take the
//! name first. The host also checks who is at the other end before it sends anything (cookies).
//! Other systems (tests): a Unix socket.

mod pending;
mod transport;
#[cfg(windows)]
mod win;

pub use pending::Pending;
pub use transport::{send, serve, serve_when_ready, SendError, MAX_REQUEST};

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Settings that only exist for tests: environment variables that send Falcon's parts elsewhere.
/// Release builds ignore them, otherwise any program that can set a variable could redirect the
/// browser's cookies or start another program in Falcon's place.
pub fn test_override(name: &str) -> Option<String> {
    if cfg!(any(debug_assertions, feature = "test-overrides")) {
        std::env::var(name).ok().filter(|v| !v.is_empty())
    } else {
        None
    }
}

/// Where Falcon and its browser helper keep their small shared files.
pub fn run_dir() -> PathBuf {
    if let Some(d) = test_override("FALCON_RUN_DIR") {
        return d.into();
    }
    std::env::var_os(if cfg!(windows) { "LOCALAPPDATA" } else { "HOME" }).map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Falcon").join("run")
}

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
    /// A download the browser was about to start. Whether Falcon asks first is the user's setting in
    /// Falcon; the sender has no say in it.
    Download { item: BrowserItem },
    /// "Download all links": Falcon shows a list to choose from.
    Links { page: Option<String>, items: Vec<BrowserItem> },
    /// A video or audio stream found on a page (direct file, HLS or DASH).
    Media { page: Option<String>, items: Vec<BrowserItem> },
}

impl Request {
    /// Whether it asks Falcon to do something (and so must never be done twice).
    pub fn is_action(&self) -> bool {
        !matches!(self, Request::Ping | Request::GetConfig)
    }
}

/// A request as it travels: with an id, so that the same one arriving twice is done once.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(flatten)]
    pub request: Request,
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

fn endpoint_file() -> PathBuf {
    run_dir().join("connection")
}

/// Where the running Falcon listens, or `None` when it never started for this user.
pub fn endpoint() -> Option<String> {
    if let Some(e) = test_override("FALCON_IPC") {
        return Some(e);
    }
    let name = std::fs::read_to_string(endpoint_file()).ok()?;
    let name = name.trim();
    // only ever one of our own local names, whatever is in the file
    let ok = if cfg!(windows) { name.strip_prefix(r"\\.\pipe\falcon-").is_some_and(|r| r.len() == 32 && r.bytes().all(|b| b.is_ascii_hexdigit())) } else { name.starts_with('/') };
    ok.then(|| name.to_string())
}

/// A new connection name for a Falcon that is starting. [`publish_endpoint`] tells the host about it.
pub fn new_endpoint() -> std::io::Result<String> {
    if let Some(e) = test_override("FALCON_IPC") {
        return Ok(e);
    }
    #[cfg(windows)]
    {
        Ok(format!(r"\\.\pipe\falcon-{}", win::random_hex()?))
    }
    #[cfg(not(windows))]
    {
        std::fs::create_dir_all(run_dir())?;
        Ok(run_dir().join("connection.sock").to_string_lossy().into_owned())
    }
}

/// Leaves the connection name where the host looks for it (written whole, then moved into place).
pub fn publish_endpoint(name: &str) -> std::io::Result<()> {
    if test_override("FALCON_IPC").is_some() {
        return Ok(());
    }
    let f = endpoint_file();
    std::fs::create_dir_all(run_dir())?;
    let tmp = f.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, name)?;
    std::fs::rename(&tmp, &f)
}

/// Native messaging framing (Chrome, Edge, Firefox): a 32-bit little-endian length, then UTF-8 JSON.
pub mod native {
    use std::io::{Read, Write};

    /// Largest message taken from the browser (5,000 links with their cookies stay well below it).
    pub const MAX_IN: usize = crate::MAX_REQUEST;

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
        // grows as the bytes arrive: a wrong length costs nothing
        let mut buf = Vec::new();
        r.take(n as u64).read_to_end(&mut buf)?;
        if buf.len() < n {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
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
        assert_eq!(r, Request::Download { item: BrowserItem { url: "https://a.test/x.zip".into(), cookies: Some("a=1".into()), ..Default::default() } });
        let p: Request = serde_json::from_str(r#"{"type":"ping"}"#).unwrap();
        assert_eq!(p, Request::Ping);
    }

    #[test]
    fn envelopes_and_old_messages() {
        let e: Envelope = serde_json::from_str(r#"{"id":"x1","type":"download","item":{"url":"https://a.test/x.zip"},"silent":true}"#).unwrap();
        assert_eq!(e.id.as_deref(), Some("x1"));
        assert!(e.request.is_action());
        let old: Envelope = serde_json::from_str(r#"{"type":"ping"}"#).unwrap();
        assert_eq!(old, Envelope { id: None, request: Request::Ping });
    }

    #[test]
    fn wrong_lengths_dont_allocate_or_panic() {
        for len in [0u32, 1, 5, MAX_REQUEST as u32, MAX_REQUEST as u32 + 1, u32::MAX] {
            let mut m = len.to_le_bytes().to_vec();
            m.extend_from_slice(b"abc");
            let r = native::read_message(&mut std::io::Cursor::new(m));
            assert_eq!(r.is_ok(), len <= 3, "length {len}");
        }
    }

    /// Whatever a browser, a broken extension or another program writes: an answer or an error, never
    /// a panic, and a message that is understood survives being passed on.
    #[test]
    fn random_messages() {
        let seeds = [
            r#"{"id":"x1","type":"download","item":{"url":"https://a.test/x.zip","final_url":"https://b.test/","filename":"\u0645.zip","size":18446744073709551615,"cookies":"a=1"}}"#,
            r#"{"type":"links","page":null,"items":[{"url":"ftp://a.test/"},{"url":"","title":"\ud83d\ude00"}]}"#,
            r#"{"type":"media","page":"https://a.test/","items":[{"url":"https://a.test/m.m3u8","kind":"hls"}],"silent":true}"#,
            r#"{"type":"get_config","id":null}"#,
        ];
        let mut rnd = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            rnd ^= rnd << 13;
            rnd ^= rnd >> 7;
            rnd ^= rnd << 17;
            rnd as usize
        };
        let mut understood = 0;
        for i in 0..60_000 {
            let mut m = seeds[i % seeds.len()].as_bytes().to_vec();
            for _ in 0..next() % 4 {
                let at = next() % m.len().max(1);
                if m.is_empty() {
                    break;
                }
                match next() % 5 {
                    0 => m[at] = next() as u8,
                    1 => m.insert(at, b"{}[]\",:\\0e-"[next() % 11]),
                    2 => drop(m.remove(at)),
                    3 => m.truncate(at + 1),
                    _ => {
                        let part = m[at..].to_vec();
                        m.extend(part);
                    }
                }
            }
            let mut framed = Vec::new();
            native::write_message(&mut framed, &m).unwrap();
            if next() % 8 == 0 {
                let at = next() % 4;
                framed[at] = next() as u8;
            }
            let Ok(Some(got)) = native::read_message(&mut std::io::Cursor::new(framed)) else { continue };
            if let Ok(e) = serde_json::from_slice::<Envelope>(&got) {
                understood += 1;
                let again: Envelope = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
                assert_eq!(again, e);
            }
        }
        assert!(understood > 10_000, "{understood}");
    }
}
