//! The gate run inside `finish_task` (O3 B, C, F, T, R1, W1): the checks, the one tree and its guard, before P2.5 C1 closes the task.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_policy::ShellKind;
use svapna_protocol::{
    ChatEvent, GateChange, GateCheck, GateCheckResult, GateFailed, GateLayer, GateLayerKind,
    GateOutput, GateResult, ProjectCheck, ProjectConfig, ProjectConfigState, StopReason,
    TaskActionResult, TaskClosedAs, TaskClosedBy, TaskRunState, ToolResultOutcome,
};
use svapna_provider::ToolOutcome;

use super::completion::Asked;
use super::stops::Cleared;
use super::{Fault, Loop, MarkDone, MarkDoneFault, RunOutcome, TurnCall, Writable, blocking};
use crate::auto::scripts::RunFile;
use crate::cancel::CancelToken;
use crate::copy;
use crate::gate::{
    self, CheckFault, CompletionInput, ConfigFacts, GatePass, StartFault, SurfaceInput,
};
use crate::shell::{self, CheckRun, HeldKeys, RunRequest, Timeout};
use crate::task::{self, CloseError, CloseKind};
use crate::tools::{FINISH_TASK, INTERRUPTED, finish_task};
use crate::workspace::{self, TakenTree, WorkspaceError};

/// When a `finish_task` call began, for its log record.
pub(super) struct Begun {
    pub(super) at: String,
    pub(super) clock: Duration,
}

/// What the close commits and records.
pub(super) struct Closing {
    pub(super) taken: Option<TakenTree>,
    pub(super) pass: Option<GatePass>,
}

/// What the gate leaves the close to do.
pub(super) enum Gated {
    /// Close the task, on the tree the gate took when it took one.
    Close(Box<Closing>),
    /// A check failed, so the loop goes on (F3).
    Failed,
    /// The run ended here.
    Ended(RunOutcome),
}

/// The task's trees as T0 found them.
pub(super) struct Before {
    start: Option<String>,
    pub(super) tree: TakenTree,
}

/// One gate run while it goes.
pub(super) struct Running {
    pub(super) run: u32,
    pub(super) layers: Vec<GateLayer>,
    /// Every process of every check so far is gone.
    settled: bool,
    /// Set by a Mark done (M2).
    pub(super) cancel: Arc<CancelToken>,
}

/// How a gate run's checks ended.
enum GateEnding {
    Passed(Box<(TakenTree, GatePass)>),
    Failed(Failure),
    /// Layer 5's reasons (O5 H2).
    NotDone(String),
    Stopped,
    /// T1: there is no tree to commit.
    NoTree(CloseError),
}

/// How a layer ended.
enum LayerEnd {
    Passed,
    /// The user denied one of its checks (U4).
    Denied,
    Failed(Failure),
    Stopped,
}

struct Failure {
    layer: GateLayerKind,
    name: String,
    fault: CheckFault,
    output: Option<String>,
    end: Option<GateOutput>,
}

/// How one check ended.
struct Checked {
    check: GateCheck,
    fault: Option<CheckFault>,
    output: Option<String>,
    end: Option<GateOutput>,
    /// svapna killed its job (R1).
    killed: bool,
    settled: bool,
}

