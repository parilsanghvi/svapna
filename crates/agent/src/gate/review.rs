//! The review floor at a close (O6 I, D): what it is computed from, its reasons on the wire, and what the close records of it.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value, json};
use svapna_policy::{
    Cause, Change, ConfigEdits, ConfigHeld, Engine, Floor, FloorDetail, FloorInput, FloorLayer,
    FloorReason, FloorRow, GuardResult, RepoGlobs, ReviewLevel as PolicyLevel, critical_paths,
    review_floor,
};
use svapna_protocol::{
    AgentReview, GateLayerKind, ProjectConfig, ProjectConfigState, ReviewDetail, ReviewLevel,
    ReviewReason, ReviewRow, TaskFlag, TaskReview,
};
use svapna_store::{ChatId, ProjectId, Store, StoreError};

use super::completion::CompletionAnswer;
use super::surface::{policy_change, surface_wire};
use super::{ConfigFacts, GateBook, GatePass, SurfaceInput, denied_layers};
use crate::auto::AutoBook;
use crate::permit;
use crate::project_config::ProjectConfigBook;
use crate::records::MODEL_COPY_FIELD;
use crate::shell::Shell;
use crate::task::Committed;
use crate::tools::finish_task::{self, AskedReview, FinishTaskArgs};
use crate::tools::{self, FINISH_TASK};
use crate::workspace::{self, ChangedPath, WorkspaceEnv};

/// The `finished` record's `gate` field holding the task's review (D2).
pub const REVIEW_FIELD: &str = "review";
/// The most guard paths a close records (D1).
pub const MAX_GUARD_PATHS: usize = 500;

/// What a review needs besides the chat's records.
#[derive(Debug, Clone)]
pub struct ReviewServices {
    /// The workspace operations' inputs.
    pub env: WorkspaceEnv,
    /// Every project's config (I6).
    pub project_configs: Arc<ProjectConfigBook>,
    /// The permission engine, for the files the checks run (I5).
    pub engine: Engine,
    /// The shell the checks run in.
    pub shell: Arc<Shell>,
    /// The user profile folder.
    pub profile: PathBuf,
}

/// The project's config as a review reads it now (I6).
#[derive(Debug, Clone)]
pub(crate) struct ConfigNow {
    pub(crate) state: ProjectConfigState,
    hash: Option<String>,
    /// The current values, or the acknowledged ones while the file is held.
    pub(crate) config: ProjectConfig,
}

impl ConfigNow {
    pub(crate) fn read(services: &ReviewServices, project: &ProjectId) -> Self {
        let view = services.project_configs.view(project);
        let values = if view.state == ProjectConfigState::Ok {
            view.current
        } else {
            view.acknowledged
        };
        Self {
            state: view.state,
            hash: view.hash,
            config: values.unwrap_or_default(),
        }
    }

    pub(crate) fn held(&self) -> Option<ConfigHeld> {
        match self.state {
            ProjectConfigState::Ok => None,
            ProjectConfigState::ChangedOutside => Some(ConfigHeld::ChangedOutside),
            ProjectConfigState::Unreadable => Some(ConfigHeld::Unreadable),
        }
    }
}

/// The critical list, compiled; a list the constructor refuses matches everything (F5).
fn critical_globs(config: &ProjectConfig) -> RepoGlobs {
    RepoGlobs::new(&config.critical_paths)
        .or_else(|_| {
            tracing::error!("a critical path glob could not be used, so every path is critical");
            RepoGlobs::new(&["**".to_owned()])
        })
        .unwrap_or_default()
}

const fn policy_level(level: ReviewLevel) -> PolicyLevel {
    match level {
        ReviewLevel::Auto => PolicyLevel::Auto,
        ReviewLevel::Approve => PolicyLevel::Approve,
        ReviewLevel::Inspect => PolicyLevel::Inspect,
    }
}

const fn wire_level(level: PolicyLevel) -> ReviewLevel {
    match level {
        PolicyLevel::Auto => ReviewLevel::Auto,
        PolicyLevel::Approve => ReviewLevel::Approve,
        PolicyLevel::Inspect => ReviewLevel::Inspect,
    }
}

