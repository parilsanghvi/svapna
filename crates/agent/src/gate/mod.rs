//! The gate at `finish_task` (O3): its texts, its records' state, the facts O4's guard needs, and the hooks later packages fill.

mod book;
mod completion;
mod config_edits;
mod surface;

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};
use svapna_policy::GuardResult;
use svapna_protocol::{
    ChatEvent, GateChange, GateCheck, GateCheckResult, GateLayer, GateLayerKind, GateLayerState,
    GateNotRunReason, HarnessNoteKind,
};
use svapna_winsys::fsinfo;

pub(crate) use book::{ANSWERED_FIELDS, STARTED_FIELDS, started_fields};
pub use book::{
    GateBook, GateCard, GateEnd, GatePass, GateRun, answered_fields, denied_layers,
    mark_done_answer, mirror, task_gate,
};
pub use completion::{
    COMPLETION_CALL_TYPE, COMPLETION_DISPLAY, CompletionAnswer, GATE_FAILURE_FIELD,
    completion_failed_text, completion_will_run,
};
pub(crate) use completion::{
    Facts, NoInput, NoUserQuota, call_record, completion_failed_fields, completion_layer,
    completion_stopped, drop_verdict, failed_reasons,
};
pub use config_edits::{
    CONFIG_BASELINE_TYPE, CONFIG_EDITED_TYPE, CONFIG_HASH_FIELD, CONFIG_STATE_FIELD,
    ConfigEditKind, ConfigFacts, Expected, agent_write_record, baseline_record, event_record,
    open_task_of, start_fields, writes_config,
};
pub(crate) use surface::change_wire;
pub use surface::{SurfaceInput, guard, surface_wire, test_files_at_start};

use crate::shell::{StartRefusal, display_command, flat_line};

/// The stored-only field of a `finish_task` result the gate gave (R7): [`MARK_HELD`], [`MARK_FAILED`] or [`MARK_CANCELLED`].
pub const GATE_FIELD: &str = "gate";
/// [`GATE_FIELD`] of B4's held-config result.
pub const MARK_HELD: &str = "held";
/// [`GATE_FIELD`] of a failed run's result.
pub const MARK_FAILED: &str = "failed";
/// [`GATE_FIELD`] of M2's result.
pub const MARK_CANCELLED: &str = "cancelled";

/// The result while the project's settings wait for the user (B4).
pub const HELD: &str = "Task not finished: the project's settings need the user's attention in svapna, so its checks wait. The task is still open; call finish_task again once the user says it is sorted.";
/// The tool line of [`HELD`] (F4).
pub const HELD_DISPLAY: &str = "checks waiting: project settings need attention";
/// The result of a run a restart cut off (R2).
pub const RESTARTED: &str = "interrupted by a restart while the checks ran; the task is still open";

/// The `ok` result when Mark done cancelled the checks (M2).
pub const CANCELLED: &str = "The user stopped the checks and marked the task done.";
/// The tool line of [`CANCELLED`].
pub const CANCELLED_DISPLAY: &str = "checks stopped: marked done";

/// The note that starts a run after Let it try again (E6).
pub const RETRY_NOTE: &str = "[svapna harness note, not from the user] The user chose to let you try again after the last failed finish_task. Fix the cause, then call finish_task again.";
/// The note before the one call that asks for a plan (E5).
pub const PLAN_NOTE: &str = "[svapna harness note, not from the user] finish_task has failed more times than this project allows, so svapna will ask the user what to do. Don't call any tool. Write a short plan for the user: what fails, what you think causes it, and what you would change next.";

/// The `gateRetry` note (E6).
#[must_use]
pub fn retry_note(task_id: &str) -> ChatEvent {
    ChatEvent::HarnessNote {
        task_id: task_id.to_owned(),
        text: RETRY_NOTE.to_owned(),
        kind: Some(HarnessNoteKind::GateRetry),
    }
}

/// The `planRequest` note (E5).
#[must_use]
pub fn plan_note(task_id: &str) -> ChatEvent {
    ChatEvent::HarnessNote {
        task_id: task_id.to_owned(),
        text: PLAN_NOTE.to_owned(),
        kind: Some(HarnessNoteKind::PlanRequest),
    }
}

/// The end of a failure's result when repair rebuilt it (R10).
pub const OUTPUT_NOT_SHOWN: &str =
    "svapna restarted before it could pass on the check's output, so it is not shown here.";

/// The `log.jsonl` record of one attempted check (C10).
pub const GATE_CHECK_TYPE: &str = "gateCheck";