impl Loop {
    /// Everything of O3 before the close.
    pub(super) async fn gate(
        &mut self,
        call: &TurnCall,
        rest: &[TurnCall],
        begun: &Begun,
    ) -> Result<Gated, Fault> {
        let close = |taken, pass| Ok(Gated::Close(Box::new(Closing { taken, pass })));
        // B2
        if self.workspace.writable != Writable::Yes {
            return close(None, None);
        }
        let before = match self.take_tree().await? {
            Ok(Some(before)) => before,
            Ok(None) => return close(None, None),
            Err(e) => {
                return self
                    .close_failed(call, rest, e, begun)
                    .await
                    .map(Gated::Ended);
            }
        };
        if before.tree.is_start() {
            return close(Some(before.tree), None);
        }
        let view = self.config_view().await?;
        let (ProjectConfigState::Ok, Some(config)) = (view.state, view.current) else {
            return self.held(call, rest, begun).await.map(Gated::Ended);
        };
        if config.test.is_empty()
            && config.constraint.is_empty()
            && !gate::completion_will_run(&config.criteria)
        {
            return close(Some(before.tree), None);
        }
        let cancel = Arc::new(CancelToken::new());
        let run = self
            .start_gate(call, &config, view.hash.as_deref(), &before.tree, &cancel)
            .await?;
        let mut going = Running {
            run,
            layers: Vec::new(),
            settled: true,
            cancel,
        };
        let ending = self.run_checks(call, &config, &before, &mut going).await?;
        // M2, M4: the last moment a Mark done can cancel the run.
        if let Some(mark) = self.rec.sink.close_gate(&self.rec.chat_id) {
            gate::drop_verdict(&mut going.layers);
            return self
                .gate_cancelled(call, rest, begun, going, mark)
                .await
                .map(Gated::Ended);
        }
        match ending {
            GateEnding::Passed(passed) => {
                let (tree, pass) = *passed;
                self.end_gate(going.run, GateResult::Passed, going.layers, None, None)
                    .await?;
                close(Some(tree), Some(pass))
            }
            GateEnding::Failed(failure) => {
                self.gate_failed(call, rest, begun, going, failure).await?;
                Ok(Gated::Failed)
            }
            GateEnding::NotDone(reasons) => {
                self.not_done(call, rest, begun, going, &reasons).await?;
                Ok(Gated::Failed)
            }
            GateEnding::Stopped => self
                .gate_stopped(call, rest, begun, going)
                .await
                .map(Gated::Ended),
            GateEnding::NoTree(e) => self
                .tree_failed(call, rest, begun, going, e)
                .await
                .map(Gated::Ended),
        }
    }

    pub(super) fn gate_over(&self, going: &Running) -> bool {
        self.cancel.is_cancelled() || going.cancel.is_cancelled()
    }

    /// B6, D2: `gateStarted`, stored before anything of the run.
    async fn start_gate(
        &mut self,
        call: &TurnCall,
        config: &ProjectConfig,
        hash: Option<&str>,
        tree: &TakenTree,
        cancel: &Arc<CancelToken>,
    ) -> Result<u32, Fault> {
        let run = self.rec.history.gate().next_run(&self.rec.task_id);
        self.rec
            .sink
            .open_gate(&self.rec.chat_id, Arc::clone(cancel));
        let stored = gate::started_fields(
            hash,
            config.gate_retries,
            config.escalation,
            &self.rec.now_rfc3339(),
            &gate::HeldTree {
                id: tree.tree().to_owned(),
                files: u32::try_from(tree.changes.len()).unwrap_or(u32::MAX),
            },
        );
        self.rec
            .put(
                ChatEvent::GateStarted {
                    task_id: self.rec.task_id.clone(),
                    run,
                    call_id: call.call_id.clone(),
                },
                stored,
            )
            .await?;
        Ok(run)
    }

    /// C1, T1 to T4: layers 3 and 4, then the one tree and everything read from it.
    async fn run_checks(
        &mut self,
        call: &TurnCall,
        config: &ProjectConfig,
        before: &Before,
        going: &mut Running,
    ) -> Result<GateEnding, Fault> {
        let layers = [
            (GateLayerKind::Tests, &config.test),
            (GateLayerKind::Constraints, &config.constraint),
        ];
        for (layer, checks) in layers {
            match self.run_layer(call, going, layer, checks).await? {
                LayerEnd::Passed | LayerEnd::Denied => {}
                LayerEnd::Stopped => return Ok(GateEnding::Stopped),
                LayerEnd::Failed(failure) => return Ok(GateEnding::Failed(failure)),
            }
        }
        if self.gate_over(going) {
            return Ok(GateEnding::Stopped);
        }
        if !going.settled {
            return Ok(GateEnding::NoTree(unsettled()));
        }
        self.clear_locks().await?;
        let after = match self.take_tree().await? {
            Ok(Some(after)) => after,
            Ok(None) => {
                return Ok(GateEnding::NoTree(CloseError::Workspace(
                    WorkspaceError::Git("the chat's clone is no longer ready".to_owned()),
                )));
            }
            Err(CloseError::Workspace(WorkspaceError::Cancelled)) => {
                return Ok(GateEnding::Stopped);
            }
            Err(e) => return Ok(GateEnding::NoTree(e)),
        };
        if self.gate_over(going) {
            return Ok(GateEnding::Stopped);
        }
        let pass = match self.judge_tree(config, before, &after, going).await? {
            Ok(pass) => pass,
            Err(e) => return Ok(GateEnding::NoTree(e)),
        };
        if self.gate_over(going) {
            return Ok(GateEnding::Stopped);
        }
        Ok(
            match self
                .ask_completion(config, &after.tree, &pass, going)
                .await?
            {
                Asked::Passed => GateEnding::Passed(Box::new((after.tree, pass))),
                Asked::NotDone(reasons) => GateEnding::NotDone(reasons),
                Asked::Stopped => GateEnding::Stopped,
            },
        )
    }