const fn row_wire(row: FloorRow) -> ReviewRow {
    match row {
        FloorRow::CriticalPath => ReviewRow::CriticalPath,
        FloorRow::TestChange => ReviewRow::TestChange,
        FloorRow::RiskyPath => ReviewRow::RiskyPath,
        FloorRow::CopiedPathLeftOut => ReviewRow::CopiedPathLeftOut,
        FloorRow::Judge => ReviewRow::Judge,
        FloorRow::LayerNotRun => ReviewRow::LayerNotRun,
        FloorRow::ConfigHeld => ReviewRow::ConfigHeld,
        FloorRow::Struggle => ReviewRow::Struggle,
        FloorRow::Agent => ReviewRow::Agent,
        FloorRow::Minimum => ReviewRow::Minimum,
    }
}

const fn detail_wire(detail: FloorDetail) -> ReviewDetail {
    match detail {
        FloorDetail::AgentWrite => ReviewDetail::AgentWrite,
        FloorDetail::Outside => ReviewDetail::Outside,
        FloorDetail::Disputed => ReviewDetail::Disputed,
        FloorDetail::CouldNotRun => ReviewDetail::CouldNotRun,
        FloorDetail::Tests => ReviewDetail::Tests,
        FloorDetail::Constraints => ReviewDetail::Constraints,
        FloorDetail::ChangedOutside => ReviewDetail::ChangedOutside,
        FloorDetail::Unreadable => ReviewDetail::Unreadable,
        FloorDetail::FailedRuns => ReviewDetail::FailedRuns,
        FloorDetail::JudgeNotDone => ReviewDetail::JudgeNotDone,
        FloorDetail::JudgeUnsure => ReviewDetail::JudgeUnsure,
        FloorDetail::ThirdBlock => ReviewDetail::ThirdBlock,
        FloorDetail::Approve => ReviewDetail::Approve,
        FloorDetail::Inspect => ReviewDetail::Inspect,
    }
}

/// A floor reason on the wire (P1).
fn reason_wire(reason: FloorReason) -> ReviewReason {
    ReviewReason {
        row: row_wire(reason.row),
        level: wire_level(reason.level),
        paths: reason.paths,
        omitted: reason.omitted.map(|n| u32::try_from(n).unwrap_or(u32::MAX)),
        detail: reason.detail.map(detail_wire),
    }
}

fn review_wire(floor: Floor) -> TaskReview {
    TaskReview {
        level: wire_level(floor.level),
        reasons: floor.reasons.into_iter().map(reason_wire).collect(),
    }
}

/// What the chat's records say of a task as it closes (I4, I7).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CloseFacts {
    /// The task's failed runs.
    pub failed_runs: u32,
    /// How often the completion judge found the task not done.
    pub not_done_count: u32,
    /// Whether it was ever unsure.
    pub unsure: bool,
    /// Whether it gave no answer in the closing run.
    pub could_not_run: bool,
    /// The layers the closing run left out after a deny.
    pub denied_layers: Vec<GateLayerKind>,
    /// The task's Auto blocks (A3 C5).
    pub auto_blocks: u32,
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl CloseFacts {
    /// The facts of `task_id`; the closing run's own come only with `pass`.
    #[must_use]
    pub fn of(book: &GateBook, auto: &AutoBook, task_id: &str, pass: Option<&GatePass>) -> Self {
        let answers = book.completion_answers(task_id);
        let not_done = |a: &&CompletionAnswer| matches!(a, CompletionAnswer::NotDone { .. });
        let could_not_run = pass
            .and_then(|p| book.runs(task_id).iter().find(|r| r.run == p.run))
            .and_then(|r| r.end.as_ref())
            .into_iter()
            .flat_map(|end| &end.layers)
            .filter_map(|l| l.verdict.as_ref())
            .any(|v| {
                matches!(
                    CompletionAnswer::of(v),
                    CompletionAnswer::CouldNotRun { .. }
                )
            });
        Self {
            failed_runs: book.failed_runs(task_id),
            not_done_count: count(answers.iter().filter(not_done).count()),
            unsure: answers.contains(&CompletionAnswer::Unsure),
            could_not_run,
            denied_layers: denied_layers(book, task_id, pass),
            auto_blocks: if auto.task() == Some(task_id) {
                count(auto.current.blocks.len())
            } else {
                0
            },
        }
    }
}

