//! SQLite state (WAL mode). Segment progress is only written after the bytes are flushed to disk,
//! so after a crash or power cut the stored progress is never ahead of the file.

use crate::error::Result;
use crate::schedule::{AfterDone, ScheduleRecord};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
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
    /// Category key (video, music, documents, compressed, programs, general).
    pub category: String,
    /// Queue this download belongs to (1 = main queue).
    pub queue_id: i64,
    /// Order inside its queue (lower runs first).
    pub queue_pos: i64,
    /// Per-download speed limit in bytes/s (0 = none).
    pub speed_limit: u64,
    /// Streaming video (HLS/DASH): JSON of `media::MediaSpec`. `None` for ordinary files.
    pub media: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct QueueRecord {
    pub id: i64,
    pub name: String,
    /// Downloads this queue runs at the same time (0 = no limit).
    pub max_active: u32,
    /// Whether the queue is processing its waiting downloads.
    pub running: bool,
    pub position: i64,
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
    path: Option<PathBuf>,
    repair: Option<Repair>,
}

/// What happened when the saved list was damaged.
#[derive(Clone, Debug, PartialEq)]
pub enum Repair {
    /// Yesterday's copy (or a little older) was used.
    FromBackup,
    /// There was no usable copy: the list starts empty.
    StartedOver,
}

const SCHEMA: i64 = 5;

fn is_damaged(e: &rusqlite::Error) -> bool {
    matches!(e.sqlite_error_code(), Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase))
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(ending);
    p.into()
}

/// Headers that anyone may read, and the private ones (encrypted), as they are stored.
fn split_headers(headers: &[(String, String)]) -> (String, Option<String>) {
    let (open, private): (Vec<_>, Vec<_>) = headers.iter().cloned().partition(|(k, _)| crate::web::is_public(k));
    let json = |h: &Vec<(String, String)>| serde_json::to_string(h).unwrap_or_else(|_| "[]".into());
    (json(&open), if private.is_empty() { None } else { crate::vault::seal(&json(&private)) })
}

/// Finished downloads don't need their cookies any more, unless their queue checks its files for
/// newer versions.
const FORGET_SECRETS: &str = "UPDATE downloads SET secret=NULL WHERE secret IS NOT NULL AND state='completed'
    AND NOT EXISTS (SELECT 1 FROM schedules s WHERE s.queue_id=downloads.queue_id AND s.enabled=1 AND s.sync_minutes>0)";

pub fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

const BUSY: std::time::Duration = std::time::Duration::from_secs(5);

enum OpenError {
    Db(rusqlite::Error),
    /// Saved by a newer Falcon.
    Newer,
}

impl From<rusqlite::Error> for OpenError {
    fn from(e: rusqlite::Error) -> Self {
        OpenError::Db(e)
    }
}

impl From<OpenError> for crate::Error {
    fn from(e: OpenError) -> Self {
        match e {
            OpenError::Db(e) => e.into(),
            OpenError::Newer => crate::Error::Invalid("The list of downloads was saved by a newer version of Falcon. Install that version again to open it.".into()),
        }
    }
}