    /// C1: a layer's checks in config order, up to the first that fails or is denied.
    async fn run_layer(
        &mut self,
        call: &TurnCall,
        going: &mut Running,
        layer: GateLayerKind,
        checks: &[ProjectCheck],
    ) -> Result<LayerEnd, Fault> {
        let mut done: Vec<GateCheck> = Vec::new();
        for (i, check) in checks.iter().enumerate() {
            if self.gate_over(going) {
                if !done.is_empty() {
                    going.layers.push(gate::layer_of(layer, done, true));
                }
                return Ok(LayerEnd::Stopped);
            }
            self.rec
                .put(
                    ChatEvent::GateProgress {
                        task_id: self.rec.task_id.clone(),
                        run: going.run,
                        layer,
                        name: Some(check.name.clone()),
                        index: u32::try_from(i + 1).ok(),
                        count: u32::try_from(checks.len()).ok(),
                    },
                    Map::new(),
                )
                .await?;
            let cleared = self.clear_check(call, layer, check, &going.cancel).await?;
            let ran = match cleared {
                Cleared::Run { held, login_off } => {
                    self.run_one(going, check, held, login_off).await?
                }
                Cleared::CouldNotStart(fault) => Err(fault),
                Cleared::Stopped => Ok(CheckRun::never_started()),
                Cleared::Denied => {
                    going.layers.push(gate::denied_layer(layer, done));
                    return Ok(LayerEnd::Denied);
                }
            };
            self.log_check(going.run, layer, &check.name, ran.as_ref().ok())
                .await;
            let checked = checked(&check.name, time_limit(check), ran);
            going.settled &= checked.settled;
            if checked.killed && checked.settled {
                self.clear_locks().await?;
            }
            let stopped = checked.check.result == GateCheckResult::Stopped;
            done.push(checked.check);
            if stopped {
                going.layers.push(gate::layer_of(layer, done, true));
                return Ok(LayerEnd::Stopped);
            }
            if let Some(fault) = checked.fault {
                going.layers.push(gate::layer_of(layer, done, false));
                return Ok(LayerEnd::Failed(Failure {
                    layer,
                    name: check.name.clone(),
                    fault,
                    output: checked.output,
                    end: checked.end,
                }));
            }
        }
        if !done.is_empty() {
            going.layers.push(gate::layer_of(layer, done, false));
        }
        Ok(LayerEnd::Passed)
    }

    /// C2 to C6: one check through P2.3's runner, its run files held until it ends (U2).
    async fn run_one(
        &self,
        going: &Running,
        check: &ProjectCheck,
        held: Vec<RunFile>,
        login_off: bool,
    ) -> Result<Result<CheckRun, StartFault>, Fault> {
        let services = Arc::clone(&self.services);
        let root = self.workspace.root.clone();
        let user_stop = self.stop_check();
        let marked_done = Arc::clone(&going.cancel);
        let stop = move || user_stop() || marked_done.is_cancelled();
        let folder = gate::folder_rel(&check.folder);
        let command = check.command.clone();
        let seconds = time_limit(check).saturating_mul(60);
        let project = self.workspace.project_id.clone();
        blocking(move || {
            let _held = held;
            if !gate::folder_usable(&root, &folder) {
                return Err(gate::folder_fault(&folder));
            }
            let keys = (services.held_keys)();
            let also_hidden = services.values_to_hide(&project);
            let request = RunRequest {
                command: &command,
                shell: &services.shell,
                workspace: &root,
                start_folder: &folder,
                timeout: Timeout {
                    requested_seconds: Some(seconds),
                    default_seconds: u32::try_from(seconds).unwrap_or(u32::MAX),
                    max_seconds: u32::try_from(seconds).unwrap_or(u32::MAX),
                },
                held_keys: keys
                    .as_deref()
                    .map_or(HeldKeys::Unreadable, HeldKeys::Known),
                agent_job: &services.agent_job,
                stop: &stop,
                git_login_off: login_off,
                also_hidden: &also_hidden,
            };
            shell::run_check(&request).map_err(|e| {
                tracing::warn!(error = %e, "a project check could not start");
                StartFault::of(&e, &folder)
            })
        })
        .await
        .ok_or(Fault)
    }