/// The review a `finish_task` call asks for (I3); `None` for none, or for arguments the call's check refuses.
#[must_use]
pub fn asked_review(args: &Map<String, Value>) -> Option<AgentReview> {
    tools::validate(FINISH_TASK, args).ok()?;
    let parsed: FinishTaskArgs =
        serde_json::from_value(Value::Object(finish_task::without_null_review(args))).ok()?;
    let review = parsed.review?;
    Some(AgentReview {
        level: match review.level {
            AskedReview::Approve => ReviewLevel::Approve,
            AskedReview::Inspect => ReviewLevel::Inspect,
        },
        reason: review.reason,
    })
}

/// The review the task's last `finish_task` call asked for, calls with refused arguments and calls F2 never ran skipped (I3). Blocking.
/// # Errors
/// A store failure.
pub fn last_asked_review(
    store: &Store,
    chat: &ChatId,
    task_id: &str,
) -> Result<Option<AgentReview>, StoreError> {
    let mut of_task = false;
    let mut calls: Vec<(String, Option<AgentReview>)> = Vec::new();
    store.scan_messages(chat, |record| {
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        match text("type") {
            Some("taskState") => of_task = text("taskId") == Some(task_id),
            Some("toolCall") if of_task && text("name") == Some(FINISH_TASK) => {
                if let (Some(call), Some(args)) = (
                    text("callId"),
                    record.get("args").and_then(Value::as_object),
                ) && tools::validate(FINISH_TASK, args).is_ok()
                {
                    calls.push((call.to_owned(), asked_review(args)));
                }
            }
            Some("toolResult") if not_run_by_f2(&record) => {
                calls.retain(|(call, _)| text("callId") != Some(call));
            }
            _ => {}
        }
        ControlFlow::Continue(())
    })?;
    Ok(calls.pop().and_then(|(_, review)| review))
}

fn not_run_by_f2(record: &Map<String, Value>) -> bool {
    record.get("outcome").and_then(Value::as_str) == Some("notRun")
        && record
            .get(MODEL_COPY_FIELD)
            .and_then(|copy| copy.get("message"))
            .and_then(Value::as_str)
            == Some(finish_task::NOT_RUN_EARLIER_FAILED)
}

/// A close with its commit made and nothing recorded yet (I8).
#[derive(Debug, Clone, Copy)]
pub struct CloseInput<'a> {
    /// The chat's project.
    pub project: &'a ProjectId,
    /// The task.
    pub task_id: &'a str,
    /// What the close committed.
    pub done: &'a Committed,
    /// The passed run it closes on.
    pub pass: Option<&'a GatePass>,
    /// The records' facts.
    pub facts: &'a CloseFacts,
    /// The review the agent asked for (I3).
    pub agent: Option<&'a AgentReview>,
}

/// A close's review and what its records gain (D1, D2).
#[derive(Debug, Clone, PartialEq)]
pub struct CloseReview {
    /// `taskFinished.review`.
    pub review: TaskReview,
    record: Value,
    /// `surface` and `testFilesAtStart` where no gate ran (I5).
    no_gate: Option<(Value, Option<bool>)>,
}

impl CloseReview {
    /// Adds the review to the `finished` record's `gate` (D2).
    pub fn record_in(&self, gate: &mut Value) {
        gate[REVIEW_FIELD] = self.record.clone();
        if let Some((surface, test_files)) = &self.no_gate {
            gate["surface"] = surface.clone();
            gate["testFilesAtStart"] = json!(test_files);
        }
    }
}

