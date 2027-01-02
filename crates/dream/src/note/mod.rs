//! What a night leaves for the user to read: ids, numbers and fixed words, never a text (V2.5 D10a NO).

mod tell;

use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_memory::{Kind, NodeId, Scope};
use svapna_provider::ProviderId;
use svapna_store::{Clock, NoDreamRoom, parse_rfc3339};

use crate::change::Left;
use crate::daily::Daily;
use crate::night::{DAY_BEGINS, next_local, night_of};
use crate::state::LedgerState;
use crate::{DreamError, DreamState, RunEnd, RunId, RunSummary, text};

pub use tell::{Before, Telling};

/// From when the note of a run committed at `at` may be shown: a day begins at 05:00 (NO7).
#[must_use]
pub fn shown_from(clock: &dyn Clock, at: SystemTime) -> SystemTime {
    next_local(clock, at, DAY_BEGINS)
}

impl LedgerState {
    /// When a run that was applied was committed, RFC 3339 in UTC.
    #[must_use]
    pub fn committed_at<'a>(&'a self, run: &'a RunSummary) -> &'a str {
        self.committed.get(&run.run).unwrap_or(&run.ended_at)
    }

    /// Whether the user has marked this run's note, or that of a later run, as seen (NO5).
    #[must_use]
    pub fn is_seen(&self, run: &RunId) -> bool {
        let place = |run: &RunId| self.order.iter().position(|known| known == run);
        let mut seen = self.seen.0.iter();
        seen.any(|seen| match (place(run), place(seen)) {
            (Some(own), Some(seen)) => own <= seen,
            _ => run <= seen,
        })
    }

    /// The runs as they came, the oldest first; one that wrote no line stays behind the one before it.
    #[must_use]
    pub fn in_order<'a>(&self, runs: &'a [RunSummary]) -> Vec<&'a RunSummary> {
        let mut last = 0;
        let placed = runs.iter().map(|run| {
            let place = self.order.iter().position(|known| *known == run.run);
            last = place.map_or(last, |place| place + 1);
            (last, run)
        });
        let mut placed: Vec<_> = placed.collect();
        placed.sort_by_key(|(place, _)| *place);
        placed.into_iter().map(|(_, run)| run).collect()
    }

    /// From when a run's note may be shown (NO7).
    #[must_use]
    pub fn shown_from(&self, clock: &dyn Clock, run: &RunSummary) -> Option<SystemTime> {
        Some(shown_from(clock, parse_rfc3339(self.committed_at(run))?))
    }
}

impl DreamState {
    /// The notes there are, the newest first, each with the day its night began; one that can't be read is left out.
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn notes_before(&self, clock: &dyn Clock) -> Result<Vec<Before>, DreamError> {
        let runs = self.runs()?;
        let ledger = &self.read()?.ledger;
        let runs = ledger.in_order(&runs).into_iter();
        let applied = runs.rev().filter(|run| run.end == RunEnd::Applied);
        let before = applied.filter_map(|run| {
            let note = Note::read(self.note(&run.run).ok()??)?;
            let began = run.started_at.as_ref().unwrap_or(&run.ended_at);
            let day = night_of(clock, parse_rfc3339(began)?)?;
            Some(Before { day, note })
        });
        Ok(before.collect())
    }
}

/// The note of one night; a part that is empty isn't in the file (NO2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Note {
    /// What went live.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub learned: Vec<Learned>,
    /// What is on the bench.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub checking: Vec<Checking>,
    /// What only the user can decide.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs_you: Vec<Need>,
    /// What went.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<Gone>,
    /// What the night couldn't do.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_done: Vec<NotDone>,
    /// What it cost, by model.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cost: Vec<Cost>,
    /// All that needed the user at its end, said in it or before, so that the next note tells what is new; never shown.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub open_needs: Vec<Need>,
}

impl Note {
    /// The note a run left, unless its file holds something else.
    #[must_use]
    pub fn read(fields: Map<String, Value>) -> Option<Self> {
        serde_json::from_value(Value::Object(fields)).ok()
    }
}

/// A memory that went live.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Learned {
    /// The memory.
    #[serde(with = "text")]
    pub id: NodeId,
    /// Where it holds.
    #[serde(with = "text")]
    pub scope: Scope,
    /// What it is about.
    #[serde(with = "text")]
    pub kind: Kind,
}

/// A memory on the bench.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checking {
    /// The memory.
    #[serde(with = "text")]
    pub id: NodeId,
    /// Where it holds.
    #[serde(with = "text")]
    pub scope: Scope,
    /// What it is about.
    #[serde(with = "text")]
    pub kind: Kind,
    /// The active days it still has to wait.
    pub left: usize,
}

/// Something only the user can decide.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Need {
    /// What.
    pub what: What,
    /// The memories it is about.
    #[serde(with = "text::list")]
    pub ids: Vec<NodeId>,
}

/// What the user can be asked for, in the note's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum What {
    /// It goes live only with their yes (D5 AF7).
    Accept,
    /// There is no room for it (D3 PL8).
    RootFull,
    /// Another memory has its title (D5 BE3).
    TitleTaken,
    /// Tasks had it and were corrected in what it says (D7 RP1).
    NotWorking,
    /// Tasks should have opened it (D7 RP2).
    Missed,
    /// Nothing uses it, and only they may delete it (D7 FA4, FA5).
    BelowLine,
    /// None of its code is there any more (D7 ST2, ST6).
    CodeGone,
    /// It is in conflict with another one.
    Conflict,
    /// It says what two memories of projects say (D5 US4).
    Merge,
    /// It holds a value that is a secret now (SK1).
    Secret,
    /// It is on the bench, and no dream may check it (D3 WR11).
    Unchecked,
}

