//! Token-bucket speed limiter shared by all connections (0 = unlimited).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct RateLimiter {
    rate: AtomicU64,
    state: Mutex<(f64, Instant)>,
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new(0)
    }
}

impl RateLimiter {
    pub fn new(bytes_per_sec: u64) -> Self {
        RateLimiter { rate: AtomicU64::new(bytes_per_sec), state: Mutex::new((0.0, Instant::now())) }
    }

    pub fn set_rate(&self, bytes_per_sec: u64) {
        self.rate.store(bytes_per_sec, Ordering::Relaxed);
    }

    pub fn rate(&self) -> u64 {
        self.rate.load(Ordering::Relaxed)
    }

    /// Waits until `n` bytes may pass.
    pub async fn acquire(&self, n: usize) {
        loop {
            let rate = self.rate.load(Ordering::Relaxed);
            if rate == 0 {
                return;
            }
            let wait = {
                let mut st = self.state.lock().unwrap();
                let now = Instant::now();
                let cap = (rate as f64).max(n as f64);
                st.0 = (st.0 + now.duration_since(st.1).as_secs_f64() * rate as f64).min(cap);
                st.1 = now;
                if st.0 >= n as f64 {
                    st.0 -= n as f64;
                    return;
                }
                Duration::from_secs_f64((n as f64 - st.0) / rate as f64)
            };
            tokio::time::sleep(wait.min(Duration::from_millis(250))).await;
        }
    }
}

/// "No more than N bytes per hour" quota shared by all downloads (0 = none).
/// When the hour's allowance is used up, connections wait until the next hour starts.
pub struct Quota {
    per_hour: AtomicU64,
    state: Mutex<(Instant, u64)>, // (window start, bytes used in window)
    window: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct QuotaStatus {
    pub limit: u64,
    pub used: u64,
    pub resets_in_secs: u64,
}

impl Default for Quota {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Quota {
    pub fn new(bytes_per_hour: u64) -> Self {
        Self::with_window(bytes_per_hour, Duration::from_secs(3600))
    }

    /// For tests: a shorter window than an hour.
    pub fn with_window(limit: u64, window: Duration) -> Self {
        Quota { per_hour: AtomicU64::new(limit), state: Mutex::new((Instant::now(), 0)), window }
    }

    pub fn set_limit(&self, bytes_per_hour: u64) {
        self.per_hour.store(bytes_per_hour, Ordering::Relaxed);
    }

    pub fn status(&self) -> QuotaStatus {
        let mut st = self.state.lock().unwrap();
        self.roll(&mut st);
        QuotaStatus {
            limit: self.per_hour.load(Ordering::Relaxed),
            used: st.1,
            resets_in_secs: self.window.saturating_sub(st.0.elapsed()).as_secs(),
        }
    }

    fn roll(&self, st: &mut (Instant, u64)) {
        if st.0.elapsed() >= self.window {
            *st = (Instant::now(), 0);
        }
    }

    /// True while the allowance is used up.
    pub fn exhausted(&self) -> bool {
        let limit = self.per_hour.load(Ordering::Relaxed);
        if limit == 0 {
            return false;
        }
        let mut st = self.state.lock().unwrap();
        self.roll(&mut st);
        st.1 >= limit
    }

    /// Counts `n` bytes, waiting first while the allowance is used up.
    /// (Bytes already received are always counted, so a window can go slightly over.)
    pub async fn acquire(&self, n: usize) {
        loop {
            let limit = self.per_hour.load(Ordering::Relaxed);
            let wait = {
                let mut st = self.state.lock().unwrap();
                self.roll(&mut st);
                if limit == 0 || st.1 < limit {
                    st.1 += n as u64;
                    return;
                }
                self.window.saturating_sub(st.0.elapsed())
            };
            tokio::time::sleep(wait.clamp(Duration::from_millis(10), Duration::from_millis(500))).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn quota_blocks_until_next_window() {
        let q = Quota::with_window(1000, Duration::from_millis(300));
        q.acquire(600).await;
        q.acquire(600).await; // still under the limit when asked
        assert!(q.exhausted());
        let t = Instant::now();
        q.acquire(10).await;
        assert!(t.elapsed() >= Duration::from_millis(150), "should wait for the next window");
        assert_eq!(q.status().used, 10);
    }

    #[tokio::test]
    async fn rate_limiter_paces() {
        let r = RateLimiter::new(200_000);
        let t = Instant::now();
        for _ in 0..10 {
            r.acquire(50_000).await;
        }
        // 500 KB at 200 KB/s, first second's burst allowed
        assert!(t.elapsed() >= Duration::from_millis(1200), "{:?}", t.elapsed());
    }
}