    /// C10; never the command (N12).
    async fn log_check(&self, run: u32, layer: GateLayerKind, name: &str, ran: Option<&CheckRun>) {
        let shell = match self.services.shell.kind {
            ShellKind::Bash => "bash",
            ShellKind::Powershell => "powershell",
        };
        self.rec
            .log(json!({
                "type": gate::GATE_CHECK_TYPE,
                "taskId": self.rec.task_id,
                "run": run,
                "layer": layer,
                "name": name,
                "outcome": ran.map_or(GateCheckResult::CouldNotStart, outcome_of),
                "exitCode": ran.and_then(|r| r.exit_code),
                "timedOut": ran.is_some_and(|r| r.timed_out),
                "stopped": ran.is_some_and(|r| r.stopped),
                "leftoversStopped": ran.is_some_and(|r| r.leftovers_stopped),
                "shell": shell,
                "durationMs": ran.map_or(0, duration_ms),
                "output": ran.map_or("", |r| r.log_text.as_str()),
            }))
            .await;
    }

    /// T3, W1, W4: everything the close records of T1.
    async fn judge_tree(
        &self,
        config: &ProjectConfig,
        before: &Before,
        after: &Before,
        going: &Running,
    ) -> Result<Result<GatePass, CloseError>, Fault> {
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let task_id = self.rec.task_id.clone();
        let env = self.services.workspace_env.clone();
        let services = Arc::clone(&self.services);
        let project = self.workspace.project_id.clone();
        let root = self.workspace.root.clone();
        let home = self.home.clone();
        let config = config.clone();
        let (first, last) = (before.tree.clone(), after.tree.clone());
        let start = after.start.clone();
        let layers = going.layers.clone();
        let run = going.run;
        blocking(move || {
            let changed_by_checks: Vec<GateChange> =
                workspace::changed_between(&env, &store, &chat, &first, &last)?
                    .iter()
                    .map(gate::change_wire)
                    .collect();
            // Z8: the read comes first, so an edit it finds is in the records too.
            let now = services.project_configs.view(&project);
            let facts = ConfigFacts::of(&store.read_tasks(&chat)?, &task_id);
            let guard = gate::guard(&SurfaceInput {
                engine: &services.engine,
                shell: &services.shell,
                root: &root,
                home: &home,
                profile: &services.profile,
                config: &config,
                changes: &last.changes,
                edits: facts.edits(now.hash.as_deref(), now.state),
            });
            let files = match start.as_deref() {
                Some(commit) => workspace::files_at(&env, &store, &chat, commit)?,
                None => Vec::new(),
            };
            let input = CompletionInput {
                tree: last.tree(),
                start_commit: start.as_deref(),
                guard: guard.as_ref(),
                layers: &layers,
            };
            if let Some(seam) = &services.gate.completion_input {
                seam(&input);
            }
            Ok(GatePass {
                run,
                changed_by_checks,
                test_files_at_start: gate::test_files_at_start(&config, &files),
                guard,
            })
        })
        .await
        .ok_or(Fault)
    }

    /// D3: the run's one `gateFinished`.
    async fn end_gate(
        &mut self,
        run: u32,
        result: GateResult,
        layers: Vec<GateLayer>,
        failed: Option<GateFailed>,
        failed_output: Option<GateOutput>,
    ) -> Result<(), Fault> {
        self.rec
            .put(
                ChatEvent::GateFinished {
                    task_id: self.rec.task_id.clone(),
                    run,
                    result,
                    layers,
                    failed,
                    failed_output,
                },
                Map::new(),
            )
            .await
            .map(|_| ())
    }