/// Something that went.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gone {
    /// The memory, or the item of the waiting list.
    #[serde(with = "text")]
    pub id: NodeId,
    /// Why.
    pub why: GoneWhy,
}

/// Why something went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GoneWhy {
    /// A memory nothing used.
    Faded,
    /// A memory whose code didn't come back.
    Stale,
    /// A memory whose code is gone, so nobody sees it for now.
    Hidden,
    /// Somebody changed its file on the bench (D3 OPS4).
    Reworded,
    /// The user said otherwise.
    Contradicted,
    /// It waited too long.
    Expired,
    /// The checker refused it on three nights (D3 WR7).
    Refused,
    /// The user rejected it before, and it came up again (Q10).
    RejectedBefore,
    /// An item: the user dropped it.
    Dropped,
    /// An item: its line left the preferences box.
    LineGone,
    /// An item: nothing it came from is there any more.
    SourceGone,
    /// An item: a live memory took it in.
    Merged,
    /// An item: the debate rejected it.
    DebateRejected,
    /// An item: the user rejected its memory.
    UserRejected,
    /// An item: the user undid its memory.
    Undone,
    /// An item: its memory was dropped before it went live.
    NotPromoted,
    /// An item: the user deleted its chat.
    ChatDeleted,
}

impl NotDoneWhy {
    /// What a daily limit left undone (b6 D5d, D8).
    #[must_use]
    pub const fn of_daily(daily: &Daily) -> Self {
        let provider = daily.provider;
        match daily.why {
            NoDreamRoom::Share(_) => Self::DailyShare { provider },
            NoDreamRoom::Day(_) => Self::DailyLimit { provider },
            NoDreamRoom::Unreadable(_) => Self::LimitUnreadable { provider },
            NoDreamRoom::TooSmall { tokens: size } => Self::LimitTooSmall { provider, size },
        }
    }

    /// The reason without what was measured, which alone isn't news (D10a NO3).
    const fn unmeasured(self) -> Self {
        match self {
            Self::LimitTooSmall { provider, .. } => Self::LimitTooSmall {
                provider,
                size: None,
            },
            why => why,
        }
    }
}

impl GoneWhy {
    /// The word for an item that left the waiting list; none for one that is a memory now, which the note has already.
    const fn of(left: Left) -> Option<Self> {
        Some(match left {
            Left::Promoted => return None,
            Left::Dropped => Self::Dropped,
            Left::LineGone => Self::LineGone,
            Left::SourceGone => Self::SourceGone,
            Left::Merged => Self::Merged,
            Left::DebateRejected => Self::DebateRejected,
            Left::UserRejected => Self::UserRejected,
            Left::Undone => Self::Undone,
            Left::NotPromoted => Self::NotPromoted,
            Left::Expired => Self::Expired,
            Left::ChatDeleted => Self::ChatDeleted,
        })
    }
}

/// One thing the night couldn't do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotDone {
    /// Why.
    pub why: NotDoneWhy,
}

/// Why something wasn't done, in the note's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotDoneWhy {
    /// The night's tokens were used up.
    Budget,
    /// Dreams used their share of the user's own daily limit (b6 D5d).
    DailyShare {
        /// Whose.
        provider: ProviderId,
    },
    /// The user's own daily limit was nearly used up (b6 D5d).
    DailyLimit {
        /// Whose.
        provider: ProviderId,
    },
    /// The user's own daily limit couldn't be kept (b6 D5d).
    LimitUnreadable {
        /// Whose.
        provider: ProviderId,
    },
    /// The user's own daily limit is too small for a dream (b6 D8).
    LimitTooSmall {
        /// Whose.
        provider: ProviderId,
        /// The tokens one request needs, and a fifth of the limit, once one was measured.
        size: Option<(u64, u64)>,
    },
    /// A part of a chat couldn't be read and is given up on (D4 RD6).
    PartSkipped,
    /// Memory was on hold when a dream wanted to work.
    MemoryHeld,
    /// Memory couldn't be used when a dream wanted to work.
    MemoryUnavailable,
    /// The checker refused tonight's changes of memory (D3 WR7).
    MemoryRefused,
    /// A debate got no good answer for the third night (D5 DB7).
    FailedCheck,
    /// The provider's quota is used up.
    QuotaExhausted,
    /// The account's spend limit was reached (Claude C8 X2).
    SpendLimit,
    /// The account's credit is used up (Claude C8 X2).
    CreditUsedUp,
    /// The provider declined several questions in a row (Claude C8 X1).
    Declined,
    /// The key is missing or was refused.
    AuthFailed,
    /// The provider doesn't know the model.
    ModelNotFound,
    /// The skeptic was asked on the dream's model (S26).
    SkepticFallback,
}

/// What a model cost in a night.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cost {
    /// The model, as the settings name it.
    pub model: String,
    /// Its tokens in.
    pub input: u64,
    /// Its tokens out.
    pub output: u64,
    /// How many calls ran at the standard price.
    pub standard: u64,
}
