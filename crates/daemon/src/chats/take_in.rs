//! The catch-up in the daemon: before a message opens a task, and `chat.moveBranch`.

use std::sync::{Arc, PoisonError};
use std::time::Duration;

use serde_json::Value;
use svapna_agent::CancelToken;
use svapna_agent::gate::ReviewServices;
use svapna_agent::task;
use svapna_agent::workspace::review::{self, Clicked};
use svapna_agent::workspace::{
    self, BringError, BringOutcome, BringTrigger, CatchUpLimits, CatchUpRequest, MoveRefused,
    WorkspaceEnv, WorkspaceError,
};
use svapna_protocol::{
    BranchAt, BringBackHeldReason, ChatMoveBranchParams, ChatMoveBranchResult, InvalidParamsReason,
};
use svapna_store::{ChatId, Store};

use super::{
    Asked, ChatError, ChatHub, Release, append_events, append_records, blocking, bring_back_stored,
    broadcast_workspace, brought_result, has_open_task, held_on, known_plain, params_as,
};
use crate::conn::Shared;
use crate::workspaces::{self, Places};

/// How long a look runs before the app is told of it (A2).
const SHOWN_AFTER: Duration = Duration::from_secs(1);

/// Before a message opens a task (W1 to W3): the repairs, held work that can go now, then what changed in the folder. An error means the message is refused and nothing of it stored (R2).
pub(super) async fn take_in(
    shared: &Arc<Shared>,
    chat: &ChatId,
    task_id: &str,
    cancel: &Arc<CancelToken>,
) -> Result<(), ChatError> {
    let (inner, target) = (Arc::clone(shared), chat.clone());
    let (task_id, cancel) = (task_id.to_owned(), Arc::clone(cancel));
    let work = blocking(move || take_in_now(&inner, &target, &task_id, &cancel));
    tokio::pin!(work);
    let ended = tokio::select! {
        ended = &mut work => ended,
        () = tokio::time::sleep(SHOWN_AFTER) => {
            show_look(shared, chat, true).await;
            let ended = work.await;
            show_look(shared, chat, false).await;
            ended
        }
    };
    match ended? {
        Ok(false) | Err(BringError::ReadOnly) => Ok(()),
        Ok(true) => Err(ChatError::Reason(InvalidParamsReason::Stopped)),
        Err(BringError::Workspace(WorkspaceError::Damaged { record, .. })) => {
            broadcast_workspace(&shared.chats, chat, &record);
            Ok(())
        }
        Err(e) => {
            tracing::warn!(chat = %chat, error = %e, "the message is refused, since the folder's changes could not be taken in");
            Err(ChatError::Failed(
                InvalidParamsReason::CatchUpFailed,
                e.to_string(),
            ))
        }
    }
}

async fn show_look(shared: &Shared, chat: &ChatId, running: bool) {
    let (store, hub, target) = (
        Arc::clone(&shared.store),
        Arc::clone(&shared.chats),
        chat.clone(),
    );
    let shown = blocking(move || {
        show_places(&store, &hub, &target, |places| places.catching_up = running);
    });
    let _ = shown.await;
}

/// `chat.workspace` to every connection when `change` changes what it says (A6). Blocking.
fn show_places(store: &Store, hub: &ChatHub, chat: &ChatId, change: impl FnOnce(&mut Places)) {
    if !hub.change_places(chat, change) {
        return;
    }
    match store.read_workspace(chat) {
        Ok(Some(record)) => broadcast_workspace(hub, chat, &record),
        Ok(None) => {}
        Err(e) => {
            tracing::warn!(chat = %chat, error = %e, "the chat's branch could not be sent");
        }
    }
}

