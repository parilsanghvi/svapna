//! An onboarding chat's one run (O7 R, X3): four tools, at most 8 calls, a bounded history, and one proposal that closes the task.

use std::sync::{Arc, PoisonError};

use serde_json::{Map, Value, json};
use svapna_protocol::{
    ChatEvent, HarnessNoteKind, ProjectConfigProposal, StopReason, TaskClosedAs, TaskClosedBy,
    TaskRunState, ToolResultOutcome,
};
use svapna_provider::{ProviderError, ToolDeclaration, ToolOutcome, provider_of};
use svapna_store::{ChatId, ChatState, Store, StoreError};

use super::call::{Done, model_copy};
use super::gate::Begun;
use super::{
    Ending, Fault, Loop, Recorder, RepeatGuard, RunOutcome, TurnCall, append_record, blocking,
    canonical_json, log_state_error,
};
use crate::context::{
    Slots, estimate_history, estimate_text, history_budget, onboarding_listing, onboarding_note,
    system_instruction,
};
use crate::copy;
use crate::gate as gates;
use crate::history::ONBOARDING_LAST_CALL_NOTE;
use crate::records::record_body;
use crate::task::{self, CloseKind};
use crate::tools::{self, PROPOSE_PROJECT_CONFIG, ToolRun, propose};

/// The most model calls the run starts (O7 R5, S12).
pub const MAX_ONBOARDING_CALLS: u32 = 8;

/// The most history tokens a request carries (O7 R6, S12).
pub const MAX_ONBOARDING_HISTORY_TOKENS: u64 = 50_000;

/// How far under the history budget a read's result must leave the next request (O7 R8).
const HISTORY_MARGIN_TOKENS: u64 = 1_000;

/// The `notRun` text of a call after the passing proposal (O7 R9).
pub const NOT_RUN_PROPOSED: &str = "not run: the proposal was already made";

/// The `notRun` text of a read in the last call's turn (O7 R9).
pub const NOT_RUN_LAST_CALL: &str = "not run: this was the onboarding run's last call";

/// The `notRun` text of a read after one that reached the history limit (O7 R8).
pub const NOT_RUN_HISTORY_LIMIT: &str = "not run: the onboarding run's history limit was reached";

/// What a read's result becomes when it doesn't fit (O7 R8).
pub const HISTORY_LIMIT_RESULT: &str = "not shown: this run's history limit is reached, so nothing more can be read. Call propose_project_config now with what you know so far.";

/// The type of the run's closing `log.jsonl` record (O7 E3).
pub const ONBOARDING_ENDED: &str = "onboardingEnded";

/// The close a proposal makes (O7 R9).
const CLOSE: CloseKind = CloseKind {
    by: TaskClosedBy::Agent,
    closed_as: TaskClosedAs::Done,
};

/// An event with its stored-only fields.
pub(crate) type Record = (ChatEvent, Map<String, Value>);

/// What E3 counts.
#[derive(Debug, Default)]
struct Tally {
    calls: u32,
    history_tokens: u64,
}

/// What every request of the run shares.
struct Frame {
    system: String,
    declarations: Vec<ToolDeclaration>,
    budget: u64,
}

/// What a turn's calls came to.
enum TurnEnd {
    Ended(RunOutcome),
    /// No valid proposal; `limited` when a result reached the history limit (R8).
    Open {
        limited: bool,
    },
}

fn last_call_note(task_id: &str) -> ChatEvent {
    ChatEvent::HarnessNote {
        task_id: task_id.to_owned(),
        text: ONBOARDING_LAST_CALL_NOTE.to_owned(),
        kind: Some(HarnessNoteKind::OnboardingLastCall),
    }
}

