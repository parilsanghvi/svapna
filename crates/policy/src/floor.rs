//! The review floor (O6): pure, over a task's changed paths and the facts of how it went.

use serde::{Deserialize, Serialize};

use crate::guard::{Cause, Change, ConfigEdit, GuardResult, RepoGlobs, repo_keys};
use crate::path::parse_absolute;

/// The most paths one reason names (F8).
const MAX_PATHS: usize = 100;

/// How closely a finished task is reviewed, lowest first (F1).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub enum ReviewLevel {
    #[default]
    Auto,
    Approve,
    Inspect,
}

/// A gate layer the user's denial can leave out (O3 U4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FloorLayer {
    Tests,
    Constraints,
}

/// Why svapna's own config is held (O1 H5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigHeld {
    ChangedOutside,
    Unreadable,
}

/// A row of the floor table, in its order (F2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FloorRow {
    CriticalPath,
    TestChange,
    RiskyPath,
    CopiedPathLeftOut,
    Judge,
    LayerNotRun,
    ConfigHeld,
    Struggle,
    Agent,
    Minimum,
}

/// The fixed token that tells a row's reasons apart, never model-written text (F8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FloorDetail {
    AgentWrite,
    Outside,
    Disputed,
    CouldNotRun,
    Tests,
    Constraints,
    ChangedOutside,
    Unreadable,
    FailedRuns,
    JudgeNotDone,
    JudgeUnsure,
    ThirdBlock,
    Approve,
    Inspect,
}

/// One reason for the floor; `omitted` is present exactly when `paths` is (F8).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FloorReason {
    pub row: FloorRow,
    pub level: ReviewLevel,
    pub paths: Option<Vec<String>>,
    pub omitted: Option<usize>,
    pub detail: Option<FloorDetail>,
}

/// The review floor, and every reason for it in the table's order (F2, F8).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Floor {
    pub level: ReviewLevel,
    pub reasons: Vec<FloorReason>,
}

/// What the floor is computed from (I).
#[derive(Debug, Clone, Copy)]
pub struct FloorInput<'a> {
    pub changes: &'a [Change],
    pub clone_root: &'a str,
    pub critical_paths: &'a RepoGlobs,
    /// The changed paths P2.8 G7 names (I2).
    pub risky_paths: &'a [String],
    pub guard: Option<&'a GuardResult>,
    pub failed_runs: u32,
    pub not_done_count: u32,
    pub unsure: bool,
    pub could_not_run: bool,
    pub layers_not_run: &'a [FloorLayer],
    pub auto_blocks: u32,
    pub config_held: Option<ConfigHeld>,
    /// The level the agent asked for (I3).
    pub agent: Option<ReviewLevel>,
    pub minimum: ReviewLevel,
}

impl Floor {
    /// The floor of a task whose commit left out a copied file that stopped being ignored (O2 I12).
    #[must_use]
    pub fn with_copied_path_left_out(mut self) -> Self {
        let row = FloorRow::CopiedPathLeftOut;
        let place = self.reasons.partition_point(|r| r.row < row);
        self.reasons.insert(
            place,
            FloorReason {
                row,
                level: ReviewLevel::Approve,
                paths: None,
                omitted: None,
                detail: None,
            },
        );
        self.level = self.level.max(ReviewLevel::Approve);
        self
    }
}

impl FloorReason {
    fn with_detail(row: FloorRow, level: ReviewLevel, detail: FloorDetail) -> Self {
        Self {
            row,
            level,
            paths: None,
            omitted: None,
            detail: Some(detail),
        }
    }

    /// A reason naming the first paths and counting the rest, or `None` for no path.
    fn with_paths<'a>(
        row: FloorRow,
        level: ReviewLevel,
        mut paths: impl Iterator<Item = &'a String>,
    ) -> Option<Self> {
        let named: Vec<String> = paths.by_ref().take(MAX_PATHS).cloned().collect();
        (!named.is_empty()).then(|| Self {
            row,
            level,
            paths: Some(named),
            omitted: Some(paths.count()),
            detail: None,
        })
    }

    /// A reason for a level someone asked for, or `None` for `auto`.
    fn asked(row: FloorRow, level: ReviewLevel) -> Option<Self> {
        let detail = match level {
            ReviewLevel::Auto => return None,
            ReviewLevel::Approve => FloorDetail::Approve,
            ReviewLevel::Inspect => FloorDetail::Inspect,
        };
        Some(Self::with_detail(row, level, detail))
    }
}

