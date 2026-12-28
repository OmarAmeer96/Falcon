//! Which downloads run. Every path that starts a download goes through here, so the limits hold
//! whatever asked for it: the window, the tray, the browser, a queue, a schedule or a new address.

use super::*;

/// Never more than this many downloads at once, also when every limit is switched off.
pub(super) const HARD_MAX_RUNNING: usize = 32;

#[derive(Clone, Copy, Debug)]
pub(super) struct QueueLimit {
    pub max_active: u32,
    pub running: bool,
    pub position: i64,
}

/// The running downloads (id → queue) and the queues' limits, under one lock: checking for a free
/// slot and taking it is one step.
#[derive(Default)]
pub(super) struct Slots {
    running: HashMap<i64, i64>,
    queues: HashMap<i64, QueueLimit>,
    /// No slots yet: see `EngineConfig::hold`.
    pub held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Admit {
    Yes,
    QueueFull,
    Full,
}

impl Slots {
    pub fn set_queues(&mut self, queues: &[QueueRecord]) {
        self.queues = queues.iter().map(|q| (q.id, QueueLimit { max_active: q.max_active, running: q.running, position: q.position })).collect();
    }

    pub fn queue(&self, id: i64) -> Option<QueueLimit> {
        self.queues.get(&id).copied()
    }

    fn check(&self, queue: i64, max_total: u32) -> Admit {
        let max = if max_total == 0 { HARD_MAX_RUNNING } else { (max_total as usize).min(HARD_MAX_RUNNING) };
        if self.held || self.running.len() >= max {
            return Admit::Full;
        }
        let in_queue = self.running.values().filter(|q| **q == queue).count() as u32;
        match self.queues.get(&queue) {
            Some(q) if q.max_active > 0 && in_queue >= q.max_active => Admit::QueueFull,
            _ => Admit::Yes,
        }
    }

    /// Takes a slot for a download, if there is one.
    pub fn admit(&mut self, id: i64, queue: i64, max_total: u32) -> Admit {
        let a = self.check(queue, max_total);
        if a == Admit::Yes {
            self.running.insert(id, queue);
        }
        a
    }

    pub fn release(&mut self, id: i64) {
        self.running.remove(&id);
    }

    pub fn moved(&mut self, id: i64, queue: i64) {
        if let Some(q) = self.running.get_mut(&id) {
            *q = queue;
        }
    }

    pub fn full(&self, max_total: u32) -> bool {
        self.check(i64::MIN, max_total) == Admit::Full
    }
}

/// File paths of downloads that aren't finished, so two of them never use the same file.
#[derive(Default)]
pub(super) struct Names {
    taken: HashMap<String, i64>,
    /// Next number to try for a name that is taken (many downloads of the same name).
    next: HashMap<String, u32>,
}

/// Order of the waiting downloads: asked for by hand first, then by queue and place in it.
type Place = (bool, u64, i64, i64, i64);

/// Reserved while a new download has no id yet.
pub(super) const NEW_JOB: i64 = -1;

fn key(p: &Path) -> String {
    let s = p.to_string_lossy();
    if cfg!(windows) {
        s.replace('/', "\\").to_lowercase()
    } else {
        s.into_owned()
    }
}

impl Names {
    pub fn claim(&mut self, p: &Path, id: i64) {
        self.taken.insert(key(p), id);
    }

    pub fn release(&mut self, p: &Path, id: i64) {
        let k = key(p);
        if self.taken.get(&k) == Some(&id) {
            self.taken.remove(&k);
        }
    }

    /// Finds a name in `dir` that no file and no other download uses, and reserves it for `id`.
    pub fn reserve(&mut self, dir: &Path, name: &str, id: i64) -> PathBuf {
        let first = dir.join(name);
        let base = key(&first);
        let free = |taken: &HashMap<String, i64>, p: &Path| taken.get(&key(p)).is_none_or(|o| *o == id && id != NEW_JOB) && !filename::in_use(p);
        let p = if free(&self.taken, &first) {
            first
        } else {
            let mut n = self.next.get(&base).copied().unwrap_or(1);
            loop {
                let c = dir.join(filename::numbered(name, n));
                n = n.wrapping_add(1);
                if free(&self.taken, &c) {
                    break c;
                }
            }
        };
        if p != dir.join(name) {
            if self.next.len() > 4096 {
                self.next.clear(); // only a shortcut: forget it rather than grow for ever
            }
            *self.next.entry(base).or_insert(1) += 1;
        }
        self.claim(&p, id);
        p
    }
}

impl Engine {
    pub(super) fn reload_queues(&self) -> Result<()> {
        let q = self.inner.store.queues()?;
        self.inner.slots.lock().unwrap().set_queues(&q);
        Ok(())
    }

