//! SQLite state (WAL mode). Segment progress is only written after the bytes are flushed to disk,
//! so after a crash or power cut the stored progress is never ahead of the file.

use crate::error::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    Queued,
    Downloading,
    Paused,
    Verifying,
    Completed,
    Failed,
    NeedsNewAddress,
    RemoteChanged,
    DiskFull,
    ChecksumMismatch,
}

impl State {
    pub fn as_str(&self) -> &'static str {
        match self {
            State::Queued => "queued",
            State::Downloading => "downloading",
            State::Paused => "paused",
            State::Verifying => "verifying",
            State::Completed => "completed",
            State::Failed => "failed",
            State::NeedsNewAddress => "needs_new_address",
            State::RemoteChanged => "remote_changed",
            State::DiskFull => "disk_full",
            State::ChecksumMismatch => "checksum_mismatch",
        }
    }
    pub fn parse(s: &str) -> State {
        match s {
            "queued" => State::Queued,
            "downloading" => State::Downloading,
            "verifying" => State::Verifying,
            "completed" => State::Completed,
            "failed" => State::Failed,
            "needs_new_address" => State::NeedsNewAddress,
            "remote_changed" => State::RemoteChanged,
            "disk_full" => State::DiskFull,
            "checksum_mismatch" => State::ChecksumMismatch,
            _ => State::Paused,
        }
    }
    pub fn is_finished(&self) -> bool {
        matches!(self, State::Completed | State::ChecksumMismatch)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HashAlgo {
    Md5,
    Sha1,
    Sha256,
}

impl HashAlgo {
    pub fn as_str(&self) -> &'static str {
        match self {
            HashAlgo::Md5 => "md5",
            HashAlgo::Sha1 => "sha1",
            HashAlgo::Sha256 => "sha256",
        }
    }
    pub fn parse(s: &str) -> Option<HashAlgo> {
        match s.to_ascii_lowercase().replace('-', "").as_str() {
            "md5" => Some(HashAlgo::Md5),
            "sha1" => Some(HashAlgo::Sha1),
            "sha256" => Some(HashAlgo::Sha256),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DownloadRecord {
    pub id: i64,
    pub url: String,
    pub final_url: String,
    pub file_path: String,
    pub total: Option<u64>,
    pub resumable: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub state: State,
    pub max_connections: u32,
    pub checksum: Option<(HashAlgo, String)>,
    pub error: Option<String>,
    pub headers: Vec<(String, String)>,
    pub downloaded: u64,
    pub created_at: i64,
    pub completed_at: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SegRecord {
    pub start: u64,
    pub end: u64,
    pub pos: u64,
}

#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
}

pub fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Store> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Store> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS downloads (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL,
                final_url TEXT NOT NULL,
                file_path TEXT NOT NULL,
                total INTEGER,
                resumable INTEGER NOT NULL,
                etag TEXT,
                last_modified TEXT,
                state TEXT NOT NULL,
                max_connections INTEGER NOT NULL,
                checksum_algo TEXT,
                checksum_expected TEXT,
                error TEXT,
                headers_json TEXT NOT NULL DEFAULT '[]',
                downloaded INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                completed_at INTEGER
            );
            CREATE TABLE IF NOT EXISTS segments (
                download_id INTEGER NOT NULL REFERENCES downloads(id) ON DELETE CASCADE,
                idx INTEGER NOT NULL,
                start INTEGER NOT NULL,
                end INTEGER NOT NULL,
                pos INTEGER NOT NULL,
                PRIMARY KEY (download_id, idx)
            );
            INSERT OR IGNORE INTO meta(key, value) VALUES ('schema_version', '1');
            "#,
        )?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(Store { conn: Arc::new(Mutex::new(conn)) })
    }

    pub fn insert(&self, r: &DownloadRecord) -> Result<i64> {
        let c = self.conn.lock().unwrap();
        c.execute(
            "INSERT INTO downloads (url, final_url, file_path, total, resumable, etag, last_modified, state, max_connections,
              checksum_algo, checksum_expected, error, headers_json, downloaded, created_at, completed_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)",
            params![
                r.url,
                r.final_url,
                r.file_path,
                r.total.map(|v| v as i64),
                r.resumable as i64,
                r.etag,
                r.last_modified,
                r.state.as_str(),
                r.max_connections as i64,
                r.checksum.as_ref().map(|c| c.0.as_str()),
                r.checksum.as_ref().map(|c| c.1.clone()),
                r.error,
                serde_json::to_string(&r.headers).unwrap_or_else(|_| "[]".into()),
                r.downloaded as i64,
                r.created_at,
                r.completed_at,
            ],
        )?;
        Ok(c.last_insert_rowid())
    }

    /// Updates the remote metadata (after a probe or a link refresh).
    pub fn update_remote(&self, id: i64, final_url: &str, total: Option<u64>, resumable: bool, etag: Option<&str>, lm: Option<&str>) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "UPDATE downloads SET final_url=?2, total=?3, resumable=?4, etag=?5, last_modified=?6 WHERE id=?1",
            params![id, final_url, total.map(|v| v as i64), resumable as i64, etag, lm],
        )?;
        Ok(())
    }

    pub fn set_url(&self, id: i64, url: &str) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE downloads SET url=?2 WHERE id=?1", params![id, url])?;
        Ok(())
    }

    pub fn set_file_path(&self, id: i64, path: &str) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE downloads SET file_path=?2 WHERE id=?1", params![id, path])?;
        Ok(())
    }

    pub fn set_state(&self, id: i64, state: State, error: Option<&str>) -> Result<()> {
        let completed = if state == State::Completed { Some(now_secs()) } else { None };
        self.conn.lock().unwrap().execute(
            "UPDATE downloads SET state=?2, error=?3, completed_at=COALESCE(?4, completed_at) WHERE id=?1",
            params![id, state.as_str(), error, completed],
        )?;
        Ok(())
    }

    pub fn set_max_connections(&self, id: i64, n: u32) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE downloads SET max_connections=?2 WHERE id=?1", params![id, n as i64])?;
        Ok(())
    }

    /// Replaces the segment table for a download in one transaction.
    pub fn save_segments(&self, id: i64, segs: &[SegRecord]) -> Result<()> {
        let mut c = self.conn.lock().unwrap();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM segments WHERE download_id=?1", params![id])?;
        {
            let mut st = tx.prepare_cached("INSERT INTO segments (download_id, idx, start, end, pos) VALUES (?1,?2,?3,?4,?5)")?;
            for (i, s) in segs.iter().enumerate() {
                st.execute(params![id, i as i64, s.start as i64, s.end as i64, s.pos as i64])?;
            }
        }
        let done: u64 = segs.iter().map(|s| s.pos - s.start).sum();
        tx.execute("UPDATE downloads SET downloaded=?2 WHERE id=?1", params![id, done as i64])?;
        tx.commit()?;
        Ok(())
    }

    pub fn segments(&self, id: i64) -> Result<Vec<SegRecord>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare_cached("SELECT start, end, pos FROM segments WHERE download_id=?1 ORDER BY start")?;
        let rows = st.query_map(params![id], |r| {
            Ok(SegRecord { start: r.get::<_, i64>(0)? as u64, end: r.get::<_, i64>(1)? as u64, pos: r.get::<_, i64>(2)? as u64 })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn get(&self, id: i64) -> Result<Option<DownloadRecord>> {
        let c = self.conn.lock().unwrap();
        Ok(c.query_row(&format!("{SELECT} WHERE id=?1"), params![id], row_to_record).optional()?)
    }

    pub fn all(&self) -> Result<Vec<DownloadRecord>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare(&format!("{SELECT} ORDER BY id"))?;
        let rows = st.query_map([], row_to_record)?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let c = self.conn.lock().unwrap();
        c.execute("DELETE FROM segments WHERE download_id=?1", params![id])?;
        c.execute("DELETE FROM downloads WHERE id=?1", params![id])?;
        Ok(())
    }
}