    /// F1 to F4.
    async fn gate_failed(
        &mut self,
        call: &TurnCall,
        rest: &[TurnCall],
        begun: &Begun,
        going: Running,
        failure: Failure,
    ) -> Result<(), Fault> {
        let failed = GateFailed {
            layer: failure.layer,
            name: Some(failure.name.clone()),
        };
        self.end_gate(
            going.run,
            GateResult::Failed,
            going.layers,
            Some(failed),
            failure.end,
        )
        .await?;
        let text = gate::failed_text(
            failure.layer,
            &failure.name,
            &failure.fault,
            failure.output.as_deref(),
        );
        let display = gate::failed_display(&failure.name);
        let stored = gate::mark_field(gate::MARK_FAILED);
        self.refuse(call, rest, begun, text, display, stored).await
    }

    /// O5 H2: layer 5's `notDone` fails the run like a check, its reasons in place of an output.
    async fn not_done(
        &mut self,
        call: &TurnCall,
        rest: &[TurnCall],
        begun: &Begun,
        going: Running,
        reasons: &str,
    ) -> Result<(), Fault> {
        let failed = GateFailed {
            layer: GateLayerKind::Completion,
            name: None,
        };
        self.end_gate(
            going.run,
            GateResult::Failed,
            going.layers,
            Some(failed),
            None,
        )
        .await?;
        self.refuse(
            call,
            rest,
            begun,
            gate::completion_failed_text(reasons),
            gate::COMPLETION_DISPLAY.to_owned(),
            gate::completion_failed_fields(reasons),
        )
        .await
    }

    /// B4: the run ends `waiting` on the project's settings.
    async fn held(
        &mut self,
        call: &TurnCall,
        rest: &[TurnCall],
        begun: &Begun,
    ) -> Result<RunOutcome, Fault> {
        self.refuse(
            call,
            rest,
            begun,
            gate::HELD.to_owned(),
            gate::HELD_DISPLAY.to_owned(),
            gate::mark_field(gate::MARK_HELD),
        )
        .await?;
        if !self.rec.task_state(TaskRunState::Waiting, None).await? {
            return self.rec.user_stopped().await;
        }
        Ok(RunOutcome::Waiting)
    }

    /// A gate `error` for `finish_task`, its stored-only fields, and `notRun` for the calls after it (F3).
    async fn refuse(
        &mut self,
        call: &TurnCall,
        rest: &[TurnCall],
        begun: &Begun,
        text: String,
        display: String,
        stored: Map<String, Value>,
    ) -> Result<(), Fault> {
        self.log_finish(call, ToolResultOutcome::Error, &text, begun)
            .await;
        self.rec
            .result_with(
                call,
                ToolResultOutcome::Error,
                &ToolOutcome::Error { message: text },
                display,
                (stored, None),
            )
            .await?;
        self.not_run_finishing(rest).await
    }

    /// R1: the run stopped, the task open, no retry counted.
    async fn gate_stopped(
        &mut self,
        call: &TurnCall,
        rest: &[TurnCall],
        begun: &Begun,
        going: Running,
    ) -> Result<RunOutcome, Fault> {
        self.end_gate(going.run, GateResult::Stopped, going.layers, None, None)
            .await?;
        self.log_finish(call, ToolResultOutcome::Error, INTERRUPTED, begun)
            .await;
        self.rec
            .result(
                call,
                ToolResultOutcome::Error,
                &ToolOutcome::Error {
                    message: INTERRUPTED.to_owned(),
                },
                format!("{FINISH_TASK}: interrupted"),
            )
            .await?;
        self.user_stop(rest).await
    }

