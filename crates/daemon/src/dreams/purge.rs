//! What goes with a deleted chat: the user's choice is checked, and then dream state and memory are cleaned until nothing is left (V2.5 D10a CD).

use std::sync::Arc;

use svapna_dream::view::{Lens, Refused, has_chat};
use svapna_dream::{Behind, Cleaning, DreamError, DreamState};
use svapna_memory::{CommitId, MAX_HISTORY};
use svapna_protocol::{ChatDeletePreviewParams, ChatDeletePreviewResult, MemoryRefusal};
use svapna_store::{ChatId, Purge};

use super::methods::with_memory;
use crate::chats::ChatError;
use crate::conn::Shared;
use crate::memory::{CHANGE_LIMIT, Call, READ_LIMIT, Refusal, ready_purge, secret_values};

/// How often a cleaning is made ready again when memory moves on meanwhile.
const TRIES: usize = 3;
/// How many files one commit takes away at most, with room for those that link to them.
const AT_ONCE: usize = 200;

/// `chat.deletePreview`.
pub(super) fn preview(
    call: &Call,
    params: &ChatDeletePreviewParams,
) -> Result<ChatDeletePreviewResult, Refusal> {
    let chat = ChatId::parse(&params.chat_id).map_err(|_| Refusal::InvalidParams)?;
    let store = &call.shared.store;
    if !has_chat(store, &chat).map_err(|error| Refusal::from(DreamError::from(error)))? {
        return Err(Refusal::UnknownChat);
    }
    with_memory(call, |view| view.chat_deletes(store, &chat))
}

/// What the user ticked in the dialog, checked as far as dream state and memory can be read now; the rest is checked when it is cleaned (CD1). Blocking.
pub fn ticked(
    shared: &Arc<Shared>,
    chat: &ChatId,
    memories: Vec<String>,
    items: Vec<String>,
) -> Result<Purge, ChatError> {
    let is_id = |id: &String| svapna_memory::NodeId::parse(id).is_some_and(|id| !id.is_root());
    if !memories.iter().chain(&items).all(is_id) {
        return Err(ChatError::InvalidParams);
    }
    let unproved = Purge { memories, items };
    if unproved == Purge::default() {
        return Ok(unproved);
    }
    let Some(dreams) = shared.pending.dreams() else {
        return Ok(unproved);
    };
    let look = |call: &Call| {
        let values = secret_values(call);
        let head = call.trusted().ok().flatten();
        let check = |memory| {
            let lens = Lens {
                memory,
                values: values.as_ref(),
                deadline: call.deadline,
            };
            let ticks = (&*unproved.memories, &*unproved.items);
            dreams.view(lens)?.ticked(&shared.store, chat, ticks)
        };
        match check(head.map(|head| (call.lent_reader(), head))) {
            Err(Refused::Failed(DreamError::Memory(_))) => check(None),
            checked => checked,
        }
    };
    match Call::own(shared, READ_LIMIT, look) {
        Some(Ok(purge)) => Ok(purge),
        Some(Err(Refused::InvalidParams)) => Err(ChatError::InvalidParams),
        Some(Err(why)) => {
            tracing::warn!(%chat, ?why, "what goes with the chat is checked later");
            Ok(unproved)
        }
        None => Ok(unproved),
    }
}

/// Cleans up after every deleted chat of which something is left; what can't be done now waits for the next try. Blocking.
pub(super) fn clean(shared: &Arc<Shared>, state: &DreamState) {
    if !state.knows_deleted()
        && let Err(error) = state.know_deleted(&shared.store)
    {
        tracing::warn!(%error, "the deleted chats can't be read, so no dream starts");
        return;
    }
    let chats = state.purges();
    if chats.is_empty() {
        return;
    }
    let deleted = match shared.store.deleted_chats() {
        Ok(deleted) => deleted,
        Err(error) => {
            tracing::warn!(%error, "the deleted chats can't be read, so their cleaning waits");
            return;
        }
    };
    for chat in chats {
        // One that isn't there is still being deleted.
        let Some(known) = deleted.iter().find(|deleted| deleted.chat == chat) else {
            continue;
        };
        let cleaning = match state.clean(&chat, known.shape.clone()) {
            Ok(cleaning) => cleaning,
            Err(error) => {
                tracing::warn!(%chat, %error, "the cleaning after a deleted chat waits for dream state");
                continue;
            }
        };
        shared.pending.tell(&cleaning.projects);
        let finished = Call::own(shared, CHANGE_LIMIT, |call| finish(call, &cleaning));
        match finished {
            Some(Ok(())) => {
                state.unmark(&chat);
                tracing::info!(%chat, "nothing is left to clean after a deleted chat");
            }
            Some(Err(why)) => {
                tracing::warn!(%chat, why = why.name(), "the cleaning after a deleted chat waits for memory");
            }
            None => return,
        }
        shared.dreams.asks();
    }
}

fn finish(call: &Call, cleaning: &Cleaning<'_>) -> Result<(), Refusal> {
    call.changeable()?;
    let mut tries = 0;
    let head = loop {
        tries += 1;
        match forget(call, cleaning) {
            Err(Refusal::Because(data))
                if data.reason == MemoryRefusal::StaleBase && tries < TRIES => {}
            head => break head?,
        }
    };
    if let Some(head) = head {
        let tree = call.reader()?.tree_view(head, call.deadline);
        let tree = tree.map_err(|error| call.refused(error))?;
        cleaning.settle(&tree)?;
    }
    let purged = call.shared.store.purged(cleaning.chat());
    purged.map_err(|error| DreamError::from(error).into())
}

/// Takes out of memory what has to go; gives the commit memory is at then.
fn forget(call: &Call, cleaning: &Cleaning<'_>) -> Result<Option<CommitId>, Refusal> {
    loop {
        let Some(head) = call.trusted()? else {
            return Ok(None);
        };
        let behind = cleaning.behind(call.lent_reader(), head, call.deadline)?;
        let mut left = not_gone_yet(call, cleaning.chat(), head, behind)?;
        if left == Behind::default() {
            return Ok(Some(head));
        }
        left.listed.truncate(AT_ONCE);
        left.dropped.truncate(AT_ONCE - left.listed.len());
        left.thinned
            .truncate(AT_ONCE - left.listed.len() - left.dropped.len());
        let commit = ready_purge(call, cleaning.chat(), head, &left)?.write(call)?;
        if commit == head {
            return Ok(Some(head));
        }
    }
}

/// Without the ticked memories that went already, before a cut, and that the user has restored since.
fn not_gone_yet(
    call: &Call,
    chat: &ChatId,
    head: CommitId,
    mut behind: Behind,
) -> Result<Behind, Refusal> {
    let mut listed = Vec::new();
    for one in behind.listed {
        let place = (&one.scope, &one.id);
        let history = call
            .reader()?
            .memory_history(head, place, MAX_HISTORY, call.deadline);
        let history = history.map_err(|error| call.refused(error))?;
        let is_ours =
            |trailers: &svapna_memory::Trailers| trailers.chat_deleted.as_ref() == Some(chat);
        let mut entries = history.entries.iter();
        if !entries.any(|entry| entry.trailers.as_ref().is_some_and(is_ours)) {
            listed.push(one);
        }
    }
    behind.listed = listed;
    Ok(behind)
}
