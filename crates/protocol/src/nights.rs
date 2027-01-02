//! What the user sees of dreams and does about them, on the wire (V2.5 D10a).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::dream::DreamSize;
use crate::memory::{MemoryKind, MemoryOrphans, MemorySource};
use crate::provider::ProviderId;

/// Params of the notification `dream.changed`: something of the dreams isn't what it was (D10a SM2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamChangedParams {}

/// Params of `dream.notes` (D10a SM1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamNotesParams {
    /// Only notes of runs older than this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<String>,
    /// How many at most; more than 200 count as 200.
    pub limit: u32,
}

/// Result of `dream.notes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamNotesResult {
    /// The notes, newest first.
    pub notes: Vec<DreamNote>,
    /// What needs the user now, whatever the notes say (D10a NO6).
    pub needs_you: Vec<DreamNeed>,
    /// How many older notes there are.
    pub left: u32,
}

/// The note of one night (D10a NO2); a part that is empty is left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamNote {
    /// The run.
    pub run: String,
    /// When it was committed, RFC 3339 in UTC.
    pub at: String,
    /// From when it may be shown, RFC 3339 in UTC (D10a NO7).
    pub from: String,
    /// Whether the user has seen it.
    pub seen: bool,
    /// What went live.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<DreamLearned>>")]
    pub learned: Vec<DreamLearned>,
    /// What is on the bench.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<DreamChecking>>")]
    pub checking: Vec<DreamChecking>,
    /// What only the user can decide.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<DreamNeed>>")]
    pub needs_you: Vec<DreamNeed>,
    /// What went.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<DreamGone>>")]
    pub gone: Vec<DreamGone>,
    /// What the night couldn't do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<DreamNotDone>>")]
    pub not_done: Vec<DreamNotDone>,
    /// What it cost, by model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<DreamCost>>")]
    pub cost: Vec<DreamCost>,
}

/// A memory that went live.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamLearned {
    /// The memory.
    pub id: String,
    /// `user`, or the project.
    pub scope: String,
    /// What it is about.
    pub kind: MemoryKind,
    /// Its title now; none when it can't be sent (D10a NO4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// Present, and true, when it isn't there any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gone: Option<bool>,
}

/// A memory on the bench.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamChecking {
    /// The memory.
    pub id: String,
    /// `user`, or the project.
    pub scope: String,
    /// What it is about.
    pub kind: MemoryKind,
    /// The active days it still had to wait.
    pub left: u32,
    /// Its title now; none when it can't be sent (D10a NO4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// Present, and true, when it isn't there any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gone: Option<bool>,
}

/// Something only the user can decide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamNeed {
    /// What.
    pub what: DreamNeedWhat,
    /// The memories it is about.
    pub ids: Vec<String>,
    /// Their titles now, in the same order; null for one that can't be sent.
    pub titles: Vec<Option<String>>,
    /// Their scopes, in the same order: `user`, or the project; null for one that isn't there any more.
    pub scopes: Vec<Option<String>>,
    /// Present, and true, when one of them isn't there any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gone: Option<bool>,
    /// Present, and true, while it stands only in notes that may not be shown yet (D10a NO7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub later: Option<bool>,
}

/// What the user can be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamNeedWhat {
    /// It goes live only with their yes.
    Accept,
    /// There is no room for it.
    RootFull,
    /// Another memory has its title.
    TitleTaken,
    /// Tasks had it and were corrected in what it says.
    NotWorking,
    /// Tasks should have opened it.
    Missed,
    /// Nothing uses it, and only they may delete it.
    BelowLine,
    /// None of its code is there any more.
    CodeGone,
    /// It is in conflict with another one.
    Conflict,
    /// It says what two memories of projects say.
    Merge,
    /// It holds a value that is a secret now.
    Secret,
    /// It is on the bench, and no dream may check it.
    Unchecked,
}

/// Something that went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamGone {
    /// The memory, or the item of the waiting list.
    pub id: String,
    /// Why.
    pub why: DreamGoneWhy,
    /// Its title now; none when it can't be sent (D10a NO4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// Present, and true, when it isn't there any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gone: Option<bool>,
}

/// Why something went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamGoneWhy {
    /// A memory nothing used.
    Faded,
    /// A memory whose code didn't come back.
    Stale,
    /// A memory whose code is gone, so nobody sees it for now.
    Hidden,
    /// Somebody changed its file on the bench.
    Reworded,
    /// The user said otherwise.
    Contradicted,
    /// It waited too long.
    Expired,
    /// The checker refused it on three nights.
    Refused,
    /// The user rejected it before, and it came up again.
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

