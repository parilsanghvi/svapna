//! The review floor's reasons, the review card and its answer (O6).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{GateChange, GatePathStatus, HiddenWhy, ReviewLevel};

/// A row of the review floor's table, in its order (O6 F2, O2 I12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReviewRow {
    /// A changed path is on the project's critical list.
    CriticalPath,
    /// The task weakened its own tests or check config.
    TestChange,
    /// A changed path is one tools may run (P2.8 G7).
    RiskyPath,
    /// A copied ignored file stopped being ignored and was left out of the commit (O2 I12).
    CopiedPathLeftOut,
    /// The completion judge disagreed twice, was unsure or could not run.
    Judge,
    /// The user denied a check, so its layer did not run.
    LayerNotRun,
    /// The project's config waits for the user.
    ConfigHeld,
    /// The task went badly on the way.
    Struggle,
    /// The agent asked for it.
    Agent,
    /// The project's `reviewMinimum`.
    Minimum,
}

/// The fixed token that tells a row's reasons apart, in F8's order; never model-written text (O6 F8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReviewDetail {
    /// `testChange`: the agent wrote the project's config.
    AgentWrite,
    /// `testChange`: something outside svapna edited the project's config.
    Outside,
    /// `judge`: a second "not done", or unsure.
    Disputed,
    /// `judge`: it gave no answer.
    CouldNotRun,
    /// `layerNotRun`: the tests.
    Tests,
    /// `layerNotRun`: the constraints.
    Constraints,
    /// `configHeld`: the file changed outside the app.
    ChangedOutside,
    /// `configHeld`: the file can't be used.
    Unreadable,
    /// `struggle`: two or more failed runs.
    FailedRuns,
    /// `struggle`: the judge found the task not done.
    JudgeNotDone,
    /// `struggle`: the judge was unsure.
    JudgeUnsure,
    /// `struggle`: three or more Auto blocks.
    ThirdBlock,
    /// `agent`, `minimum`: the level asked for.
    Approve,
    /// `agent`, `minimum`: the level asked for.
    Inspect,
}

/// One reason for a review level (O6 F8, P1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewReason {
    /// The table's row.
    pub row: ReviewRow,
    /// The level it asks for.
    pub level: ReviewLevel,
    /// The paths it names, at most 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<String>>,
    /// At least this many paths were left out, as a merged reason's sources may be cut already; present exactly when `paths` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted: Option<u32>,
    /// Which of the row's reasons it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<ReviewDetail>,
}

/// A closed task's review level and every reason for it (O6 D1, P1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskReview {
    /// The highest level among the reasons; `auto` for none.
    pub level: ReviewLevel,
    /// The reasons, in the table's order.
    pub reasons: Vec<ReviewReason>,
}

/// The stricter review the agent asked for, in its own words (O6 I3, P2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AgentReview {
    /// `approve` or `inspect`.
    pub level: ReviewLevel,
    /// Why, model-written.
    pub reason: String,
}

/// One task a review card covers (O6 K1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewCardTask {
    /// The task.
    pub task_id: String,
    /// Its own level, as fixed at its close.
    pub level: ReviewLevel,
    /// Its `finish_task` summary, model-written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// The review the agent asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_review: Option<AgentReview>,
}

/// A section of a review card, in the card's order (O6 K2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReviewSectionKind {
    /// Paths on the project's critical list.
    CriticalPaths,
    /// Changed tests and check config that weakened a covered task's own checks.
    WeakenedTests,
    /// Every changed test and check config file.
    TestsAndCheckConfig,
    /// Paths tools may run (P2.8 G7).
    RiskyPaths,
    /// Paths a check changed.
    ChangedByChecks,
    /// Everything else.
    Rest,
}

/// One section of a review card's whole change; an empty one is left off the card (O6 K2, P2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewSection {
    /// Its id, equal to its kind; `diff` is reserved for the whole change.
    pub id: String,
    /// What it holds.
    pub kind: ReviewSectionKind,
    /// Whether it must be opened before Bring back.
    pub flagged: bool,
    /// Its paths in change order, at most 500.
    pub paths: Vec<GateChange>,
    /// At least this many paths were left out.
    pub omitted: u32,
}

/// The user's answer to a review card (O6 A1, P2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReviewAnswer {
    /// Bring the card's tasks into the user's folder.
    BringBack,
    /// Keep them in the private copy.
    Keep,
}

/// Params of `review.answer`, which answers `{}` for `keep` and `TaskBringBackResult` for `bringBack` (O6 P3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewAnswerParams {
    /// The chat.
    pub chat_id: String,
    /// The pending card.
    pub card_id: String,
    /// The answer.
    pub answer: ReviewAnswer,
    /// The ids of the sections the user opened, `diff` for the whole change; read only for `bringBack` at `inspect`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<Vec<String>>,
}

/// Params of `review.diff` (O6 K4, P4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewDiffParams {
    /// The chat.
    pub chat_id: String,
    /// The pending card.
    pub card_id: String,
    /// One of the paths the card's change lists, exactly.
    pub path: String,
    /// Whether the text of a file with a secret file's name is wanted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal: Option<bool>,
}

/// Result of `review.diff`: one path's diff over the card's whole change (O6 K4, P4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReviewDiffResult {
    /// The path.
    pub path: String,
    /// How it changed.
    pub status: GatePathStatus,
    /// The diff, raw; absent for a binary file and for a hidden one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Whether the file is binary, by its bytes; `false` for a hidden one, which is not read.
    pub binary: bool,
    /// Whether the path has a secret file's name, whose text comes only with `reveal`.
    pub secret: bool,
    /// Why the text comes only with `reveal`, a secret file's name included; absent when it always comes (b4 CV9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<HiddenWhy>,
    /// Whether the text was cut.
    pub cut: bool,
}
