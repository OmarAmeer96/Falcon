//! Requests that wait for the app's answer. The browser gives up its copy of a download only on an
//! "accepted" reply, so that reply must come from the part of Falcon that really took the download.

use crate::Reply;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::oneshot;

#[derive(Default)]
struct Waiting {
    last: i64,
    replies: HashMap<i64, oneshot::Sender<Reply>>,
}

#[derive(Default)]
pub struct Pending(Mutex<Waiting>);

impl Pending {
    /// Hands a request to the app (`deliver` gets its number and says whether the app is there) and
    /// waits for [`Pending::answer`]. Without an answer in time the request counts as refused, and a
    /// late answer is told so.
    pub async fn ask(&self, timeout: Duration, deliver: impl FnOnce(i64) -> bool) -> Reply {
        let (tx, mut rx) = oneshot::channel();
        let token = {
            let mut w = self.lock();
            w.last += 1;
            let token = w.last;
            w.replies.insert(token, tx);
            token
        };
        if !deliver(token) {
            self.lock().replies.remove(&token);
            return Reply::err("Falcon is closing");
        }
        if let Ok(Ok(r)) = tokio::time::timeout(timeout, &mut rx).await {
            return r;
        }
        self.lock().replies.remove(&token);
        // an answer that came at the very last moment still counts: the app was told it did
        rx.close();
        rx.try_recv().unwrap_or_else(|_| Reply::err("Falcon is too busy to take this now"))
    }

    /// The app's answer. False when it came too late: the browser keeps the download, so the app must
    /// drop it.
    pub fn answer(&self, token: i64, reply: Reply) -> bool {
        let tx = self.lock().replies.remove(&token);
        tx.is_some_and(|tx| tx.send(reply).is_ok())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Waiting> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[tokio::test]
    async fn the_apps_answer_is_the_reply() {
        let p = Arc::new(Pending::default());
        let p2 = p.clone();
        let r = p
            .ask(Duration::from_secs(5), move |t| {
                tokio::spawn(async move { assert!(p2.answer(t, Reply::ok(serde_json::json!({"accepted": true})))) });
                true
            })
            .await;
        assert!(r.ok);
        assert!(p.lock().replies.is_empty());
    }

    #[tokio::test]
    async fn no_answer_means_refused_and_a_late_answer_is_told() {
        let p = Pending::default();
        let mut token = 0;
        let r = p.ask(Duration::from_millis(50), |t| {
            token = t;
            true
        });
        assert!(!r.await.ok);
        assert!(!p.answer(token, Reply::ok(serde_json::Value::Null)), "a late answer must be refused");
        assert!(p.lock().replies.is_empty());
    }

    #[tokio::test]
    async fn an_app_that_is_closing_refuses_at_once() {
        let p = Pending::default();
        assert!(!p.ask(Duration::from_secs(60), |_| false).await.ok);
        assert!(p.lock().replies.is_empty());
    }
}
