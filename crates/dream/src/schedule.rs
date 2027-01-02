//! When a dream starts, steps aside and keeps the PC awake: rules over plain facts (D6 S, P, N).

use std::time::{Duration, SystemTime};

use svapna_memory::Date;
use svapna_provider::ProviderId;
use svapna_store::{Clock, NoDreamRoom, Unreadable};

use crate::caller::Pause;
use crate::daily::Daily;
use crate::night::{DAY_BEGINS, NIGHT_BEGINS, is_day, next_local, night_of};

/// How long everything has to hold before a run starts (S3).
const QUIET: Duration = Duration::from_mins(10);

/// Input within this time means that the user is at the PC (P1).
const AT_THE_PC: Duration = Duration::from_mins(1);

/// The hour at which the day's count starts over (b6 W4).
const MIDNIGHT: u64 = 0;

/// The longest wait, so that a changed clock is noticed (S6).
const LONGEST_WAIT: Duration = Duration::from_hours(1);

/// An open run older than this isn't carried on (S5).
const TOO_OLD: Duration = Duration::from_hours(7 * 24);

/// The waits after the first and the second failed try; after the third comes the next night (S7).
const RETRY_WAITS: [Duration; 2] = [Duration::from_hours(1), Duration::from_hours(3)];

/// Whether memory can be used (S4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryIs {
    /// It can.
    Ok,
    /// It waits for the user.
    Held,
    /// It can't.
    Unavailable,
}

/// The tries that failed since the last one that didn't (S7).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Failures {
    count: usize,
    at: Duration,
    night: Option<Date>,
}

impl Failures {
    /// Notes one more, at the tick `at` in the night `night`.
    pub fn add(&mut self, at: Duration, night: Option<Date>) {
        let count = if self.count > RETRY_WAITS.len() {
            1
        } else {
            self.count + 1
        };
        *self = Self { count, at, night };
    }
}

/// Everything the rules look at; ticks are times on one count that never goes back.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "each is a fact of its own")]
pub struct Facts {
    /// The wall clock.
    pub now: SystemTime,
    /// The same moment as a tick.
    pub tick: Duration,
    /// The user's answer; `None` until they give one (O1).
    pub on: Option<bool>,
    /// When they last said yes, if that is known (O2).
    pub agreed_at: Option<SystemTime>,
    /// Whether svapna may keep the PC awake (O1).
    pub keep_awake: bool,
    /// When each finished automatic run ended (S1).
    pub ended: Vec<SystemTime>,
    /// The failed tries.
    pub failures: Failures,
    /// Whether the user asked for a run that isn't over (N2).
    pub wish: bool,
    /// The tick of the last keyboard or mouse input.
    pub input: Duration,
    /// Since when the PC is awake and the daemon runs.
    pub up: Duration,
    /// Since when no task runs or is queued; `None` while one is.
    pub no_task: Option<Duration>,
    /// Since when the PC is on mains power; `None` while it isn't.
    pub mains: Option<Duration>,
    /// Memory's state.
    pub memory: MemoryIs,
    /// Whether the yes names the dream model's provider (D10a CO5).
    pub provider_agreed: bool,
    /// Whether the cleaning after a chat delete waits (D10a CD4).
    pub purge: bool,
    /// Whether a window of svapna is connected (S8).
    pub window: bool,
    /// Whether a note waits for the next 05:00 (D10a NO7).
    pub note_waits: bool,
    /// Whether the user has stopped dreams for this night (D10a SM1).
    pub stopped: bool,
    /// Whether an open run was stopped, so that only its steps without a model are left (D10a SM1).
    pub finish: bool,
    /// Why the day has no room for a dream under the user's own daily limit (b6 D5).
    pub daily: Option<Daily>,
}

/// By which rule a run works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Way {
    /// Nobody uses the PC (S3).
    Idle,
    /// By day, while svapna is open (S8).
    Window,
    /// The user asked for it (N1).
    Wish,
}

