//! When a task's window closes (D2 W1 to W3).

use std::collections::BTreeSet;
use std::time::{Duration, SystemTime};

use svapna_memory::Date;
use svapna_store::{Clock, parse_rfc3339, rfc3339_utc};

use super::numbers::{ACTIVE_DAYS, CALENDAR_DAYS};

const DAY: Duration = Duration::from_hours(24);

/// The day at whose end the window of a task that ended on `ended` closes, by the active days known so far (W2).
#[must_use]
pub fn closes_on(ended: &Date, active: &BTreeSet<Date>) -> Date {
    let latest = after(ended, CALENDAR_DAYS);
    let third = active
        .iter()
        .filter(|day| *day > ended)
        .nth(ACTIVE_DAYS - 1);
    match third {
        Some(third) if *third < latest => third.clone(),
        _ => latest,
    }
}

/// The date `days` after `day`; `day` itself past the year 9999.
pub(crate) fn after(day: &Date, days: u32) -> Date {
    midnight(day)
        .and_then(|at| at.checked_add(DAY * days))
        .and_then(|at| Date::parse(rfc3339_utc(at).get(..10)?))
        .unwrap_or_else(|| day.clone())
}

/// The date before `day`; `day` itself at the start of time.
pub(crate) fn before(day: &Date) -> Date {
    midnight(day)
        .and_then(|at| at.checked_sub(DAY))
        .and_then(|at| Date::parse(rfc3339_utc(at).get(..10)?))
        .unwrap_or_else(|| day.clone())
}

/// How many days `day` is after the first of 1970.
pub(crate) fn day_number(day: &Date) -> usize {
    let since = midnight(day).and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok());
    let days = since.map_or(0, |since| since.as_secs() / DAY.as_secs());
    usize::try_from(days).unwrap_or_default()
}

/// The local day of `at` in the zone the PC has now (R4).
pub(crate) fn day_of(clock: &dyn Clock, at: SystemTime) -> Option<Date> {
    Date::parse(&clock.local_day(at))
}

/// The first moment after `day`, in the zone the PC has now; none past the year 9999 (W2).
pub(super) fn end_of(clock: &dyn Clock, day: &Date) -> Option<SystemTime> {
    let next = midnight(day)?.checked_add(DAY)?;
    // A clock change may fall on this very midnight, so both offsets around it are tried.
    [next.checked_sub(DAY)?, next.checked_add(DAY)?]
        .into_iter()
        .filter_map(|near| {
            let offset = clock.local_offset_seconds(near);
            let shift = Duration::from_secs(offset.unsigned_abs().into());
            if offset < 0 {
                next.checked_add(shift)
            } else {
                next.checked_sub(shift)
            }
        })
        .filter(|at| day_of(clock, *at).is_some_and(|local| local > *day))
        .min()
}

/// Whether `day` is over at `now`.
pub(crate) fn is_over(clock: &dyn Clock, day: &Date, now: SystemTime) -> bool {
    end_of(clock, day).is_some_and(|end| end <= now)
}

/// Midnight of `day`, read as UTC.
fn midnight(day: &Date) -> Option<SystemTime> {
    parse_rfc3339(&format!("{}T00:00:00Z", day.as_str()))
}