    /// Starts or resumes a download. When the limits are reached it waits its turn instead, ahead of
    /// the downloads nobody asked for by hand, and also when its queue is stopped.
    pub fn start(&self, id: i64) -> Result<()> {
        let job = self.job(id).ok_or_else(|| Error::Invalid("no such download".into()))?;
        let _life = job.life.lock().unwrap();
        if !job.can_start() || self.inner.shutdown.is_cancelled() {
            return Ok(());
        }
        let queue = job.queue_id.load(Ordering::Relaxed);
        let max = self.inner.max_active_total.load(Ordering::Relaxed);
        if self.inner.slots.lock().unwrap().admit(id, queue, max) == Admit::Yes {
            self.launch(&job);
            return Ok(());
        }
        job.wanted.store(self.inner.wanted_seq.fetch_add(1, Ordering::Relaxed), Ordering::Relaxed);
        job.wait_in_queue();
        self.inner.store.set_state(id, State::Queued, None)
    }

    /// Starts or resumes many downloads, in this order, as slots become free ("Resume all").
    pub fn start_many(&self, ids: &[i64]) -> Result<()> {
        if self.inner.shutdown.is_cancelled() {
            return Ok(());
        }
        let mut changed = Vec::new();
        for id in ids {
            let Some(job) = self.job(*id) else { continue };
            let _life = job.life.lock().unwrap();
            if job.can_start() {
                job.wanted.store(self.inner.wanted_seq.fetch_add(1, Ordering::Relaxed), Ordering::Relaxed);
                job.wait_in_queue();
                changed.push(*id);
            }
        }
        self.inner.store.set_states(&changed, State::Queued)?;
        self.pump();
        Ok(())
    }

    /// Puts a stopped download back in its queue to wait for a free slot.
    pub fn enqueue(&self, id: i64) -> Result<()> {
        let job = self.job(id).ok_or_else(|| Error::Invalid("no such download".into()))?;
        {
            let _life = job.life.lock().unwrap();
            if !job.can_start() {
                return Ok(());
            }
            job.wanted.store(0, Ordering::Relaxed);
            job.wait_in_queue();
            self.inner.store.set_state(id, State::Queued, None)?;
        }
        self.pump();
        Ok(())
    }

    /// Asks for a look at the waiting downloads (many requests at once become one look).
    pub fn pump(&self) {
        self.inner.pump_wake.notify_one();
    }

    pub(super) fn spawn_pump(&self) {
        let weak = Arc::downgrade(&self.inner);
        let wake = self.inner.pump_wake.clone();
        tokio::spawn(async move {
            loop {
                wake.notified().await;
                let Some(inner) = weak.upgrade() else { break };
                if inner.shutdown.is_cancelled() {
                    break;
                }
                Engine { inner }.fill_slots();
            }
        });
    }

    /// Starts waiting downloads while there are free slots.
    fn fill_slots(&self) {
        let max = self.inner.max_active_total.load(Ordering::Relaxed);
        let mut waiting: Vec<(Place, Arc<Job>)> = {
            let slots = self.inner.slots.lock().unwrap();
            if slots.full(max) {
                return;
            }
            let jobs = self.inner.jobs.lock().unwrap();
            jobs.values()
                .filter(|j| *j.state.lock().unwrap() == State::Queued && !j.running.load(Ordering::SeqCst))
                .filter_map(|j| {
                    let wanted = j.wanted.load(Ordering::Relaxed);
                    let q = slots.queue(j.queue_id.load(Ordering::Relaxed));
                    if wanted == 0 && !q.is_some_and(|q| q.running) {
                        return None;
                    }
                    Some(((wanted == 0, wanted, q.map_or(0, |q| q.position), j.queue_pos.load(Ordering::Relaxed), j.id), j.clone()))
                })
                .collect()
        };
        waiting.sort_unstable_by_key(|(k, _)| *k);
        for (_, job) in waiting {
            let _life = job.life.lock().unwrap();
            if !job.can_start() || *job.state.lock().unwrap() != State::Queued {
                continue; // paused or started meanwhile
            }
            let queue = job.queue_id.load(Ordering::Relaxed);
            match self.inner.slots.lock().unwrap().admit(job.id, queue, max) {
                Admit::Yes => {}
                Admit::QueueFull => continue,
                Admit::Full => break,
            }
            self.launch(&job);
        }
    }

    /// Runs a download that has a slot. The caller holds its `life` lock.
    fn launch(&self, job: &Arc<Job>) {
        job.running.store(true, Ordering::SeqCst);
        job.wanted.store(0, Ordering::Relaxed);
        let token = self.inner.shutdown.child_token();
        *job.cancel.lock().unwrap() = token.clone();
        job.finished.send_replace(None);
        job.set_state(State::Downloading, None);
        let _ = self.inner.store.set_state(job.id, State::Downloading, None);
        let (eng, job) = (self.clone(), job.clone());
        tokio::spawn(async move {
            // in its own task, so that even a crash in there gives the slot back
            let (e, j) = (eng.clone(), job.clone());
            let res = match tokio::spawn(async move { e.run_and_scan(j, token).await }).await {
                Ok(r) => r,
                Err(e) if e.is_panic() => Err(Error::Io("Falcon hit an internal error with this download. Resume to try again.".into())),
                Err(_) => Err(Error::Cancelled),
            };
            eng.stopped(&job, res);
        });
    }

