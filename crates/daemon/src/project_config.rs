//! `projectConfig.get`, `set`, `acknowledge` and the status broadcast (O1 P1 to P5).

use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_agent::{
    ProjectConfigBook, ProjectConfigError, ProjectConfigEvent, config_from_wire, gate,
};
use svapna_protocol::{
    InvalidParamsReason, ProjectConfigAcknowledgeParams, ProjectConfigAcknowledgeResult,
    ProjectConfigGetParams, ProjectConfigSetResult, ProjectConfigStatusParams, method,
};
use svapna_store::{ChatId, ProjectId, Store, StoreError, rfc3339_utc};

use crate::chats::{ChatError, ChatHub, notification_line};
use crate::conn::Shared;

/// `projectConfig.status` to every connection, latest-only per project (P4).
pub fn broadcast_status(hub: &ChatHub, status: &ProjectConfigStatusParams) {
    let line = notification_line(
        method::PROJECT_CONFIG_STATUS,
        serde_json::to_value(status).ok(),
    );
    hub.broadcast(
        &format!("{}:{}", method::PROJECT_CONFIG_STATUS, status.project_id),
        method::PROJECT_CONFIG_STATUS,
        &line,
    );
}

/// O3 W3: a config event as a fact of every open task of the project, its chat loaded or not; called under the project's lock, so it never calls the book.
pub fn store_task_facts(store: &Store, event: &ProjectConfigEvent) {
    let chats = match store.list_chats() {
        Ok(chats) => chats,
        Err(e) => {
            tracing::warn!(error = %e, "a config change could not be recorded on the open tasks");
            return;
        }
    };
    for chat in chats {
        if let Err(e) = store_task_fact(store, &chat, event) {
            tracing::warn!(chat = %chat, error = %e, "a config change could not be recorded on the chat's open task");
        }
    }
}

fn store_task_fact(
    store: &Store,
    chat: &ChatId,
    event: &ProjectConfigEvent,
) -> Result<(), StoreError> {
    if store.chat_meta(chat)?.project_id != event.project_id {
        return Ok(());
    }
    let tasks = store.read_tasks(chat)?;
    let Some(task_id) = gate::open_task_of(&tasks) else {
        return Ok(());
    };
    let at = rfc3339_utc(store.clock().now());
    match gate::event_record(&tasks, &task_id, event, &at) {
        Some(record) => store.append_task(chat, &record),
        None => Ok(()),
    }
}

fn params_as<T: DeserializeOwned>(params: Option<&Value>) -> Result<T, ChatError> {
    params
        .filter(|p| p.is_object())
        .cloned()
        .and_then(|p| serde_json::from_value(p).ok())
        .ok_or(ChatError::InvalidParams)
}

/// A refused change, as the method answers it; a failed write is -32603, never -32010 (P5).
fn refused(e: ProjectConfigError) -> ChatError {
    match e {
        ProjectConfigError::Held => ChatError::Reason(InvalidParamsReason::ConfigHeld),
        ProjectConfigError::Unreadable => ChatError::Reason(InvalidParamsReason::ConfigUnreadable),
        ProjectConfigError::HashMismatch => ChatError::Reason(InvalidParamsReason::HashMismatch),
        ProjectConfigError::Invalid { field } => ChatError::InvalidConfig(field),
        e @ (ProjectConfigError::Edit | ProjectConfigError::Store(_)) => {
            tracing::warn!(error = %e, "the project config could not be written");
            ChatError::Internal
        }
    }
}

/// Runs `f` on the blocking pool for a project that has a project file; any other id is `unknownProject` (P5).
async fn with_project<T: Serialize + Send + 'static>(
    shared: &Shared,
    project_id: &str,
    f: impl FnOnce(&ProjectConfigBook, &ProjectId) -> Result<T, ProjectConfigError> + Send + 'static,
) -> Result<Value, ChatError> {
    let unknown = || ChatError::Reason(InvalidParamsReason::UnknownProject);
    let project = ProjectId::parse(project_id).map_err(|_| unknown())?;
    let store = Arc::clone(&shared.store);
    let book = Arc::clone(&shared.project_configs);
    let result = tokio::task::spawn_blocking(move || {
        store.load_project(&project).map_err(|_| unknown())?;
        f(&book, &project).map_err(refused)
    })
    .await
    .map_err(|_| ChatError::Internal)??;
    serde_json::to_value(result).map_err(|_| ChatError::Internal)
}

/// `projectConfig.get` (P1).
/// # Errors
/// `unknownProject`.
pub async fn get(shared: &Shared, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: ProjectConfigGetParams = params_as(params)?;
    with_project(shared, &p.project_id, |book, project| Ok(book.get(project))).await
}

/// `ProjectConfigSetParams` with the values as sent, so a wrong one is named (W5).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetParams {
    project_id: String,
    base_hash: Option<String>,
    config: Map<String, Value>,
}

/// `projectConfig.set` (P2).
/// # Errors
/// `unknownProject`, `invalidConfig`, `configHeld`, `configUnreadable`, `hashMismatch`, or a failed write.
pub async fn set(shared: &Shared, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: SetParams = params_as(params)?;
    with_project(shared, &p.project_id, move |book, project| {
        let config = config_from_wire(&p.config)?;
        book.set(project, p.base_hash.as_deref(), &config)
            .map(|hash| ProjectConfigSetResult { hash })
    })
    .await
}

/// `projectConfig.acknowledge` (P3).
/// # Errors
/// `unknownProject`, `configUnreadable` or `hashMismatch`.
pub async fn acknowledge(shared: &Shared, params: Option<&Value>) -> Result<Value, ChatError> {
    let p: ProjectConfigAcknowledgeParams = params_as(params)?;
    with_project(shared, &p.project_id, move |book, project| {
        book.acknowledge(project, p.hash.as_deref())
            .map(|()| ProjectConfigAcknowledgeResult {})
    })
    .await
}
