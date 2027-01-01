//! Repairing an onboarding chat at start (O7 H6, H10): never resumed, a stored proposal kept, an unstarted run given one `error`.

use std::collections::HashMap;
use std::ops::ControlFlow;

use serde_json::{Map, Value};
use svapna_protocol::{ChatEvent, ProjectConfigProposal, StopReason, WorkspaceState};
use svapna_store::{Appended, ChatId, ChatState, Store, StoreError, rfc3339_utc};

use super::{RESTART_COPY, RepairSettings, Repairer, Target, repair, state_of};
use crate::run::onboarding::{NOT_RUN_LAST_CALL, NOT_RUN_PROPOSED, close_records};
use crate::tail::Tail;
use crate::tools::{PROPOSE_PROJECT_CONFIG, propose};

/// Stores an onboarding chat's repair records (H6, H10), applies each to `tail`, and gives them with the chat's state.
/// # Errors
/// A store failure; the records stored before it stay, and a second repair finishes the job.
pub fn repair_onboarding(
    store: &Store,
    chat: &ChatId,
    tail: &mut Tail,
    settings: &RepairSettings,
) -> Result<(Vec<(Appended, ChatEvent)>, ChatState), StoreError> {
    if store.read_tasks(chat)?.is_empty() {
        return never_started(store, chat, tail);
    }
    let stored = if tail.pending_close.is_none()
        && tail.is_cut_off()
        && (tail.proposed || tail.proposal_ok.is_some())
        && let Some(proposal) = stored_proposal(store, chat, tail)?
    {
        close_proposed(store, chat, tail, proposal)?
    } else {
        repair(store, chat, Target::Tail(tail), settings)?
    };
    Ok((stored, state_of(tail, false)))
}

/// A cut-off run's proposal (H6).
enum Proposed {
    /// Its `onboardingProposal` is stored.
    Stored,
    /// Only its call's `ok` result is: the call and the proposal its stored arguments make.
    Unstored(String, ProjectConfigProposal),
}

/// H10: a run that never opened its task gets one `error` with no task, once; a clone that ended unusable needs none.
fn never_started(
    store: &Store,
    chat: &ChatId,
    tail: &mut Tail,
) -> Result<(Vec<(Appended, ChatEvent)>, ChatState), StoreError> {
    let unusable = store.read_workspace(chat)?.is_some_and(|r| {
        matches!(
            r.state,
            WorkspaceState::Failed | WorkspaceState::Damaged | WorkspaceState::ReadOnly
        )
    });
    let mut r = Repairer {
        store,
        chat,
        target: Target::Tail(tail),
        stored: Vec::new(),
        actions: HashMap::new(),
    };
    if r.target.tail().pending_error.is_none() && !unusable {
        r.error(StopReason::InterruptedByRestart, RESTART_COPY)?;
    }
    let state = if r.target.tail().pending_error.is_some() {
        ChatState::Stopped
    } else {
        ChatState::Idle
    };
    Ok((r.stored, state))
}

/// The run's proposal; `None` when its call's arguments can't be read back.
fn stored_proposal(
    store: &Store,
    chat: &ChatId,
    tail: &Tail,
) -> Result<Option<Proposed>, StoreError> {
    if tail.proposed {
        return Ok(Some(Proposed::Stored));
    }
    let Some(call_id) = tail.proposal_ok.clone() else {
        return Ok(None);
    };
    let mut args = None;
    store.scan_messages(chat, |record| {
        if record.get("type").and_then(Value::as_str) == Some("toolCall")
            && record.get("callId").and_then(Value::as_str) == Some(call_id.as_str())
        {
            args = record.get("args").and_then(Value::as_object).cloned();
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    })?;
    Ok(args
        .and_then(|a| propose::check(&a).ok())
        .map(|proposal| Proposed::Unstored(call_id, proposal)))
}

/// H6: a run cut off after its proposal's `ok` result ends as R9 says, with no model call.
fn close_proposed(
    store: &Store,
    chat: &ChatId,
    tail: &mut Tail,
    proposal: Proposed,
) -> Result<Vec<(Appended, ChatEvent)>, StoreError> {
    let task_id = tail.task_id.clone().unwrap_or_default();
    let mut r = Repairer {
        store,
        chat,
        target: Target::Tail(tail),
        stored: Vec::new(),
        actions: HashMap::new(),
    };
    let last = r.target.tail().last_call_noted;
    for (call_id, name) in r.target.tail().unanswered.clone() {
        let text = if last && name != PROPOSE_PROJECT_CONFIG {
            NOT_RUN_LAST_CALL
        } else {
            NOT_RUN_PROPOSED
        };
        r.not_run(call_id, name, text)?;
    }
    if let Proposed::Unstored(call_id, proposal) = proposal {
        r.put(
            ChatEvent::OnboardingProposal {
                task_id: task_id.clone(),
                call_id,
                proposal,
            },
            Map::new(),
        )?;
    }
    let now = rfc3339_utc(store.clock().now());
    let gate = crate::gate::mirror(r.target.tail().gate(), &task_id, None);
    let (close, mirror) = close_records(store, chat, &task_id, &now, &gate);
    for (event, stored_only) in close {
        let finished = matches!(event, ChatEvent::TaskFinished { .. });
        r.put(event, stored_only)?;
        if finished && let Some((appended, _)) = r.stored.last() {
            store.append_task(
                chat,
                &crate::task::mirror_with_seq(mirror.clone(), appended.seq),
            )?;
        }
    }
    Ok(r.stored)
}
