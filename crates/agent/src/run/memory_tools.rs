//! The memory tools' calls (M3 MO, MA, UH3): reads of the task's pinned commit, with no verdict, prompt or judge (TD6).

use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use serde_json::Value;
use svapna_memory::{NodeId, escape_line};

use super::call::{Done, failure};
use super::{Loop, TurnCall};
use crate::memory::{
    self, Answer, Applied, AppliedField, NewlyApplied, OpenField, Opening, READ_LIMIT, Refusal,
    RefusedId, UsedScope,
};
use crate::tools::memory_applied::{self, MemoryAppliedArgs};
use crate::tools::memory_open::{self, MemoryOpenArgs};
use crate::tools::{MEMORY_OPEN, MEMORY_UNAVAILABLE, ToolRun};

fn answered(text: String, display: String) -> ToolRun {
    ToolRun::ok(text.clone(), text, display)
}

impl Loop {
    /// Runs one valid memory call; `None` when a Stop ended its read.
    pub(super) async fn memory_call(&mut self, call: &TurnCall) -> Option<Done> {
        let args = Value::Object(call.args.clone());
        let bad = |e: serde_json::Error| {
            let text = format!("invalid arguments for {}: {e}", call.name);
            Some(failure(&call.name, &text, "invalid call"))
        };
        if call.name == MEMORY_OPEN {
            match serde_json::from_value(args) {
                Ok(args) => self.open_memory(args).await,
                Err(e) => bad(e),
            }
        } else {
            match serde_json::from_value(args) {
                Ok(args) => self.apply_memories(args).await,
                Err(e) => bad(e),
            }
        }
    }

    /// The call's result with its stored-only fields (RC1).
    fn memory_done(&self, run: ToolRun, field: &impl Serialize) -> Done {
        Done {
            stored: memory::result_fields(field, self.rec.now_rfc3339()),
            ..Done::of(run)
        }
    }

    /// `memory_open` (MO): an id that can't name a memory is refused before any read (MO2).
    async fn open_memory(&mut self, args: MemoryOpenArgs) -> Option<Done> {
        let model = self.settings.model.clone();
        let refused = |reason| OpenField {
            opened: None,
            listed: Vec::new(),
            refused: Some(reason),
            model: model.clone(),
        };
        let no_such = |display| ToolRun::error(memory_open::NO_SUCH_MEMORY.to_owned(), display);
        let Some(id) = NodeId::parse(&args.id).filter(|id| !id.is_root()) else {
            let run = no_such(memory_open::NO_SUCH_DISPLAY.to_owned());
            return Some(self.memory_done(run, &refused(Refusal::Unknown)));
        };
        let display = memory_open::display(id.as_str());
        let cancel = Arc::clone(&self.cancel);
        let opening = match &mut self.memory_view {
            Some(view) => view.open(id, &cancel).await,
            None => Answer::Unavailable,
        };
        let (run, field) = match opening {
            Answer::Stopped => return None,
            Answer::Unavailable => (
                answered(MEMORY_UNAVAILABLE.to_owned(), display),
                refused(Refusal::Unavailable),
            ),
            Answer::Given(Opening::Unknown) => (no_such(display), refused(Refusal::Unknown)),
            Answer::Given(Opening::TooLarge) => (
                ToolRun::error(memory_open::TOO_LARGE.to_owned(), display),
                refused(Refusal::TooLarge),
            ),
            Answer::Given(Opening::Text { text, listed }) => (
                answered(text, display),
                OpenField {
                    opened: Some(args.id),
                    listed,
                    refused: None,
                    model,
                },
            ),
        };
        Some(self.memory_done(run, &field))
    }

    /// `memory_applied` (MA): every id is judged before any is recorded (MA2).
    async fn apply_memories(&mut self, args: MemoryAppliedArgs) -> Option<Done> {
        let ids = memory_applied::distinct(&args.ids);
        let deadline = Instant::now() + READ_LIMIT;
        let scopes = match &self.memory_view {
            Some(view) => view.scopes(&ids, deadline, &self.cancel).await,
            None => Answer::Unavailable,
        };
        let model = self.settings.model.clone();
        let refusal = |id: &str, reason| RefusedId {
            id: escape_line(id),
            reason,
        };
        let scopes = match scopes {
            Answer::Stopped => return None,
            Answer::Given(scopes) => scopes,
            Answer::Unavailable => {
                let display = memory_applied::UNAVAILABLE_DISPLAY.to_owned();
                let field = AppliedField {
                    applied: Vec::new(),
                    refused: ids
                        .iter()
                        .map(|id| refusal(id, Refusal::Unavailable))
                        .collect(),
                    note: None,
                    model,
                };
                let run = answered(MEMORY_UNAVAILABLE.to_owned(), display);
                return Some(self.memory_done(run, &field));
            }
        };
        let mut field = AppliedField {
            applied: Vec::new(),
            refused: Vec::new(),
            note: None,
            model,
        };
        let mut applied = Vec::new();
        let mut answers = Vec::with_capacity(ids.len());
        for (id, scope) in ids.into_iter().zip(scopes) {
            let reason = self.judge_applied(&id, scope, &mut applied).err();
            field.refused.extend(reason.map(|r| refusal(&id, r)));
            answers.push((id, reason.is_none()));
        }
        field.applied = self.with_titles(applied, deadline).await;
        let note = memory_applied::kept_note(args.note.as_deref());
        if !field.applied.is_empty() {
            field.note = note.clone().ok().flatten();
        }
        let run = answered(
            memory_applied::answer(&answers, note.err()),
            memory_applied::display(&answers),
        );
        Some(self.memory_done(run, &field))
    }

    /// Reads the title of each newly recorded memory; one that can't be read in the call's time is left out, and changes nothing else (MA2, DV2).
    async fn with_titles(&self, applied: Vec<Applied>, deadline: Instant) -> Vec<NewlyApplied> {
        let mut out = Vec::with_capacity(applied.len());
        for applied in applied {
            let in_time = !self.cancel.is_cancelled() && Instant::now() < deadline;
            let title = match &self.memory_view {
                Some(view) if in_time => {
                    view.title(&applied.id, applied.scope, deadline, &self.cancel)
                        .await
                }
                _ => None,
            };
            out.push(NewlyApplied { applied, title });
        }
        out
    }

    /// Adds one id when the task was shown or opened it and hadn't recorded it yet, or says why it can't be recorded (MA2, MA3).
    fn judge_applied(
        &self,
        id: &str,
        scope: Option<UsedScope>,
        applied: &mut Vec<Applied>,
    ) -> Result<(), Refusal> {
        let scope = scope.ok_or(Refusal::Unknown)?;
        let used = self.rec.history.memory().used_in(&self.rec.task_id);
        let in_root = self.start_memory.as_ref().is_some_and(|m| m.shown.has(id));
        let opened = used.is_some_and(|u| u.has_opened(id));
        if !in_root && !opened {
            return Err(Refusal::NotOpened);
        }
        if !used.is_some_and(|u| u.has_declared(id)) {
            applied.push(Applied {
                id: id.to_owned(),
                scope,
                in_root,
                opened,
            });
        }
        Ok(())
    }
}