/// What a run waits for (N5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Why {
    /// The user to be away.
    Input,
    /// A task to end.
    Task,
    /// Mains power.
    Battery,
    /// Memory to be usable.
    Memory,
    /// The next try after a failed one.
    Retry,
    /// The user's yes.
    Off,
    /// A yes that names the model's provider.
    Provider,
    /// The cleaning after a chat delete.
    Purge,
    /// The day's count of the user's own daily limit to start over (b6 D5).
    DailyLimit,
}

/// Whether a run may start or go on now (I).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// It may, by this rule.
    Start(Way),
    /// One is due, but something is missing.
    Wait {
        /// The earliest tick at which it could start, when that can be told.
        until: Option<Duration>,
        /// What is missing.
        why: Why,
    },
    /// This night has had its run.
    Done {
        /// The tick at which the next night begins.
        until: Duration,
    },
    /// Dreams are off, or the user hasn't answered.
    Off,
}

/// What `/dream now` answers (N3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NowAnswer {
    /// A run starts, or goes on as soon as no task runs.
    Started,
    /// The user hasn't answered yet.
    NotAnswered,
    /// Dreams are off.
    Off,
    /// One works already, and works for the user from now on.
    AlreadyRunning,
    /// The yes doesn't name the model's provider.
    ProviderNotAgreed,
    /// The cleaning after a chat delete waits.
    PurgeWaiting,
    /// Memory waits for the user.
    MemoryHeld,
    /// Memory can't be used.
    MemoryUnavailable,
    /// The user's own daily limit can't be kept (b6 D5c).
    LimitUnreadable(ProviderId),
    /// The user's own daily limit is too small for a dream: the tokens it needs and its share, once a request was measured (b6 D8).
    LimitTooSmall(ProviderId, Option<(u64, u64)>),
    /// The user's own daily limit leaves no room today (b6 D5c).
    DailyLimit(ProviderId),
    /// Tonight's budget has ended.
    CapUsed,
    /// Dream state can't be used.
    DreamStateUnavailable,
}

/// Whether a run may start, or a paused one go on (S2 to S5, S7, S8, N1, P2).
#[must_use]
pub fn due(clock: &dyn Clock, facts: &Facts) -> Due {
    if facts.on != Some(true) {
        return Due::Off;
    }
    let tonight = night_of(clock, facts.now);
    let had = |at: &SystemTime| night_of(clock, *at) == tonight;
    let is_asked = facts.wish || facts.finish;
    if !is_asked && (facts.stopped || facts.ended.iter().any(had)) {
        return Due::Done {
            until: facts.next(clock, NIGHT_BEGINS),
        };
    }
    let wait = |why| Due::Wait { until: None, why };
    if let Err(why) = facts.allowed() {
        return wait(why);
    }
    if facts.waits_for_midnight() {
        return Due::Wait {
            until: Some(facts.next(clock, MIDNIGHT)),
            why: Why::DailyLimit,
        };
    }
    if facts.no_task.is_none() {
        return wait(Why::Task);
    }
    if facts.wish {
        return Due::Start(Way::Wish);
    }
    if facts.finish {
        let retry = facts.retry(clock).filter(|at| *at > facts.tick);
        return match retry {
            None => Due::Start(Way::Wish),
            until => Due::Wait {
                until,
                why: Why::Retry,
            },
        };
    }
    let by_day = facts.by_day(clock);
    let (missing, quiet) = facts.quiet();
    let Some(earliest) = by_day.into_iter().chain(quiet).min() else {
        return wait(missing);
    };
    let retry = facts.retry(clock).unwrap_or_default();
    let until = Some(earliest.max(retry));
    if retry > facts.tick && retry >= earliest {
        Due::Wait {
            until,
            why: Why::Retry,
        }
    } else if earliest > facts.tick {
        Due::Wait {
            until,
            why: missing,
        }
    } else if by_day.is_some_and(|at| at <= facts.tick) {
        Due::Start(Way::Window)
    } else {
        Due::Start(Way::Idle)
    }
}

