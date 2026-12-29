//! The numbers of the rules for candidates, debates and the bench (V2.5 D5).

use crate::reading::Kind;

/// How many sources a kind needs by numbers alone (SO2).
pub(crate) const fn sources_needed(kind: Kind) -> usize {
    match kind {
        Kind::Preference | Kind::Convention | Kind::Pointer | Kind::AiFailure => 2,
        Kind::Behavior => 4,
    }
}

/// The active days a behaviour's sources span at least (SO2).
pub(crate) const BEHAVIOR_SPAN: usize = 5;

/// How many sources a claim needs that the user has rejected before, and how many of them typed (SO6).
pub(crate) const AFTER_REJECTION: usize = 3;
pub(crate) const TYPED_AFTER_REJECTION: usize = 2;

/// How long a candidate lives without a new source (SO7).
pub(crate) const ACTIVE_DAYS: usize = 20;
pub(crate) const CALENDAR_DAYS: u32 = 60;

/// The most sources that keep their words, and the most that a debate shows (CA3, DB3).
pub(crate) const WITH_WORDS: usize = 20;
pub(crate) const SHOWN: usize = 8;

/// The most contradictions kept against a candidate and against a memory on the bench (CA1, BE4).
pub(crate) const AGAINST: usize = 3;
pub(crate) const AGAINST_MEMORY: usize = 5;

/// The most lines of a call, and the least room new ones get when it can't show everything (GR5, US2).
pub const LINES: usize = 120;
pub(crate) const BATCH: usize = 60;

/// After how many nights without a good answer a question isn't asked again (GR6, DB7).
pub(crate) const NIGHTS: usize = 3;

/// The most debates of a night (DB5).
pub const MOST: usize = 20;

/// The most tokens of an answer (DB4).
pub(crate) const ANSWER_TOKENS: u32 = 8_000;

/// How many bytes make a token at least, as a guess before the provider counts them.
pub(crate) const BYTES_A_TOKEN: usize = 3;

/// How many active days a memory waits before the agent sees it (BE2).
pub(crate) const BENCH_DAYS: usize = 3;
pub(crate) const BEHAVIOR_BENCH_DAYS: usize = 5;

/// How many active days pass before a contradiction is asked about again (BE4).
pub(crate) const DAYS_TO_ASK_AGAIN: usize = 3;

/// The calendar days after which one that still waits for something is dropped, and how many of them are its last week (BE7).
pub(crate) const LONGEST: u32 = 30;
pub(crate) const LAST_DAYS: u32 = 7;