/// R9's records after the proposal's event, closing the task with nothing committed, and the `tasks.jsonl` mirror stored after `taskFinished`. Blocking.
pub(crate) fn close_records(
    store: &Store,
    chat: &ChatId,
    task_id: &str,
    now: &str,
    gate: &Value,
) -> (Vec<Record>, Map<String, Value>) {
    let start = store
        .read_tasks(chat)
        .ok()
        .and_then(|tasks| task::start_commit_of(&tasks, task_id))
        .flatten();
    let nothing = task::Committed {
        start,
        ..task::Committed::default()
    };
    let mirror = task::finished_mirror(task_id, now, CLOSE, None, &nothing, gate, None);
    let mut stored = Map::new();
    stored.insert(task::MIRROR_FIELD.to_owned(), Value::Object(mirror.clone()));
    let usage = task::task_usage(store, chat, task_id);
    let finished = task::finished_event(task_id, CLOSE, &nothing, None, usage, None, None);
    let state = ChatEvent::TaskState {
        task_id: task_id.to_owned(),
        state: TaskRunState::Finished,
        reason: None,
    };
    (vec![(finished, stored), (state, Map::new())], mirror)
}

impl Recorder {
    /// Stores the records that end a proposed run under one write lock, so no Stop splits them (O7 R9); false when a Stop was accepted first and nothing was stored.
    async fn put_close(
        &mut self,
        events: Vec<Record>,
        mirror: Map<String, Value>,
    ) -> Result<bool, Fault> {
        let store = Arc::clone(&self.store);
        let sink = Arc::clone(&self.sink);
        let chat = self.chat_id.clone();
        let cancel = Arc::clone(&self.cancel);
        let stored = blocking(move || {
            let lock = sink.write_lock(&chat);
            let _guard = lock
                .as_ref()
                .map(|l| l.lock().unwrap_or_else(PoisonError::into_inner));
            if cancel.is_cancelled() {
                return None;
            }
            let count = events.len();
            let mut stored = Vec::with_capacity(count);
            for (event, stored_only) in events {
                let body = record_body(&event, stored_only);
                let Some((appended, body)) = append_record(&store, &chat, body) else {
                    break;
                };
                stored.push(body);
                let terminal = matches!(event, ChatEvent::TaskState { .. });
                let mut written = false;
                if terminal {
                    written = store
                        .set_chat_state(&chat, ChatState::Idle)
                        .inspect_err(log_state_error)
                        .is_ok();
                    sink.run_ended(&chat, ChatState::Idle);
                }
                sink.publish(&chat, &appended, &event);
                if written {
                    sink.state_changed(&chat, ChatState::Idle, appended.seq);
                }
                if matches!(event, ChatEvent::TaskFinished { .. })
                    && let Err(e) =
                        store.append_task(&chat, &task::mirror_with_seq(mirror.clone(), appended.seq))
                {
                    tracing::error!(chat = %chat, error = %e, "the finished task record could not be stored; repair completes the close");
                    break;
                }
            }
            let complete = stored.len() == count;
            Some((stored, complete))
        })
        .await
        .ok_or(Fault)?;
        let Some((stored, complete)) = stored else {
            return Ok(false);
        };
        for body in &stored {
            self.history.apply(body);
        }
        self.sync_book();
        if !complete {
            return Err(Fault);
        }
        self.meta_written = Some(self.clock.now());
        self.finished = true;
        Ok(true)
    }

    /// H10's record: one `error` with no task, for a run that never started.
    async fn never_started(
        &mut self,
        reason: StopReason,
        message: &str,
    ) -> Result<RunOutcome, Fault> {
        self.put_inner(
            ChatEvent::Error {
                kind: reason,
                message: message.to_owned(),
                auth: None,
                declined: None,
                limit: None,
            },
            Map::new(),
            Some(ChatState::Stopped),
            false,
        )
        .await?;
        Ok(RunOutcome::Stopped(reason))
    }

    /// As [`Recorder::never_started`], for a launch that failed once the clone was ready (O7 G4).
    async fn could_not_start(&mut self) -> Result<RunOutcome, Fault> {
        self.never_started(StopReason::OnboardingLimit, copy::ONBOARDING_NOT_STARTED)
            .await
    }
}

impl Loop {
    /// Runs the onboarding chat's one run to its end (O7 R), then records it (E3).
    pub(super) async fn run_onboarding(
        &mut self,
        prompt_version: u32,
    ) -> Result<RunOutcome, Fault> {
        // G6: the run starts at the clone's root, whatever folder was picked.
        self.workspace.start.clear();
        if let Some(outcome) = self.open_onboarding(prompt_version).await? {
            return Ok(outcome);
        }
        self.rec.task_state(TaskRunState::Running, None).await?;
        let mut tally = Tally::default();
        let outcome = self.onboarding_calls(&mut tally).await?;
        self.onboarding_ended(&tally, outcome).await;
        Ok(outcome)
    }