const SELECT: &str = "SELECT id, url, final_url, file_path, total, resumable, etag, last_modified, state, max_connections,
    checksum_algo, checksum_expected, error, headers_json, downloaded, created_at, completed_at FROM downloads";

fn row_to_record(r: &rusqlite::Row) -> rusqlite::Result<DownloadRecord> {
    let algo: Option<String> = r.get(10)?;
    let expected: Option<String> = r.get(11)?;
    let headers_json: String = r.get(13)?;
    Ok(DownloadRecord {
        id: r.get(0)?,
        url: r.get(1)?,
        final_url: r.get(2)?,
        file_path: r.get(3)?,
        total: r.get::<_, Option<i64>>(4)?.map(|v| v as u64),
        resumable: r.get::<_, i64>(5)? != 0,
        etag: r.get(6)?,
        last_modified: r.get(7)?,
        state: State::parse(&r.get::<_, String>(8)?),
        max_connections: r.get::<_, i64>(9)? as u32,
        checksum: match (algo.and_then(|a| HashAlgo::parse(&a)), expected) {
            (Some(a), Some(e)) => Some((a, e)),
            _ => None,
        },
        error: r.get(12)?,
        headers: serde_json::from_str(&headers_json).unwrap_or_default(),
        downloaded: r.get::<_, i64>(14)? as u64,
        created_at: r.get(15)?,
        completed_at: r.get(16)?,
    })
}