/// One thing the night couldn't do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamNotDone {
    /// Why.
    pub why: DreamNotDoneWhy,
    /// With the four about a limit: whose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub provider: Option<ProviderId>,
    /// With `limitTooSmall`: what a dream needs, once a request was measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub size: Option<DreamSize>,
}

/// Why something wasn't done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamNotDoneWhy {
    /// The night's tokens were used up.
    Budget,
    /// A part of a chat couldn't be read and is given up on.
    PartSkipped,
    /// Memory was on hold.
    MemoryHeld,
    /// Memory couldn't be used.
    MemoryUnavailable,
    /// The checker refused the night's changes of memory.
    MemoryRefused,
    /// A debate got no good answer for the third night.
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
    /// The skeptic was asked on the dream's model.
    SkepticFallback,
    /// Dreams used their share of the user's own daily limit (b6 D5d).
    DailyShare,
    /// The user's own daily limit was nearly used up (b6 D5d).
    DailyLimit,
    /// The user's own daily limit couldn't be kept (b6 D5d).
    LimitUnreadable,
    /// The user's own daily limit is too small for a dream (b6 D8).
    LimitTooSmall,
}

/// What a model cost in a night.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamCost {
    /// The model.
    pub model: String,
    /// Its tokens in.
    #[ts(type = "number")]
    pub input: u64,
    /// Its tokens out.
    #[ts(type = "number")]
    pub output: u64,
    /// How many calls ran at the standard price.
    #[ts(type = "number")]
    pub standard: u64,
}

/// Params of `dream.runs` (D10a SM1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamRunsParams {
    /// Only runs older than this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<String>,
    /// How many at most; more than 200 count as 200.
    pub limit: u32,
}

/// Result of `dream.runs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamRunsResult {
    /// The runs that are over, newest first.
    pub runs: Vec<DreamRunEntry>,
    /// How many older ones there are.
    pub left: u32,
}

/// One run that is over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamRunEntry {
    /// The run.
    pub run: String,
    /// When it was committed or ended, RFC 3339 in UTC.
    pub at: String,
    /// How it ended.
    pub end: DreamRunEnd,
    /// Present, and true, when the user stopped it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stopped: Option<bool>,
    /// Whether it left a note.
    pub note: bool,
    /// With a note: whether the user has seen it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub seen: Option<bool>,
    /// With a note: how much is in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub counts: Option<DreamCounts>,
    /// The tokens in, of all models together.
    #[ts(type = "number")]
    pub input: u64,
    /// The tokens out, of all models together.
    #[ts(type = "number")]
    pub output: u64,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamRunEnd {
    /// Everything it changed is in place.
    Applied,
    /// There was nothing to change and nothing to say.
    Empty,
    /// It was called off.
    Cancelled,
}

/// How much a note has of each part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamCounts {
    /// What went live.
    pub learned: u32,
    /// What is on the bench.
    pub checking: u32,
    /// What only the user can decide.
    pub needs_you: u32,
    /// What went.
    pub gone: u32,
}

/// Params of `dream.memory` (D10a SM1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamMemoryParams {
    /// The memory.
    pub id: String,
}

/// Result of `dream.memory`: why a memory has its score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamMemoryResult {
    /// The memory.
    pub id: String,
    /// Its score, in points; null while it has none.
    pub score: Option<f64>,
    /// How sure svapna is of it; null for one no dream has seen.
    pub confidence: Option<DreamConfidence>,
    /// Its bench; null on none.
    pub state: Option<DreamBench>,
    /// The day of the newest task that used it.
    pub last_used: Option<String>,
    /// What moved its score, newest first.
    pub history: Vec<DreamMoment>,
    /// How many older moments there are.
    pub left: u32,
}

/// How sure svapna is of a memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamConfidence {
    /// It is contradicted, or rests on one source.
    Low,
    /// Everything else.
    Medium,
    /// It has several sources, a new one among them, and nothing against it.
    High,
}

/// The benches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamBench {
    /// It is new and being tried out.
    Probation,
    /// It is about to be deleted.
    Deletion,
    /// Its code is gone or has changed.
    Stale,
    /// Work went worse with it.
    Regression,
}

