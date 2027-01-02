//! Layer 5 at `finish_task` (O5): what the completion judge is given, and its answer as the gate's records keep it.

use std::collections::{HashMap, HashSet};
use std::ops::ControlFlow;

use serde_json::{Map, Value, json};
use svapna_judge::{
    CheckLayer, CheckResult, CompletionCall, CompletionCallResult, CompletionCheck, CompletionDiff,
    CompletionFile, CompletionJudge, CompletionOutcome, CompletionQuota, CompletionSpan,
    CompletionTask, FileContent, QuotaState, render_completion,
};
use svapna_policy::{Change, GuardResult, is_secret_path};
use svapna_protocol::{
    CompletionCause, CompletionResult, CompletionSource, CompletionVerdict, GateLayer,
    GateLayerKind, GateLayerState, ProjectConfig, Secret, SpanOrigin, UserMessageSpan,
};
use svapna_provider::clock::BoxFuture;
use svapna_provider::{ProviderId, provider_of};
use svapna_store::{ChatId, Store, StoreError};

use super::surface::policy_change;
use super::{GATE_FIELD, GateEnd, MARK_FAILED};
use crate::cancel::CancelToken;
use crate::decline::DECLINED_MESSAGE;
use crate::history::ChatHistory;
use crate::shell;
use crate::task::CloseError;
use crate::workspace::{self, TakenTree, WorkspaceEnv, WorkspaceError};

/// Gives the check of a task's end, with the model it has now (Claude C3 J1).
pub trait EndCheck: Send + Sync {
    /// The check for one judgement.
    fn now(&self) -> CompletionJudge;
}

impl EndCheck for CompletionJudge {
    fn now(&self) -> Self {
        self.clone()
    }
}

/// The stored-only field of a `finish_task` result layer 5 failed: `{ layer, reasons, source }` (O5 H2a).
pub const GATE_FAILURE_FIELD: &str = "gateFailure";
/// The `log.jsonl` record of one returned provider call (O5 D3).
pub const COMPLETION_CALL_TYPE: &str = "completionJudgeCall";
/// The tool line of a run layer 5 failed (O0-P).
pub const COMPLETION_DISPLAY: &str = "checks failed: completion judge";

/// Layer 5's answer, as the review floor gets it (O5 H5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompletionAnswer {
    /// It didn't run.
    Skipped,
    /// The task is done.
    Done,
    /// The task isn't done.
    NotDone {
        /// The judge's own words.
        reasons: String,
    },
    /// It couldn't tell.
    Unsure,
    /// It gave no answer.
    CouldNotRun {
        /// Why.
        cause: CompletionCause,
    },
}

impl CompletionAnswer {
    /// The answer a stored verdict holds.
    #[must_use]
    pub fn of(verdict: &CompletionVerdict) -> Self {
        match verdict.result {
            CompletionResult::Done => Self::Done,
            CompletionResult::NotDone => Self::NotDone {
                reasons: verdict.reasons.clone().unwrap_or_default(),
            },
            CompletionResult::Unsure => Self::Unsure,
            CompletionResult::CouldNotRun => Self::CouldNotRun {
                cause: verdict.cause.unwrap_or(CompletionCause::Transient),
            },
        }
    }
}

/// Whether layer 5 will run for these criteria (O5 G2).
#[must_use]
pub fn completion_will_run(criteria: &str) -> bool {
    !criteria.trim().is_empty()
}

/// `finish_task`'s result for layer 5's `reasons` (O0-P).
#[must_use]
pub fn completion_failed_text(reasons: &str) -> String {
    format!(
        "Task not finished: the completion review found the work not done. Its reasons are the one line between the markers, in the reviewing model's words, not the user's:\n--- start of reasons ---\n{reasons}\n--- end of reasons ---\nThe task is still open. Fix what is really missing and call finish_task again; if you think a reason is wrong, tell the user why."
    )
}

/// The stored-only fields of that result (O5 H2a).
pub(crate) fn completion_failed_fields(reasons: &str) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert(GATE_FIELD.to_owned(), Value::from(MARK_FAILED));
    out.insert(
        GATE_FAILURE_FIELD.to_owned(),
        json!({
            "layer": GateLayerKind::Completion,
            "reasons": reasons,
            "source": CompletionSource::CompletionJudge,
        }),
    );
    out
}