/// How a check ended, when it didn't pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckFault {
    /// It exited with another code than 0.
    Exit(i32),
    /// It ran past its limit.
    TimedOut {
        /// The limit.
        minutes: u64,
    },
    /// It never started.
    CouldNotStart(StartFault),
    /// It never started, and the reason is no longer known.
    StartUnknown,
}

/// Why a check never started (C6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartFault {
    /// C3: its folder.
    Folder(String),
    /// The shell.
    Shell(String),
    /// X4's length.
    TooLong,
    /// E2: the held keys.
    Keys,
    /// U2: what it runs changed while its prompt waited.
    TargetChanged,
}

impl StartFault {
    /// The fault a runner refusal is for a check in `folder`.
    #[must_use]
    pub fn of(refusal: &StartRefusal, folder: &str) -> Self {
        match refusal {
            StartRefusal::Command(_) => Self::TooLong,
            StartRefusal::KeysUnreadable => Self::Keys,
            StartRefusal::ShellGone(_) => Self::Shell("not found".to_owned()),
            StartRefusal::Folder => folder_fault(folder),
            StartRefusal::Launch(e) => Self::Shell(match e.kind() {
                std::io::ErrorKind::NotFound => "not found".to_owned(),
                std::io::ErrorKind::PermissionDenied => "access denied".to_owned(),
                _ => format!("system error {}", e.raw_os_error().unwrap_or_default()),
            }),
        }
    }

    fn text(&self) -> String {
        match self {
            Self::Folder(folder) => format!(
                "its folder \"{}\" is missing, not a folder, or reached through a link",
                quoted(&flat_line(folder))
            ),
            Self::Shell(kind) => format!("the shell could not be started: {kind}"),
            Self::TooLong => "its command is too long to run".to_owned(),
            Self::Keys => "svapna couldn't read the keys it holds, so it can't make sure they stay out of the check's environment".to_owned(),
            Self::TargetChanged => {
                "a file it runs changed while the user was being asked about it".to_owned()
            }
        }
    }
}

impl CheckFault {
    fn text(&self) -> String {
        match self {
            Self::Exit(code) => format!("failed with exit code {code}"),
            Self::TimedOut { minutes } => {
                format!("was stopped at its time limit of {minutes} minutes")
            }
            Self::CouldNotStart(fault) => format!("could not start: {}", fault.text()),
            Self::StartUnknown => "could not start".to_owned(),
        }
    }
}

fn quoted(text: &str) -> String {
    text.replace('"', "'")
}

fn layer_title(layer: GateLayerKind) -> &'static str {
    match layer {
        GateLayerKind::Tests => "Tests",
        GateLayerKind::Constraints => "Constraints",
        GateLayerKind::Completion => "Completion",
    }
}

/// `finish_task`'s result for a failed check, its output last (F1, F2).
#[must_use]
pub fn failed_text(
    layer: GateLayerKind,
    name: &str,
    fault: &CheckFault,
    output: Option<&str>,
) -> String {
    let mut text = format!(
        "Task not finished: the check \"{}\" under {} {}. The task is still open. If the cause is in the code, fix it and call finish_task again; if not, tell the user.",
        quoted(&display_command(name)),
        layer_title(layer),
        fault.text()
    );
    if let Some(output) = output {
        text.push_str("\nOutput:\n");
        text.push_str(output);
    }
    text
}

/// The tool line of a failed check (F4).
#[must_use]
pub fn failed_display(name: &str) -> String {
    format!("checks failed: {}", display_command(name))
}

/// The stored-only field of a `finish_task` result the gate gave (R7).
pub(crate) fn mark_field(mark: &str) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert(GATE_FIELD.to_owned(), Value::from(mark));
    out
}

/// The stored-only fields of a failed run's result, from its stored end (R7, O5 H2a).
pub(crate) fn failure_fields(end: &GateEnd) -> Map<String, Value> {
    failed_reasons(end).map_or_else(|| mark_field(MARK_FAILED), completion_failed_fields)
}