    /// The listing note and the task it opens (O7 X3, H5); the outcome when the run could not start (H10).
    async fn open_onboarding(&mut self, prompt_version: u32) -> Result<Option<RunOutcome>, Fault> {
        if self.cancel.is_cancelled() {
            return self
                .rec
                .never_started(StopReason::UserStopped, copy::USER_STOPPED)
                .await
                .map(Some);
        }
        let root = self.workspace.root.clone();
        let home = self.home.clone();
        let excludes = self.global_excludes.clone();
        let listing = match blocking(move || onboarding_listing(&root, &home, excludes)).await {
            Some(Ok(listing)) => listing,
            other => {
                if let Some(Err(e)) = other {
                    tracing::warn!(chat = %self.rec.chat_id, error = %e, "the onboarding listing could not be built");
                }
                return self.rec.could_not_start().await.map(Some);
            }
        };
        let note = ChatEvent::HarnessNote {
            task_id: self.rec.task_id.clone(),
            text: onboarding_note(&listing, self.services.shell.kind),
            kind: Some(HarnessNoteKind::OnboardingListing),
        };
        let seq = self.rec.put(note, Map::new()).await?;
        self.rec
            .sink
            .state_changed(&self.rec.chat_id, ChatState::Running, seq);
        let record = crate::task_record(
            &self.rec.task_id,
            &self.rec.now_rfc3339(),
            seq,
            prompt_version,
            self.settings.model.as_deref(),
        );
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let task_id = self.rec.task_id.clone();
        let opened = blocking(move || -> Result<(), StoreError> {
            store.append_task(&chat, &record)?;
            if let Err(e) = task::ensure_start_commit(&store, &chat, &task_id) {
                tracing::warn!(chat = %chat, error = %e, "the task's start commit could not be recorded");
            }
            Ok(())
        })
        .await;
        if let Some(Ok(())) = opened {
            return Ok(None);
        }
        if let Some(Err(e)) = opened {
            tracing::error!(chat = %self.rec.chat_id, error = %e, "the onboarding task could not be stored");
        }
        self.rec.could_not_start().await.map(Some)
    }

    /// What the run's requests share, with the history's budget fixed at R6's cap or below.
    fn onboarding_frame(&self) -> Frame {
        let slots = Slots::default();
        let context_tokens = self.provider.capabilities(&self.model).context_tokens;
        let budget = history_budget(
            &self.system_prompt,
            &slots,
            &self.settings.budgets,
            context_tokens,
        );
        Frame {
            system: system_instruction(&self.system_prompt, &slots),
            declarations: tools::onboarding_declarations(),
            budget: budget.min(MAX_ONBOARDING_HISTORY_TOKENS),
        }
    }

