//! Asking for a summary of a long chat's older messages, between two requests (b5 SU).

use serde_json::{Map, json};
use svapna_protocol::ChatEvent;
use svapna_provider::{
    CallRequest, Event, FinishKind, Message, Part, ProviderError, ProviderId, Role,
    ToolDeclaration, provider_of,
};

use super::{Ending, Fault, Fullness, Loop, RunOutcome, Turn, model_left, retry_reason};
use crate::context::ANSWER_RESERVE_TOKENS;
use crate::summary::{
    CALLED_TOOL_FIELD, CUT_OFF_FIELD, REQUEST_NOTE, Room, SMALL_ANSWER_TOKENS,
    SUMMARY_ANSWER_TOKENS, SUMMARY_BYTES, SUMMARY_ROLE, TASK_START_FIELD, WORDS_FIELD, is_over,
    percent_full, room_of, will_help,
};
use crate::tools::text;

/// What came of it.
pub(super) enum Summarised {
    /// None was due or none came; the loop goes on with the chat as it is.
    No,
    /// The next request is a shorter one, or goes to another model.
    Again,
    /// The run ended.
    Ended(RunOutcome),
}

/// Whether this error ends the task as it would end any request; the others only mean that there is no summary (SU8).
const fn ends_task(error: &ProviderError) -> bool {
    matches!(
        error,
        ProviderError::RateLimited { .. }
            | ProviderError::QuotaExhausted
            | ProviderError::CreditExhausted { .. }
            | ProviderError::AuthFailed { .. }
            | ProviderError::ModelNotFound
            | ProviderError::Transient
            | ProviderError::Timeout
            | ProviderError::Overloaded
    )
}

/// The chat's next request with one note more, so that the provider's cache of the chat serves it (SU5).
fn asking(mut request: CallRequest) -> CallRequest {
    request.messages.push(Message {
        role: Role::User,
        parts: vec![Part::Text {
            text: REQUEST_NOTE.to_owned(),
            provider: None,
        }],
    });
    request
}

impl Loop {
    /// Asks for a summary when the chat is nearly full and it helps; `budget` is the one of the model in use.
    pub(super) async fn summarise(
        &mut self,
        system: &str,
        declarations: &[ToolDeclaration],
        budget: u64,
    ) -> Result<Summarised, Fault> {
        let next = self.request(system, declarations);
        let room = room_of(&next.messages, budget);
        let may_try = self.rec.history.summaries().may_try();
        self.tell_fullness(Fullness {
            percent: percent_full(&next.messages, budget),
            can_summarise: may_try && will_help(&next.messages, budget),
        });
        let (Room::Cut(from), true) = (room, may_try) else {
            return Ok(Summarised::No);
        };
        let Some(up_to_seq) = self.rec.history.seq_at(from) else {
            return Ok(Summarised::No);
        };
        let is_over = is_over(&next.messages, budget);
        let mut request = asking(next);
        request.no_tool_calls = self.rec.history.summaries().has_called_tool();
        let size = self.provider.capabilities(&self.model).context_tokens;
        let mut most = None;
        for answer in [SUMMARY_ANSWER_TOKENS, SMALL_ANSWER_TOKENS] {
            if self.fits_with(&request, size, u64::from(answer)).await {
                most = Some(answer);
                break;
            }
        }
        if most.is_none() {
            return Ok(Summarised::No);
        }
        request.options.max_output_tokens = most;
        let task_id = self.rec.task_id.clone();
        let started = ChatEvent::SummaryStarted {
            task_id: task_id.clone(),
        };
        self.rec.put(started, Map::new()).await?;
        let (turn, text) = loop {
            let started_at = self.rec.now_rfc3339();
            let (turn, text) = self.hear_summary(request.clone()).await?;
            let level = request.thinking_level.as_deref();
            self.account(&turn, started_at, level, SUMMARY_ROLE).await;
            if !self.drops_refused(&turn, &mut request) {
                break (turn, text);
            }
        };
        let text = text.trim();
        let is_whole = turn.calls.is_empty()
            && !text.is_empty()
            && text.len() <= SUMMARY_BYTES
            && matches!(turn.ending, Ending::Finished(_, FinishKind::Answered));
        if is_whole {
            let made = ChatEvent::HistorySummarised {
                task_id,
                up_to_seq,
                text: text.to_owned(),
                model: self.model.clone(),
            };
            let mut kept = Map::new();
            kept.insert(WORDS_FIELD.to_owned(), json!(budget / 20));
            if let Some(start) = self.task_start {
                kept.insert(TASK_START_FIELD.to_owned(), json!(start));
            }
            // B2: a Stop that came first leaves no summary.
            if self.rec.put_inner(made, kept, None, true).await?.is_none() {
                return self.rec.user_stopped().await.map(Summarised::Ended);
            }
            return Ok(Summarised::Again);
        }
        let declined = matches!(
            turn.ending,
            Ending::Error(ProviderError::Declined { .. } | ProviderError::Blocked { .. })
        );
        let failed = ChatEvent::SummaryFailed { task_id, declined };
        let is_cut_off = match &turn.ending {
            Ending::Cancelled | Ending::Moved => true,
            Ending::Error(error) => ends_task(error),
            Ending::Finished(..) => false,
        };
        let mut kept = Map::new();
        kept.insert(CUT_OFF_FIELD.to_owned(), json!(is_cut_off));
        kept.insert(CALLED_TOOL_FIELD.to_owned(), json!(!turn.calls.is_empty()));
        self.rec.put(failed, kept).await?;
        match &turn.ending {
            Ending::Cancelled => self.user_stop(&[]).await.map(Summarised::Ended),
            Ending::Moved => Ok(Summarised::Again),
            Ending::Error(_) if self.is_moved() && turn.failed_early() => Ok(Summarised::Again),
            Ending::Error(error) if ends_task(error) => {
                self.provider_stop(&[], error).await.map(Summarised::Ended)
            }
            // The chat would stop before a next step, so the second try is now.
            _ if is_over && self.rec.history.summaries().may_try() => Ok(Summarised::Again),
            _ => Ok(Summarised::No),
        }
    }