    /// M2: the checks are cancelled, `finish_task` is answered, then the task closes as Mark done closes it.
    async fn gate_cancelled(
        &mut self,
        call: &TurnCall,
        rest: &[TurnCall],
        begun: &Begun,
        going: Running,
        mark: MarkDone,
    ) -> Result<RunOutcome, Fault> {
        self.end_gate(going.run, GateResult::Cancelled, going.layers, None, None)
            .await?;
        self.log_finish(call, ToolResultOutcome::Ok, gate::CANCELLED, begun)
            .await;
        self.rec
            .put(
                ChatEvent::ToolResult {
                    call_id: call.call_id.clone(),
                    name: call.name.clone(),
                    outcome: ToolResultOutcome::Ok,
                    display: gate::CANCELLED_DISPLAY.to_owned(),
                    outside: None,
                },
                crate::repair::cancelled_fields(),
            )
            .await?;
        self.not_run_finishing(rest).await?;
        let kind = CloseKind {
            by: TaskClosedBy::User,
            closed_as: TaskClosedAs::Done,
        };
        let closed = if going.settled {
            self.clear_locks().await?;
            self.commit(task::commit_message(kind, None), None).await?
        } else {
            Err(unsettled())
        };
        let done = match closed {
            Ok(done) => done,
            Err(CloseError::Workspace(WorkspaceError::Cancelled)) => {
                let outcome = self.user_stop(&[]).await;
                let _ = mark.reply.send(Err(MarkDoneFault::Quit));
                return outcome;
            }
            Err(e) => {
                let e = self.workspace_error(e)?;
                let reason = e.to_string();
                let outcome = self
                    .rec
                    .stop(StopReason::CommitFailed, copy::commit_failed(&reason))
                    .await;
                let _ = mark.reply.send(Err(MarkDoneFault::Commit(reason)));
                return outcome;
            }
        };
        self.store_finished(kind, None, &done, None, Some(call))
            .await?;
        let note = task::user_action_note(&self.rec.task_id, TaskRunState::Finished);
        self.rec.finished_with_note(note).await?;
        let _ = mark.reply.send(Ok(TaskActionResult {
            task_id: self.rec.task_id.clone(),
            commit: done.commit,
        }));
        Ok(RunOutcome::Finished)
    }

    /// The workspace's failure, a damaged clone announced; a store failure ends the run with no record.
    pub(super) fn workspace_error(&self, e: CloseError) -> Result<WorkspaceError, Fault> {
        let e = match e {
            CloseError::Workspace(e) => e,
            CloseError::Store(e) => {
                tracing::error!(chat = %self.rec.chat_id, error = %e, "the close could not read svapna's records; the run stops");
                return Err(Fault);
            }
        };
        if let WorkspaceError::Damaged { record, .. } = &e {
            self.rec.sink.workspace_changed(&self.rec.chat_id, record);
        }
        Ok(e)
    }

    /// T1, D3: the tree could not be taken, so the run is cut off and nothing is counted.
    async fn tree_failed(
        &mut self,
        call: &TurnCall,
        rest: &[TurnCall],
        begun: &Begun,
        going: Running,
        e: CloseError,
    ) -> Result<RunOutcome, Fault> {
        tracing::warn!(chat = %self.rec.chat_id, run = going.run, error = %e, "the gate run was cut off with no tree to commit");
        self.end_gate(going.run, GateResult::CutOff, Vec::new(), None, None)
            .await?;
        self.close_failed(call, rest, e, begun).await
    }

    /// P2.5 C5 and C6: a close that could not commit, or that a Stop cancelled first.
    pub(super) async fn close_failed(
        &mut self,
        call: &TurnCall,
        rest: &[TurnCall],
        e: CloseError,
        begun: &Begun,
    ) -> Result<RunOutcome, Fault> {
        if matches!(e, CloseError::Workspace(WorkspaceError::Cancelled)) {
            let mut cut: Vec<TurnCall> = vec![call.clone()];
            cut.extend(rest.iter().cloned());
            return self.user_stop(&cut).await;
        }
        let reason = self.workspace_error(e)?.to_string();
        let text = finish_task::commit_failed_text(&reason);
        self.log_finish(call, ToolResultOutcome::Error, &text, begun)
            .await;
        self.rec
            .result(
                call,
                ToolResultOutcome::Error,
                &ToolOutcome::Error { message: text },
                format!("{FINISH_TASK}: failed"),
            )
            .await?;
        self.not_run_finishing(rest).await?;
        self.rec
            .stop(StopReason::CommitFailed, copy::commit_failed(&reason))
            .await
    }