/// One moment of a score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamMoment {
    /// What happened.
    pub why: DreamMomentWhy,
    /// The change in points; with `set`, the new score.
    pub points: f64,
    /// The task behind it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<String>,
    /// The chat of that task, which may be deleted by now; none before the task has its label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chat: Option<String>,
    /// The day it counts on.
    pub day: String,
}

/// What moves a score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamMomentWhy {
    /// It was set.
    Set,
    /// A task used it and passed.
    Reward,
    /// It is to blame for a task that went wrong.
    Blame,
    /// The user's words speak against it.
    Contradicted,
    /// Nobody used it.
    Decay,
}

/// Params of `dream.stop` (D10a SM1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamStopParams {}

/// Result of `dream.stop`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamStopResult {}

/// Params of `dream.marks` (D10a SM1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamMarksParams {
    /// Only this project's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project_id: Option<String>,
}

/// Result of `dream.marks`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamMarksResult {
    /// On the bench since their code is gone.
    pub stale: Vec<DreamNamed>,
    /// Below the line.
    pub fading: Vec<DreamMark>,
    /// Tasks had them and were corrected in what they say.
    pub not_working: Vec<DreamMark>,
    /// How many more there are.
    pub left: u32,
}

/// A memory by its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamNamed {
    /// The memory.
    pub id: String,
    /// `user`, or the project.
    pub scope: String,
    /// Its title; null when it can't be sent.
    pub title: Option<String>,
}

/// A marked memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamMark {
    /// The memory.
    pub id: String,
    /// `user`, or the project.
    pub scope: String,
}

/// Params of `dream.run` (D10a SM1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamRunParams {
    /// The run.
    pub run: String,
}

/// Result of `dream.run`: one night in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamRunResult {
    /// The run.
    pub run: String,
    /// When it was committed or ended, RFC 3339 in UTC.
    pub at: String,
    /// Memory's commit the texts were read at.
    pub commit: Option<String>,
    /// Its note, if it left one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<DreamNote>,
    /// The first 200 lines of what its calls gave.
    #[ts(type = "Array<Record<string, unknown>>")]
    pub lines: Vec<Value>,
    /// What it made of each thing it learned.
    pub learnings: Vec<DreamLearning>,
    /// Whether its lines are gone after 90 days.
    pub trimmed: bool,
    /// How many learnings aren't listed.
    pub left: u32,
}

/// One thing a night learned (D10a SM1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamLearning {
    /// The memory or candidate.
    pub id: String,
    /// What it is now.
    pub now: DreamLearningNow,
    /// What the night did.
    pub outcome: DreamOutcome,
    /// Why: a word of the debate or of the note.
    pub reason: Option<String>,
    /// Its title or claim; null when it can't be sent.
    pub title: Option<String>,
    /// What it is about.
    pub kind: MemoryKind,
    /// `user`, or the project.
    pub scope: String,
    /// The day it went on the bench.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub day: Option<String>,
    /// Whether it goes live only with the user's yes.
    pub held: bool,
    /// The active days it still waits on the bench; none for one that isn't on its way to go live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub days_left: Option<u32>,
    /// Its one-line summary; none for one that is no memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub summary: Option<String>,
    /// When the agent is to open it; none for one that is no memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub open_when: Option<String>,
    /// Its text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub body: Option<String>,
    /// What it rests on.
    pub sources: Vec<DreamSource>,
    /// The advocate's argument.
    #[serde(rename = "for", default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub supporting: Option<String>,
    /// The skeptic's argument.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub against: Option<String>,
}

/// What a learning is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamLearningNow {
    /// A memory.
    Live,
    /// A memory on the bench.
    Benched,
    /// A candidate.
    Open,
    /// A candidate the debate refused.
    Refused,
    /// Gone.
    Deleted,
    /// The user rejected it.
    Rejected,
}

/// What a night did with a learning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamOutcome {
    /// It went live.
    Live,
    /// It went on the bench.
    Benched,
    /// It went on the bench and waits for the user's yes.
    NeedsYou,
    /// It needs more.
    NotYet,
    /// The debate refused it.
    Refused,
    /// It left the bench for good.
    Dropped,
    /// It was deleted.
    Deleted,
    /// It was hidden, since its code is gone.
    Hidden,
}

/// One source of a learning, as it is stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamSource {
    /// Who said it.
    pub origin: MemorySource,
    /// The day.
    pub day: String,
    /// The chat; null for a fact of svapna's own.
    pub chat: Option<String>,
    /// The words.
    pub text: String,
    /// With a reply: the question it answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub question: Option<String>,
}