/// The surface record O3 D5 keeps of a guard's answer.
fn surface_record(guard: &GuardResult) -> Value {
    let wire = surface_wire(guard);
    json!({
        "flag": wire.flag,
        "raisesFloor": guard.raises_floor,
        "causes": wire.causes,
    })
}

/// I5: the guard on a commit no gate took, and whether the task began with test files.
fn guard_without_gate(
    services: &ReviewServices,
    store: &Store,
    chat: &ChatId,
    input: &CloseInput<'_>,
    commit: &str,
    root: &Path,
    now: &ConfigNow,
) -> (Option<GuardResult>, Option<bool>) {
    let config = &now.config;
    let list = |commit: &str| {
        workspace::files_at(&services.env, store, chat, commit)
            .inspect_err(|e| {
                tracing::warn!(chat = %chat, error = %e, "a commit's files could not be listed for the review");
            })
            .ok()
    };
    let has_checks = !(config.test.is_empty() && config.constraint.is_empty());
    let files = if has_checks {
        list(commit)
    } else {
        Some(Vec::new())
    };
    let edits = match store.read_tasks(chat) {
        Ok(tasks) => ConfigFacts::of(&tasks, input.task_id).edits(now.hash.as_deref(), now.state),
        // An edit that can't be ruled out holds the task.
        Err(e) => {
            tracing::warn!(chat = %chat, error = %e, "the task's config edits could not be read for the review");
            ConfigEdits {
                outside: true,
                ..ConfigEdits::default()
            }
        }
    };
    let guard = super::guard_at_commit(
        &SurfaceInput {
            engine: &services.engine,
            shell: &services.shell,
            root,
            home: &services.env.home,
            profile: &services.profile,
            config,
            changes: &input.done.files,
            edits,
        },
        files.as_deref(),
    );
    let at_start = match input.done.start.as_deref() {
        Some(start) if !config.test_files.is_empty() => {
            list(start).and_then(|files| super::test_files_at_start(config, &files))
        }
        _ => Some(false),
    };
    (guard, at_start)
}

/// The paths a guard's answer names as weakening the task's own checks (D1).
fn guard_paths(guard: &GuardResult) -> impl Iterator<Item = &String> {
    guard.causes.iter().filter_map(|cause| match cause {
        Cause::Path(change) => Some(&change.path),
        Cause::Edit(_) => None,
    })
}

/// The review of a close with a commit, `None` without one (I, D1, D2): a failed read only ever holds the task, since the commit is already made. Blocking.
#[must_use]
pub fn close_review(
    services: &ReviewServices,
    store: &Store,
    chat: &ChatId,
    input: &CloseInput<'_>,
) -> Option<CloseReview> {
    let commit = input.done.commit.as_deref()?;
    let now = ConfigNow::read(services, input.project);
    let clone = store.read_workspace(chat).ok().flatten();
    let root = clone
        .as_ref()
        .and_then(|r| r.path.as_deref())
        .map_or_else(PathBuf::new, PathBuf::from);
    let checkout = clone.as_ref().and_then(|r| r.checkout.as_deref());
    let mut no_gate = None;
    let own;
    let guard = if let Some(pass) = input.pass {
        pass.guard.as_ref()
    } else {
        let (guard, at_start) =
            guard_without_gate(services, store, chat, input, commit, &root, &now);
        no_gate = Some((guard.as_ref().map_or(Value::Null, surface_record), at_start));
        own = guard;
        own.as_ref()
    };
    let changes: Vec<Change> = input.done.files.iter().map(policy_change).collect();
    let risky = workspace::risky_paths(&services.env, checkout, &input.done.files);
    let layers: Vec<FloorLayer> = input
        .facts
        .denied_layers
        .iter()
        .filter_map(|layer| match layer {
            GateLayerKind::Tests => Some(FloorLayer::Tests),
            GateLayerKind::Constraints => Some(FloorLayer::Constraints),
            GateLayerKind::Completion => None,
        })
        .collect();
    let clone_root = clone_root(services, &root);
    let mut floor = review_floor(&FloorInput {
        changes: &changes,
        clone_root: &clone_root,
        critical_paths: &critical_globs(&now.config),
        risky_paths: &risky,
        guard,
        failed_runs: input.facts.failed_runs,
        not_done_count: input.facts.not_done_count,
        unsure: input.facts.unsure,
        could_not_run: input.facts.could_not_run,
        layers_not_run: &layers,
        auto_blocks: input.facts.auto_blocks,
        config_held: now.held(),
        agent: input.agent.map(|a| policy_level(a.level)),
        minimum: policy_level(now.config.review_minimum),
    });
    if input.done.flags.contains(&TaskFlag::CopiedPathLeftOut) {
        floor = floor.with_copied_path_left_out();
    }
    let review = review_wire(floor);
    let paths: Vec<&String> = guard.into_iter().flat_map(guard_paths).collect();
    let kept = &paths[..paths.len().min(MAX_GUARD_PATHS)];
    let mut record = json!({
        "level": review.level,
        "reasons": review.reasons,
        "minimum": now.config.review_minimum,
        "configState": now.state,
        "guardPaths": kept,
        "guardPathsOmitted": paths.len() - kept.len(),
    });
    if let Some(agent) = input.agent {
        record["agent"] = json!(agent);
    }
    Some(CloseReview {
        review,
        record,
        no_gate,
    })
}

