//! How dreams keep to their part of the user's own daily limit: what the daemon remembers of it until it ends (b6 D).

use svapna_provider::ProviderId;
use svapna_store::{DreamShare, NoDreamRoom, ProviderLimits, Store, Used};

/// The least a dream needs to begin: room for one call and for any token at all (b6 D4).
const ANY: Used = Used {
    calls: 1,
    tokens: 1,
};

/// Why a dream has no room at its model's provider, and whether it waits for midnight (b6 D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Daily {
    /// Whose limit.
    pub provider: ProviderId,
    /// Why.
    pub why: NoDreamRoom,
    /// Whether the run waits for it; if not, its model steps end.
    pub waits: bool,
}

/// The last request that had no room (b6 D5e).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Refused {
    provider: ProviderId,
    limits: ProviderLimits,
    day: String,
    why: NoDreamRoom,
}

/// What reading may still use of the share, worked out from what was left then (b6 D3).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Reading {
    provider: ProviderId,
    limits: ProviderLimits,
    after_wait: bool,
    most: DreamShare,
    used: Used,
}

/// The marks of the daily limit; all but the refusal belong to one run.
#[derive(Debug, Default)]
pub(crate) struct DailyMarks {
    refused: Option<Refused>,
    /// The day on which the run began to wait.
    waited: Option<String>,
    /// The day of the run's last request.
    sent: Option<String>,
    /// Why the run's model steps ended, with the limits of then.
    ended: Option<(Daily, ProviderLimits)>,
    reading: Option<Reading>,
}

/// Two thirds, rounded down (D6 B6).
pub(crate) const fn two_thirds(of: u64) -> u64 {
    of - of.div_ceil(3)
}

pub(crate) fn today(store: &Store) -> String {
    store.clock().local_day(store.clock().now())
}

impl DailyMarks {
    fn has_waited(&self, day: &str) -> bool {
        self.waited.as_deref().is_some_and(|since| since != day)
    }

    /// Whether the run waits for midnight instead of ending its model steps (b6 D5).
    fn waits(&self, day: &str, why: &NoDreamRoom) -> bool {
        let sent_today = self.sent.as_deref() == Some(day);
        match why {
            NoDreamRoom::Share(_) => !self.has_waited(day) && !sent_today,
            NoDreamRoom::Day(_) => !self.has_waited(day),
            NoDreamRoom::TooSmall { .. } | NoDreamRoom::Unreadable(_) => false,
        }
    }

    /// Why a dream has no room now, by what is remembered or else by a look.
    pub(crate) fn of(&self, store: &Store, provider: ProviderId) -> Option<Daily> {
        let (day, limits) = (today(store), store.daily_limits().of(provider.into()));
        let looked = store.look_for_dream(provider.into(), ANY).err();
        let known = self.refused.as_ref().filter(|refused| {
            refused.provider == provider && refused.limits == limits && refused.day == day
        });
        let why = match (looked, known) {
            (Some(why @ NoDreamRoom::Unreadable(_)), _) => why,
            (_, Some(known)) => known.why,
            (why, None) => why?,
        };
        Some(Daily {
            provider,
            why,
            waits: self.waits(&day, &why),
        })
    }

    /// Takes in that a request or a debate had no room on `day`, and gives what follows; a run that sent something never says that the limit is too small (b6 D8).
    pub(crate) fn refuse(
        &mut self,
        store: &Store,
        provider: ProviderId,
        day: String,
        why: NoDreamRoom,
    ) -> Daily {
        let waits = self.waits(&day, &why);
        let why = match why {
            NoDreamRoom::TooSmall { tokens } if self.sent.is_some() => {
                NoDreamRoom::Share(if tokens.is_some() {
                    svapna_store::LimitUnit::Tokens
                } else {
                    svapna_store::LimitUnit::Calls
                })
            }
            why => why,
        };
        if !matches!(why, NoDreamRoom::Unreadable(_)) {
            self.refused = Some(Refused {
                provider,
                limits: store.daily_limits().of(provider.into()),
                day,
                why,
            });
        }
        Daily {
            provider,
            why,
            waits,
        }
    }

    /// Ends the run's model steps.
    pub(crate) fn end(&mut self, store: &Store, daily: Daily) {
        let limits = store.daily_limits().of(daily.provider.into());
        self.ended = Some((daily, limits));
    }

    /// Why the run's model steps ended earlier, while the limits are as they were.
    pub(crate) fn ended(&self, store: &Store) -> Option<Daily> {
        let (daily, limits) = self.ended.as_ref()?;
        let is_same = store.daily_limits().of(daily.provider.into()) == *limits;
        is_same.then_some(*daily)
    }

    /// The user asked for the run, so its model steps may begin again.
    pub(crate) fn wished(&mut self) {
        self.ended = None;
    }

    /// The run waits from now on; false when it did already.
    pub(crate) fn wait(&mut self, store: &Store) -> bool {
        let is_new = self.waited.is_none();
        self.waited.get_or_insert_with(|| today(store));
        is_new
    }

    /// The run is over; the next one waits and reads for itself.
    pub(crate) fn run_ended(&mut self) {
        *self = Self {
            refused: self.refused.take(),
            ..Self::default()
        };
    }

    /// Whether reading may use this much more; `left` is what the share has left now.
    pub(crate) fn may_read(
        &mut self,
        store: &Store,
        provider: ProviderId,
        left: DreamShare,
        need: Used,
    ) -> bool {
        let limits = store.daily_limits().of(provider.into());
        let after_wait = self.has_waited(&today(store));
        let known = self.reading.take().filter(|known| {
            known.provider == provider && known.limits == limits && known.after_wait == after_wait
        });
        let reading = self.reading.insert(known.unwrap_or_else(|| Reading {
            provider,
            limits,
            after_wait,
            most: DreamShare {
                calls: left.calls.map(two_thirds),
                tokens: left.tokens.map(two_thirds),
            },
            used: Used::default(),
        }));
        let fits = |used: u64, need: u64, most: Option<u64>| {
            most.is_none_or(|most| used.saturating_add(need) <= most)
        };
        let (used, most) = (&reading.used, &reading.most);
        fits(used.calls, need.calls, most.calls) && fits(used.tokens, need.tokens, most.tokens)
    }

    /// A request left this PC and cost these tokens.
    pub(crate) fn sent(&mut self, store: &Store, is_reading: bool, tokens: u64) {
        self.sent = Some(today(store));
        if let Some(reading) = self.reading.as_mut().filter(|_| is_reading) {
            reading.used.calls = reading.used.calls.saturating_add(1);
            reading.used.tokens = reading.used.tokens.saturating_add(tokens);
        }
    }
}

/// The diagnostics line of a dream that a limit holds back (b6 PR6).
pub fn log(store: &Store, daily: &Daily, role: &str) {
    let provider = daily.provider.as_str();
    let limits = store.daily_limits().of(daily.provider.into());
    let used = store.used_today(daily.provider.into()).map(|t| t.used);
    let unit = match daily.why {
        NoDreamRoom::Share(unit) | NoDreamRoom::Day(unit) => Some(unit),
        NoDreamRoom::TooSmall { tokens: Some(_) } => Some(svapna_store::LimitUnit::Tokens),
        NoDreamRoom::TooSmall { .. } | NoDreamRoom::Unreadable(_) => None,
    };
    let limit = unit.map(|unit| limits.of(unit));
    tracing::info!(provider, role, ?unit, ?limit, ?used, why = ?daily.why, waits = daily.waits, "a daily limit leaves a dream no room");
}