/// The changed paths on the critical list, failing closed on a malformed path or clone root unless the list is empty (F5).
pub fn critical_paths<'a>(input: &FloorInput<'a>) -> impl Iterator<Item = &'a String> {
    let globs = input.critical_paths;
    let changes = if globs.is_empty() { &[] } else { input.changes };
    let root_refused = parse_absolute(input.clone_root).is_none();
    let mut row = Vec::new();
    changes.iter().map(|c| &c.path).filter(move |path| {
        root_refused || repo_keys(path).is_none_or(|keys| globs.matches_file(&keys, &mut row))
    })
}

/// The risky paths in change order, then those not among the changes as given (F8).
fn risky_paths<'a>(input: &FloorInput<'a>) -> Vec<&'a String> {
    let mut order: Vec<(&String, usize)> = input.changes.iter().map(|c| &c.path).zip(0..).collect();
    order.sort_unstable();
    let mut paths: Vec<&String> = input.risky_paths.iter().collect();
    paths.sort_by_cached_key(|path| {
        let at = order.partition_point(|(changed, _)| changed < path);
        order
            .get(at)
            .filter(|(changed, _)| changed == path)
            .map_or(usize::MAX, |(_, place)| *place)
    });
    paths
}

fn test_change(guard: &GuardResult) -> impl Iterator<Item = FloorReason> {
    let paths = guard.causes.iter().filter_map(|cause| match cause {
        Cause::Path(change) => Some(&change.path),
        Cause::Edit(_) => None,
    });
    let edits = [
        (ConfigEdit::AgentWrite, FloorDetail::AgentWrite),
        (ConfigEdit::Outside, FloorDetail::Outside),
    ];
    FloorReason::with_paths(FloorRow::TestChange, ReviewLevel::Approve, paths)
        .into_iter()
        .chain(
            edits
                .into_iter()
                .filter(|(edit, _)| guard.causes.contains(&Cause::Edit(*edit)))
                .map(|(_, detail)| {
                    FloorReason::with_detail(FloorRow::TestChange, ReviewLevel::Approve, detail)
                }),
        )
}

/// The highest level among the rows that hold, `auto` when none does.
#[must_use]
pub fn review_floor(input: &FloorInput<'_>) -> Floor {
    let mut reasons = Vec::new();
    reasons.extend(FloorReason::with_paths(
        FloorRow::CriticalPath,
        ReviewLevel::Inspect,
        critical_paths(input),
    ));
    reasons.extend(
        input
            .guard
            .filter(|g| g.raises_floor)
            .into_iter()
            .flat_map(test_change),
    );
    reasons.extend(FloorReason::with_paths(
        FloorRow::RiskyPath,
        ReviewLevel::Approve,
        risky_paths(input).into_iter(),
    ));

    let not_run = |layer| input.layers_not_run.contains(&layer);
    let held = |state| input.config_held == Some(state);
    let facts = [
        (
            input.not_done_count >= 2 || input.unsure,
            FloorRow::Judge,
            FloorDetail::Disputed,
        ),
        (
            input.could_not_run,
            FloorRow::Judge,
            FloorDetail::CouldNotRun,
        ),
        (
            not_run(FloorLayer::Tests),
            FloorRow::LayerNotRun,
            FloorDetail::Tests,
        ),
        (
            not_run(FloorLayer::Constraints),
            FloorRow::LayerNotRun,
            FloorDetail::Constraints,
        ),
        (
            held(ConfigHeld::ChangedOutside),
            FloorRow::ConfigHeld,
            FloorDetail::ChangedOutside,
        ),
        (
            held(ConfigHeld::Unreadable),
            FloorRow::ConfigHeld,
            FloorDetail::Unreadable,
        ),
        (
            input.failed_runs >= 2,
            FloorRow::Struggle,
            FloorDetail::FailedRuns,
        ),
        (
            input.not_done_count >= 1,
            FloorRow::Struggle,
            FloorDetail::JudgeNotDone,
        ),
        (input.unsure, FloorRow::Struggle, FloorDetail::JudgeUnsure),
        (
            input.auto_blocks >= 3,
            FloorRow::Struggle,
            FloorDetail::ThirdBlock,
        ),
    ];
    reasons.extend(
        facts
            .into_iter()
            .filter(|(holds, ..)| *holds)
            .map(|(_, row, detail)| FloorReason::with_detail(row, ReviewLevel::Approve, detail)),
    );
    reasons.extend(
        input
            .agent
            .and_then(|level| FloorReason::asked(FloorRow::Agent, level)),
    );
    reasons.extend(FloorReason::asked(FloorRow::Minimum, input.minimum));

    Floor {
        level: reasons.iter().map(|r| r.level).max().unwrap_or_default(),
        reasons,
    }
}