/// The whole change a bring-back would write, by today's lists and state (U2, K2); every path uncut.
#[derive(Debug, Clone, Default)]
pub(crate) struct WholeFloor {
    pub(crate) reasons: Vec<ReviewReason>,
    pub(crate) critical: Vec<String>,
    /// Its tests and check config.
    pub(crate) surface: Vec<String>,
    pub(crate) risky: Vec<String>,
}

/// The rows of a whole change that read paths or the present, `files` being its last commit's (U2). Blocking.
pub(crate) fn whole_floor(
    services: &ReviewServices,
    root: &Path,
    checkout: Option<&str>,
    changes: &[ChangedPath],
    files: &[String],
    now: &ConfigNow,
) -> WholeFloor {
    let guard = super::guard_at_commit(
        &SurfaceInput {
            engine: &services.engine,
            shell: &services.shell,
            root,
            home: &services.env.home,
            profile: &services.profile,
            config: &now.config,
            changes,
            edits: ConfigEdits::default(),
        },
        Some(files),
    );
    let risky = workspace::risky_paths(&services.env, checkout, changes);
    let changes: Vec<Change> = changes.iter().map(policy_change).collect();
    let clone_root = clone_root(services, root);
    let globs = critical_globs(&now.config);
    let input = FloorInput {
        changes: &changes,
        clone_root: &clone_root,
        critical_paths: &globs,
        risky_paths: &risky,
        guard: guard.as_ref(),
        failed_runs: 0,
        not_done_count: 0,
        unsure: false,
        could_not_run: false,
        layers_not_run: &[],
        auto_blocks: 0,
        config_held: now.held(),
        agent: None,
        minimum: policy_level(now.config.review_minimum),
    };
    let critical: Vec<String> = critical_paths(&input).cloned().collect();
    let mut reasons: Vec<ReviewReason> = review_floor(&input)
        .reasons
        .into_iter()
        .map(reason_wire)
        .collect();
    for reason in reasons.iter_mut().filter(|r| r.paths.is_some()) {
        reason.omitted = Some(0);
        reason.paths = Some(match reason.row {
            ReviewRow::CriticalPath => critical.clone(),
            ReviewRow::TestChange => guard.iter().flat_map(guard_paths).cloned().collect(),
            _ => risky.clone(),
        });
    }
    WholeFloor {
        reasons,
        critical,
        surface: guard
            .into_iter()
            .flat_map(|g| g.tests_and_check_config)
            .map(|c| c.path)
            .collect(),
        risky,
    }
}

fn clone_root(services: &ReviewServices, root: &Path) -> String {
    if root.as_os_str().is_empty() {
        return String::new();
    }
    permit::context(
        root,
        "",
        &services.env.home,
        &services.profile,
        &services.shell,
    )
    .workspace
}