    /// The call's text; nothing of it is stored, and a tool call in it only makes it no summary (SU5).
    async fn hear_summary(&mut self, request: CallRequest) -> Result<(Turn, String), Fault> {
        let call = self.provider.call(request);
        let (mut events, handle) = (call.events, call.usage);
        let mut turn = Turn::moved(None);
        let (mut text, mut usage) = (String::new(), None);
        let mut picked = self.picked.clone();
        // The attempt a wait under way comes before.
        let mut waits_for = None;
        turn.ending = loop {
            let event = tokio::select! {
                event = events.next() => event,
                () = self.cancel.cancelled() => break Ending::Cancelled,
                () = model_left(&mut picked, &self.model), if waits_for.is_some() => {
                    if waits_for.take().is_some_and(|attempt| handle.get().attempts < attempt) {
                        break Ending::Moved;
                    }
                    continue;
                }
            };
            match event {
                None => break Ending::Error(ProviderError::Transient),
                Some(Event::TextDelta { text: more, .. }) => text.push_str(&more),
                Some(Event::ToolCall {
                    call_id,
                    name,
                    args,
                    ..
                }) => turn.calls.push(super::TurnCall {
                    call_id,
                    name,
                    args,
                }),
                Some(Event::Retrying {
                    attempt,
                    wait_seconds,
                    reason,
                }) => {
                    if self.is_moved() {
                        break Ending::Moved;
                    }
                    waits_for = Some(attempt);
                    let provider = provider_of(&self.model);
                    let waits = ChatEvent::Retrying {
                        attempt,
                        wait_seconds,
                        reason: retry_reason(reason),
                        provider: Some(provider).filter(|p| *p != ProviderId::Gemini),
                    };
                    self.rec.put(waits, Map::new()).await?;
                }
                Some(Event::Usage(told)) => usage = Some(told),
                Some(Event::Finished { reason, kind }) => break Ending::Finished(reason, kind),
                Some(Event::Error(error)) => break Ending::Error(error),
                Some(Event::PartEnd { .. } | Event::Note { .. }) => {}
            }
        };
        drop(events);
        turn.said = !text.trim().is_empty();
        turn.usage = usage.unwrap_or_else(|| handle.get());
        Ok((turn, text))
    }

    /// The history budget of the chat's model, within its real size (BM3).
    fn held_history(&self) -> u64 {
        let size = self.provider.capabilities(&self.model).context_tokens;
        let held = size.map_or(u64::MAX, |size| size.saturating_sub(ANSWER_RESERVE_TOKENS));
        self.settings.budgets_of(&self.model).history.min(held)
    }

    /// The most tokens of one tool result for the chat's model (BM4).
    pub(super) fn result_tokens(&self) -> usize {
        text::result_tokens(self.held_history())
    }

    /// After a task's end: how full the chat is for the next one (FL3).
    pub(super) fn tell_next_fullness(&self, outcome: RunOutcome) {
        if outcome != RunOutcome::Finished || self.mode != super::RunMode::Chat {
            return;
        }
        let budget = self.held_history();
        let messages = self.rec.history.messages_after(provider_of(&self.model));
        self.tell_fullness(Fullness {
            percent: percent_full(&messages, budget),
            can_summarise: !self.rec.history.summaries().is_declined()
                && will_help(&messages, budget),
        });
    }

    fn tell_fullness(&self, fullness: Fullness) {
        self.rec.sink.fullness(&self.rec.chat_id, fullness);
    }
}