    fn stopped(&self, job: &Arc<Job>, res: Result<State>) {
        let (state, err) = match res {
            Ok(s) => (s, None),
            Err(Error::Cancelled) => (State::Paused, None),
            Err(Error::LinkExpired(c)) => (State::NeedsNewAddress, Some(format!("The link stopped working (HTTP {c}). Give Falcon a fresh link to continue."))),
            Err(Error::RemoteChanged) => (State::RemoteChanged, Some("The file changed on the server since this download started.".into())),
            Err(Error::DiskFull) => (State::DiskFull, Some("The disk is full. Free some space and resume.".into())),
            Err(Error::Checksum { expected, actual }) => (State::ChecksumMismatch, Some(format!("Checksum mismatch: expected {expected}, got {actual}"))),
            Err(e) => (State::Failed, Some(e.to_string())),
        };
        {
            let _life = job.life.lock().unwrap();
            job.speed.store(0, Ordering::Relaxed);
            job.connections.store(0, Ordering::Relaxed);
            job.quota_wait.store(false, Ordering::Relaxed);
            for s in job.segs.lock().unwrap().iter_mut() {
                s.active = false;
            }
            job.set_state(state, err.clone());
            let _ = self.inner.store.set_state(job.id, state, err.as_deref());
            if state.is_finished() {
                let p = PathBuf::from(job.file_path.lock().unwrap().as_str());
                self.inner.names.lock().unwrap().release(&p, job.id);
            }
            job.running.store(false, Ordering::SeqCst);
            self.inner.slots.lock().unwrap().release(job.id);
            job.finished.send_replace(Some(state));
        }
        let _ = self.inner.events_tx.send(JobEvent { id: job.id, state, file_path: job.file_path.lock().unwrap().clone(), error: err });
        self.pump();
    }

    /// Asks a download to stop, without waiting for it. Returns true if it was running.
    fn ask_to_pause(&self, job: &Job, stored: &mut Vec<i64>) -> bool {
        let _life = job.life.lock().unwrap();
        job.wanted.store(0, Ordering::Relaxed);
        if job.running.load(Ordering::SeqCst) {
            job.cancel.lock().unwrap().cancel();
            return true;
        }
        if *job.state.lock().unwrap() == State::Queued {
            // a download waiting in a queue just leaves the queue
            job.set_state(State::Paused, None);
            job.finished.send_replace(Some(State::Paused));
            stored.push(job.id);
        }
        false
    }

    async fn wait_until_stopped(job: &Job) {
        let mut rx = job.finished.subscribe();
        while job.running.load(Ordering::SeqCst) && rx.borrow_and_update().is_none() {
            if rx.changed().await.is_err() {
                break;
            }
        }
    }

    /// Pauses a download. Everything received so far is flushed and kept.
    pub async fn pause(&self, id: i64) -> Result<()> {
        self.pause_many(&[id]).await
    }

    /// Pauses many downloads together: the waiting ones first, so none of them takes a freed slot.
    pub async fn pause_many(&self, ids: &[i64]) -> Result<()> {
        let mut jobs: Vec<Arc<Job>> = ids.iter().filter_map(|id| self.job(*id)).collect();
        jobs.sort_by_key(|j| j.running.load(Ordering::SeqCst));
        let mut stored = Vec::new();
        jobs.retain(|j| self.ask_to_pause(j, &mut stored));
        self.inner.store.set_states(&stored, State::Paused)?;
        for j in &jobs {
            Self::wait_until_stopped(j).await;
        }
        Ok(())
    }

    pub async fn pause_all(&self) -> Result<()> {
        let ids: Vec<i64> = self.inner.jobs.lock().unwrap().keys().copied().collect();
        self.pause_many(&ids).await
    }

    /// Stops all downloads (flushing progress) — call before the app exits. Nothing starts any more.
    pub async fn shutdown(&self) {
        self.inner.shutdown.cancel();
        self.pump(); // its task ends
        let _ = self.pause_all().await;
    }
}

impl Job {
    /// Not running, not finished, not removed. Ask only while holding `life`.
    fn can_start(&self) -> bool {
        !self.removed.load(Ordering::SeqCst) && !self.running.load(Ordering::SeqCst) && !self.state.lock().unwrap().is_finished()
    }

    fn wait_in_queue(&self) {
        self.finished.send_replace(None);
        self.set_state(State::Queued, None);
    }
}