impl Store {
    /// Opens the saved list. A damaged one is put aside (`<name>.broken-<time>`) and the latest
    /// copy takes its place; `repair` then says so.
    pub fn open(path: &Path) -> Result<Store> {
        let try_open = || Connection::open(path).map_err(OpenError::from).and_then(Self::init);
        let mut store = match try_open() {
            Ok(s) => Ok(s),
            Err(OpenError::Db(e)) if is_damaged(&e) => {
                let aside = beside(path, &format!(".broken-{}", now_secs()));
                std::fs::rename(path, &aside).map_err(crate::Error::from_io)?;
                for end in ["-wal", "-shm"] {
                    let _ = std::fs::rename(beside(path, end), beside(&aside, end));
                }
                let copy = beside(path, ".backup");
                let restored = std::fs::copy(&copy, path).is_ok().then(try_open).and_then(|r| r.ok());
                let repair = if restored.is_some() { Repair::FromBackup } else { Repair::StartedOver };
                let store = match restored {
                    Some(s) => Ok(s),
                    None => {
                        for end in ["", "-wal", "-shm"] {
                            let _ = std::fs::remove_file(beside(path, end)); // the copy was damaged too
                        }
                        try_open()
                    }
                };
                store.map(|s| Store { repair: Some(repair), ..s })
            }
            Err(e) => Err(e),
        }?;
        store.path = Some(path.to_path_buf());
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Store> {
        Ok(Self::init(Connection::open_in_memory()?)?)
    }

    /// Whether the saved list was damaged and what was done about it.
    pub fn repair(&self) -> Option<Repair> {
        self.repair.clone()
    }

    /// Keeps a copy of the list for the day it gets damaged, at most once a day.
    pub fn back_up(&self) -> Result<bool> {
        let Some(path) = &self.path else { return Ok(false) };
        let copy = beside(path, ".backup");
        let age = std::fs::metadata(&copy).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a < std::time::Duration::from_secs(24 * 3600)) {
            return Ok(false);
        }
        let tmp = beside(path, ".backup-new");
        let _ = std::fs::remove_file(&tmp);
        // a connection of its own, so that nothing waits for the copy
        let c = Connection::open(path)?;
        c.busy_timeout(BUSY)?;
        c.execute("VACUUM INTO ?1", params![tmp.to_string_lossy()])?;
        std::fs::rename(&tmp, &copy).map_err(crate::Error::from_io)?;
        Ok(true)
    }

    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        // a panic elsewhere must not lock everyone out: an unfinished transaction was rolled back
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn init(conn: Connection) -> std::result::Result<Store, OpenError> {
        conn.busy_timeout(BUSY)?;
        let check: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if check != "ok" {
            return Err(OpenError::Db(rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT), Some(check))));
        }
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
        let v = schema_version(&conn)?;
        if v > SCHEMA {
            return Err(OpenError::Newer);
        }
        migrate(&conn, v)?;
        conn.execute(FORGET_SECRETS, [])?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(Store { conn: Arc::new(Mutex::new(conn)), path: None, repair: None })
    }

    /// Adds a download. Returns its id and its place in the queue.
    pub fn insert(&self, r: &DownloadRecord) -> Result<(i64, i64)> {
        let (open, secret) = split_headers(&r.headers);
        let c = self.db();
        c.execute(
            "INSERT INTO downloads (url, final_url, file_path, total, resumable, etag, last_modified, state, max_connections,
              checksum_algo, checksum_expected, error, headers_json, downloaded, created_at, completed_at,
              category, queue_id, queue_pos, speed_limit, media, secret)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,
               COALESCE(NULLIF(?19, 0), (SELECT COALESCE(MAX(queue_pos), 0) + 1 FROM downloads WHERE queue_id=?18)), ?20, ?21, ?22)",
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
                open,
                r.downloaded as i64,
                r.created_at,
                r.completed_at,
                r.category,
                r.queue_id,
                r.queue_pos,
                r.speed_limit as i64,
                r.media,
                secret,
            ],
        )?;
        let id = c.last_insert_rowid();
        let pos = c.query_row("SELECT queue_pos FROM downloads WHERE id=?1", params![id], |r| r.get(0))?;
        Ok((id, pos))
    }

    /// (id, queue, place) of every download.
    pub fn queue_order(&self) -> Result<Vec<(i64, i64, i64)>> {
        let c = self.db();
        let mut st = c.prepare("SELECT id, queue_id, queue_pos FROM downloads")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    /// Sets the state of many downloads in one transaction, and clears their errors.
    pub fn set_states(&self, ids: &[i64], state: State) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let mut c = self.db();
        let tx = c.transaction()?;
        {
            let mut st = tx.prepare_cached("UPDATE downloads SET state=?2, error=NULL WHERE id=?1")?;
            for id in ids {
                st.execute(params![id, state.as_str()])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Updates the remote metadata (after a probe or a link refresh).
    pub fn update_remote(&self, id: i64, final_url: &str, total: Option<u64>, resumable: bool, etag: Option<&str>, lm: Option<&str>) -> Result<()> {
        self.db().execute(
            "UPDATE downloads SET final_url=?2, total=?3, resumable=?4, etag=?5, last_modified=?6 WHERE id=?1",
            params![id, final_url, total.map(|v| v as i64), resumable as i64, etag, lm],
        )?;
        Ok(())
    }

    /// Progress of a streaming download (no byte segments): bytes so far and the estimated size.
    pub fn set_downloaded(&self, id: i64, downloaded: u64, total: Option<u64>) -> Result<()> {
        self.db().execute("UPDATE downloads SET downloaded=?2, total=?3 WHERE id=?1", params![id, downloaded as i64, total.map(|v| v as i64)])?;
        Ok(())
    }

    /// Starts a finished download over (periodic sync found the file changed). The old file is
    /// replaced only when the new one is complete.
    pub fn restart_for_sync(&self, id: i64) -> Result<()> {
        let mut c = self.db();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM segments WHERE download_id=?1", params![id])?;
        tx.execute(FORGET_PROGRESS, params![progress_key(id)])?;
        tx.execute(
            "UPDATE downloads SET state='queued', error=NULL, downloaded=0, completed_at=NULL, replace_file=1, in_place=0 WHERE id=?1",
            params![id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn replace_file(&self, id: i64) -> Result<bool> {
        Ok(self.db().query_row("SELECT replace_file FROM downloads WHERE id=?1", params![id], |r| r.get::<_, i64>(0))? != 0)
    }

    /// The site asked for Windows sign-in: use WinHTTP for this download from now on.
    pub fn set_windows_auth(&self, id: i64) -> Result<()> {
        self.db().execute("UPDATE downloads SET windows_auth=1 WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn windows_auth(&self, id: i64) -> Result<bool> {
        Ok(self.db().query_row("SELECT windows_auth FROM downloads WHERE id=?1", params![id], |r| r.get::<_, i64>(0))? != 0)
    }

    /// Remembers that the file at `path` is (or is about to be) this download's finished file, `size`
    /// bytes long. Written before the partial file gets its real name, so that a crash right after
    /// doesn't download everything again.
    pub fn set_in_place(&self, id: i64, path: &str, size: u64) -> Result<()> {
        self.db().execute("UPDATE downloads SET in_place=1, file_path=?2, total=?3, downloaded=?3 WHERE id=?1", params![id, path, size as i64])?;
        Ok(())
    }

    pub fn in_place(&self, id: i64) -> Result<bool> {
        Ok(self.db().query_row("SELECT in_place FROM downloads WHERE id=?1", params![id], |r| r.get::<_, i64>(0)).optional()?.unwrap_or(0) != 0)
    }

    /// The finished file is no longer good (or no longer there): the next one replaces it.
    pub fn start_over(&self, id: i64, replace: bool) -> Result<()> {
        self.db().execute("UPDATE downloads SET in_place=0, replace_file=?2 WHERE id=?1", params![id, replace as i64])?;
        Ok(())
    }

    /// A new address, with the headers that may still go there.
    pub fn set_url(&self, id: i64, url: &str, headers: &[(String, String)]) -> Result<()> {
        let (open, secret) = split_headers(headers);
        self.db().execute("UPDATE downloads SET url=?2, headers_json=?3, secret=?4 WHERE id=?1", params![id, url, open, secret])?;
        Ok(())
    }

    pub fn has_url(&self, url: &str) -> Result<bool> {
        Ok(self.db().query_row("SELECT EXISTS(SELECT 1 FROM downloads WHERE url=?1)", params![url], |r| r.get(0))?)
    }

    pub fn set_file_path(&self, id: i64, path: &str) -> Result<()> {
        self.db().execute("UPDATE downloads SET file_path=?2 WHERE id=?1", params![id, path])?;
        Ok(())
    }

    pub fn set_state(&self, id: i64, state: State, error: Option<&str>) -> Result<()> {
        let completed = if state == State::Completed { Some(now_secs()) } else { None };
        let mut c = self.db();
        let tx = c.transaction()?;
        tx.prepare_cached("UPDATE downloads SET state=?2, error=?3, completed_at=COALESCE(?4, completed_at) WHERE id=?1")?
            .execute(params![id, state.as_str(), error, completed])?;
        if state == State::Completed {
            tx.prepare_cached(&format!("{FORGET_SECRETS} AND id=?1"))?.execute(params![id])?;
            tx.prepare_cached("UPDATE downloads SET replace_file=0 WHERE id=?1")?.execute(params![id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_max_connections(&self, id: i64, n: u32) -> Result<()> {
        self.db().execute("UPDATE downloads SET max_connections=?2 WHERE id=?1", params![id, n as i64])?;
        Ok(())
    }

    /// Rows written since the database was opened (tests check that an idle download writes nothing).
    pub fn rows_written(&self) -> u64 {
        self.db().total_changes()
    }

    /// Replaces the segment table for a download in one transaction.
    pub fn save_segments(&self, id: i64, segs: &[SegRecord]) -> Result<()> {
        let mut c = self.db();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM segments WHERE download_id=?1", params![id])?;
        tx.execute(FORGET_PROGRESS, params![progress_key(id)])?;
        {
            let mut st = tx.prepare_cached("INSERT INTO segments (download_id, idx, start, end, pos) VALUES (?1,?2,?3,?4,?5)")?;
            for (i, s) in segs.iter().enumerate() {
                st.execute(params![id, i as i64, s.start as i64, s.end as i64, s.pos as i64])?;
            }
        }
        tx.execute("UPDATE downloads SET downloaded=?2 WHERE id=?1", params![id, done_bytes(segs) as i64])?;
        tx.commit()?;
        Ok(())
    }

    /// Saves only the parts that changed since `old` was saved (parts are only ever added at the end).
    pub fn update_segments(&self, id: i64, old: &[SegRecord], new: &[SegRecord]) -> Result<()> {
        if new.len() < old.len() {
            return self.save_segments(id, new);
        }
        let changed: Vec<(usize, &SegRecord)> = new.iter().enumerate().filter(|(i, s)| old.get(*i) != Some(*s)).collect();
        if changed.is_empty() {
            return Ok(());
        }
        let mut c = self.db();
        let tx = c.transaction()?;
        {
            let mut st = tx.prepare_cached(
                "INSERT INTO segments (download_id, idx, start, end, pos) VALUES (?1,?2,?3,?4,?5)
                 ON CONFLICT(download_id, idx) DO UPDATE SET start=excluded.start, end=excluded.end, pos=excluded.pos",
            )?;
            for (i, s) in changed {
                st.execute(params![id, i as i64, s.start as i64, s.end as i64, s.pos as i64])?;
            }
            tx.prepare_cached("UPDATE downloads SET downloaded=?2 WHERE id=?1")?.execute(params![id, done_bytes(new) as i64])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Notes how far a running download is, without waiting for the drive: true as long as the computer
    /// runs (`boot`), but after a power cut some of it may not have reached the drive.
    pub fn note_progress(&self, id: i64, boot: &str, segs: &[SegRecord]) -> Result<()> {
        let note = ProgressNote { boot: boot.into(), segs: segs.to_vec() };
        self.set_meta(&progress_key(id), &serde_json::to_string(&note).map_err(|e| crate::Error::Invalid(e.to_string()))?)
    }

    /// The last note, if Falcon ended without `forget_progress` since the computer started.
    pub fn noted_progress(&self, id: i64, boot: &str) -> Result<Option<Vec<SegRecord>>> {
        let note = self.get_meta(&progress_key(id))?.and_then(|j| serde_json::from_str::<ProgressNote>(&j).ok());
        Ok(note.filter(|n| n.boot == boot).map(|n| n.segs))
    }

    pub fn forget_progress(&self, id: i64) -> Result<()> {
        self.db().execute(FORGET_PROGRESS, params![progress_key(id)])?;
        Ok(())
    }

    pub fn segments(&self, id: i64) -> Result<Vec<SegRecord>> {
        let c = self.db();
        let mut st = c.prepare_cached("SELECT start, end, pos FROM segments WHERE download_id=?1 ORDER BY start")?;
        let rows = st.query_map(params![id], |r| {
            Ok(SegRecord { start: r.get::<_, i64>(0)? as u64, end: r.get::<_, i64>(1)? as u64, pos: r.get::<_, i64>(2)? as u64 })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    /// One download, with its private headers (cookies, logins). Lists of downloads leave them out.
    pub fn get(&self, id: i64) -> Result<Option<DownloadRecord>> {
        let found = {
            let c = self.db();
            let mut st = c.prepare_cached(&format!("{SELECT} WHERE id=?1"))?;
            st.query_row(params![id], |r| Ok((row_to_record(r)?, r.get::<_, Option<String>>(22)?))).optional()?
        };
        Ok(found.map(|(mut rec, secret)| {
            let private: Option<Vec<(String, String)>> = secret.and_then(|s| crate::vault::open(&s)).and_then(|j| serde_json::from_str(&j).ok());
            rec.headers.extend(private.unwrap_or_default());
            rec
        }))
    }

    /// The records of these downloads (those that exist), read in one go.
    pub fn get_many(&self, ids: &[i64]) -> Result<Vec<DownloadRecord>> {
        let c = self.db();
        let mut st = c.prepare_cached(&format!("{SELECT} WHERE id=?1"))?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            out.extend(st.query_row(params![id], row_to_record).optional()?);
        }
        Ok(out)
    }

    pub fn all(&self) -> Result<Vec<DownloadRecord>> {
        let c = self.db();
        let mut st = c.prepare(&format!("{SELECT} ORDER BY id"))?;
        let rows = st.query_map([], row_to_record)?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn set_category(&self, id: i64, category: &str) -> Result<()> {
        self.db().execute("UPDATE downloads SET category=?2 WHERE id=?1", params![id, category])?;
        Ok(())
    }

    pub fn set_speed_limit(&self, id: i64, bytes_per_sec: u64) -> Result<()> {
        self.db().execute("UPDATE downloads SET speed_limit=?2 WHERE id=?1", params![id, bytes_per_sec as i64])?;
        Ok(())
    }

    /// Moves a download to the end of a queue. Returns its place there.
    pub fn set_queue(&self, id: i64, queue_id: i64) -> Result<i64> {
        let c = self.db();
        c.execute(
            "UPDATE downloads SET queue_id=?2, queue_pos=(SELECT COALESCE(MAX(queue_pos), 0) + 1 FROM downloads WHERE queue_id=?2) WHERE id=?1",
            params![id, queue_id],
        )?;
        Ok(c.query_row("SELECT queue_pos FROM downloads WHERE id=?1", params![id], |r| r.get(0)).optional()?.unwrap_or(0))
    }

    /// Rewrites the order of a queue: `ids` first, in that order, then any others as they were.
    pub fn reorder_queue(&self, queue_id: i64, ids: &[i64]) -> Result<()> {
        let mut c = self.db();
        let tx = c.transaction()?;
        let rest: Vec<i64> = {
            let mut st = tx.prepare("SELECT id FROM downloads WHERE queue_id=?1 ORDER BY queue_pos, id")?;
            let rows = st.query_map(params![queue_id], |r| r.get::<_, i64>(0))?;
            {
                let first: std::collections::HashSet<i64> = ids.iter().copied().collect();
                rows.collect::<std::result::Result<Vec<_>, _>>()?.into_iter().filter(|i| !first.contains(i)).collect()
            }
        };
        {
            let mut up = tx.prepare("UPDATE downloads SET queue_pos=?2 WHERE id=?1 AND queue_id=?3")?;
            for (pos, id) in ids.iter().chain(rest.iter()).enumerate() {
                up.execute(params![id, pos as i64 + 1, queue_id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn queues(&self) -> Result<Vec<QueueRecord>> {
        let c = self.db();
        let mut st = c.prepare("SELECT id, name, max_active, running, position FROM queues ORDER BY position, id")?;
        let rows = st.query_map([], |r| {
            Ok(QueueRecord { id: r.get(0)?, name: r.get(1)?, max_active: r.get::<_, i64>(2)? as u32, running: r.get::<_, i64>(3)? != 0, position: r.get(4)? })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn add_queue(&self, name: &str, max_active: u32) -> Result<i64> {
        let c = self.db();
        c.execute(
            "INSERT INTO queues (name, max_active, running, position) VALUES (?1, ?2, 0, (SELECT COALESCE(MAX(position), 0) + 1 FROM queues))",
            params![name, max_active as i64],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn update_queue(&self, q: &QueueRecord) -> Result<()> {
        self.db().execute(
            "UPDATE queues SET name=?2, max_active=?3, running=?4 WHERE id=?1",
            params![q.id, q.name, q.max_active as i64, q.running as i64],
        )?;
        Ok(())
    }

    /// Deletes a queue; its downloads move to the main queue. The main queue can't be deleted.
    pub fn delete_queue(&self, id: i64) -> Result<()> {
        if id == 1 {
            return Ok(());
        }
        let mut c = self.db();
        let tx = c.transaction()?;
        tx.execute(
            "UPDATE downloads SET queue_id=1, queue_pos=queue_pos + (SELECT COALESCE(MAX(queue_pos), 0) FROM downloads WHERE queue_id=1) WHERE queue_id=?1",
            params![id],
        )?;
        tx.execute("DELETE FROM queues WHERE id=?1", params![id])?;
        tx.execute("DELETE FROM schedules WHERE queue_id=?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    /// A free-form setting kept with the downloads (the app stores its settings JSON here).
    pub fn get_meta(&self, key: &str) -> Result<Option<String>> {
        let c = self.db();
        Ok(c.query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| r.get(0)).optional()?)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.db().execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn schedules(&self) -> Result<Vec<ScheduleRecord>> {
        let c = self.db();
        let mut st = c.prepare(
            "SELECT id, queue_id, enabled, start_min, stop_min, days, once_date, after_done, sync_minutes, last_start, last_stop, last_sync FROM schedules ORDER BY id",
        )?;
        let rows = st.query_map([], |r| {
            Ok(ScheduleRecord {
                id: r.get(0)?,
                queue_id: r.get(1)?,
                enabled: r.get::<_, i64>(2)? != 0,
                start_min: r.get::<_, Option<i64>>(3)?.map(|v| v as u32),
                stop_min: r.get::<_, Option<i64>>(4)?.map(|v| v as u32),
                days: r.get::<_, i64>(5)? as u8,
                once_date: r.get(6)?,
                after_done: AfterDone::parse(&r.get::<_, String>(7)?),
                sync_minutes: r.get::<_, i64>(8)? as u32,
                last_start: r.get(9)?,
                last_stop: r.get(10)?,
                last_sync: r.get(11)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    /// Adds or replaces (when `id` > 0) a schedule. Returns its id.
    pub fn save_schedule(&self, s: &ScheduleRecord) -> Result<i64> {
        let c = self.db();
        let p = params![
            s.queue_id,
            s.enabled as i64,
            s.start_min.map(|v| v as i64),
            s.stop_min.map(|v| v as i64),
            s.days as i64,
            s.once_date,
            s.after_done.as_str(),
            s.sync_minutes as i64,
            s.last_start,
            s.last_stop,
            s.last_sync
        ];
        if s.id > 0 {
            c.execute(
                "UPDATE schedules SET queue_id=?1, enabled=?2, start_min=?3, stop_min=?4, days=?5, once_date=?6, after_done=?7, sync_minutes=?8, last_start=MAX(last_start, ?9), last_stop=MAX(last_stop, ?10), last_sync=MAX(last_sync, ?11) WHERE id=?12",
                rusqlite::params_from_iter(p.iter().copied().chain(std::iter::once(&s.id as &dyn rusqlite::ToSql))),
            )?;
            Ok(s.id)
        } else {
            c.execute(
                "INSERT INTO schedules (queue_id, enabled, start_min, stop_min, days, once_date, after_done, sync_minutes, last_start, last_stop, last_sync) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
                p,
            )?;
            Ok(c.last_insert_rowid())
        }
    }

    /// Notes when a schedule last did something, leaving alone what the user may be editing.
    pub fn touch_schedule(&self, s: &ScheduleRecord) -> Result<()> {
        self.db().execute("UPDATE schedules SET last_start=?2, last_stop=?3, last_sync=?4 WHERE id=?1", params![s.id, s.last_start, s.last_stop, s.last_sync])?;
        Ok(())
    }

    pub fn grabber_projects(&self) -> Result<Vec<crate::grabber::GrabberProject>> {
        let c = self.db();
        let mut st = c.prepare("SELECT id, json FROM grabber_projects ORDER BY id")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = Vec::new();
        for row in rows {
            let (id, json) = row?;
            if let Ok(mut p) = serde_json::from_str::<crate::grabber::GrabberProject>(&json) {
                p.id = id;
                out.push(p);
            }
        }
        Ok(out)
    }

    pub fn save_grabber_project(&self, p: &crate::grabber::GrabberProject) -> Result<i64> {
        let c = self.db();
        let json = serde_json::to_string(p).map_err(|e| crate::Error::Invalid(e.to_string()))?;
        if p.id > 0 {
            // (the time of the last run is the later one: it may have run while the user edited it)
            c.execute("UPDATE grabber_projects SET json=json_set(?1, '$.last_run', MAX(?3, COALESCE(json_extract(json, '$.last_run'), 0))) WHERE id=?2", params![json, p.id, p.last_run])?;
            Ok(p.id)
        } else {
            c.execute("INSERT INTO grabber_projects (json) VALUES (?1)", params![json])?;
            Ok(c.last_insert_rowid())
        }
    }

    /// Notes when a project ran, leaving the rest as it is.
    pub fn touch_grabber_project(&self, id: i64, at: i64) -> Result<()> {
        self.db().execute("UPDATE grabber_projects SET json=json_set(json, '$.last_run', ?2) WHERE id=?1", params![id, at])?;
        Ok(())
    }

    /// Every address in the list.
    pub fn urls(&self) -> Result<std::collections::HashSet<String>> {
        let c = self.db();
        let mut st = c.prepare("SELECT url FROM downloads")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn delete_grabber_project(&self, id: i64) -> Result<()> {
        self.db().execute("DELETE FROM grabber_projects WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn delete_schedule(&self, id: i64) -> Result<()> {
        self.db().execute("DELETE FROM schedules WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let mut c = self.db();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM segments WHERE download_id=?1", params![id])?;
        tx.execute(FORGET_PROGRESS, params![progress_key(id)])?;
        tx.execute("DELETE FROM downloads WHERE id=?1", params![id])?;
        tx.commit()?;
        Ok(())
    }
}

const FORGET_PROGRESS: &str = "DELETE FROM meta WHERE key=?1";

/// See `Store::note_progress`.
#[derive(Serialize, Deserialize)]
struct ProgressNote {
    boot: String,
    segs: Vec<SegRecord>,
}

fn progress_key(id: i64) -> String {
    format!("progress:{id}")
}

pub(crate) fn done_bytes(segs: &[SegRecord]) -> u64 {
    segs.iter().map(|s| s.pos.saturating_sub(s.start)).sum()
}

const SELECT: &str = "SELECT id, url, final_url, file_path, total, resumable, etag, last_modified, state, max_connections,
    checksum_algo, checksum_expected, error, headers_json, downloaded, created_at, completed_at,
    category, queue_id, queue_pos, speed_limit, media, secret FROM downloads";

fn schema_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get::<_, String>(0)).map(|s| s.parse().unwrap_or(1))
}

/// Schema upgrades. Version 2 (M2) adds categories, queues and per-download limits.
fn migrate(conn: &Connection, v: i64) -> rusqlite::Result<()> {
    if v < 2 {
        conn.execute_batch(
            r#"
            BEGIN;
            ALTER TABLE downloads ADD COLUMN category TEXT NOT NULL DEFAULT 'general';
            ALTER TABLE downloads ADD COLUMN queue_id INTEGER NOT NULL DEFAULT 1;
            ALTER TABLE downloads ADD COLUMN queue_pos INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE downloads ADD COLUMN speed_limit INTEGER NOT NULL DEFAULT 0;
            UPDATE downloads SET queue_pos = id;
            CREATE TABLE IF NOT EXISTS queues (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                max_active INTEGER NOT NULL DEFAULT 3,
                running INTEGER NOT NULL DEFAULT 1,
                position INTEGER NOT NULL DEFAULT 0
            );
            INSERT OR IGNORE INTO queues (id, name, max_active, running, position) VALUES (1, 'Main queue', 3, 1, 0);
            CREATE INDEX IF NOT EXISTS downloads_queue ON downloads(queue_id, queue_pos);
            UPDATE meta SET value='2' WHERE key='schema_version';
            COMMIT;
            "#,
        )?;
    }
    if v < 3 {
        // M3: streaming video downloads
        conn.execute_batch(
            r#"
            BEGIN;
            ALTER TABLE downloads ADD COLUMN media TEXT;
            UPDATE meta SET value='3' WHERE key='schema_version';
            COMMIT;
            "#,
        )?;
    }
    if v < 4 {
        // M4: schedules (one per queue or more)
        conn.execute_batch(
            r#"
            BEGIN;
            CREATE TABLE IF NOT EXISTS schedules (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                queue_id INTEGER NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                start_min INTEGER,
                stop_min INTEGER,
                days INTEGER NOT NULL DEFAULT 127,
                once_date TEXT,
                after_done TEXT NOT NULL DEFAULT 'nothing',
                sync_minutes INTEGER NOT NULL DEFAULT 0,
                last_start INTEGER NOT NULL DEFAULT 0,
                last_stop INTEGER NOT NULL DEFAULT 0,
                last_sync INTEGER NOT NULL DEFAULT 0
            );
            ALTER TABLE downloads ADD COLUMN replace_file INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE downloads ADD COLUMN windows_auth INTEGER NOT NULL DEFAULT 0;
            CREATE TABLE IF NOT EXISTS grabber_projects (id INTEGER PRIMARY KEY AUTOINCREMENT, json TEXT NOT NULL);
            UPDATE meta SET value='4' WHERE key='schema_version';
            COMMIT;
            "#,
        )?;
    }
    if v < 5 {
        encrypt_secrets(conn)?;
    }
    Ok(())
}

/// Version 5 (0.4.2): cookies and logins move out of `headers_json` and out of addresses into
/// `secret`, encrypted, and the old text is wiped from the file.
fn encrypt_secrets(conn: &Connection) -> rusqlite::Result<()> {
    conn.pragma_update(None, "secure_delete", "ON")?;
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(
        "ALTER TABLE downloads ADD COLUMN secret TEXT;
         ALTER TABLE downloads ADD COLUMN in_place INTEGER NOT NULL DEFAULT 0;
         UPDATE downloads SET in_place=1 WHERE state IN ('completed', 'checksum_mismatch');",
    )?;
    {
        let mut st = tx.prepare("SELECT id, url, final_url, headers_json FROM downloads WHERE headers_json<>'[]' OR url LIKE '%@%' OR final_url LIKE '%@%'")?;
        let mut up = tx.prepare("UPDATE downloads SET url=?2, final_url=?3, headers_json=?4, secret=?5 WHERE id=?1")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?;
        for row in rows {
            let (id, url, last, json) = row?;
            let mut headers: Vec<(String, String)> = serde_json::from_str(&json).unwrap_or_default();
            let last = crate::web::take_login(&last, &mut Vec::new()).unwrap_or(last);
            let url = crate::web::take_login(&url, &mut headers).unwrap_or(url);
            let (open, secret) = split_headers(&headers);
            up.execute(params![id, url, last, open, secret])?;
        }
    }
    tx.execute(FORGET_SECRETS, [])?;
    tx.execute("UPDATE meta SET value='5' WHERE key='schema_version'", [])?;
    // (also of a download that was deleted: its text stays in the file until it's overwritten)
    let used: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_sequence WHERE name='downloads')", [], |r| r.get(0))?;
    tx.commit()?;
    if !used {
        return Ok(()); // a new list
    }
    // free pages and the write-ahead log can still hold the old text
    conn.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")
}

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
        category: r.get(17)?,
        queue_id: r.get(18)?,
        queue_pos: r.get(19)?,
        speed_limit: r.get::<_, i64>(20)? as u64,
        media: r.get(21)?,
    })
}
