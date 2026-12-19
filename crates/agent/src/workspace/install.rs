//! The project's install command, run once in a new clone, and the commit or reset after it (O2 J, C, R2).

use std::path::Path;
use std::sync::Arc;

use serde_json::{Map, Value, json};
use svapna_policy::ShellKind;
use svapna_protocol::{
    ChatMode, GateChange, InstallOutcome, InstallReason, InstallResult, ProjectConfigState, Secret,
    WorkspaceStage, WorkspaceState,
};
use svapna_store::{ChatId, Store, WorkspaceRecord};

use super::commit::{InClone, clear_install_locks, commit_install, discard};
use super::{ChangedPath, WorkspaceEnv, WorkspaceError};
use crate::cancel::CancelToken;
use crate::gate::change_wire;
use crate::project_config::ProjectConfigView;
use crate::shell::{
    AgentJob, CheckRun, CommandRefusal, HeldKeys, RunRequest, Shell, StartRefusal, Timeout,
    run_check,
};
use crate::tools::Stop;

/// The install's time limit in seconds, which no setting cuts (J5).
const LIMIT_SECONDS: u32 = 600;

/// The most paths each list of the result holds (P3).
const MAX_LISTED: usize = 1_000;

/// What an install needs from the daemon, each source read only when the install starts (L4).
#[derive(Clone, Copy)]
pub struct InstallServices<'a> {
    /// The shell, found once more when none is known yet (J3).
    pub shell: &'a dyn Fn() -> Arc<Shell>,
    /// The keys svapna holds; `None` when they can't be read (J4).
    pub held_keys: &'a dyn Fn() -> Option<Vec<Secret>>,
    /// The daemon's agent job (J7).
    pub agent_job: &'a AgentJob,
    /// The chat's mode (U1, U4).
    pub mode: &'a dyn Fn() -> ChatMode,
    /// Stops the install and keeps the clone (R1).
    pub stop: &'a CancelToken,
    /// Whether the daemon is quitting, which cuts the install off (R2).
    pub quitting: Stop<'a>,
}

/// The chat an install belongs to.
#[derive(Clone, Copy)]
pub(super) struct Job<'a> {
    pub(super) env: &'a WorkspaceEnv,
    pub(super) store: &'a Store,
    pub(super) chat: &'a ChatId,
    /// Cancels the whole preparation (R3).
    pub(super) cancel: Option<&'a CancelToken>,
}

/// How a clone stands once its install is dealt with.
pub(super) enum Settled {
    /// The clone stays, `ready` or `damaged`; the record is not written yet.
    Kept(WorkspaceRecord),
    /// The clone can't be used and must go (C5).
    Failed(WorkspaceRecord, String),
    /// The preparation was cancelled.
    Cancelled,
    /// Quit cut the install off; the record and the clone wait for the next start (R2).
    CutOff,
}

fn limit_seconds() -> u32 {
    #[cfg(feature = "test-support")]
    if let Some(limit) = crate::seams::install_limit() {
        return limit;
    }
    LIMIT_SECONDS
}

fn result(outcome: InstallOutcome, reason: Option<InstallReason>) -> InstallResult {
    InstallResult {
        outcome,
        reason,
        exit_code: None,
        duration_ms: None,
        changed: Vec::new(),
        changed_more: 0,
        reset: Vec::new(),
        reset_more: 0,
        flags: Vec::new(),
    }
}

fn reason_of(refusal: &StartRefusal) -> InstallReason {
    match refusal {
        StartRefusal::KeysUnreadable => InstallReason::KeysUnreadable,
        StartRefusal::Command(CommandRefusal::TooLong { .. }) => InstallReason::CommandTooLong,
        StartRefusal::ShellGone(_) => InstallReason::NoShell,
        StartRefusal::Command(_) | StartRefusal::Folder | StartRefusal::Launch(_) => {
            InstallReason::LaunchFailed
        }
    }
}

