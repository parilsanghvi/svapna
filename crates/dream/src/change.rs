//! What can change in dream state: ledger events and items (D1 L2 to L4, N1 to N3).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_memory::{CommitId, Date, Hash, NodeId, Scope};
use svapna_store::{ChatId, ProjectId, RunId, is_lowercase_uuid, parse_rfc3339};

use crate::reading::Cause;
use crate::text::{self, Text as _};

/// The most bytes a key may have (L2).
const MAX_KEY: usize = 200;

/// The highest score, in thousandths of a point (L4).
pub const MAX_SCORE: u32 = 100_000;

/// Where a node stands besides being live (L3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BenchState {
    /// On no bench.
    None,
    /// New, and being tried out.
    Probation,
    /// About to be deleted.
    Deletion,
    /// Its code has changed.
    Stale,
    /// Work went worse with it.
    Regression,
}

impl BenchState {
    /// Its word in the file.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Probation => "probation",
            Self::Deletion => "deletion",
            Self::Stale => "stale",
            Self::Regression => "regression",
        }
    }
}

/// Who said what a node rests on (D5 CA1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// The user, in their own words.
    Typed,
    /// The user, answering a question.
    Reply,
    /// Text the user pasted.
    Pasted,
    /// The agent.
    Agent,
    /// svapna's own record.
    Fact,
}

/// How a finished task turned out (D2 LA1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Label {
    /// The user discarded it.
    Discarded,
    /// It was given up, or its chat was deleted while it was open.
    Abandoned,
    /// Its work was undone, or the user said it was wrong.
    Corrected,
    /// Its checks passed the first time.
    PassedFirst,
    /// Its checks passed after one or more failed runs.
    PassedAfterRetry,
    /// Its checks failed and the user closed it.
    Failed,
    /// It had no checks, and the user looked at it and took it.
    ReviewedClean,
    /// Nobody can tell.
    NoSignal,
}

impl Label {
    /// Its word in a file and in a text for a model.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Discarded => "discarded",
            Self::Abandoned => "abandoned",
            Self::Corrected => "corrected",
            Self::PassedFirst => "passedFirst",
            Self::PassedAfterRetry => "passedAfterRetry",
            Self::Failed => "failed",
            Self::ReviewedClean => "reviewedClean",
            Self::NoSignal => "noSignal",
        }
    }
}

/// What came of two that say the same (D5 US3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Pair {
    /// Nobody has looked for one text yet.
    Waits,
    /// No text stands for both.
    No,
    /// This memory of the user does.
    Made(#[serde(with = "text")] NodeId),
}

impl Pair {
    const fn as_str(&self) -> &'static str {
        match self {
            Self::Waits => "waits",
            Self::No => "no",
            Self::Made(_) => "made",
        }
    }
}

/// What shows that a task's work was wrong (D2 CO).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CorrectedBy {
    /// One commit undid all of it.
    Undone,
    /// A commit put some of the old lines back.
    OldLines,
    /// The user's own words.
    Words,
}

impl CorrectedBy {
    /// Its word in a key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Undone => "undone",
            Self::OldLines => "oldLines",
            Self::Words => "words",
        }
    }
}

/// Why an item left the waiting list (D9 E4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Left {
    /// The user dropped it.
    Dropped,
    /// Its line left the preferences box.
    LineGone,
    /// Nothing it came from is there any more.
    SourceGone,
    /// It is a memory now.
    Promoted,
    /// A live memory took it in.
    Merged,
    /// The debate rejected it.
    DebateRejected,
    /// The user rejected it.
    UserRejected,
    /// The user undid it.
    Undone,
    /// It was dropped at promotion.
    NotPromoted,
    /// It had its time.
    Expired,
    /// The user deleted the chat it came from, and it too (D10a CD2).
    ChatDeleted,
}

/// Some memories.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Ids(#[serde(with = "text::set")] pub BTreeSet<NodeId>);

