//! The scheduler clock: starts and stops queues at their times, reports when a scheduled queue
//! has finished (the app then quits, sleeps or shuts down, after a countdown you can cancel), and
//! re-checks finished files for changes (periodic synchronization).

use super::*;
use crate::schedule::{self, ScheduleEvent, ScheduleRecord};

impl Engine {
    pub(super) fn spawn_scheduler(&self) {
        let weak = Arc::downgrade(&self.inner);
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(15));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tick.tick().await;
                let Some(inner) = weak.upgrade() else { break };
                if inner.shutdown.is_cancelled() {
                    break;
                }
                let eng = Engine { inner };
                eng.scheduler_tick(schedule::now_local()).await;
                eng.grabber_tick();
            }
        });
    }

    pub fn schedules(&self) -> Result<Vec<ScheduleRecord>> {
        self.inner.store.schedules()
    }

    pub fn save_schedule(&self, s: &ScheduleRecord) -> Result<i64> {
        self.inner.store.save_schedule(s)
    }

    pub fn delete_schedule(&self, id: i64) -> Result<()> {
        self.inner.armed.lock().unwrap().remove(&id);
        self.inner.store.delete_schedule(id)
    }

    pub fn schedule_events(&self) -> broadcast::Receiver<ScheduleEvent> {
        self.inner.schedule_tx.subscribe()
    }

    /// Starts a queue: it runs its waiting downloads (paused ones stay paused).
    pub fn start_queue(&self, queue_id: i64) -> Result<()> {
        if let Some(mut q) = self.queues()?.into_iter().find(|q| q.id == queue_id) {
            q.running = true;
            self.update_queue(&q)?;
        }
        Ok(())
    }

    /// Stops a queue: no new downloads start, and its running downloads go back to waiting.
    pub async fn stop_queue(&self, queue_id: i64) -> Result<()> {
        if let Some(mut q) = self.queues()?.into_iter().find(|q| q.id == queue_id) {
            q.running = false;
            self.inner.store.update_queue(&q)?;
        }
        self.reload_queues()?;
        let running: Vec<i64> = self
            .inner
            .jobs
            .lock()
            .unwrap()
            .values()
            .filter(|j| j.queue_id.load(Ordering::Relaxed) == queue_id && j.running.load(Ordering::SeqCst))
            .map(|j| j.id)
            .collect();
        self.pause_many(&running).await?;
        for id in running {
            self.enqueue(id)?; // waits in the stopped queue for the next start
        }
        Ok(())
    }

    /// Whether a queue still has downloads waiting or running.
    fn queue_busy(&self, queue_id: i64) -> bool {
        self.inner.jobs.lock().unwrap().values().any(|j| {
            j.queue_id.load(Ordering::Relaxed) == queue_id && (j.running.load(Ordering::SeqCst) || *j.state.lock().unwrap() == State::Queued)
        })
    }

    fn emit(&self, s: &ScheduleRecord, kind: &str, checked: u32, changed: u32) {
        let _ = self.inner.schedule_tx.send(ScheduleEvent { schedule_id: s.id, queue_id: s.queue_id, kind: kind.into(), after_done: s.after_done, checked, changed });
    }

    /// One pass of the scheduler at local time `now`.
    pub async fn scheduler_tick(&self, now: chrono::NaiveDateTime) {
        let Ok(list) = self.schedules() else { return };
        for mut s in list {
            // what is due is noted before doing it: the schedule may be edited meanwhile
            if let Some(at) = schedule::should_stop(&s, now) {
                s.last_stop = at;
                let _ = self.inner.store.touch_schedule(&s);
                let _ = self.stop_queue(s.queue_id).await;
                self.inner.armed.lock().unwrap().remove(&s.id);
                self.emit(&s, "stopped", 0, 0);
            }
            if let Some(at) = schedule::should_start(&s, now) {
                s.last_start = at;
                let _ = self.inner.store.touch_schedule(&s);
                let _ = self.start_queue(s.queue_id);
                self.inner.armed.lock().unwrap().insert(s.id);
                self.emit(&s, "started", 0, 0);
            }
            if schedule::should_sync(&s, now) {
                s.last_sync = now.and_utc().timestamp();
                let _ = self.inner.store.touch_schedule(&s);
                // on the side: many files on a slow server take longer than the clock may wait
                if self.inner.syncing.lock().unwrap().insert(s.id) {
                    let (eng, s) = (self.clone(), s.clone());
                    tokio::spawn(async move {
                        let (checked, n) = eng.sync_queue(s.queue_id).await;
                        eng.inner.syncing.lock().unwrap().remove(&s.id);
                        if n > 0 {
                            let _ = eng.start_queue(s.queue_id);
                        }
                        eng.emit(&s, "synced", checked, n);
                    });
                }
            }
            // Finished? (give the queue a moment to start its first downloads)
            let armed = self.inner.armed.lock().unwrap().contains(&s.id);
            if armed && now.and_utc().timestamp() - s.last_start >= 20 && !self.queue_busy(s.queue_id) {
                self.inner.armed.lock().unwrap().remove(&s.id);
                self.emit(&s, "finished", 0, 0);
            }
        }
    }

    /// Re-checks the queue's finished files on their servers; those that changed download again.
    /// Returns (checked, changed).
    pub async fn sync_queue(&self, queue_id: i64) -> (u32, u32) {
        let Ok(records) = self.records() else { return (0, 0) };
        let mut checked = 0;
        let mut changed = 0;
        for rec in records.into_iter().filter(|r| r.queue_id == queue_id && r.state == State::Completed && r.media.is_none()) {
            if self.inner.shutdown.is_cancelled() {
                break;
            }
            let Ok(Some(rec)) = self.record(rec.id) else { continue }; // with its cookies
            let Ok(src) = self.source_for(&rec.url, &rec.headers) else { continue };
            let Ok(info) = self.guarded(&self.inner.shutdown, src.probe()).await else { continue };
            checked += 1;
            let v = Validator { etag: rec.etag.clone(), last_modified: rec.last_modified.clone(), total: rec.total };
            if v.conflicts_with(info.etag.as_deref(), info.last_modified.as_deref(), info.total) {
                let restarted = self.inner.store.restart_for_sync(rec.id).and_then(|_| {
                    self.inner.store.update_remote(rec.id, &info.final_url, info.total, info.resumable, info.etag.as_deref(), info.last_modified.as_deref())
                });
                if restarted.is_ok() {
                    if let Some(job) = self.job(rec.id) {
                        job.segs.lock().unwrap().clear();
                        job.downloaded.store(0, Ordering::Relaxed);
                        *job.total.lock().unwrap() = info.total;
                        job.finished.send_replace(None);
                        job.set_state(State::Queued, None);
                    }
                    changed += 1;
                }
            }
        }
        if changed > 0 {
            self.pump();
        }
        (checked, changed)
    }
}
