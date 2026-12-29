//! What one night has spent, and what old runs may forget (D1 R5, SF4, I).

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use svapna_memory::Date;
use svapna_store::{Clock, RunId, parse_rfc3339, rfc3339_utc, torn_path};

use crate::DreamState;
use crate::budget::{Budget, Phase};
use crate::desk::Desk;
use crate::error::DreamError;
use crate::files::Dir;
use crate::folder::Stage;
use crate::run::{Trace, read_answers};

/// How many calendar days an ended run keeps its answers (R5).
pub(crate) const TRACE_DAYS: i32 = 90;

/// The local hour a night begins at (D6 S1).
pub(crate) const NIGHT_BEGINS: u64 = 22;

/// The local hour from which a dream may work by day, and a note is shown (D6 S8, D10a NO7).
pub(crate) const DAY_BEGINS: u64 = 5;

const HOUR: u64 = 3600;

/// What a night has used of its budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spent {
    /// This many tokens, with the whole reservation of each request that has no real cost yet (D6 B4, B5).
    Tokens(u64),
    /// All of it, because dream state was started fresh in it (SF4).
    Full,
}

/// A night's spending as the budget needs it (D6 B5 to B7).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Spending {
    pub(crate) read: u64,
    pub(crate) debate: u64,
    /// No model step may follow in this night.
    pub(crate) ended: bool,
    fresh: bool,
}

/// The key of the line that says a night's budget has ended (D6 B7).
pub(crate) fn end_key(night: &Date) -> String {
    format!("{SPEND}end:{}", night.as_str())
}

/// How the keys of the spending lines begin (D6 B5).
pub(crate) const SPEND: &str = "spend:";

/// The local day on which the night of `at` began: a night lasts from 22:00 to 22:00 (D6 S1).
#[must_use]
pub fn night_of(clock: &dyn Clock, at: SystemTime) -> Option<Date> {
    let mut day = rfc3339_utc(local(clock, at) - Duration::from_secs(NIGHT_BEGINS * HOUR));
    day.truncate(10);
    Date::parse(&day)
}

/// `at` moved by the zone's offset, so that its UTC reading is the local one.
fn local(clock: &dyn Clock, at: SystemTime) -> SystemTime {
    let offset = clock.local_offset_seconds(at);
    let shift = Duration::from_secs(offset.unsigned_abs().into());
    if offset < 0 { at - shift } else { at + shift }
}

/// How long after local midnight `at` is.
fn since_midnight(clock: &dyn Clock, at: SystemTime) -> Duration {
    let local = local(clock, at).duration_since(UNIX_EPOCH);
    let local = local.unwrap_or_default();
    Duration::new(local.as_secs() % (24 * HOUR), local.subsec_nanos())
}

/// Whether `at` lies between 05:00 and 22:00 local time (D6 S8).
pub(crate) fn is_day(clock: &dyn Clock, at: SystemTime) -> bool {
    let hour = since_midnight(clock, at).as_secs() / HOUR;
    (DAY_BEGINS..NIGHT_BEGINS).contains(&hour)
}

/// The next time after `from` at which the local clock shows `hour`, also across a change of the offset.
pub(crate) fn next_local(clock: &dyn Clock, from: SystemTime, hour: u64) -> SystemTime {
    let (now, wanted) = (
        since_midnight(clock, from),
        Duration::from_secs(hour * HOUR),
    );
    let day = Duration::from_secs(24 * HOUR);
    let ahead = if wanted > now { wanted } else { wanted + day };
    let near = from + ahead.saturating_sub(now);
    let (before, after) = (
        i64::from(clock.local_offset_seconds(from)),
        i64::from(clock.local_offset_seconds(near)),
    );
    let moved = Duration::from_secs(before.abs_diff(after));
    if after > before {
        near - moved
    } else {
        near + moved
    }
}

/// A calendar day's number in one unbroken count.
fn day_number(day: &str) -> Option<i32> {
    let mut parts = day.splitn(3, '-').map(|part| part.parse::<i32>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let year = if month > 2 { year } else { year - 1 };
    let from_march = (month + 9) % 12;
    let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    Some(365 * year + leap_days + (153 * from_march + 2) / 5 + day)
}

/// How many local calendar days lie between two times; none when `to` comes first.
pub(crate) fn days_between(clock: &dyn Clock, from: SystemTime, to: SystemTime) -> i32 {
    let day = |at| day_number(&clock.local_day(at));
    match (day(from), day(to)) {
        (Some(from), Some(to)) => (to - from).max(0),
        _ => 0,
    }
}

/// One request's cost: what was set aside for it, then what it really took (D6 B5).
#[derive(Default)]
struct Request {
    tonight: bool,
    debate: bool,
    reserved: u64,
    cost: Option<u64>,
}

impl DreamState {
    /// What the night that began on the day `night` has used, over all runs (D6 B5).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn spent(&self, night: &Date) -> Result<Spent, DreamError> {
        let spending = self.spending(night)?;
        Ok(if spending.fresh {
            Spent::Full
        } else {
            Spent::Tokens(spending.read.saturating_add(spending.debate))
        })
    }

    /// What this night may still use of `cap`.
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn budget(&self, night: &Date, cap: u64) -> Result<Budget, DreamError> {
        Ok(Budget::of(cap, self.spending(night)?))
    }

    /// Every night on which a run asked a model, runs called off too (T6).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn nights_spent(&self) -> Result<BTreeSet<Date>, DreamError> {
        self.shared.call("nights", |desk| {
            let runs: Vec<_> = desk.held()?.runs.keys().cloned().collect();
            let mut nights = BTreeSet::new();
            for run in runs {
                for trace in Trace::ALL {
                    read_answers(&desk.folders, &run, trace, |answer| {
                        let night = answer.fields.get("night").and_then(Value::as_str);
                        let night = night.filter(|_| answer.key.starts_with(SPEND));
                        nights.extend(night.and_then(Date::parse));
                    })?;
                }
                desk.folders.let_go(&Dir::Run(run));
            }
            Ok(nights)
        })
    }

    pub(crate) fn spending(&self, night: &Date) -> Result<Spending, DreamError> {
        self.shared.call("spent", |desk| desk.spending(night))
    }

    /// Deletes the answers of runs that ended 90 or more calendar days before `now`, and what else has had its time (R5, SF6).
    /// # Errors
    /// `Unavailable` or `Io`; the next call goes on.
    pub fn trim(&self, now: SystemTime) -> Result<(), DreamError> {
        self.shared.call("trim", |desk| desk.trim(now))
    }
}