    /// The run's calls, within R5's and R6's caps, until a proposal passes or a stop.
    async fn onboarding_calls(&mut self, tally: &mut Tally) -> Result<RunOutcome, Fault> {
        if !self.take_model() {
            return self.no_model().await;
        }
        let mut frame = self.onboarding_frame();
        let mut reasks: u32 = 0;
        let mut repeat = RepeatGuard::default();
        let mut last = false;
        let mut is_told = false;
        loop {
            if self.cancel.is_cancelled() {
                return self.user_stop(&[]).await;
            }
            if self.is_moved() {
                self.take_model();
                frame = self.onboarding_frame();
            }
            if estimate_text(&frame.system) > self.settings.budgets.system {
                return self
                    .rec
                    .stop(StopReason::ContextLimit, copy::ONBOARDING_LIMIT.to_owned())
                    .await;
            }
            let taken = match self.take_place().await? {
                Ok(taken) => taken,
                Err(why) => return self.limit_stop(&[], why).await,
            };
            last |= tally.calls + 1 >= MAX_ONBOARDING_CALLS;
            if last && !is_told {
                is_told = true;
                // R7: a note that would not fit is not stored.
                if self.history_tokens_with(&frame, None) > frame.budget {
                    return self.onboarding_limit().await;
                }
                let note = last_call_note(&self.rec.task_id);
                self.rec.put(note, Map::new()).await?;
            }
            let request = self.request(&frame.system, &frame.declarations);
            let history_tokens = estimate_history(&request);
            if history_tokens > frame.budget {
                return self.onboarding_limit().await;
            }
            tally.calls += 1;
            tally.history_tokens = history_tokens;
            let turn = self.ask_model(request, taken).await?;
            let (errors, results, malformation) = match &turn.ending {
                Ending::Cancelled => return self.user_stop(&turn.calls).await,
                Ending::Moved => {
                    tally.calls -= 1;
                    continue;
                }
                Ending::Error(ProviderError::MalformedToolCall) => {
                    let malformed = copy::malformed_tool_call(provider_of(&self.model));
                    let results = vec![None; turn.calls.len()];
                    (vec![malformed.clone()], results, Some(malformed))
                }
                Ending::Error(e) => return self.provider_stop(&turn.calls, e).await,
                Ending::NoRoom(why) => return self.limit_stop(&turn.calls, *why).await,
                Ending::Finished(..) => {
                    let results: Vec<Option<String>> = turn
                        .calls
                        .iter()
                        .map(|c| tools::validate_onboarding(&c.name, &c.args).err())
                        .collect();
                    let errors: Vec<String> = results.iter().flatten().cloned().collect();
                    (errors, results, None)
                }
            };
            if !errors.is_empty() {
                self.invalid_turn(&turn.calls, &results, malformation.as_deref())
                    .await?;
                // R9: the last call gets no re-ask.
                if last {
                    return self.onboarding_limit().await;
                }
                if let Some(stopped) = self.reask(&mut reasks, &errors).await? {
                    return Ok(stopped);
                }
                continue;
            }
            reasks = 0;
            let limited = match self
                .onboarding_turn(&frame, &turn.calls, last, &mut repeat)
                .await?
            {
                TurnEnd::Ended(outcome) => return Ok(outcome),
                TurnEnd::Open { limited } => limited,
            };
            if last {
                return self.onboarding_limit().await;
            }
            // R7: a full history, or a turn with no call, makes the next call the last.
            last = limited || turn.calls.is_empty();
        }
    }

    /// One valid turn's calls, in order (O7 R8, R9).
    async fn onboarding_turn(
        &mut self,
        frame: &Frame,
        calls: &[TurnCall],
        last: bool,
        repeat: &mut RepeatGuard,
    ) -> Result<TurnEnd, Fault> {
        let mut limited = false;
        for (i, call) in calls.iter().enumerate() {
            if self.cancel.is_cancelled() {
                return self.user_stop(&calls[i..]).await.map(TurnEnd::Ended);
            }
            let rest = &calls[i + 1..];
            let began = Begun {
                at: self.rec.now_rfc3339(),
                clock: self.clock.now(),
            };
            let ok = if call.name == PROPOSE_PROJECT_CONFIG {
                let problems = match propose::check(&call.args) {
                    Ok(proposal) => {
                        return self
                            .proposed(call, proposal, rest, last, began)
                            .await
                            .map(TurnEnd::Ended);
                    }
                    Err(problems) => problems,
                };
                let refused = ToolRun::error(
                    propose::refused_text(&problems),
                    format!("{PROPOSE_PROJECT_CONFIG}: not accepted"),
                );
                self.store_done(call, Done::of(refused), began.at, began.clock, None)
                    .await?;
                false
            } else if last || limited {
                let text = if last {
                    NOT_RUN_LAST_CALL
                } else {
                    NOT_RUN_HISTORY_LIMIT
                };
                self.rec.not_run(call, text.to_owned()).await?;
                continue;
            } else {
                let done = self.onboarding_read(call).await;
                let ok = done.run.ok;
                let instead = self.over_history(frame, call, &done.run);
                limited = instead.is_some();
                self.store_done(call, done, began.at, began.clock, instead)
                    .await?;
                ok
            };
            if self.cancel.is_cancelled() {
                return self.user_stop(rest).await.map(TurnEnd::Ended);
            }
            let args = canonical_json(&Value::Object(call.args.clone()));
            if repeat.observe(&call.name, &args, !ok) {
                return self
                    .repeated_stop(call, &args, rest)
                    .await
                    .map(TurnEnd::Ended);
            }
        }
        Ok(TurnEnd::Open { limited })
    }

