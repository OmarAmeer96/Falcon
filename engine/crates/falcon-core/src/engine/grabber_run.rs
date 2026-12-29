//! Running grabber projects: crawl, then add the files found as downloads (skipping ones already
//! in the list), in the project's queue, laid out like the site when an offline copy is kept.

use super::*;
use crate::grabber::{Crawler, GrabberProject};

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct GrabberEvent {
    pub project_id: i64,
    /// "running", "done", "failed" or "stopped"
    pub state: String,
    pub pages: u32,
    pub files: u32,
    pub added: u32,
    pub skipped_by_robots: u32,
    pub message: Option<String>,
}

impl Engine {
    pub fn grabber_projects(&self) -> Result<Vec<GrabberProject>> {
        self.inner.store.grabber_projects()
    }

    pub fn save_grabber_project(&self, p: &GrabberProject) -> Result<i64> {
        self.inner.store.save_grabber_project(p)
    }

    pub fn delete_grabber_project(&self, id: i64) -> Result<()> {
        self.stop_grabber(id);
        self.inner.store.delete_grabber_project(id)
    }

    pub fn grabber_events(&self) -> broadcast::Receiver<GrabberEvent> {
        self.inner.grabber_tx.subscribe()
    }

    /// Asks a project to stop. It counts as running until it has.
    pub fn stop_grabber(&self, id: i64) {
        if let Some(t) = self.inner.grabbing.lock().unwrap().get(&id) {
            t.cancel();
        }
    }

    pub fn grabber_running(&self, id: i64) -> bool {
        self.inner.grabbing.lock().unwrap().contains_key(&id)
    }

    /// Starts a project in the background; events tell how it goes.
    pub fn start_grabber(&self, id: i64) -> Result<()> {
        let p = self.grabber_projects()?.into_iter().find(|p| p.id == id).ok_or_else(|| Error::Invalid("no such project".into()))?;
        let token = self.inner.shutdown.child_token();
        {
            let mut g = self.inner.grabbing.lock().unwrap();
            if let Some(t) = g.get(&id) {
                return if t.is_cancelled() { Err(Error::Invalid("it's still stopping; try again in a moment".into())) } else { Ok(()) };
            }
            g.insert(id, token.clone());
        }
        let eng = self.clone();
        tokio::spawn(async move {
            let ev = eng.run_grabber(p, &token).await;
            eng.inner.grabbing.lock().unwrap().remove(&id);
            let _ = eng.inner.grabber_tx.send(ev);
        });
        Ok(())
    }

    /// Runs a project to the end (also used by tests). Returns the final event.
    pub async fn run_grabber(&self, p: GrabberProject, token: &CancellationToken) -> GrabberEvent {
        let id = p.id;
        let mut ev = GrabberEvent { project_id: id, state: "running".into(), pages: 0, files: 0, added: 0, skipped_by_robots: 0, message: None };
        let _ = self.inner.grabber_tx.send(ev.clone());
        let _ = self.inner.store.touch_grabber_project(id, crate::store::now_secs());
        let crawler = Crawler { web: self.inner.web.clone() };
        let tx = self.inner.grabber_tx.clone();
        let crawl = crawler.crawl(&p, token, |pages, files| {
            let _ = tx.send(GrabberEvent { project_id: id, state: "running".into(), pages: pages as u32, files: files as u32, added: 0, skipped_by_robots: 0, message: None });
        });
        let res = tokio::select! {
            _ = token.cancelled() => Err(Error::Cancelled), // also while a site doesn't answer
            r = crawl => r,
        };
        let r = match res {
            Ok(r) => r,
            Err(Error::Cancelled) => {
                ev.state = "stopped".into();
                return ev;
            }
            Err(e) => {
                ev.state = "failed".into();
                ev.message = Some(e.to_string());
                return ev;
            }
        };
        ev.pages = r.pages.len() as u32;
        ev.files = r.files.len() as u32;
        ev.skipped_by_robots = r.skipped_by_robots;
        let known = self.inner.store.urls().unwrap_or_default();
        let dest = PathBuf::from(&p.dest_dir);
        for (url, page) in r.files {
            if token.is_cancelled() {
                ev.state = "stopped".into();
                break;
            }
            if known.contains(&url) {
                continue;
            }
            let Ok(u) = url::Url::parse(&url) else { continue };
            let (dir, filename) = if p.offline_copy {
                let lp = crate::grabber::local_path(&dest, &u, false);
                (lp.parent().map(Path::to_path_buf).unwrap_or(dest.clone()), lp.file_name().map(|f| f.to_string_lossy().into_owned()))
            } else {
                (dest.clone(), None)
            };
            let req = AddRequest {
                url: url.clone(),
                dir,
                filename,
                headers: vec![("Referer".into(), page)],
                queue_id: Some(p.queue_id),
                defer_probe: true,
                ..Default::default()
            };
            if self.add(req).await.is_ok() {
                ev.added += 1;
            }
        }
        if ev.added > 0 {
            let _ = self.start_queue(p.queue_id);
        }
        if ev.state == "running" {
            ev.state = "done".into();
        }
        ev
    }

    /// Starts projects whose repeat time has come (called by the scheduler).
    pub(super) fn grabber_tick(&self) {
        let now = crate::store::now_secs();
        for p in self.grabber_projects().unwrap_or_default() {
            if p.repeat_hours > 0 && now - p.last_run >= p.repeat_hours as i64 * 3600 && !self.grabber_running(p.id) {
                let _ = self.start_grabber(p.id);
            }
        }
    }
}