/// How long until the rules have to be looked at again; `None` when only an event can change the answer (S6).
#[must_use]
pub fn timer(clock: &dyn Clock, facts: &Facts) -> Option<Duration> {
    let left = |until: Duration| until.saturating_sub(facts.tick);
    let run = if facts.memory == MemoryIs::Ok {
        match due(clock, facts) {
            Due::Off => None,
            Due::Start(_) => Some(Duration::ZERO),
            Due::Wait { until, .. } => Some(until.map_or(LONGEST_WAIT, left)),
            Due::Done { until } => Some(left(until)),
        }
    } else {
        None
    };
    let note = facts
        .note_waits
        .then(|| left(facts.next(clock, DAY_BEGINS)));
    let next = run.into_iter().chain(note).min()?;
    Some(next.min(LONGEST_WAIT))
}

/// By which rule a run that worked by `way` may go on, asked before each request and between steps (P1, S8, N2).
/// # Errors
/// Why it pauses.
pub fn go_on(clock: &dyn Clock, facts: &Facts, way: Way) -> Result<Way, Pause> {
    facts.allowed().map_err(|why| match why {
        Why::Provider => Pause::Provider,
        Why::Purge => Pause::Purge,
        Why::Memory => Pause::Memory,
        _ => Pause::Off,
    })?;
    if facts.no_task.is_none() {
        return Err(Pause::Task);
    }
    if facts.wish || facts.finish {
        return Ok(Way::Wish);
    }
    if facts.mains.is_none() {
        return Err(Pause::Battery);
    }
    if facts.by_day(clock).is_some_and(|at| at <= facts.tick) {
        return Ok(Way::Window);
    }
    let away = facts.tick.saturating_sub(facts.input);
    let quiet = || facts.quiet().1.is_some_and(|at| at <= facts.tick);
    let holds = match way {
        Way::Idle => away >= AT_THE_PC,
        // S3 counts again once nothing else lets it work.
        Way::Window | Way::Wish => quiet(),
    };
    if holds {
        Ok(Way::Idle)
    } else {
        Err(Pause::Input)
    }
}

/// Whether Windows should be asked not to fall asleep by itself (P4).
#[must_use]
pub fn stay_awake(clock: &dyn Clock, facts: &Facts, working: bool) -> bool {
    let may = facts.keep_awake
        && facts.allowed().is_ok()
        && facts.no_task.is_some()
        && facts.mains.is_some()
        && (working || !facts.waits_for_midnight());
    if !may || working {
        return may;
    }
    let retry = facts.retry(clock).is_some_and(|at| at > facts.tick);
    match due(clock, facts) {
        Due::Start(_) => true,
        Due::Wait { .. } => !retry,
        Due::Done { .. } | Due::Off => false,
    }
}

/// What `/dream now` answers; the first reason that fits counts (N3).
#[must_use]
pub fn answer_now(facts: &Facts, working: bool, cap_used: bool, usable: bool) -> NowAnswer {
    if let Some(Daily { provider, why, .. }) = facts.daily
        && why == NoDreamRoom::Unreadable(Unreadable::File)
    {
        return NowAnswer::LimitUnreadable(provider);
    }
    match facts.on {
        None => return NowAnswer::NotAnswered,
        Some(false) => return NowAnswer::Off,
        Some(true) => {}
    }
    if working {
        return NowAnswer::AlreadyRunning;
    }
    if !facts.provider_agreed {
        return NowAnswer::ProviderNotAgreed;
    }
    if facts.purge {
        return NowAnswer::PurgeWaiting;
    }
    match facts.memory {
        MemoryIs::Held => NowAnswer::MemoryHeld,
        MemoryIs::Unavailable => NowAnswer::MemoryUnavailable,
        MemoryIs::Ok if let Some(no_room) = facts.no_day_room() => no_room,
        MemoryIs::Ok if cap_used => NowAnswer::CapUsed,
        MemoryIs::Ok if !usable => NowAnswer::DreamStateUnavailable,
        MemoryIs::Ok => NowAnswer::Started,
    }
}

