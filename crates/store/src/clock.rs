//! The injectable clock and local-offset source (S10), and the store's RFC 3339 UTC time formats (S22).

use std::time::SystemTime;

use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

/// Where the store gets the time and the local offset (S10); the daemon uses [`SystemClock`].
pub trait Clock: Send + Sync {
    /// The current time.
    fn now(&self) -> SystemTime;

    /// Seconds east of UTC at `at`; usage totals bucket rows by the local calendar day (U1, U4).
    fn local_offset_seconds(&self, at: SystemTime) -> i32;

    /// The local calendar day of `at` as `YYYY-MM-DD` (U1, U4); an out-of-range offset counts as UTC.
    fn local_day(&self, at: SystemTime) -> String {
        let offset = UtcOffset::from_whole_seconds(self.local_offset_seconds(at));
        let t = OffsetDateTime::from(at).to_offset(offset.unwrap_or(UtcOffset::UTC));
        format!("{:04}-{:02}-{:02}", t.year(), u8::from(t.month()), t.day())
    }
}

/// The system clock and the system's time zone.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn local_offset_seconds(&self, at: SystemTime) -> i32 {
        UtcOffset::local_offset_at(OffsetDateTime::from(at)).map_or(0, UtcOffset::whole_seconds)
    }
}

/// `at` as RFC 3339 in UTC with milliseconds, e.g. `2026-11-29T07:05:44.123Z` (S22).
#[must_use]
pub fn rfc3339_utc(at: SystemTime) -> String {
    let t = OffsetDateTime::from(at);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
        t.millisecond()
    )
}

/// As [`rfc3339_utc`], to the second (UI-2 TM1).
#[must_use]
pub fn rfc3339_utc_seconds(at: SystemTime) -> String {
    let t = OffsetDateTime::from(at);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

/// Parses an RFC 3339 timestamp.
#[must_use]
pub fn parse_rfc3339(s: &str) -> Option<SystemTime> {
    OffsetDateTime::parse(s, &Rfc3339)
        .ok()
        .map(SystemTime::from)
}

/// The UTC month of `at` as `YYYY-MM`: the meter file name (S10).
pub(crate) fn utc_month(at: SystemTime) -> String {
    let t = OffsetDateTime::from(at);
    format!("{:04}-{:02}", t.year(), u8::from(t.month()))
}

/// Every UTC month from the one of `from` to the one of `to`, as `YYYY-MM`.
#[must_use]
pub fn utc_months(from: SystemTime, to: SystemTime) -> Vec<String> {
    let count = |at: SystemTime| {
        let t = OffsetDateTime::from(at);
        t.year() * 12 + i32::from(u8::from(t.month())) - 1
    };
    (count(from)..=count(to))
        .map(|month| {
            format!(
                "{:04}-{:02}",
                month.div_euclid(12),
                month.rem_euclid(12) + 1
            )
        })
        .collect()
}
