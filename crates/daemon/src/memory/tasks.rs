//! What the chats' task records say of memory: how often each one was used, and which tasks ran while it was held or unavailable (M4 CN).

use std::ops::ControlFlow;

use serde::Deserialize;
use serde_json::{Map, Value};
use svapna_agent::memory::{
    COUNT_WINDOW, FinishedMemory, MEMORY_FIELD, StartMemory, StartState, use_counts,
};
use svapna_agent::task::FINISHED_TYPE;
use svapna_memory::Scope;
use svapna_protocol::{
    MemoryChatNotice, MemoryChatNoticesParams, MemoryChatNoticesResult, MemoryCount,
    MemoryCountsParams, MemoryCountsResult, MemoryNoticeReason, MemoryNoticeState,
    MemoryReasonKind,
};
use svapna_store::{ChatId, StoreError};

use super::reads::{check_known, trusted_tree};
use super::serve::{Call, Refusal, internal};
use super::wire::{count, scope_in, word};

const MAX_NOTICES: usize = 200;

/// The fields of a `finished` record that a count needs.
const COUNTED_FIELDS: [&str; 4] = ["type", "taskId", "at", MEMORY_FIELD];

fn text<'a>(record: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    record.get(key).and_then(Value::as_str)
}

/// Gives `visit` each of a chat's task records, which says whether it could use it, and answers how many couldn't be read; a file that can't be read counts as one (CN3).
fn each_record(
    call: &Call,
    chat: &ChatId,
    mut visit: impl FnMut(Map<String, Value>) -> bool,
) -> Result<usize, Refusal> {
    let mut wanted = Ok(());
    let mut unusable = 0;
    let scanned = call.shared.store.scan_tasks(chat, |record| {
        wanted = call.go_on();
        if wanted.is_err() {
            return ControlFlow::Break(());
        }
        unusable += usize::from(!visit(record));
        ControlFlow::Continue(())
    });
    wanted?;
    Ok(unusable + scanned.unwrap_or(1))
}

fn log_skipped(skipped: usize) {
    if skipped > 0 {
        tracing::warn!(skipped, "task records that can't be read were skipped");
    }
}

/// `memory.counts` (CN1 to CN3).
pub(super) fn counts(
    call: &Call,
    params: &MemoryCountsParams,
) -> Result<MemoryCountsResult, Refusal> {
    let scope = scope_in(&params.scope)?;
    let store = &call.shared.store;
    let mut skipped = 0;
    let mut finished = Vec::new();
    for chat in store.list_task_chats().map_err(|_| internal("io"))? {
        call.go_on()?;
        let project = match &scope {
            Scope::User => None,
            Scope::Project(wanted) => match store.chat_project(&chat) {
                Ok(Some(project)) if project == *wanted => Some(project),
                Ok(_) => continue,
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            },
        };
        skipped += each_record(call, &chat, |mut record| {
            let is_counted = text(&record, "type") == Some(FINISHED_TYPE);
            if !is_counted || !record.contains_key(MEMORY_FIELD) {
                return true;
            }
            record.retain(|key, _| COUNTED_FIELDS.contains(&key.as_str()));
            let is_whole = text(&record, "taskId").is_some()
                && text(&record, "at").is_some()
                && FinishedMemory::in_record(&record).is_some();
            if is_whole {
                finished.push((project.clone(), record));
            }
            is_whole
        })?;
    }
    log_skipped(skipped);
    if finished.is_empty() {
        check_scope(call, &scope)?;
    }
    let records = finished.iter().map(|(of, record)| (of.as_ref(), record));
    let items = use_counts(records, &scope)
        .into_iter()
        .map(|(id, uses)| MemoryCount {
            id,
            shown: uses.shown,
            listed: uses.listed,
            opened: uses.opened,
            declared: uses.declared,
        });
    Ok(MemoryCountsResult {
        tasks: count(finished.len().min(COUNT_WINDOW)),
        items: items.collect(),
    })
}

/// Refuses a project svapna doesn't know (WT1); one with no record passes while memory can't say whether it has a folder there (CN5).
fn check_scope(call: &Call, scope: &Scope) -> Result<(), Refusal> {
    if check_known(call, scope, None).is_ok() || !call.shared.memory.has_started() {
        return Ok(());
    }
    match trusted_tree(call) {
        Ok(trusted) => check_known(call, scope, trusted.as_ref().map(|(_, tree)| &**tree)),
        Err(_) => Ok(()),
    }
}

/// `memory.chatNotices` (CN4).
pub(super) fn chat_notices(
    call: &Call,
    params: &MemoryChatNoticesParams,
) -> Result<MemoryChatNoticesResult, Refusal> {
    let chat = ChatId::parse(&params.chat_id).map_err(|_| Refusal::InvalidParams)?;
    let is_unknown = call.shared.chats.is_creating(&chat)
        || matches!(
            call.shared.store.chat_meta(&chat),
            Err(StoreError::ChatNotFound(_))
        );
    if is_unknown {
        return Err(Refusal::UnknownChat);
    }
    let mut notices = Vec::new();
    let skipped = each_record(call, &chat, |record| {
        let Some(field) = record.get(MEMORY_FIELD) else {
            return true;
        };
        if record.contains_key("type") {
            return true;
        }
        let start = StartMemory::deserialize(field);
        let (Some(task_id), Ok(start)) = (text(&record, "taskId"), start) else {
            return false;
        };
        notices.extend(notice(task_id, &start));
        true
    })?;
    log_skipped(skipped);
    notices.reverse();
    let more = count(notices.len().saturating_sub(MAX_NOTICES));
    notices.truncate(MAX_NOTICES);
    Ok(MemoryChatNoticesResult { notices, more })
}

/// What the chat says of a task's start, `None` when there is nothing for the user to do (CN4).
fn notice(task_id: &str, start: &StartMemory) -> Option<MemoryChatNotice> {
    let state = match start.state {
        StartState::Held => MemoryNoticeState::Held,
        StartState::Unavailable => MemoryNoticeState::Unavailable,
        StartState::Ok | StartState::NotReady => return None,
    };
    let reason_kind = start.reason.as_deref().and_then(word);
    let is_git = matches!(
        reason_kind,
        Some(MemoryNoticeReason::Memory(
            MemoryReasonKind::GitMissing | MemoryReasonKind::GitTooOld
        ))
    );
    if is_git {
        return None;
    }
    Some(MemoryChatNotice {
        task_id: task_id.to_owned(),
        state,
        reason_kind,
    })
}