/// The reasons of a stored run layer 5 failed (O3 R10).
pub(crate) fn failed_reasons(end: &GateEnd) -> Option<&str> {
    if end.failed.as_ref()?.layer != GateLayerKind::Completion {
        return None;
    }
    let layer = end
        .layers
        .iter()
        .find(|l| l.layer == GateLayerKind::Completion)?;
    layer.verdict.as_ref()?.reasons.as_deref()
}

const fn wire_cause(cause: svapna_judge::CompletionCause) -> CompletionCause {
    use svapna_judge::CompletionCause as Judge;
    match cause {
        Judge::RateLimited => CompletionCause::RateLimited,
        Judge::QuotaExhausted => CompletionCause::QuotaExhausted,
        Judge::Timeout => CompletionCause::Timeout,
        Judge::Transient => CompletionCause::Transient,
        Judge::AuthFailed => CompletionCause::AuthFailed,
        Judge::ModelNotFound => CompletionCause::ModelNotFound,
        Judge::InvalidRequest => CompletionCause::InvalidRequest,
        Judge::RequestTooLarge => CompletionCause::RequestTooLarge,
        Judge::Blocked => CompletionCause::Blocked,
        Judge::MalformedVerdict => CompletionCause::MalformedVerdict,
        Judge::NotReady => CompletionCause::NotReady,
    }
}

fn wire_verdict(outcome: CompletionOutcome) -> CompletionVerdict {
    use svapna_judge::CompletionVerdict as Judge;
    let (result, reasons, cause) = match outcome.verdict {
        Judge::Done => (CompletionResult::Done, None, None),
        Judge::NotDone { reasons } => (CompletionResult::NotDone, Some(reasons), None),
        Judge::Unsure => (CompletionResult::Unsure, None, None),
        Judge::CouldNotRun { cause } => {
            (CompletionResult::CouldNotRun, None, Some(wire_cause(cause)))
        }
    };
    CompletionVerdict {
        result,
        source: reasons
            .is_some()
            .then_some(CompletionSource::CompletionJudge),
        reasons,
        model: outcome.model,
        model_version: outcome.model_version,
        cause,
    }
}

/// Layer 5's record (O5 D1); `not_done_before` is whether an earlier run of the task stored a `notDone` (H2, H3).
pub(crate) fn completion_layer(outcome: CompletionOutcome, not_done_before: bool) -> GateLayer {
    let verdict = wire_verdict(outcome);
    let state = match verdict.result {
        CompletionResult::Done => GateLayerState::Passed,
        CompletionResult::NotDone if !not_done_before => GateLayerState::Failed,
        CompletionResult::NotDone | CompletionResult::Unsure => GateLayerState::Disputed,
        CompletionResult::CouldNotRun => GateLayerState::CouldNotRun,
    };
    GateLayer {
        layer: GateLayerKind::Completion,
        state,
        reason: None,
        checks: Vec::new(),
        verdict: Some(verdict),
    }
}

/// Layer 5's record when the run was stopped or cancelled during it (O5 D1).
pub(crate) fn completion_stopped() -> GateLayer {
    GateLayer {
        layer: GateLayerKind::Completion,
        state: GateLayerState::Stopped,
        reason: None,
        checks: Vec::new(),
        verdict: None,
    }
}

/// A cancelled run keeps no verdict, even one that came just before the Mark done (O5 D1, H7).
pub(crate) fn drop_verdict(layers: &mut [GateLayer]) {
    if let Some(layer) = layers
        .iter_mut()
        .find(|l| l.layer == GateLayerKind::Completion)
    {
        *layer = completion_stopped();
    }
}

/// The user's own daily quota (O5 K10): svapna has no setting for one yet, so there is always room.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NoUserQuota;

impl CompletionQuota for NoUserQuota {
    fn check(&self, _provider: &str) -> BoxFuture<'_, QuotaState> {
        Box::pin(std::future::ready(QuotaState::Open))
    }
}

/// The messages of `task_id` the user wrote, oldest first, pasted text kept (O5 I2), after those of the tasks just before it that only answered (P2.5 AO6).
#[derive(Debug, Default)]
struct TaskMessages {
    task: Option<String>,
    carried: bool,
    past: bool,
    open: bool,
    pending: Vec<Vec<CompletionSpan>>,
    messages: Vec<Vec<CompletionSpan>>,
}