/// What a run changed in one scope (D8 RE2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Touched {
    /// They went live.
    #[serde(skip_serializing_if = "Ids::is_empty")]
    pub promoted: Ids,
    /// They are new on the bench.
    #[serde(skip_serializing_if = "Ids::is_empty")]
    pub benched: Ids,
    /// Their code is gone, so they were hidden.
    #[serde(skip_serializing_if = "Ids::is_empty")]
    pub hidden: Ids,
    /// They were hidden and came back.
    #[serde(skip_serializing_if = "Ids::is_empty")]
    pub returned: Ids,
    /// They stand in another place.
    #[serde(skip_serializing_if = "Ids::is_empty")]
    pub moved: Ids,
    /// New indexes.
    #[serde(skip_serializing_if = "Ids::is_empty")]
    pub indexed: Ids,
    /// They were deleted.
    #[serde(skip_serializing_if = "Ids::is_empty")]
    pub deleted: Ids,
}

impl Ids {
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The word for a dream that can't be told (D8 RE1).
pub(crate) const UNKNOWN: &str = "unknown";

/// One thing that happened; ids, dates, numbers and fixed words only (F7, L3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Event {
    /// A chat is read up to this message.
    Watermark {
        /// The chat.
        #[serde(with = "text")]
        chat: ChatId,
        /// The message's `seq`.
        seq: u64,
    },
    /// The score becomes this.
    ScoreSet {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// Thousandths of a point.
        value: u32,
        /// The day it counts for.
        #[serde(with = "text")]
        day: Date,
    },
    /// The score changes by this.
    Score {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// Thousandths of a point.
        delta: i64,
        /// The day it counts for.
        #[serde(with = "text")]
        day: Date,
    },
    /// The node's bench state.
    Bench {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// The state.
        state: BenchState,
        /// When it went on.
        #[serde(with = "text")]
        since: Date,
        /// From when its days count.
        #[serde(with = "text")]
        from: Date,
        /// Its end.
        #[serde(with = "text::or_null")]
        until: Option<Date>,
    },
    /// A task blamed the node.
    Strike {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// The task's id.
        task: String,
        /// The day it counts for.
        #[serde(with = "text")]
        day: Date,
    },
    /// Dream state was started fresh (SF3).
    Fresh {
        /// The day.
        #[serde(with = "text")]
        day: Date,
        /// Memory's commit then.
        #[serde(with = "text")]
        base: CommitId,
    },
    /// One source of the node.
    Source {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// The chat.
        #[serde(with = "text")]
        chat: ChatId,
        /// The task's id; none for a message sent before the chat's first.
        #[serde(deserialize_with = "Option::deserialize")]
        task: Option<String>,
        /// The message's `seq`.
        message: u64,
        /// The day it was said.
        #[serde(with = "text")]
        day: Date,
        /// Who said it.
        origin: Origin,
    },
    /// An ended task was seen for the first time (D2 R4).
    Seen {
        /// Its project.
        #[serde(with = "text")]
        project: ProjectId,
        /// The task's id.
        task: String,
        /// When it started, RFC 3339 in UTC.
        started: String,
        /// The local day it ended.
        #[serde(with = "text")]
        ended: Date,
    },
    /// A day on which a task of the project was closed or discarded is over (D2 W3).
    Day {
        /// The project.
        #[serde(with = "text")]
        project: ProjectId,
        /// The day.
        #[serde(with = "text")]
        day: Date,
    },
    /// The task's work was wrong (D2 CO).
    Correction {
        /// Its project.
        #[serde(with = "text")]
        project: ProjectId,
        /// The chat of the task, or for words the chat they are in.
        #[serde(with = "text")]
        chat: ChatId,
        /// The task's id.
        task: String,
        /// What shows it.
        by: CorrectedBy,
        /// The `seq` of the user's message, for words.
        #[serde(deserialize_with = "Option::deserialize")]
        message: Option<u64>,
    },
    /// How the task turned out, for good (D2 LA, W4).
    Label {
        /// Its project.
        #[serde(with = "text")]
        project: ProjectId,
        /// Its chat.
        #[serde(with = "text")]
        chat: ChatId,
        /// The task's id.
        task: String,
        /// The label.
        label: Label,
        /// The local day it ended.
        #[serde(with = "text")]
        ended: Date,
        /// Its failed gate runs.
        failed_runs: u32,
        /// Whether it may have weakened its own checks.
        weakened: bool,
        /// Its commands that ended with another exit code than 0; none when its chat is gone.
        #[serde(deserialize_with = "Option::deserialize")]
        failed_commands: Option<u32>,
    },
    /// The approved fields of a benched memory (D5 BE1).
    Approved {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// Their hash.
        #[serde(with = "text")]
        hash: Hash,
    },
    /// The user's places from before the fresh start at `base` are in the ledger (D1 SF3).
    PlacesRead {
        /// Memory's commit at the fresh start.
        #[serde(with = "text")]
        base: CommitId,
    },
    /// The user gave the node its place (D3 OPS5).
    PlacedByUser {
        /// The node.
        #[serde(with = "text")]
        node: NodeId,
        /// The day.
        #[serde(with = "text")]
        day: Date,
    },
    /// The records of a seen task are gone before it got a label (D2 E2).
    Gone {
        /// The task's id.
        task: String,
    },
    /// A part of a chat couldn't be read in a night (D4 RD6).
    PartFailed {
        /// The chat.
        #[serde(with = "text")]
        chat: ChatId,
        /// The part's first `seq`.
        from: u64,
        /// Its last; none when the chat's file can't be read.
        #[serde(deserialize_with = "Option::deserialize")]
        to: Option<u64>,
        /// The day the night began.
        #[serde(with = "text")]
        day: Date,
    },
    /// A part of a chat is given up on (D4 RD6).
    PartSkipped {
        /// The chat.
        #[serde(with = "text")]
        chat: ChatId,
        /// The part's first `seq`.
        from: u64,
        /// Its last; none for everything after it, when the chat's file can't be read.
        #[serde(deserialize_with = "Option::deserialize")]
        to: Option<u64>,
    },
    /// Why the task went wrong (D4 R4).
    Cause {
        /// The task's id.
        task: String,
        /// The cause.
        cause: Cause,
        /// The memory, if one is to blame.
        #[serde(with = "text::or_null")]
        node: Option<NodeId>,
    },
    /// The memory was in front of a task that was corrected in what it says (D5 GR9).
    NotWorking {
        /// The memory.
        #[serde(with = "text")]
        node: NodeId,
        /// The task's id.
        task: String,
    },
    /// Words of the user were held against a memory, so nobody asks about them again (D5 CF5).
    Checked {
        /// The memory.
        #[serde(with = "text")]
        node: NodeId,
        /// The source: its task, or else its message or item.
        by: String,
    },
    /// The user's typed words contradict a live memory (D5 CF2, D7 PT4).
    Contradicted {
        /// The memory.
        #[serde(with = "text")]
        node: NodeId,
        /// The source: its task, or else its message or item.
        by: String,
    },
    /// The projects' preferences and habits were compared (D5 US2).
    Compared {
        /// The night.
        #[serde(with = "text")]
        day: Date,
        /// What was shown, as hashes.
        shown: BTreeSet<String>,
    },
    /// Two memories or candidates of two projects say the same (D5 US2, US3).
    Paired {
        /// The one with the smaller id.
        #[serde(with = "text")]
        one: NodeId,
        /// The other.
        #[serde(with = "text")]
        other: NodeId,
        /// The hash of what both said.
        texts: String,
        /// What came of it.
        came: Pair,
    },
    /// A question was asked in a night and led to nothing yet (D5 DB7).
    Asked {
        /// The hash of what it was about.
        what: String,
        /// The night.
        #[serde(with = "text")]
        day: Date,
    },
    /// What a day of work took from the scores of a scope's memories (D7 DY4).
    Decay {
        /// The scope.
        #[serde(with = "text")]
        scope: Scope,
        /// The day.
        #[serde(with = "text")]
        day: Date,
        /// The memories, by the thousandths each lost.
        #[serde(with = "text::keys")]
        amounts: BTreeMap<u32, Ids>,
    },
    /// The user reworded or restored the memory, so what was held against its text is gone (D7 US2).
    Cleared {
        /// The memory.
        #[serde(with = "text")]
        node: NodeId,
        /// The day of the user's commit.
        #[serde(with = "text")]
        day: Date,
        /// Its time, RFC 3339 in UTC.
        at: String,
    },
    /// The memory names other code than before, so what looks found of the old is over (D7 ST2).
    CodeChanged {
        /// The memory.
        #[serde(with = "text")]
        node: NodeId,
        /// The day of the user's commit.
        #[serde(with = "text")]
        day: Date,
    },
    /// Whether the code that memories name is still there (D7 ST2).
    Look {
        /// The project.
        #[serde(with = "text")]
        project: ProjectId,
        /// Its newest day of work that had ended.
        #[serde(with = "text")]
        day: Date,
        /// Those whose code is all gone.
        stale: Ids,
        /// Those with some of it found.
        found: Ids,
    },
    /// The memory was in front of a task that should have opened it (D7 RP2).
    Missed {
        /// The memory.
        #[serde(with = "text")]
        node: NodeId,
        /// The task's id.
        task: String,
    },
    /// Which memories a labelled task had (D8 RE1).
    TaskMemory {
        /// Its project.
        #[serde(with = "text")]
        project: ProjectId,
        /// The task's id.
        task: String,
        /// When it started, RFC 3339 in UTC.
        started: String,
        /// Whether a check of layer 3 or 4 ran.
        gate: bool,
        /// Whether something the user said about it may be unread.
        unread: bool,
        /// The newest dream in the memory it started on; none before the first, `unknown` when that can't be told.
        #[serde(deserialize_with = "Option::deserialize")]
        dream: Option<String>,
        /// What it was shown.
        #[serde(with = "text::list")]
        shown: Vec<NodeId>,
        /// What it opened.
        #[serde(with = "text::list")]
        opened: Vec<NodeId>,
        /// What it said it used.
        #[serde(with = "text::list")]
        declared: Vec<NodeId>,
        /// Its calls of the agent's model; none when that can't be read.
        #[serde(deserialize_with = "Option::deserialize")]
        model_calls: Option<u64>,
        /// The first 8 hex characters of the hash of the model's id.
        model: String,
        /// The version of the system prompt.
        prompt: u64,
        /// The thinking level, if the model has one.
        #[serde(deserialize_with = "Option::deserialize")]
        thinking: Option<String>,
    },
    /// What a run changed in memory (D8 RE2).
    Dreamed {
        /// The validator's model, as in `TaskMemory`.
        model: String,
        /// The version of the dream's logic.
        logic: u64,
        /// The changes by scope.
        #[serde(with = "text::keys_by_text")]
        scopes: BTreeMap<Scope, Touched>,
    },
    /// The user changed live memories (D8 RE4).
    UserChanged {
        /// When, RFC 3339 in UTC.
        time: String,
        /// Where.
        #[serde(with = "text::set")]
        scopes: BTreeSet<Scope>,
    },
    /// The user asked svapna to remember something (D9 E4).
    PendingAdded {
        /// The item's id.
        #[serde(with = "text")]
        item: NodeId,
        /// Its project.
        #[serde(with = "text")]
        project: ProjectId,
    },
    /// An item left the waiting list, for good (D9 E4).
    PendingLeft {
        /// The item's id.
        #[serde(with = "text")]
        item: NodeId,
        /// Its project.
        #[serde(with = "text")]
        project: ProjectId,
        /// Why.
        why: Left,
    },
    /// The user has seen the note of this run and every older one (D10a NO5).
    NoteSeen {
        /// The run.
        #[serde(with = "text")]
        run: RunId,
    },
    /// The user lets a memory on the bench go live once its days are over (D5 AF7).
    Accepted {
        /// The memory.
        #[serde(with = "text")]
        node: NodeId,
    },
    /// The user undid the run (D10a UD5).
    Undone {
        /// The run.
        #[serde(with = "text")]
        run: RunId,
    },
    /// The user stopped the dream of this night (D10a SM1).
    Stopped {
        /// The night.
        #[serde(with = "text")]
        night: Date,
        /// The run that was stopped, when it began after an earlier stop of the same night.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "text::or_null"
        )]
        run: Option<RunId>,
    },
}