    pub(super) async fn not_run_finishing(&mut self, rest: &[TurnCall]) -> Result<(), Fault> {
        for later in rest {
            self.rec
                .not_run(later, finish_task::NOT_RUN_FINISHING.to_owned())
                .await?;
        }
        Ok(())
    }

    /// B3, T1: the work tree in svapna's kept index.
    pub(super) async fn take_tree(&self) -> Result<Result<Option<Before>, CloseError>, Fault> {
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let task_id = self.rec.task_id.clone();
        let env = self.services.workspace_env.clone();
        let cancel = Arc::clone(&self.cancel);
        blocking(move || {
            task::take_tree(&env, &store, &chat, &task_id, Some(&cancel))
                .map(|taken| taken.map(|(start, tree)| Before { start, tree }))
        })
        .await
        .ok_or(Fault)
    }

    /// B4, B6: the config, with the task's baseline when its records have none (Z10).
    async fn config_view(&self) -> Result<crate::ProjectConfigView, Fault> {
        let services = Arc::clone(&self.services);
        let project = self.workspace.project_id.clone();
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let task_id = self.rec.task_id.clone();
        let at = self.rec.now_rfc3339();
        blocking(move || {
            let view = services.project_configs.view(&project);
            let baseline = store.read_tasks(&chat).and_then(|tasks| {
                if ConfigFacts::of(&tasks, &task_id).expected.is_some() {
                    return Ok(());
                }
                store.append_task(
                    &chat,
                    &gate::baseline_record(&task_id, &at, view.hash.as_deref(), view.state),
                )
            });
            if let Err(e) = baseline {
                tracing::warn!(chat = %chat, error = %e, "the task's config baseline could not be stored");
            }
            view
        })
        .await
        .ok_or(Fault)
    }

    /// R1: a lock that stays makes the next tree or commit fail, which is reported there.
    async fn clear_locks(&self) -> Result<(), Fault> {
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let env = self.services.workspace_env.clone();
        let cleared = blocking(move || workspace::clear_stale_locks(&env, &store, &chat))
            .await
            .ok_or(Fault)?;
        if let Err(e) = cleared {
            tracing::warn!(chat = %self.rec.chat_id, error = %e, "stale git locks could not be cleared");
        }
        Ok(())
    }
}

fn unsettled() -> CloseError {
    CloseError::Workspace(WorkspaceError::Git(
        "a check's processes could not be stopped".to_owned(),
    ))
}

/// C5, in minutes.
fn time_limit(check: &ProjectCheck) -> u64 {
    u64::try_from(check.timeout_minutes).unwrap_or(1).max(1)
}

fn duration_ms(ran: &CheckRun) -> u64 {
    u64::try_from(ran.duration.as_millis()).unwrap_or(u64::MAX)
}

fn outcome_of(ran: &CheckRun) -> GateCheckResult {
    if ran.stopped {
        GateCheckResult::Stopped
    } else if ran.timed_out {
        GateCheckResult::TimedOut
    } else if ran.exit_code == Some(0) {
        GateCheckResult::Passed
    } else {
        GateCheckResult::Failed
    }
}

fn checked(name: &str, minutes: u64, ran: Result<CheckRun, StartFault>) -> Checked {
    let ran = match ran {
        Ok(ran) => ran,
        Err(fault) => {
            return Checked {
                check: GateCheck {
                    name: name.to_owned(),
                    result: GateCheckResult::CouldNotStart,
                    exit_code: None,
                    duration_ms: 0,
                },
                fault: Some(CheckFault::CouldNotStart(fault)),
                output: None,
                end: None,
                killed: false,
                settled: true,
            };
        }
    };
    let result = outcome_of(&ran);
    Checked {
        fault: match result {
            GateCheckResult::TimedOut => Some(CheckFault::TimedOut { minutes }),
            GateCheckResult::Failed => Some(CheckFault::Exit(ran.exit_code.unwrap_or(-1))),
            _ => None,
        },
        check: GateCheck {
            name: name.to_owned(),
            result,
            exit_code: ran.exit_code,
            duration_ms: duration_ms(&ran),
        },
        killed: ran.stopped || ran.timed_out || ran.leftovers_stopped,
        settled: ran.job_empty,
        output: Some(ran.output),
        end: ran.end,
    }
}