/// Params of `dream.items` (D10a SM1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamItemsParams {
    /// Only this project's, and the user's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project_id: Option<String>,
}

/// Result of `dream.items`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamItemsResult {
    /// Memory's commit the texts were read at.
    pub commit: Option<String>,
    /// The candidates, the rejections and the memories on the bench.
    pub items: Vec<DreamItem>,
    /// How many aren't listed.
    pub left: u32,
}

/// Something that isn't a live memory (D10a SM1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamItem {
    /// Its id.
    pub id: String,
    /// What it is.
    pub state: DreamItemState,
    /// What it is about.
    pub kind: MemoryKind,
    /// `user`, or the project.
    pub scope: String,
    /// Its title or claim; null when it can't be sent.
    pub title: Option<String>,
    /// The day of its newest change.
    pub day: String,
    /// Whether it goes live only with the user's yes.
    pub held: bool,
    /// The active days it still waits on the bench; none for one that isn't on its way to go live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub days_left: Option<u32>,
    /// How its last debate ended; null without one.
    pub outcome: Option<DreamOutcome>,
    /// Why: a word of the debate.
    pub reason: Option<String>,
    /// Its one-line summary; none for one that is no memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub summary: Option<String>,
    /// When the agent is to open it; none for one that is no memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub open_when: Option<String>,
    /// Its text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub body: Option<String>,
    /// What it rests on.
    pub sources: Vec<DreamSource>,
    /// The advocate's argument.
    #[serde(rename = "for", default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub supporting: Option<String>,
    /// The skeptic's argument.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub against: Option<String>,
}

/// The states of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamItemState {
    /// A candidate.
    Open,
    /// The debate refused it.
    Refused,
    /// The user rejected it.
    RejectedByUser,
    /// A memory on the bench.
    Benched,
}

/// Params of `dream.accept` (D10a AC1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamAcceptParams {
    /// The memory on the bench.
    pub id: String,
    /// Memory's commit at which its text was read.
    pub base: String,
}

/// Result of `dream.accept`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamAcceptResult {}

/// Params of `dream.reject` (D10a RJ1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamRejectParams {
    /// The memory or the candidate.
    pub id: String,
    /// Memory's commit at which its text was read.
    pub base: String,
    /// What becomes of the memories that only this one leads to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub orphans: Option<MemoryOrphans>,
}

/// Result of `dream.reject`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamRejectResult {
    /// The commit that took the memory away; none for a candidate, and none when it was gone already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub commit: Option<String>,
    /// What is gone now.
    pub ids: Vec<String>,
    /// The two memories of projects that a user memory was made from, as far as they are there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub made_from: Option<Vec<DreamNamed>>,
}

/// Params of `dream.dropRejection` (D10a RJ6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamDropRejectionParams {
    /// The rejected candidate.
    pub id: String,
}

/// Result of `dream.dropRejection`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamDropRejectionResult {}

/// Params of `dream.undoPreview` (D10a UD5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamUndoPreviewParams {}

/// Result of `dream.undoPreview`: what an undo of the newest night would do, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum DreamUndoPreviewResult {
    /// It can be undone.
    Lists(DreamUndoLists),
    /// Nothing can.
    Nothing {
        /// Why.
        none: DreamRefusal,
    },
}

/// What an undo does to each memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamUndoLists {
    /// The night.
    pub run: String,
    /// Memory's commit the lists are true for.
    pub base: String,
    /// They are deleted.
    pub goes: Vec<DreamUndone>,
    /// They come back.
    pub back: Vec<DreamUndone>,
    /// They stay as they are.
    pub stays: Vec<DreamUndoStays>,
}

/// A memory that an undo changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamUndone {
    /// Its id.
    pub id: String,
    /// Its title, unless that can't be shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
}

/// A memory that an undo leaves as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamUndoStays {
    /// Its id.
    pub id: String,
    /// Its title, unless that can't be shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// Why.
    pub why: DreamUndoWhy,
}

/// Why an undo leaves a memory as it is (D10a UD2 to UD4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamUndoWhy {
    /// The user changed it since.
    Touched,
    /// Another memory has its title now.
    TitleTaken,
    /// It holds a secret.
    Secret,
    /// The code it points at can't be found.
    CodeRefGone,
    /// What it rested on went with a chat.
    EvidenceGone,
    /// It is deleted already.
    Gone,
    /// The night only hid it.
    Hidden,
    /// The night only moved it.
    Moved,
    /// The night only brought it back.
    Returned,
}