impl Event {
    /// Its word in the file.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Watermark { .. } => "watermark",
            Self::ScoreSet { .. } => "scoreSet",
            Self::Score { .. } => "score",
            Self::Bench { .. } => "bench",
            Self::Strike { .. } => "strike",
            Self::Fresh { .. } => "fresh",
            Self::Source { .. } => "source",
            Self::Seen { .. } => "seen",
            Self::Day { .. } => "day",
            Self::Correction { .. } => "correction",
            Self::Label { .. } => "label",
            Self::Approved { .. } => "approved",
            Self::PlacedByUser { .. } => "placedByUser",
            Self::PlacesRead { .. } => "placesRead",
            Self::Gone { .. } => "gone",
            Self::PartFailed { .. } => "partFailed",
            Self::PartSkipped { .. } => "partSkipped",
            Self::Cause { .. } => "cause",
            Self::NotWorking { .. } => "notWorking",
            Self::Checked { .. } => "checked",
            Self::Contradicted { .. } => "contradicted",
            Self::Compared { .. } => "compared",
            Self::Paired { .. } => "paired",
            Self::Asked { .. } => "asked",
            Self::Decay { .. } => "decay",
            Self::Cleared { .. } => "cleared",
            Self::CodeChanged { .. } => "codeChanged",
            Self::Look { .. } => "look",
            Self::Missed { .. } => "missed",
            Self::TaskMemory { .. } => "taskMemory",
            Self::Dreamed { .. } => "dreamed",
            Self::UserChanged { .. } => "userChanged",
            Self::PendingAdded { .. } => "pendingAdded",
            Self::PendingLeft { .. } => "pendingLeft",
            Self::NoteSeen { .. } => "noteSeen",
            Self::Accepted { .. } => "accepted",
            Self::Undone { .. } => "undone",
            Self::Stopped { .. } => "stopped",
        }
    }

    /// The only key it may have, for a kind that has one (D2 E).
    #[must_use]
    pub fn own_key(&self) -> Option<String> {
        match self {
            Self::Seen { task, .. } => Some(format!("seen:{task}")),
            Self::Day { project, day } => Some(format!("day:{project}:{}", day.as_str())),
            Self::Correction { task, by, .. } => Some(format!("correction:{task}:{}", by.as_str())),
            Self::Label { task, .. } => Some(format!("label:{task}")),
            Self::Gone { task } => Some(format!("gone:{task}")),
            Self::Approved { node, .. } => Some(format!("approved:{node}")),
            Self::PartFailed {
                chat, from, day, ..
            } => Some(format!("partFailed:{chat}:{from}:{}", day.as_str())),
            Self::PartSkipped { chat, from, .. } => Some(format!("partSkipped:{chat}:{from}")),
            Self::Cause { task, .. } => Some(format!("cause:{task}")),
            Self::NotWorking { node, task } => Some(format!("notWorking:{node}:{task}")),
            Self::Checked { node, by } => Some(format!("checked:{node}:{by}")),
            Self::Contradicted { node, by } => Some(format!("contradicted:{node}:{by}")),
            Self::Compared { day, .. } => Some(format!("compared:{}", day.as_str())),
            Self::Paired {
                one,
                other,
                texts,
                came,
            } => Some(format!("paired:{one}:{other}:{texts}:{}", came.as_str())),
            Self::Asked { what, day } => Some(format!("asked:{what}:{}", day.as_str())),
            Self::Decay { scope, day, .. } => {
                Some(format!("decay:{}:{}", scope.text(), day.as_str()))
            }
            Self::Look { project, day, .. } => Some(format!("look:{project}:{}", day.as_str())),
            Self::Missed { node, task } => Some(format!("missed:{node}:{task}")),
            Self::TaskMemory { task, .. } => Some(format!("taskMemory:{task}")),
            Self::PendingAdded { item, .. } => Some(added_key(item)),
            Self::PendingLeft { item, .. } => Some(left_key(item)),
            Self::NoteSeen { run } => Some(format!("noteSeen:{run}")),
            Self::PlacesRead { base } => Some(format!("placesRead:{base}")),
            Self::Accepted { node } => Some(format!("accepted:{node}")),
            Self::Undone { run } => Some(format!("undone:{run}")),
            Self::Stopped { night, run } => Some(match run {
                Some(run) => format!("stopped:{}:{run}", night.as_str()),
                None => format!("stopped:{}", night.as_str()),
            }),
            _ => None,
        }
    }

    /// The node it is about, if any.
    #[must_use]
    pub const fn node(&self) -> Option<&NodeId> {
        match self {
            Self::ScoreSet { node, .. }
            | Self::Score { node, .. }
            | Self::Bench { node, .. }
            | Self::Strike { node, .. }
            | Self::Source { node, .. }
            | Self::Approved { node, .. }
            | Self::NotWorking { node, .. }
            | Self::Missed { node, .. }
            | Self::Cleared { node, .. }
            | Self::CodeChanged { node, .. }
            | Self::Checked { node, .. }
            | Self::Contradicted { node, .. }
            | Self::Accepted { node }
            | Self::PlacedByUser { node, .. } => Some(node),
            Self::Cause { node, .. } => node.as_ref(),
            _ => None,
        }
    }

    /// The task it is about, if any.
    fn task(&self) -> Option<&str> {
        match self {
            Self::Source { task, .. } => task.as_deref(),
            Self::Strike { task, .. }
            | Self::NotWorking { task, .. }
            | Self::Missed { task, .. }
            | Self::TaskMemory { task, .. }
            | Self::Seen { task, .. }
            | Self::Correction { task, .. }
            | Self::Label { task, .. }
            | Self::Cause { task, .. }
            | Self::Gone { task } => Some(task),
            _ => None,
        }
    }

    /// What is wrong with it under `key` in a line of `by`, if anything.
    pub(crate) fn fault(&self, key: &str, by: &str) -> Option<&'static str> {
        if !is_key(key) {
            return Some("its key isn't in a key's form");
        }
        let kind = key.split_once(':').map(|(kind, _)| kind);
        if kind != Some(self.kind()) {
            return Some("its key doesn't start with its kind");
        }
        if self.task().is_some_and(|task| !is_lowercase_uuid(task)) {
            return Some("its task isn't an id");
        }
        if self.own_key().is_some_and(|own| own != key) {
            return Some("its key names something else");
        }
        let is_own =
            RunId::read(by).is_some() && key.split_once(':').is_some_and(|(_, run)| run == by);
        if matches!(self, Self::Dreamed { .. }) && !is_own {
            return Some("its key isn't its run's");
        }
        match self {
            Self::ScoreSet { value, .. } if *value > MAX_SCORE => Some("its score is too high"),
            Self::Seen { started, .. } | Self::TaskMemory { started, .. }
                if parse_rfc3339(started).is_none() =>
            {
                Some("its start isn't a time")
            }
            Self::Correction { by, message, .. }
                if message.is_some() != (*by == CorrectedBy::Words) =>
            {
                Some("words have a message, and nothing else has")
            }
            Self::PartFailed { from, to, .. } | Self::PartSkipped { from, to, .. }
                if to.is_some_and(|to| to < *from) =>
            {
                Some("its part ends before it starts")
            }
            Self::Cause { cause, node, .. } if node.is_some() && *cause != Cause::Memory => {
                Some("only a memory that is blamed is named")
            }
            Self::Cleared { at, .. } | Self::UserChanged { time: at, .. }
                if parse_rfc3339(at).is_none() =>
            {
                Some("its time isn't one")
            }
            Self::UserChanged { scopes, .. } if scopes.is_empty() => Some("it names no scope"),
            Self::Decay { amounts, .. }
                if amounts
                    .iter()
                    .any(|(lost, ids)| *lost == 0 || ids.0.is_empty()) =>
            {
                Some("an amount is nothing, or nobody's")
            }
            Self::Look { stale, found, .. } if !stale.0.is_disjoint(&found.0) => {
                Some("a memory's code is both gone and found")
            }
            Self::TaskMemory { dream, .. }
                if dream
                    .as_ref()
                    .is_some_and(|run| run != UNKNOWN && RunId::read(run).is_none()) =>
            {
                Some("its dream isn't a run")
            }
            Self::TaskMemory { thinking, .. }
                if thinking.as_ref().is_some_and(|level| !is_word(level)) =>
            {
                Some("its thinking level isn't a word")
            }
            Self::TaskMemory { model, .. } | Self::Dreamed { model, .. } if !is_short(model) => {
                Some("its model isn't a short hash")
            }
            _ => None,
        }
    }
}

