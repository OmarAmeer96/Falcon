//! SQLite state (WAL mode). Segment progress is only written after the bytes are flushed to disk,
//! so after a crash or power cut the stored progress is never ahead of the file.

use crate::error::Result;
use crate::schedule::{AfterDone, ScheduleRecord};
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
        migrate(&conn)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(Store { conn: Arc::new(Mutex::new(conn)) })
    }

    /// Adds a download. Returns its id and its place in the queue.
    pub fn insert(&self, r: &DownloadRecord) -> Result<(i64, i64)> {
        let c = self.conn.lock().unwrap();
        c.execute(
            "INSERT INTO downloads (url, final_url, file_path, total, resumable, etag, last_modified, state, max_connections,
              checksum_algo, checksum_expected, error, headers_json, downloaded, created_at, completed_at,
              category, queue_id, queue_pos, speed_limit, media)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,
               COALESCE(NULLIF(?19, 0), (SELECT COALESCE(MAX(queue_pos), 0) + 1 FROM downloads WHERE queue_id=?18)), ?20, ?21)",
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
                r.category,
                r.queue_id,
                r.queue_pos,
                r.speed_limit as i64,
                r.media,
            ],
        )?;
        let id = c.last_insert_rowid();
        let pos = c.query_row("SELECT queue_pos FROM downloads WHERE id=?1", params![id], |r| r.get(0))?;
        Ok((id, pos))
    }

    /// (id, queue, place) of every download.
    pub fn queue_order(&self) -> Result<Vec<(i64, i64, i64)>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT id, queue_id, queue_pos FROM downloads")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    /// Sets the state of many downloads in one transaction, and clears their errors.
    pub fn set_states(&self, ids: &[i64], state: State) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let mut c = self.conn.lock().unwrap();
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
        self.conn.lock().unwrap().execute(
            "UPDATE downloads SET final_url=?2, total=?3, resumable=?4, etag=?5, last_modified=?6 WHERE id=?1",
            params![id, final_url, total.map(|v| v as i64), resumable as i64, etag, lm],
        )?;
        Ok(())
    }

    /// Progress of a streaming download (no byte segments): bytes so far and the estimated size.
    pub fn set_downloaded(&self, id: i64, downloaded: u64, total: Option<u64>) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE downloads SET downloaded=?2, total=?3 WHERE id=?1", params![id, downloaded as i64, total.map(|v| v as i64)])?;
        Ok(())
    }

    /// Starts a finished download over (periodic sync found the file changed). The old file is
    /// replaced only when the new one is complete.
    pub fn restart_for_sync(&self, id: i64) -> Result<()> {
        let mut c = self.conn.lock().unwrap();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM segments WHERE download_id=?1", params![id])?;
        tx.execute(
            "UPDATE downloads SET state='queued', error=NULL, downloaded=0, completed_at=NULL, replace_file=1 WHERE id=?1",
            params![id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn replace_file(&self, id: i64) -> Result<bool> {
        Ok(self.conn.lock().unwrap().query_row("SELECT replace_file FROM downloads WHERE id=?1", params![id], |r| r.get::<_, i64>(0))? != 0)
    }

    /// The site asked for Windows sign-in: use WinHTTP for this download from now on.
    pub fn set_windows_auth(&self, id: i64) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE downloads SET windows_auth=1 WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn windows_auth(&self, id: i64) -> Result<bool> {
        Ok(self.conn.lock().unwrap().query_row("SELECT windows_auth FROM downloads WHERE id=?1", params![id], |r| r.get::<_, i64>(0))? != 0)
    }

    pub fn clear_replace_file(&self, id: i64) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE downloads SET replace_file=0 WHERE id=?1", params![id])?;
        Ok(())
    }

    /// A new address, with the headers that may still go there.
    pub fn set_url(&self, id: i64, url: &str, headers: &[(String, String)]) -> Result<()> {
        let h = serde_json::to_string(headers).unwrap_or_else(|_| "[]".into());
        self.conn.lock().unwrap().execute("UPDATE downloads SET url=?2, headers_json=?3 WHERE id=?1", params![id, url, h])?;
        Ok(())
    }

    pub fn has_url(&self, url: &str) -> Result<bool> {
        Ok(self.conn.lock().unwrap().query_row("SELECT EXISTS(SELECT 1 FROM downloads WHERE url=?1)", params![url], |r| r.get(0))?)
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

    /// Rows written since the database was opened (tests check that an idle download writes nothing).
    pub fn rows_written(&self) -> u64 {
        self.conn.lock().unwrap().total_changes()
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
        let mut c = self.conn.lock().unwrap();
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

    /// The records of these downloads (those that exist), read in one go.
    pub fn get_many(&self, ids: &[i64]) -> Result<Vec<DownloadRecord>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare_cached(&format!("{SELECT} WHERE id=?1"))?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            out.extend(st.query_row(params![id], row_to_record).optional()?);
        }
        Ok(out)
    }

    pub fn all(&self) -> Result<Vec<DownloadRecord>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare(&format!("{SELECT} ORDER BY id"))?;
        let rows = st.query_map([], row_to_record)?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn set_category(&self, id: i64, category: &str) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE downloads SET category=?2 WHERE id=?1", params![id, category])?;
        Ok(())
    }

    pub fn set_speed_limit(&self, id: i64, bytes_per_sec: u64) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE downloads SET speed_limit=?2 WHERE id=?1", params![id, bytes_per_sec as i64])?;
        Ok(())
    }

    /// Moves a download to the end of a queue. Returns its place there.
    pub fn set_queue(&self, id: i64, queue_id: i64) -> Result<i64> {
        let c = self.conn.lock().unwrap();
        c.execute(
            "UPDATE downloads SET queue_id=?2, queue_pos=(SELECT COALESCE(MAX(queue_pos), 0) + 1 FROM downloads WHERE queue_id=?2) WHERE id=?1",
            params![id, queue_id],
        )?;
        Ok(c.query_row("SELECT queue_pos FROM downloads WHERE id=?1", params![id], |r| r.get(0)).optional()?.unwrap_or(0))
    }

    /// Rewrites the order of a queue: `ids` first, in that order, then any others as they were.
    pub fn reorder_queue(&self, queue_id: i64, ids: &[i64]) -> Result<()> {
        let mut c = self.conn.lock().unwrap();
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
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT id, name, max_active, running, position FROM queues ORDER BY position, id")?;
        let rows = st.query_map([], |r| {
            Ok(QueueRecord { id: r.get(0)?, name: r.get(1)?, max_active: r.get::<_, i64>(2)? as u32, running: r.get::<_, i64>(3)? != 0, position: r.get(4)? })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn add_queue(&self, name: &str, max_active: u32) -> Result<i64> {
        let c = self.conn.lock().unwrap();
        c.execute(
            "INSERT INTO queues (name, max_active, running, position) VALUES (?1, ?2, 0, (SELECT COALESCE(MAX(position), 0) + 1 FROM queues))",
            params![name, max_active as i64],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn update_queue(&self, q: &QueueRecord) -> Result<()> {
        self.conn.lock().unwrap().execute(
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
        let mut c = self.conn.lock().unwrap();
        let tx = c.transaction()?;
        tx.execute(
            "UPDATE downloads SET queue_id=1, queue_pos=queue_pos + (SELECT COALESCE(MAX(queue_pos), 0) FROM downloads WHERE queue_id=1) WHERE queue_id=?1",
            params![id],
        )?;
        tx.execute("DELETE FROM queues WHERE id=?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    /// A free-form setting kept with the downloads (the app stores its settings JSON here).
    pub fn get_meta(&self, key: &str) -> Result<Option<String>> {
        let c = self.conn.lock().unwrap();
        Ok(c.query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| r.get(0)).optional()?)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn schedules(&self) -> Result<Vec<ScheduleRecord>> {
        let c = self.conn.lock().unwrap();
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
        let c = self.conn.lock().unwrap();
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
                "UPDATE schedules SET queue_id=?1, enabled=?2, start_min=?3, stop_min=?4, days=?5, once_date=?6, after_done=?7, sync_minutes=?8, last_start=?9, last_stop=?10, last_sync=?11 WHERE id=?12",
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

    pub fn grabber_projects(&self) -> Result<Vec<crate::grabber::GrabberProject>> {
        let c = self.conn.lock().unwrap();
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
        let c = self.conn.lock().unwrap();
        let json = serde_json::to_string(p).map_err(|e| crate::Error::Invalid(e.to_string()))?;
        if p.id > 0 {
            c.execute("UPDATE grabber_projects SET json=?1 WHERE id=?2", params![json, p.id])?;
            Ok(p.id)
        } else {
            c.execute("INSERT INTO grabber_projects (json) VALUES (?1)", params![json])?;
            Ok(c.last_insert_rowid())
        }
    }

    pub fn delete_grabber_project(&self, id: i64) -> Result<()> {
        self.conn.lock().unwrap().execute("DELETE FROM grabber_projects WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn delete_schedule(&self, id: i64) -> Result<()> {
        self.conn.lock().unwrap().execute("DELETE FROM schedules WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let c = self.conn.lock().unwrap();
        c.execute("DELETE FROM segments WHERE download_id=?1", params![id])?;
        c.execute("DELETE FROM downloads WHERE id=?1", params![id])?;
        Ok(())
    }
}

fn done_bytes(segs: &[SegRecord]) -> u64 {
    segs.iter().map(|s| s.pos.saturating_sub(s.start)).sum()
}

const SELECT: &str = "SELECT id, url, final_url, file_path, total, resumable, etag, last_modified, state, max_connections,
    checksum_algo, checksum_expected, error, headers_json, downloaded, created_at, completed_at,
    category, queue_id, queue_pos, speed_limit, media FROM downloads";

/// Schema upgrades. Version 2 (M2) adds categories, queues and per-download limits.
fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let v: i64 = conn.query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get::<_, String>(0)).map(|s| s.parse().unwrap_or(1))?;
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
    Ok(())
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
