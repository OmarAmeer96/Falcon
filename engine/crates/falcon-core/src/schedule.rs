//! Scheduler rules: when a schedule starts or stops its queue. Pure functions over local time, so
//! they can be tested without waiting for the clock.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};

/// What to do once a scheduled queue has finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AfterDone {
    #[default]
    Nothing,
    Quit,
    Sleep,
    Hibernate,
    Shutdown,
}

impl AfterDone {
    pub fn as_str(&self) -> &'static str {
        match self {
            AfterDone::Nothing => "nothing",
            AfterDone::Quit => "quit",
            AfterDone::Sleep => "sleep",
            AfterDone::Hibernate => "hibernate",
            AfterDone::Shutdown => "shutdown",
        }
    }
    pub fn parse(s: &str) -> AfterDone {
        match s {
            "quit" => AfterDone::Quit,
            "sleep" => AfterDone::Sleep,
            "hibernate" => AfterDone::Hibernate,
            "shutdown" => AfterDone::Shutdown,
            _ => AfterDone::Nothing,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScheduleRecord {
    pub id: i64,
    pub queue_id: i64,
    pub enabled: bool,
    /// Minutes after midnight (local time).
    pub start_min: Option<u32>,
    pub stop_min: Option<u32>,
    /// Days of the week, bit 0 = Monday … bit 6 = Sunday. 0 = once, on `once_date`.
    pub days: u8,
    /// For a one-off schedule: "YYYY-MM-DD".
    pub once_date: Option<String>,
    pub after_done: AfterDone,
    /// Check the queue's finished files for changes every this many minutes (0 = off).
    pub sync_minutes: u32,
    /// Local time of the last start / stop / sync this schedule did (seconds since 1970, local clock).
    pub last_start: i64,
    pub last_stop: i64,
    pub last_sync: i64,
}

/// What the scheduler did, for the app (notifications, and the "when done" countdown).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScheduleEvent {
    pub schedule_id: i64,
    pub queue_id: i64,
    /// "started", "stopped", "finished" or "synced"
    pub kind: String,
    pub after_done: AfterDone,
    /// For "synced": files checked and files that changed (and are downloading again).
    pub checked: u32,
    pub changed: u32,
}

/// A schedule acts only this long after its time, so a computer that was off doesn't start
/// downloads hours late.
pub const GRACE_MINUTES: i64 = 10;

fn local_secs(t: NaiveDateTime) -> i64 {
    t.and_utc().timestamp()
}

/// The latest occurrence of `minute` at or before `now`, on an allowed day, within the grace window.
pub fn due_occurrence(now: NaiveDateTime, minute: u32, days: u8, once_date: Option<&str>) -> Option<NaiveDateTime> {
    let time = NaiveTime::from_num_seconds_from_midnight_opt(minute.min(24 * 60 - 1) * 60, 0)?;
    for back in 0..=1 {
        let day: NaiveDate = now.date() - Duration::days(back);
        let at = day.and_time(time);
        if at > now || now - at > Duration::minutes(GRACE_MINUTES) {
            continue;
        }
        let allowed = if days == 0 {
            once_date.and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) == Some(day)
        } else {
            days & (1 << day.weekday().num_days_from_monday()) != 0
        };
        if allowed {
            return Some(at);
        }
    }
    None
}

/// Should the schedule start its queue now? (`last_start` is when it last did, local seconds.)
pub fn should_start(s: &ScheduleRecord, now: NaiveDateTime) -> Option<i64> {
    if !s.enabled {
        return None;
    }
    let at = due_occurrence(now, s.start_min?, s.days, s.once_date.as_deref())?;
    let at = local_secs(at);
    (s.last_start < at).then_some(at)
}

pub fn should_stop(s: &ScheduleRecord, now: NaiveDateTime) -> Option<i64> {
    if !s.enabled {
        return None;
    }
    let at = due_occurrence(now, s.stop_min?, s.days, s.once_date.as_deref())?;
    let at = local_secs(at);
    (s.last_stop < at).then_some(at)
}

pub fn should_sync(s: &ScheduleRecord, now: NaiveDateTime) -> bool {
    s.enabled && s.sync_minutes > 0 && local_secs(now) - s.last_sync >= s.sync_minutes as i64 * 60
}

pub fn now_local() -> NaiveDateTime {
    chrono::Local::now().naive_local()
}

pub fn local_now_secs() -> i64 {
    local_secs(now_local())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    fn sched(start: Option<u32>, stop: Option<u32>, days: u8) -> ScheduleRecord {
        ScheduleRecord { id: 1, queue_id: 1, enabled: true, start_min: start, stop_min: stop, days, once_date: None, after_done: AfterDone::Nothing, sync_minutes: 0, last_start: 0, last_stop: 0, last_sync: 0 }
    }

    #[test]
    fn daily_start_on_allowed_days_within_grace() {
        // 2026-12-28 is a Monday
        let mut s = sched(Some(2 * 60), Some(7 * 60), 0b0011111); // weekdays, 02:00 to 07:00
        assert!(should_start(&s, dt("2026-12-28 01:59")).is_none());
        let at = should_start(&s, dt("2026-12-28 02:03")).expect("due");
        s.last_start = at;
        assert!(should_start(&s, dt("2026-12-28 02:05")).is_none(), "once per occurrence");
        assert!(should_start(&s, dt("2026-12-28 02:30")).is_none(), "too late (computer was off)");
        assert!(should_start(&sched(Some(120), None, 0b0011111), dt("2027-01-02 02:01")).is_none(), "Saturday not allowed");
        assert!(should_stop(&s, dt("2026-12-28 07:00")).is_some());
    }

    #[test]
    fn once_and_midnight() {
        let mut s = sched(Some(23 * 60 + 55), None, 0);
        s.once_date = Some("2026-12-31".into());
        assert!(should_start(&s, dt("2026-12-30 23:56")).is_none());
        assert!(should_start(&s, dt("2026-12-31 23:56")).is_some());
        // started at 23:55 yesterday, now 00:02: still within the grace window of yesterday's time
        assert!(should_start(&s, dt("2027-01-01 00:02")).is_some());
        s.enabled = false;
        assert!(should_start(&s, dt("2026-12-31 23:56")).is_none());
    }

    #[test]
    fn sync_interval() {
        let mut s = sched(None, None, 127);
        s.sync_minutes = 30;
        let now = dt("2026-12-28 10:00");
        assert!(should_sync(&s, now));
        s.last_sync = local_secs(now);
        assert!(!should_sync(&s, dt("2026-12-28 10:20")));
        assert!(should_sync(&s, dt("2026-12-28 10:31")));
    }
}