    /// The history estimate of a request sent after `record` and the last-call note (O7 R7, R8).
    fn history_tokens_with(&self, frame: &Frame, record: Option<&Map<String, Value>>) -> u64 {
        let mut preview = self.rec.history.clone();
        if let Some(record) = record {
            preview.apply(record);
        }
        preview.apply(&record_body(&last_call_note(&self.rec.task_id), Map::new()));
        let mut request = self.request(&frame.system, &frame.declarations);
        request.messages = self.messages_of(&preview);
        estimate_history(&request)
    }

    /// R8: the fixed `error` stored in place of a read's result that would leave no room for the last call.
    fn over_history(&self, frame: &Frame, call: &TurnCall, run: &ToolRun) -> Option<ToolRun> {
        let (event, stored) = Recorder::result_event(
            call,
            ToolResultOutcome::Ok,
            &model_copy(run),
            run.display.clone(),
        );
        let tokens = self.history_tokens_with(frame, Some(&record_body(&event, stored)));
        (tokens > frame.budget.saturating_sub(HISTORY_MARGIN_TOKENS)).then(|| {
            ToolRun::error(
                HISTORY_LIMIT_RESULT.to_owned(),
                format!("{}: not shown (history limit)", call.name),
            )
        })
    }

    /// R9's end: the proposal's result, `notRun` for the rest, the proposal's event, and the task closed with nothing committed.
    async fn proposed(
        &mut self,
        call: &TurnCall,
        proposal: ProjectConfigProposal,
        rest: &[TurnCall],
        last: bool,
        began: Begun,
    ) -> Result<RunOutcome, Fault> {
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let task_id = self.rec.task_id.clone();
        let now = self.rec.now_rfc3339();
        let gate = gates::mirror(self.rec.history.gate(), &task_id, None);
        let (close, mirror) = blocking(move || close_records(&store, &chat, &task_id, &now, &gate))
            .await
            .ok_or(Fault)?;
        let task_id = self.rec.task_id.clone();
        let accepted = ToolOutcome::Ok {
            output: Value::String(propose::ACCEPTED.to_owned()),
        };
        let mut events = vec![Recorder::result_event(
            call,
            ToolResultOutcome::Ok,
            &accepted,
            propose::display(&proposal),
        )];
        events.extend(rest.iter().map(|later| {
            let text = if last && later.name != PROPOSE_PROJECT_CONFIG {
                NOT_RUN_LAST_CALL
            } else {
                NOT_RUN_PROPOSED
            };
            Recorder::not_run_event(later, text.to_owned())
        }));
        let proposed = ChatEvent::OnboardingProposal {
            task_id,
            call_id: call.call_id.clone(),
            proposal,
        };
        events.push((proposed, Map::new()));
        events.extend(close);
        if !self.rec.put_close(events, mirror).await? {
            let mut cut = vec![call.clone()];
            cut.extend_from_slice(rest);
            return self.user_stop(&cut).await;
        }
        self.log_finish(call, ToolResultOutcome::Ok, propose::ACCEPTED, &began)
            .await;
        Ok(RunOutcome::Finished)
    }

    async fn onboarding_limit(&mut self) -> Result<RunOutcome, Fault> {
        let message = copy::ONBOARDING_LIMIT.to_owned();
        self.rec.stop(StopReason::OnboardingLimit, message).await
    }

    /// E3: the counts of a run that ended, never what it proposed (N9).
    async fn onboarding_ended(&self, tally: &Tally, outcome: RunOutcome) {
        let outcome = match outcome {
            RunOutcome::Finished => "proposed",
            RunOutcome::Stopped(StopReason::OnboardingLimit) => "limit",
            _ => "stopped",
        };
        self.rec
            .log(json!({
                "type": ONBOARDING_ENDED,
                "taskId": self.rec.task_id,
                "calls": tally.calls,
                "historyTokens": tally.history_tokens,
                "outcome": outcome,
            }))
            .await;
        tracing::info!(
            chat = %self.rec.chat_id,
            task = self.rec.task_id.as_str(),
            calls = tally.calls,
            history_tokens = tally.history_tokens,
            outcome,
            "onboarding run ended"
        );
    }
}