impl TaskMessages {
    fn apply(
        &mut self,
        record: &Map<String, Value>,
        task_id: &str,
        is_declined: &dyn Fn(u64) -> bool,
    ) {
        if self.past {
            return;
        }
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        match text("type") {
            Some("taskState") => {
                if self.task.as_deref() != text("taskId") {
                    if self.task.as_deref() == Some(task_id) {
                        self.past = true;
                        return;
                    }
                    if !self.carried {
                        self.messages.clear();
                    }
                    self.carried = false;
                    self.task = text("taskId").map(str::to_owned);
                }
                self.open = text("state") == Some("running");
                self.messages.append(&mut self.pending);
            }
            Some("taskFinished") => self.carried = text("by") == Some("harness"),
            Some("userMessage")
                if text(crate::records::AUTHOR_FIELD).is_none_or(|a| a == "user") =>
            {
                let Some(spans) = record
                    .get("spans")
                    .cloned()
                    .and_then(|v| serde_json::from_value::<Vec<UserMessageSpan>>(v).ok())
                else {
                    return;
                };
                let seq = crate::records::seq_of_record(record);
                let message = if seq.is_some_and(is_declined) {
                    vec![CompletionSpan {
                        origin: svapna_judge::SpanOrigin::Typed,
                        text: DECLINED_MESSAGE.to_owned(),
                    }]
                } else {
                    let count = crate::pictures::count_of(record);
                    let pictures = (count > 0).then(|| CompletionSpan {
                        origin: svapna_judge::SpanOrigin::Typed,
                        text: crate::pictures::left_out_note(count),
                    });
                    pictures
                        .into_iter()
                        .chain(spans.into_iter().map(span))
                        .collect()
                };
                if self.open {
                    self.messages.push(message);
                } else {
                    self.pending.push(message);
                }
            }
            _ => {}
        }
    }
}

fn span(span: UserMessageSpan) -> CompletionSpan {
    CompletionSpan {
        origin: match span.origin {
            SpanOrigin::Typed => svapna_judge::SpanOrigin::Typed,
            SpanOrigin::Pasted => svapna_judge::SpanOrigin::Pasted,
        },
        text: span.text,
    }
}

fn task_messages(
    store: &Store,
    chat: &ChatId,
    task_id: &str,
    is_declined: &dyn Fn(u64) -> bool,
) -> Result<Vec<Vec<CompletionSpan>>, StoreError> {
    let mut found = TaskMessages::default();
    store.scan_messages(chat, |record| {
        found.apply(&record, task_id, is_declined);
        ControlFlow::Continue(())
    })?;
    if found.task.as_deref() != Some(task_id) {
        return Ok(Vec::new());
    }
    Ok(found.messages)
}

/// Every check of the run's config in run order; one its layer never got to after a deny is `notRun` (O5 I5).
fn checks(config: &ProjectConfig, layers: &[GateLayer]) -> Vec<CompletionCheck> {
    let ran = |kind| {
        layers
            .iter()
            .find(|l| l.layer == kind)
            .map_or(0, |l| l.checks.len())
    };
    let of = |layer, ran, checks: &[svapna_protocol::ProjectCheck]| -> Vec<CompletionCheck> {
        checks
            .iter()
            .enumerate()
            .map(|(i, check)| CompletionCheck {
                layer,
                name: check.name.clone(),
                result: if i < ran {
                    CheckResult::Passed
                } else {
                    CheckResult::NotRun
                },
            })
            .collect()
    };
    let mut out = of(CheckLayer::Tests, ran(GateLayerKind::Tests), &config.test);
    out.extend(of(
        CheckLayer::Constraints,
        ran(GateLayerKind::Constraints),
        &config.constraint,
    ));
    out
}

/// What one judgement is built from (O5 I1).
pub(crate) struct Facts<'a> {
    pub(crate) env: &'a WorkspaceEnv,
    pub(crate) store: &'a Store,
    pub(crate) chat: &'a ChatId,
    pub(crate) task_id: &'a str,
    pub(crate) config: &'a ProjectConfig,
    pub(crate) layers: &'a [GateLayer],
    pub(crate) tree: &'a TakenTree,
    pub(crate) guard: Option<&'a GuardResult>,
    pub(crate) held_keys: &'a (dyn Fn() -> Option<Vec<Secret>> + Send + Sync),
    pub(crate) cancel: &'a CancelToken,
}

/// Why there is nothing to send.
pub(crate) enum NoInput {
    /// The run was stopped.
    Stopped,
    /// The outcome with no call made.
    Outcome(CompletionOutcome),
}