/// Whether an open run that began at `begun` is too old to be carried on (S5).
#[must_use]
pub fn is_too_old(begun: SystemTime, now: SystemTime) -> bool {
    now.duration_since(begun).is_ok_and(|age| age > TOO_OLD)
}

impl Facts {
    /// Whether the run has to wait for the next local midnight; one that was stopped asks no model (b6 D5).
    fn waits_for_midnight(&self) -> bool {
        let asks = self.wish || !self.finish;
        asks && self.daily.is_some_and(|daily| daily.waits)
    }

    fn no_day_room(&self) -> Option<NowAnswer> {
        let Daily { provider, why, .. } = self.daily?;
        Some(match why {
            NoDreamRoom::Unreadable(_) => NowAnswer::LimitUnreadable(provider),
            NoDreamRoom::TooSmall { tokens } => NowAnswer::LimitTooSmall(provider, tokens),
            NoDreamRoom::Share(_) | NoDreamRoom::Day(_) => NowAnswer::DailyLimit(provider),
        })
    }

    /// What must hold for any run, also for one the user asked for (S4, O4).
    fn allowed(&self) -> Result<(), Why> {
        if self.on != Some(true) {
            return Err(Why::Off);
        }
        if !self.provider_agreed {
            return Err(Why::Provider);
        }
        if self.purge {
            return Err(Why::Purge);
        }
        if self.memory != MemoryIs::Ok {
            return Err(Why::Memory);
        }
        Ok(())
    }

    /// What S3 is missing or was missing last, and the tick at which all of it has held for ten minutes.
    fn quiet(&self) -> (Why, Option<Duration>) {
        let Some(no_task) = self.no_task else {
            return (Why::Task, None);
        };
        let Some(mains) = self.mains else {
            return (Why::Battery, None);
        };
        let mut last = (Why::Input, self.input.max(self.up));
        for (why, since) in [(Why::Task, no_task), (Why::Battery, mains)] {
            if since > last.1 {
                last = (why, since);
            }
        }
        (last.0, Some(last.1.saturating_add(QUIET)))
    }

    /// The tick from which a run may work by day, or now; `None` when nothing but an event can allow it (S8).
    fn by_day(&self, clock: &dyn Clock) -> Option<Duration> {
        let open = !self.keep_awake && self.window && self.mains.is_some();
        if !open || self.no_task.is_none() {
            return None;
        }
        let of_the_yes = |at| {
            self.agreed_at
                .is_some_and(|yes| night_of(clock, yes) == night_of(clock, at))
        };
        if is_day(clock, self.now) && !of_the_yes(self.now) {
            return Some(self.tick);
        }
        let morning = next_local(clock, self.now, DAY_BEGINS);
        (!of_the_yes(morning)).then(|| self.next(clock, DAY_BEGINS))
    }

    /// The tick of the next try, while failed ones hold it back (S7).
    fn retry(&self, clock: &dyn Clock) -> Option<Duration> {
        let failures = &self.failures;
        let last = failures.count.checked_sub(1)?;
        match RETRY_WAITS.get(last) {
            Some(wait) => Some(failures.at.saturating_add(*wait)),
            None if failures.night == night_of(clock, self.now) => {
                Some(self.next(clock, NIGHT_BEGINS))
            }
            None => None,
        }
    }

    /// The tick of the next time the local clock shows `hour`.
    fn next(&self, clock: &dyn Clock, hour: u64) -> Duration {
        let wait = next_local(clock, self.now, hour).duration_since(self.now);
        self.tick.saturating_add(wait.unwrap_or_default())
    }
}