/// The key of the line that says `item` came onto the waiting list.
pub(crate) fn added_key(item: &NodeId) -> String {
    format!("pendingAdded:{item}")
}

/// The key of the line that says `item` left the waiting list.
pub(crate) fn left_key(item: &NodeId) -> String {
    format!("pendingLeft:{item}")
}

/// 8 hex characters.
fn is_short(hash: &str) -> bool {
    hash.len() == 8 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// 1 to 32 letters, digits, `-` and `_`.
fn is_word(text: &str) -> bool {
    let is_part = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_');
    (1..=32).contains(&text.len()) && text.bytes().all(is_part)
}

/// 1 to 200 bytes of letters, digits, `-`, `_`, `.` and `:` (L2).
pub(crate) fn is_key(key: &str) -> bool {
    (1..=MAX_KEY).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
}

/// Which files hold an item (F1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemStore {
    /// `candidates\`: what is still being checked.
    Candidates,
    /// `pending\`: what the user asked svapna to remember.
    Pending,
}

/// One item as its package wrote it; D1 knows its `id` and `chats` (N2).
pub type Item = Map<String, Value>;

/// One file's items by id.
pub type Items = BTreeMap<NodeId, Item>;

/// Whether an item has the two fields D1 needs (N2).
pub(crate) fn is_item(id: &NodeId, item: &Item) -> bool {
    let chats = item.get("chats").and_then(Value::as_array);
    item.get("id").and_then(Value::as_str) == Some(id.as_str())
        && chats.is_some_and(|chats| {
            chats
                .iter()
                .all(|chat| chat.as_str().is_some_and(is_lowercase_uuid))
        })
}

/// One change of dream state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Change {
    /// An event; one whose key is known does nothing (L2).
    Event {
        /// What it is about.
        key: String,
        /// The event.
        event: Event,
    },
    /// The whole item, in place of an older one.
    Put {
        /// Which files.
        store: ItemStore,
        /// Which of them.
        #[serde(with = "text")]
        scope: Scope,
        /// The item's id.
        #[serde(with = "text")]
        id: NodeId,
        /// The item.
        item: Item,
    },
    /// The item goes; one that isn't there is fine.
    Remove {
        /// Which files.
        store: ItemStore,
        /// Which of them.
        #[serde(with = "text")]
        scope: Scope,
        /// The item's id.
        #[serde(with = "text")]
        id: NodeId,
    },
}

impl Change {
    /// An event of a kind that has only one key.
    pub(crate) fn of(event: Event) -> Self {
        let key = event.own_key().unwrap_or_default();
        Self::Event { key, event }
    }
}

/// Who changes dream state outside a run (L1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// The user.
    User,
    /// svapna itself.
    Svapna,
}

impl By {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Svapna => "svapna",
        }
    }
}