/// The outcome of an install that started (J8).
fn result_of(ran: &CheckRun) -> InstallResult {
    let (outcome, reason) = if !ran.job_empty {
        (InstallOutcome::Failed, Some(InstallReason::JobNotEmpty))
    } else if ran.timed_out {
        (InstallOutcome::TimedOut, None)
    } else if ran.stopped {
        (InstallOutcome::Stopped, None)
    } else if ran.exit_code == Some(0) {
        (InstallOutcome::Passed, None)
    } else {
        (InstallOutcome::Failed, None)
    };
    InstallResult {
        exit_code: ran.exit_code,
        duration_ms: Some(u64::try_from(ran.duration.as_millis()).unwrap_or(u64::MAX)),
        ..result(outcome, reason)
    }
}

/// The install's `log.jsonl` record, never with the command (D4).
fn log_record(
    result: &InstallResult,
    config_hash: Option<&str>,
    ran: Option<(&CheckRun, ShellKind)>,
) -> Map<String, Value> {
    let mut record = Map::new();
    record.insert("type".to_owned(), json!("install"));
    record.insert("outcome".to_owned(), json!(result.outcome));
    if let Some(reason) = result.reason {
        record.insert("reason".to_owned(), json!(reason));
    }
    record.insert("exitCode".to_owned(), json!(result.exit_code));
    for (name, value) in [
        ("timedOut", ran.is_some_and(|(r, _)| r.timed_out)),
        ("stopped", ran.is_some_and(|(r, _)| r.stopped)),
        (
            "leftoversStopped",
            ran.is_some_and(|(r, _)| r.leftovers_stopped),
        ),
    ] {
        record.insert(name.to_owned(), json!(value));
    }
    record.insert("configHash".to_owned(), json!(config_hash));
    if let Some((ran, shell)) = ran {
        let shell = match shell {
            ShellKind::Bash => "bash",
            ShellKind::Powershell => "powershell",
        };
        record.insert("shell".to_owned(), json!(shell));
        record.insert("durationMs".to_owned(), json!(result.duration_ms));
        record.insert("output".to_owned(), json!(ran.log_text));
    }
    record
}

fn log(job: Job<'_>, record: &Map<String, Value>) {
    if let Err(e) = job.store.append_log(job.chat, record) {
        tracing::warn!(chat = %job.chat, error = %e, "the install's log record could not be written");
    }
}

fn not_run(mut record: WorkspaceRecord, reason: InstallReason) -> Settled {
    record.install = Some(result(InstallOutcome::NotRun, Some(reason)));
    Settled::Kept(record)
}

/// Runs the project's install in a clone that is otherwise ready, then commits what it changed or puts the clone back (J, C); `on_stage` sees the record once it says `installing`.
pub(super) fn install(
    job: Job<'_>,
    services: &InstallServices<'_>,
    view: &ProjectConfigView,
    mut record: WorkspaceRecord,
    on_stage: &mut dyn FnMut(&WorkspaceRecord),
) -> Settled {
    record.state = WorkspaceState::Ready;
    let command = match &view.current {
        Some(config) if view.state == ProjectConfigState::Ok => config.install.as_str(),
        _ => return not_run(record, InstallReason::ConfigHeld),
    };
    if command.is_empty() {
        return Settled::Kept(record);
    }
    let shell = (services.shell)();
    let keys = (services.held_keys)();
    // Read last, so a change to Auto while the clone was made counts (U1).
    if (services.mode)() == ChatMode::Auto {
        return not_run(record, InstallReason::AutoPending);
    }
    let Some(root) = record.path.clone() else {
        return Settled::Failed(record, "the clone has no folder".to_owned());
    };
    record.state = WorkspaceState::Preparing;
    record.stage = Some(WorkspaceStage::Installing);
    record.config_hash.clone_from(&view.hash);
    if let Err(e) = job.store.write_workspace(job.chat, &record) {
        return Settled::Failed(record, e.to_string());
    }
    on_stage(&record);
    let ran = run(
        command,
        &shell,
        keys.as_deref(),
        Path::new(&root),
        services,
        job.cancel,
    );
    if job.cancel.is_some_and(CancelToken::is_cancelled) {
        return Settled::Cancelled;
    }
    if (services.quitting)() && ran.as_ref().is_ok_and(|ran| ran.stopped) {
        return Settled::CutOff;
    }
    let hash = view.hash.as_deref();
    let (result, started, emptied) = match &ran {
        Ok(ran) => {
            let result = result_of(ran);
            log(job, &log_record(&result, hash, Some((ran, shell.kind))));
            (result, true, ran.job_empty)
        }
        Err(refusal) => {
            let result = result(InstallOutcome::CouldNotStart, Some(reason_of(refusal)));
            log(job, &log_record(&result, hash, None));
            (result, false, true)
        }
    };
    if !emptied {
        record.install = Some(result);
        // The agent can read a failed workspace's message, and it isn't told about the install.
        return Settled::Failed(record, "a process in it couldn't be stopped".to_owned());
    }
    settle(job, record, result, started)
}