impl Desk<'_> {
    fn spending(&mut self, night: &Date) -> Result<Spending, DreamError> {
        let clock = &*self.shared.clock;
        let held = self.held()?;
        let fresh = held.state.ledger.fresh.as_ref();
        let fresh = fresh.and_then(|fresh| parse_rfc3339(&fresh.at));
        if held
            .owed
            .or(fresh)
            .and_then(|at| night_of(clock, at))
            .as_ref()
            == Some(night)
        {
            return Ok(Spending {
                ended: true,
                fresh: true,
                ..Spending::default()
            });
        }
        let runs = self.counted_in(night)?;
        let mut spending = Spending::default();
        let end = end_key(night);
        for run in runs {
            let mut requests = BTreeMap::<String, Request>::new();
            for trace in Trace::ALL {
                read_answers(&self.folders, &run, trace, |answer| {
                    spending.ended |= answer.key == end;
                    let Some(name) = answer.key.strip_prefix(SPEND) else {
                        return;
                    };
                    let tokens = |name: &str| answer.fields.get(name).and_then(Value::as_u64);
                    let (number, done) = match name.strip_suffix(":done") {
                        Some(number) => (number, true),
                        None => (name, false),
                    };
                    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
                        return;
                    }
                    let request = requests.entry(number.to_owned()).or_default();
                    if done {
                        request.cost = request.cost.or(tokens("cost"));
                    } else {
                        let day = answer.fields.get("night").and_then(Value::as_str);
                        request.tonight = day == Some(night.as_str());
                        let phase = answer.fields.get("phase").and_then(Value::as_str);
                        request.debate = phase == Some(Phase::Debate.as_str());
                        request.reserved = tokens("reserved").unwrap_or(u64::MAX);
                    }
                })?;
            }
            self.folders.let_go(&Dir::Run(run));
            for request in requests.values().filter(|request| request.tonight) {
                let cost = request.cost.unwrap_or(request.reserved);
                spending.ended |= cost > request.reserved;
                let part = if request.debate {
                    &mut spending.debate
                } else {
                    &mut spending.read
                };
                *part = part.saturating_add(cost);
            }
        }
        Ok(spending)
    }

    /// The runs whose costs may be of this night.
    pub(crate) fn counted_in(&mut self, night: &Date) -> Result<Vec<RunId>, DreamError> {
        let first = day_number(night.as_str()).unwrap_or_default() - 1;
        let runs = self.held()?.runs.iter().filter(|(_, folder)| {
            let ended = match &folder.stage {
                Stage::Done(at) => at,
                Stage::Dropped(ended) => &ended.at,
                Stage::InDoubt(_) | Stage::Open => return true,
            };
            day_number(&ended[..10]).is_none_or(|day| day >= first)
        });
        Ok(runs.map(|(run, _)| run.clone()).collect())
    }

    fn trim(&mut self, now: SystemTime) -> Result<(), DreamError> {
        self.held()?;
        self.drop_leftovers();
        let clock = &*self.shared.clock;
        let old: Vec<_> = self
            .held()?
            .runs
            .iter()
            .filter(|(_, folder)| {
                let ended = match &folder.stage {
                    Stage::Done(at) => at,
                    Stage::Dropped(ended) => &ended.at,
                    Stage::InDoubt(_) | Stage::Open => return false,
                };
                parse_rfc3339(ended)
                    .is_some_and(|ended| days_between(clock, ended, now) >= TRACE_DAYS)
            })
            .map(|(run, _)| run.clone())
            .collect();
        for run in &old {
            let dir = Dir::Run(run.clone());
            for trace in Trace::ALL {
                let torn = torn_path(trace.file().as_ref());
                self.folders.delete(&dir, trace.file())?;
                self.folders.delete(&dir, &torn.to_string_lossy())?;
            }
            self.folders.let_go(&dir);
        }
        self.drop_set_aside(now)?;
        tracing::info!(runs = old.len(), "old dream answers were trimmed");
        Ok(())
    }
}