/// The blocking part of [`take_in`]; whether a Stop ended it.
fn take_in_now(
    shared: &Shared,
    chat: &ChatId,
    task_id: &str,
    cancel: &CancelToken,
) -> Result<bool, BringError> {
    let (store, hub) = (&*shared.store, &*shared.chats);
    if task::ready_clone(store.read_workspace(chat)?.as_ref()).is_none() {
        return Ok(false);
    }
    let env = workspaces::env(shared);
    repair(&env, store, hub, chat, true)?;
    if workspace::held_can_go(&env, store, chat)? {
        bring_held(&workspaces::review_services(shared), store, hub, chat)?;
    }
    let request = CatchUpRequest {
        env: &env,
        store,
        chat,
        task_id,
        cancel: Some(cancel),
        limits: CatchUpLimits::default(),
    };
    let done = workspace::catch_up(&request, &mut |event, marks| {
        append_records(store, hub, chat, [(event, marks)], true)
    })?;
    append_events(store, hub, chat, done.events, true)?;
    seen(store, hub, chat, done.folder)?;
    Ok(done.stopped)
}

/// The chat's branch and, when it was read, the folder's, sent when either is new (A6).
fn seen(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    folder: Option<BranchAt>,
) -> Result<(), BringError> {
    let at = workspace::chat_branch(store, chat)?;
    show_places(store, hub, chat, |places| {
        places.chat = at;
        if folder.is_some() {
            places.folder = folder;
        }
    });
    Ok(())
}

/// The branch a bring-back read the folder on (A6). Blocking.
pub(super) fn seen_by_bring_back(
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    outcome: &BringOutcome,
) -> Result<(), BringError> {
    let own = match outcome {
        BringOutcome::Nothing => return Ok(()),
        BringOutcome::Held(held) => match (&held.branches, held.reason) {
            (Some((folder, _)), _) => return seen(store, hub, chat, Some(folder.clone())),
            (
                None,
                BringBackHeldReason::CheckoutNotReady
                | BringBackHeldReason::EarlierNotBroughtBack
                | BringBackHeldReason::Interrupted
                | BringBackHeldReason::RiskyPath,
            ) => return Ok(()),
            (None, _) => workspace::chat_branch(store, chat)?,
        },
        BringOutcome::Brought { .. } => workspace::chat_branch(store, chat)?,
    };
    seen(store, hub, chat, own)
}

/// Finishes what a crash cut off: a bring-back (P2.8 W5), then a catch-up (R3). Blocking.
pub(super) fn repair(
    env: &WorkspaceEnv,
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
    activity: bool,
) -> Result<(), BringError> {
    match workspace::repair_bring_back(env, store, chat) {
        Ok(BringOutcome::Nothing) => {}
        Ok(_) => {
            let missing = workspace::missing_events(store, chat)?;
            append_events(store, hub, chat, missing, activity)?;
        }
        Err(e) => {
            tracing::warn!(chat = %chat, error = %e, "an interrupted bring-back could not be repaired");
        }
    }
    let events = workspace::repair_catch_up(env, store, chat, &mut |event, marks| {
        append_records(store, hub, chat, [(event, marks)], activity)
    })?;
    append_events(store, hub, chat, events, activity)?;
    Ok(())
}

/// Finished work held for the branch, brought in by the automatic bring-back's rules (B6, M3); `None` when nothing was brought in or newly held. Blocking.
fn bring_held(
    services: &ReviewServices,
    store: &Store,
    hub: &ChatHub,
    chat: &ChatId,
) -> Result<Option<Asked>, BringError> {
    let lock = hub.review_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    match review::held_again(services, store, chat, hub.mode(chat))? {
        Clicked::Nothing | Clicked::Bring => Ok(None),
        Clicked::Answered {
            task_ids,
            consented_risky_paths,
        } => {
            let trigger = BringTrigger::Answered {
                task_ids: &task_ids,
                consented_risky_paths: &consented_risky_paths,
            };
            let outcome = bring_back_stored(&services.env, store, hub, chat, trigger, &[])?;
            Ok(Some(Asked::Brought(outcome)))
        }
        Clicked::Pending { task_ids, card_id } => Ok(Some(Asked::Review { task_ids, card_id })),
        Clicked::Card(card) => Ok(Some(held_on(store, hub, chat, *card)?)),
    }
}