fn run(
    command: &str,
    shell: &Shell,
    keys: Option<&[Secret]>,
    root: &Path,
    services: &InstallServices<'_>,
    cancel: Option<&CancelToken>,
) -> Result<CheckRun, StartRefusal> {
    let (stopped, quitting) = (services.stop, services.quitting);
    let stop =
        || stopped.is_cancelled() || quitting() || cancel.is_some_and(CancelToken::is_cancelled);
    let limit = limit_seconds();
    let ran = run_check(&RunRequest {
        command,
        shell,
        workspace: root,
        start_folder: "",
        timeout: Timeout {
            requested_seconds: None,
            default_seconds: limit,
            max_seconds: limit,
        },
        held_keys: keys.map_or(HeldKeys::Unreadable, HeldKeys::Known),
        agent_job: services.agent_job,
        stop: &stop,
        git_login_off: false,
    })?;
    #[cfg(feature = "test-support")]
    let ran = CheckRun {
        job_empty: ran.job_empty && !crate::seams::install_job_stuck(),
        ..ran
    };
    Ok(ran)
}

/// Commits a passed install's changes, or puts the clone back to its baseline after any other (C1 to C5); only for when no process of the install is alive.
fn settle(
    job: Job<'_>,
    mut record: WorkspaceRecord,
    result: InstallResult,
    started: bool,
) -> Settled {
    record.state = WorkspaceState::Ready;
    record.stage = None;
    record.config_hash = None;
    record.install = Some(result.clone());
    match tidy(job, record.clone(), result, started) {
        Ok(record) => Settled::Kept(record),
        Err(WorkspaceError::Damaged {
            mut record, flags, ..
        }) => {
            if let Some(install) = &mut record.install {
                install.flags = flags;
            }
            Settled::Kept(*record)
        }
        Err(WorkspaceError::Cancelled) => Settled::Cancelled,
        Err(e) => Settled::Failed(record, format!("its files couldn't be put in order: {e}")),
    }
}

fn tidy(
    job: Job<'_>,
    record: WorkspaceRecord,
    mut result: InstallResult,
    started: bool,
) -> Result<WorkspaceRecord, WorkspaceError> {
    let mut op = InClone::of(job.env, job.store, job.chat, record)?;
    op.cancel = job.cancel;
    if started {
        clear_install_locks(&mut op)?;
    }
    if result.outcome == InstallOutcome::Passed {
        let (commit, changed) = commit_install(&mut op)?;
        op.record.install_commit = commit;
        (result.changed, result.changed_more) = listed(changed);
    } else {
        #[cfg(feature = "test-support")]
        if crate::seams::install_reset_fails() {
            return Err(WorkspaceError::Io("the reset was made to fail".to_owned()));
        }
        let baseline = op.record.baseline_commit.clone();
        let put_back = discard(&mut op, baseline.as_deref(), job.cancel)?;
        (result.reset, result.reset_more) = listed(put_back.changed);
    }
    result.flags.clone_from(&op.flags);
    op.record.install = Some(result);
    Ok(op.record)
}

fn listed(mut paths: Vec<ChangedPath>) -> (Vec<GateChange>, u64) {
    let more = paths.len().saturating_sub(MAX_LISTED);
    paths.truncate(MAX_LISTED);
    let shown = paths.iter().map(change_wire).collect();
    (shown, u64::try_from(more).unwrap_or(u64::MAX))
}

/// At daemon start: puts back a clone whose install the last daemon's end cut off, and logs it (R2, D4).
pub(super) fn cut_off(job: Job<'_>, record: WorkspaceRecord) -> Settled {
    let result = result(InstallOutcome::CutOff, None);
    log(
        job,
        &log_record(&result, record.config_hash.as_deref(), None),
    );
    settle(job, record, result, true)
}