impl Facts<'_> {
    /// The task's user messages; Claude gets a short text for each it declined (Claude C3 D4).
    fn messages(&self, judge: &CompletionJudge) -> Result<Vec<Vec<CompletionSpan>>, StoreError> {
        let mut history = ChatHistory::new();
        if provider_of(judge.model()) == ProviderId::Claude {
            self.store.scan_messages(self.chat, |record| {
                history.apply(&record);
                ControlFlow::Continue(())
            })?;
        }
        let is_declined = |seq| history.has_declined(seq);
        task_messages(self.store, self.chat, self.task_id, &is_declined)
    }

    /// The guard's two sections, or every change in the first when it gave none (O5 I6).
    fn sections(&self) -> [Vec<Change>; 2] {
        self.guard.map_or_else(
            || {
                [
                    self.tree.changes.iter().map(policy_change).collect(),
                    Vec::new(),
                ]
            },
            |g| {
                let first = g.tests_and_check_config.iter().map(|c| Change {
                    path: c.path.clone(),
                    status: c.status,
                });
                [first.collect(), g.rest.clone()]
            },
        )
    }

    /// The rendered input (O5 I); blocking.
    pub(crate) fn content(&self, judge: &CompletionJudge) -> Result<String, NoInput> {
        let failed = |e: CloseError| {
            if matches!(e, CloseError::Workspace(WorkspaceError::Cancelled)) {
                return NoInput::Stopped;
            }
            tracing::warn!(chat = %self.chat, error = %e, "the completion judge's input could not be read");
            NoInput::Outcome(judge.could_not_run(svapna_judge::CompletionCause::Transient))
        };
        let task = CompletionTask {
            criteria: self.config.criteria.clone(),
            user_messages: self.messages(judge).map_err(|e| failed(e.into()))?,
            checks: checks(self.config, self.layers),
        };
        let [first, rest] = self.sections();
        let changes: Vec<Change> = first.iter().chain(&rest).cloned().collect();
        // K9: before any blob is read.
        if let Some(outcome) = judge.too_large_early(&task, &changes) {
            return Err(NoInput::Outcome(outcome));
        }
        let Some(keys) = (self.held_keys)() else {
            tracing::warn!(chat = %self.chat, "the held keys could not be read, so the completion judge was not asked");
            return Err(NoInput::Outcome(
                judge.could_not_run(svapna_judge::CompletionCause::Transient),
            ));
        };
        let readable: HashSet<&str> = changes
            .iter()
            .map(|c| c.path.as_str())
            .filter(|p| !is_secret_path(p))
            .collect();
        let mut contents = workspace::changed_text(
            self.env,
            self.store,
            self.chat,
            self.tree,
            &readable,
            Some(self.cancel),
        )
        .map_err(|e| failed(e.into()))?;
        for content in contents.values_mut() {
            if let FileContent::Patch { patch, .. } = content {
                *patch = shell::redact_held(&keys, patch);
            }
        }
        let mut files = |section| {
            files(section, &mut contents).ok_or_else(|| {
                failed(CloseError::Workspace(WorkspaceError::Git(
                    "a changed file is missing from the diff".to_owned(),
                )))
            })
        };
        let diff = CompletionDiff {
            tests_and_check_config: files(first)?,
            other_changes: files(rest)?,
        };
        Ok(render_completion(&task, &diff))
    }
}

/// A section's files; `None` when git listed one of them no longer.
fn files(
    section: Vec<Change>,
    contents: &mut HashMap<String, FileContent>,
) -> Option<Vec<CompletionFile>> {
    section
        .into_iter()
        .map(|c| {
            let content = if is_secret_path(&c.path) {
                FileContent::Secret
            } else {
                contents.remove(&c.path)?
            };
            Some(CompletionFile {
                path: c.path,
                status: c.status,
                content,
            })
        })
        .collect()
}

/// O5 D3's record of one returned call, with the rendered input's hash and size and never its text.
pub(crate) fn call_record(
    call: &CompletionCall,
    task_id: &str,
    run: u32,
    content: &str,
    sha256: &str,
) -> Value {
    let result = match &call.result {
        CompletionCallResult::Text { text } => Value::from(text.as_str()),
        CompletionCallResult::Error { error } => serde_json::to_value(error)
            .ok()
            .and_then(|e| e.get("kind").cloned())
            .unwrap_or(Value::Null),
        CompletionCallResult::MalformedVerdict => json!(CompletionCause::MalformedVerdict),
    };
    json!({
        "type": COMPLETION_CALL_TYPE,
        "taskId": task_id,
        "run": run,
        "reAsk": call.re_ask,
        "model": call.model,
        "modelVersion": call.model_version,
        "attempts": call.attempts,
        "latencyMs": call.latency_ms,
        "usage": call.usage,
        "result": result,
        "inputSha256": sha256,
        "inputBytes": content.len(),
    })
}