/// `chat.moveBranch` (M1 to M3): the user's press moves the chat to the branch its folder is on, under the run lock, then finished work goes in.
pub async fn move_branch(shared: &Arc<Shared>, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: ChatMoveBranchParams = params_as(params)?;
    let id = ChatId::parse(&p.chat_id).map_err(|_| ChatError::InvalidParams)?;
    let named = BranchAt {
        branch: p.branch,
        head_commit: p.head_commit,
    };
    if named.branch.is_none() && named.head_commit.is_none() {
        return Err(ChatError::InvalidParams);
    }
    known_plain(shared, &id).await?;
    let hub = Arc::clone(&shared.chats);
    let claim = hub.claim_bring(&id).map_err(ChatError::Reason)?;
    let release = Release {
        hub: Arc::clone(&hub),
        chat: id.clone(),
        claim,
    };
    if shared.workspaces.is_preparing(&id) {
        return Err(ChatError::Reason(InvalidParamsReason::WorkspaceBusy));
    }
    let (inner, target) = (Arc::clone(shared), id.clone());
    let moved = blocking(move || move_now(&inner, &target, &named)).await?;
    drop(release);
    let result = moved.map_err(|refused| move_error(&hub, &id, refused))?;
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

fn move_now(
    shared: &Shared,
    chat: &ChatId,
    named: &BranchAt,
) -> Result<ChatMoveBranchResult, MoveRefused> {
    let (store, hub) = (&*shared.store, &*shared.chats);
    let env = workspaces::env(shared);
    repair(&env, store, hub, chat, true)?;
    let task_open = has_open_task(store, chat)?;
    let event = match workspace::move_chat(&env, store, chat, named, task_open) {
        Err(MoveRefused::BranchChanged(at)) => {
            seen(store, hub, chat, Some(at.clone()))?;
            return Err(MoveRefused::BranchChanged(at));
        }
        answer => answer?,
    };
    let moved = event.is_some();
    append_events(store, hub, chat, event.into_iter().collect(), true)?;
    let at = workspace::chat_branch(store, chat)?;
    seen(store, hub, chat, at)?;
    let services = workspaces::review_services(shared);
    let asked = match bring_held(&services, store, hub, chat) {
        // The move is stored: the work stays held, with its own button.
        Err(e) if moved => {
            could_not(
                hub,
                chat,
                &e,
                "the held work could not go in after the move",
            );
            None
        }
        asked => asked?,
    };
    Ok(ChatMoveBranchResult {
        moved,
        bring_back: asked.and_then(brought_result),
    })
}

/// Logs what failed, and tells the app when the copy is damaged now.
fn could_not(hub: &ChatHub, chat: &ChatId, e: &BringError, what: &str) {
    if let BringError::Workspace(WorkspaceError::Damaged { record, .. }) = e {
        broadcast_workspace(hub, chat, record);
    }
    tracing::warn!(chat = %chat, error = %e, "{what}");
}

fn move_error(hub: &ChatHub, chat: &ChatId, refused: MoveRefused) -> ChatError {
    match refused {
        MoveRefused::ReadOnly | MoveRefused::Failed(BringError::ReadOnly) => {
            ChatError::Reason(InvalidParamsReason::ReadOnly)
        }
        MoveRefused::NotReady(what) => {
            ChatError::Failed(InvalidParamsReason::CheckoutNotReady, what)
        }
        MoveRefused::TaskOpen => ChatError::Reason(InvalidParamsReason::TaskOpen),
        MoveRefused::BranchChanged(at) => ChatError::BranchChanged(at),
        MoveRefused::Failed(BringError::Store(e)) => e.into(),
        MoveRefused::Failed(e) => {
            could_not(
                hub,
                chat,
                &e,
                "the chat could not be moved to another branch",
            );
            ChatError::Internal
        }
    }
}