/// Params of `dream.undo` (D10a UD1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamUndoParams {
    /// The night of the preview.
    pub run: String,
    /// The commit of the preview.
    pub base: String,
}

/// Result of `dream.undo`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamUndoResult {
    /// The commit that undid it.
    pub commit: String,
}

/// Params of `dream.noteSeen` (D10a NO5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamNoteSeenParams {
    /// The newest run whose note was seen.
    pub run: String,
}

/// Result of `dream.noteSeen`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamNoteSeenResult {}

/// Params of `dream.report` (D8 SH3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamReportParams {}

/// Result of `dream.report`: whether dreams help.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamReportResult {
    /// The ten newest comparisons, newest first.
    pub windows: Vec<DreamWindow>,
    /// How many dreams have one.
    pub compared: u32,
    /// How many windows were cut short.
    pub cut: u32,
    /// How many aren't full yet.
    pub filling: u32,
    /// How often work got worse; null while there are too few.
    pub drops: Option<DreamDrops>,
}

/// A dream in one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamWindow {
    /// The run.
    pub run: String,
    /// When, RFC 3339 in UTC.
    pub at: String,
    /// The project.
    pub project_id: String,
    /// The tasks that passed the first time.
    pub passed_first: DreamCompared,
    /// The tasks the user didn't correct.
    pub not_corrected: DreamCompared,
}

/// One rate before and after a dream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum DreamCompared {
    /// Both sides.
    Rates {
        /// The tasks before.
        before: DreamShare,
        /// Those after.
        after: DreamShare,
    },
    /// It can't be given.
    Nothing {
        /// Why.
        none: DreamNoRate,
    },
}

/// Why a rate can't be given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamNoRate {
    /// There are too few tasks.
    TooFew,
    /// The project has no tests.
    NoTests,
}

/// So many of so many.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamShare {
    /// The tasks that did.
    pub n: u32,
    /// All of them.
    pub of: u32,
    /// The share, rounded.
    pub percent: u32,
}

/// How often work got worse after a dream, and after quiet days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamDrops {
    /// After a dream.
    pub after_dream: DreamPart,
    /// After a day without one.
    pub quiet_days: DreamPart,
}

/// So many of so many, without a share.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamPart {
    /// Those that did.
    pub n: u32,
    /// All of them.
    pub of: u32,
}

/// Params of `dream.startFresh` (D1 SF).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamStartFreshParams {
    /// The reason the user read.
    pub seen: DreamFault,
}

/// Result of `dream.startFresh`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamStartFreshResult {}

/// Why dream state is set aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamFault {
    /// A file is damaged.
    Damaged,
    /// A newer svapna wrote it.
    NewerFormat,
}

/// Params of `dream.consent`: the card's answer (D10a CO1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamConsentParams {
    /// Yes or no.
    pub enabled: bool,
    /// The providers the card named.
    pub providers: Vec<String>,
    /// The tick: svapna may keep a plugged-in PC awake for a dream.
    pub keep_awake: bool,
    /// The model picked for dreams before the card opened, set with the yes; absent on any other card (Claude C8 P1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// Result of `dream.consent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamConsentResult {}

/// Params of `dream.settings` (D10a CO3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamSettingsParams {}

/// Result of `dream.settings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamSettingsResult {
    /// The user's answer; null until there is one.
    pub enabled: Option<bool>,
    /// Whether the card is to be shown.
    pub ask: bool,
    /// The most a night may use.
    #[ts(type = "number")]
    pub nightly_tokens: u64,
    /// What a usual night uses.
    #[ts(type = "number")]
    pub usual_tokens: u64,
    /// Whether svapna may keep a plugged-in PC awake.
    pub keep_awake: bool,
    /// The models.
    pub models: DreamModels,
    /// The providers of the two models now.
    pub providers: Vec<String>,
    /// Those the stored yes names.
    pub agreed: Vec<String>,
    /// The prices svapna knows (Claude C8 P5).
    pub prices: Vec<DreamPrice>,
}

/// What a model that may dream costs (Claude C8 P2, P5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamPrice {
    /// The model.
    pub model: String,
    /// What a usual busy night costs at least, in US cents.
    pub usual_low: u32,
    /// And at most.
    pub usual_high: u32,
    /// US cents for a million tokens out, the dearest a night can be.
    pub output: u32,
    /// The day of the price, as it is shown.
    pub as_of: String,
}

