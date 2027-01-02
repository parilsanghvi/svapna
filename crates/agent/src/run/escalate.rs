//! What follows a failed gate run past the task's allowance (O3 E4, E5, E9): a plan when the project asks for one, then the card.

use serde_json::Map;
use svapna_protocol::TaskRunState;
use svapna_provider::{CallRequest, Event, ToolDeclaration};
use svapna_store::QueueEntry;

use super::{Ending, Fault, Loop, RunOutcome, TextParts};
use crate::gate;

/// What an escalation leaves the loop to do.
pub(super) enum Escalated {
    /// The run ended.
    Ended(RunOutcome),
    /// Queued messages go in instead of the card (E9).
    Queued(Vec<QueueEntry>),
}

impl Loop {
    /// E4, E5: the card and `waiting`; `over` says a request is past its budget.
    pub(super) async fn escalate(
        &mut self,
        system: &str,
        declarations: &[ToolDeclaration],
        over: &(impl Fn(&CallRequest) -> bool + Sync),
    ) -> Result<Escalated, Fault> {
        if let Some(entries) = self.take_queued() {
            return Ok(Escalated::Queued(entries));
        }
        if self.rec.history.gate().plan_wanted() {
            if self.plan(system, declarations, over).await?.is_none() {
                return self.user_stop(&[]).await.map(Escalated::Ended);
            }
            if let Some(entries) = self.take_queued() {
                return Ok(Escalated::Queued(entries));
            }
        }
        let card = self.rec.history.gate().new_card(&self.rec.task_id);
        let stored = self.rec.put_inner(card, Map::new(), None, true).await?;
        if stored.is_none() || !self.rec.task_state(TaskRunState::Waiting, None).await? {
            return self.rec.user_stopped().await.map(Escalated::Ended);
        }
        Ok(Escalated::Ended(RunOutcome::Waiting))
    }

    /// E5: one call with no tool calls, its answer kept as a model message; `None` when the user stopped it.
    async fn plan(
        &mut self,
        system: &str,
        declarations: &[ToolDeclaration],
        over: &(impl Fn(&CallRequest) -> bool + Sync),
    ) -> Result<Option<()>, Fault> {
        let mut is_noted = false;
        loop {
            self.take_model();
            // b6 R1: no room for the plan leaves the card without one.
            let Ok((place, pass)) = self.take_place().await? else {
                return Ok(Some(()));
            };
            if !std::mem::replace(&mut is_noted, true) {
                let note = gate::plan_note(&self.rec.task_id);
                self.rec.put(note, Map::new()).await?;
            }
            let mut request = self.request(system, declarations);
            request.no_tool_calls = true;
            let model = self.provider.capabilities(&request.model);
            if over(&request)
                || !self
                    .fits(&request, model.context_tokens, &pass.looked())
                    .await
            {
                if self.is_moved() {
                    continue;
                }
                tracing::warn!(chat = %self.rec.chat_id, "the plan request is past the context budget, so the card has no plan");
                return Ok(Some(()));
            }
            let turn = self.ask_model(request, (place, pass)).await?;
            if !matches!(turn.ending, Ending::Moved) {
                return Ok((!matches!(turn.ending, Ending::Cancelled)).then_some(()));
            }
        }
    }

    /// E5: the plan call's next event, its message started only once there is text; `None` for what isn't kept.
    pub(super) async fn plan_event(
        &mut self,
        event: Event,
        message_id: &mut Option<String>,
        held: &mut TextParts,
    ) -> Result<Option<Event>, Fault> {
        Ok(match event {
            Event::ToolCall { .. } => None,
            Event::TextDelta { part_index, text } if message_id.is_none() => {
                let mut whole = held.remove(&part_index).unwrap_or_default();
                whole.push_str(&text);
                if whole.trim().is_empty() {
                    held.insert(part_index, whole);
                    return Ok(None);
                }
                *message_id = Some(self.start_message().await?);
                Some(Event::TextDelta {
                    part_index,
                    text: whole,
                })
            }
            Event::PartEnd { part_index, .. } if message_id.is_none() => {
                held.remove(&part_index);
                None
            }
            other => Some(other),
        })
    }
}
