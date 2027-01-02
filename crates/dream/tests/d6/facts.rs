//! FACTS: what the rules look at, with the defaults of the case document, and the zones they are read in.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use svapna_dream::{DreamFacts as Facts, Failures, MemoryIs, Way, night_of};
use svapna_store::{Clock, rfc3339_utc};

use crate::lab::{KOLKATA, time};

pub const MINUTE: Duration = Duration::from_mins(1);
pub const HOUR: Duration = Duration::from_hours(1);

const OFFSET: Duration = Duration::from_mins(330);

/// `22 22:05` or `22 22:05:30`: a day of December 2026 and a local time in `Asia/Kolkata`.
pub fn at(text: &str) -> SystemTime {
    let (day, clock) = text.split_once(' ').expect("a day and a time");
    let seconds = if clock.len() == 5 { ":00" } else { "" };
    time(&format!("2026-12-{day}T{clock}{seconds}.000Z")) - OFFSET
}

/// The same moment on the count that never goes back.
pub fn tick(text: &str) -> Duration {
    let since = at(text).duration_since(at("01 00:00"));
    since.expect("in December")
}

/// The other way round.
pub fn say(at: SystemTime) -> String {
    rfc3339_utc(at + OFFSET)[8..19].replace('T', " ")
}

/// A zone; the rules get the time from the facts and never from the clock.
pub struct Zone(pub fn(SystemTime) -> i32);

pub const HOME: Zone = Zone(|_| KOLKATA);

/// Its clocks go back on 25 Oct 2026 and forward on 28 Mar 2027, both at 01:00 UTC.
pub const BERLIN: Zone = Zone(|at| {
    let winter = time("2026-10-25T01:00:00.000Z")..time("2027-03-28T01:00:00.000Z");
    if winter.contains(&at) { 3_600 } else { 7_200 }
});

pub const NEW_YORK: Zone = Zone(|_| -18_000);

impl Clock for Zone {
    fn now(&self) -> SystemTime {
        unreachable!("the rules read the facts' own time")
    }

    fn local_offset_seconds(&self, at: SystemTime) -> i32 {
        (self.0)(at)
    }
}

/// Dreams on since a week, all quiet since long ago, N21 done, no window; but for the time as the document has it.
pub fn facts(now: &str) -> Facts {
    Facts {
        now: at(now),
        tick: tick(now),
        on: Some(true),
        agreed_at: Some(at("15 12:00")),
        keep_awake: false,
        ended: vec![at("21 22:30")],
        failures: Failures::default(),
        wish: false,
        input: tick("21 21:55"),
        up: tick("14 08:00"),
        no_task: Some(tick("20 20:00")),
        mains: Some(tick("21 00:00")),
        memory: MemoryIs::Ok,
        provider_agreed: true,
        purge: false,
        window: false,
        note_waits: false,
        stopped: false,
        finish: false,
        daily: None,
    }
}

/// The same with some of them changed.
pub fn with(now: &str, change: impl FnOnce(&mut Facts)) -> Facts {
    let mut facts = facts(now);
    change(&mut facts);
    facts
}

/// The user types at this very moment.
pub fn typing(now: &str, change: impl FnOnce(&mut Facts)) -> Facts {
    let mut facts = with(now, change);
    facts.input = facts.tick;
    facts
}

/// Tries that failed at these times.
pub fn failed(times: &[&str]) -> Failures {
    let mut failures = Failures::default();
    for text in times {
        failures.add(tick(text), night_of(&HOME, at(text)));
    }
    failures
}

pub const WAYS: [Way; 3] = [Way::Idle, Way::Window, Way::Wish];

/// Seconds since 1970 on the local clock of `Asia/Kolkata`, for oracles that ask svapna nothing.
pub fn local_seconds(at: SystemTime) -> u64 {
    let since = at.duration_since(UNIX_EPOCH).expect("after 1970");
    (since + OFFSET).as_secs()
}