/// The dream's two models.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamModels {
    /// The one that reads and writes.
    pub dream: String,
    /// The one that argues against.
    pub dream_skeptic: String,
}

/// Params of `dream.setSettings`; what is left out stays (D10a CO3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamSetSettingsParams {
    /// Only false works; a yes needs the card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub enabled: Option<bool>,
    /// The most a night may use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub nightly_tokens: Option<i64>,
    /// Whether svapna may keep a plugged-in PC awake.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub keep_awake: Option<bool>,
    /// The models.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub models: Option<DreamModelsChange>,
}

/// The models to change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DreamModelsChange {
    /// The one that reads and writes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub dream: Option<String>,
    /// The one that argues against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub dream_skeptic: Option<String>,
}

/// Result of `dream.setSettings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamSetSettingsResult {}

/// `data` of a refused dream method (D10a SM1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DreamRefusedData {
    /// Why.
    pub reason: DreamRefusal,
    /// With `dreamStateUnavailable`: what is wrong.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<DreamStateFault>,
    /// With `guardFailed`: the link that is in the way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    /// With `badSetting`: the setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub key: Option<String>,
    /// With `otherProvider`: the provider the yes doesn't name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub provider: Option<String>,
}

/// Why a dream method is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamRefusal {
    /// No such run, or it isn't over.
    UnknownRun,
    /// No such memory on the bench, and no such candidate.
    UnknownLearning,
    /// No dream wrote it.
    NotFromDream,
    /// It doesn't wait for a yes.
    NotWaiting,
    /// Only the card can switch dreams on.
    NeedsConsent,
    /// The yes doesn't name this model's provider.
    OtherProvider,
    /// The value can't be used.
    BadSetting,
    /// A newer night has changed memory.
    NotNewest,
    /// The night is too long ago.
    TooOld,
    /// No night has changed memory.
    NothingToUndo,
    /// It was undone already.
    AlreadyUndone,
    /// Not in this state.
    NotAllowed,
    /// A dream works on it.
    Busy,
    /// An earlier change isn't settled yet.
    DreamStateBusy,
    /// What dreams remember can't be used.
    DreamStateUnavailable,
}

/// What is wrong with dream state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DreamStateFault {
    /// A file is damaged.
    Damaged,
    /// A newer svapna wrote it.
    NewerFormat,
    /// A link stands where svapna's own file should be.
    GuardFailed,
}

/// Params of `chat.deletePreview` (D10a CD1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ChatDeletePreviewParams {
    /// The chat.
    pub chat_id: String,
}

/// Result of `chat.deletePreview`: what rests on the chat (D10a CD1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatDeletePreviewResult {
    /// The memories, which stay unless the user ticks them; at most 200.
    pub memories: Vec<ChatMemory>,
    /// How many more there are.
    pub left: u32,
    /// The waiting items, which stay unless the user ticks them.
    pub items: Vec<ChatWaiting>,
    /// What goes anyway.
    pub goes: ChatGoes,
    /// What stays, and where.
    pub stays: Vec<ChatStays>,
}

/// A memory that rests on a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatMemory {
    /// Its id.
    pub id: String,
    /// `user`, or its project's id.
    pub scope: String,
    /// Its title; null when that can't be shown.
    pub title: Option<String>,
    /// Whether it is hidden from tasks now.
    pub stale: bool,
}

/// A waiting item that was said in a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatWaiting {
    /// Its id.
    pub id: String,
    /// Its text, or a mark when that can't be shown.
    pub text: String,
}

/// What goes with a chat and is no memory yet (D10a CD1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatGoes {
    /// Claims that nothing else supports.
    pub candidates: u32,
    /// Memories still being checked that nothing else supports.
    pub benched: u32,
    /// Lines in the records of nights.
    pub lines: u32,
}

/// What of a deleted chat stays (D10a CD6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChatStays {
    /// The memories and waiting items that aren't ticked, with their snippets.
    NotTicked,
    /// Memory's history has the texts.
    History,
    /// Tasks in other chats that were shown a waiting item keep its words.
    StartRecords,
    /// Other chats in which a memory was shown or opened keep its text.
    OtherChats,
    /// A rejection keeps its claim.
    Rejections,
    /// A deleted memory's title stays, and a rejected one's summary.
    Tombstones,
    /// The chat's task records stay for 30 days.
    TaskRecords,
}