/// `finish_task`'s result and tool line from a stored failed run, whose check output only the log kept (R10).
#[must_use]
pub fn rebuilt_failure(end: &GateEnd) -> Option<(String, String)> {
    if let Some(reasons) = failed_reasons(end) {
        return Some((
            completion_failed_text(reasons),
            COMPLETION_DISPLAY.to_owned(),
        ));
    }
    let failed = end.failed.as_ref()?;
    let name = failed.name.as_deref()?;
    let check = end
        .layers
        .iter()
        .find(|l| l.layer == failed.layer)
        .and_then(|l| l.checks.last());
    let fault = match check {
        Some(c) if c.result == GateCheckResult::TimedOut => CheckFault::TimedOut {
            minutes: (c.duration_ms.saturating_add(30_000) / 60_000).max(1),
        },
        Some(GateCheck {
            exit_code: Some(code),
            ..
        }) => CheckFault::Exit(*code),
        _ => CheckFault::StartUnknown,
    };
    let text = failed_text(failed.layer, name, &fault, None);
    Some((format!("{text} {OUTPUT_NOT_SHOWN}"), failed_display(name)))
}

/// A check's folder `/`-separated, and empty for the clone's root.
#[must_use]
pub fn folder_rel(folder: &str) -> String {
    folder
        .split(['/', '\\'])
        .filter(|p| !p.is_empty() && *p != ".")
        .collect::<Vec<_>>()
        .join("/")
}

/// C3's fault for a check in `rel`.
#[must_use]
pub fn folder_fault(rel: &str) -> StartFault {
    StartFault::Folder(if rel.is_empty() { "." } else { rel }.to_owned())
}

/// C3: whether every component from the clone's root down to the check's folder is a real folder.
#[must_use]
pub fn folder_usable(root: &Path, rel: &str) -> bool {
    let is_folder = |path: &Path| {
        fsinfo::entry_info(path).is_ok_and(|i| i.is_directory() && !i.is_reparse_point())
    };
    let mut path = root.to_path_buf();
    if !is_folder(&path) {
        return false;
    }
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        path.push(part);
        if part == ".." || !is_folder(&path) {
            return false;
        }
    }
    true
}

/// A layer's record, its state from its last check (P2).
#[must_use]
pub fn layer_of(layer: GateLayerKind, checks: Vec<GateCheck>, stopped: bool) -> GateLayer {
    let state = match checks.last().map(|c| c.result) {
        _ if stopped => GateLayerState::Stopped,
        None | Some(GateCheckResult::Passed) => GateLayerState::Passed,
        Some(GateCheckResult::Stopped) => GateLayerState::Stopped,
        Some(_) => GateLayerState::Failed,
    };
    GateLayer {
        layer,
        state,
        reason: None,
        checks,
        verdict: None,
    }
}

/// The record of a layer whose check the user denied, after `checks` ran (U4).
#[must_use]
pub fn denied_layer(layer: GateLayerKind, checks: Vec<GateCheck>) -> GateLayer {
    GateLayer {
        layer,
        state: GateLayerState::NotRun,
        reason: Some(GateNotRunReason::Denied),
        checks,
        verdict: None,
    }
}

/// What layer 5 is given, all of it from T1 (H1), as the test hook is told.
#[derive(Debug, Clone, Copy)]
pub struct CompletionInput<'a> {
    /// T1.
    pub tree: &'a str,
    /// The task's start commit; `None` for an empty clone.
    pub start_commit: Option<&'a str>,
    /// The guard's answer, with its sections.
    pub guard: Option<&'a GuardResult>,
    /// Every layer that started.
    pub layers: &'a [GateLayer],
}

/// Test-only hooks; every field is `None` in the product.
#[derive(Clone, Default)]
#[expect(clippy::type_complexity, reason = "plain test hooks")]
pub struct GateSeams {
    /// R5's check: the live gate runs after each append.
    pub live_book: Option<Arc<Mutex<Option<GateBook>>>>,
    /// Told what layer 5 is given (H1).
    pub completion_input: Option<Arc<dyn Fn(&CompletionInput<'_>) + Send + Sync>>,
}

impl std::fmt::Debug for GateSeams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GateSeams").finish_non_exhaustive()
    }
}

/// What the review floor gets at a close (H3).
#[derive(Debug, Clone, Copy)]
pub struct FloorInput<'a> {
    /// The closing run's guard answer.
    pub guard: Option<&'a GuardResult>,
    /// The task's failed runs.
    pub failed_runs: u32,
    /// The layers the closing run left out after a deny.
    pub denied_layers: &'a [GateLayerKind],
    /// The task's layer 5 answers from all its runs.
    pub completion_answers: &'a [CompletionAnswer],
    /// T3's paths.
    pub changed_by_checks: &'a [GateChange],
}

/// Takes the review floor's inputs (H3); unused until O6 lands.
pub fn floor(input: &FloorInput<'_>) {
    let _ = input;
}
