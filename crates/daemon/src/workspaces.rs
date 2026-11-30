//! Chat workspaces in the daemon: clones made in the background, the state each run start waits for, and `chat.workspace` to every connection (P2.2 W1, W7, N2, S1, S2, Y9).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use svapna_agent::CancelToken;
use svapna_agent::workspace::{self, MAX_ATTEMPTS, Prepared, WorkspaceEnv};
use svapna_protocol::{ChatWorkspaceParams, WorkspaceKind, WorkspaceState, method};
use svapna_store::{ChatId, Store, WorkspaceRecord};
use tokio::sync::watch;

use crate::chats::notification_line;
use crate::conn::Shared;

/// A preparation in flight.
#[derive(Debug)]
struct Running {
    cancel: Arc<CancelToken>,
    done: watch::Receiver<bool>,
    /// The clone's path once the `preparing` record names it.
    path: Option<String>,
}

/// The chats whose clone is being made.
#[derive(Debug, Default)]
pub struct WorkspaceHub {
    running: Mutex<HashMap<ChatId, Running>>,
}

/// The latest-only key of a chat's `chat.workspace` (S2).
pub fn workspace_key(chat: &ChatId) -> String {
    format!("{}:{}", method::CHAT_WORKSPACE, chat.as_str())
}

/// The workspace operations' inputs for this daemon.
pub fn env(shared: &Shared) -> WorkspaceEnv {
    WorkspaceEnv {
        git: shared.resolver.git_path().map(PathBuf::from),
        home: shared.home.clone(),
        clones_root: shared.services.clones_root.clone(),
        global_excludes: shared.services.global_excludes.clone(),
    }
}

/// `chat.workspace`'s params for a record (S2).
pub fn params_of(chat: &ChatId, record: &WorkspaceRecord) -> ChatWorkspaceParams {
    let clone = record.kind == WorkspaceKind::Clone && record.path.is_some();
    ChatWorkspaceParams {
        chat_id: chat.as_str().to_owned(),
        state: record.state,
        kind: record.kind,
        path: record.path.clone(),
        branch: clone.then(|| workspace::branch_name(chat)),
        start_folder: record.start_folder.clone(),
        source_branch: record.source_branch.clone(),
        base_commit: record.base_commit.clone(),
        report: record.report.clone(),
        reason: record.reason,
        message: record.message.clone(),
    }
}

fn preparing_params(chat: &ChatId, path: Option<String>) -> ChatWorkspaceParams {
    ChatWorkspaceParams {
        chat_id: chat.as_str().to_owned(),
        state: WorkspaceState::Preparing,
        kind: WorkspaceKind::Clone,
        branch: path.as_ref().map(|_| workspace::branch_name(chat)),
        path,
        start_folder: None,
        source_branch: None,
        base_commit: None,
        report: None,
        reason: None,
        message: None,
    }
}

fn line(params: &ChatWorkspaceParams) -> String {
    notification_line(method::CHAT_WORKSPACE, serde_json::to_value(params).ok())
}

/// Sends `chat.workspace` to every connection (S2).
fn broadcast(shared: &Shared, params: &ChatWorkspaceParams) {
    let Ok(chat) = ChatId::parse(&params.chat_id) else {
        return;
    };
    shared
        .chats
        .broadcast(&workspace_key(&chat), method::CHAT_WORKSPACE, &line(params));
}

impl WorkspaceHub {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<ChatId, Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn preparing(&self, chat: &ChatId) -> Option<(watch::Receiver<bool>, Option<String>)> {
        self.lock()
            .get(chat)
            .map(|r| (r.done.clone(), r.path.clone()))
    }

    fn set_path(&self, chat: &ChatId, path: Option<String>) {
        if let Some(running) = self.lock().get_mut(chat) {
            running.path = path;
        }
    }

    /// Cancels a preparation in flight and waits for it to end, its partial folder gone (X1).
    pub async fn cancel_and_wait(&self, chat: &ChatId) {
        let found = self
            .lock()
            .get(chat)
            .map(|r| (Arc::clone(&r.cancel), r.done.clone()));
        if let Some((cancel, mut done)) = found {
            cancel.cancel();
            let _ = done.wait_for(|d| *d).await;
        }
    }

    /// Whether the chat's clone is being made.
    pub fn is_preparing(&self, chat: &ChatId) -> bool {
        self.lock().contains_key(chat)
    }
}

/// Starts making the chat's workspace in the background, unless already started; `chat.create` and run starts call it (W1, N2, W7).
pub fn start(shared: &Arc<Shared>, chat: &ChatId, folder: &str, attempts: u32) {
    let hub = Arc::clone(&shared.workspaces);
    let cancel = Arc::new(CancelToken::new());
    let (done_tx, done_rx) = watch::channel(false);
    {
        let mut running = hub.lock();
        if running.contains_key(chat) {
            return;
        }
        running.insert(
            chat.clone(),
            Running {
                cancel: Arc::clone(&cancel),
                done: done_rx,
                path: None,
            },
        );
    }
    broadcast(shared, &preparing_params(chat, None));
    let shared = Arc::clone(shared);
    let chat = chat.clone();
    let folder = PathBuf::from(folder);
    tokio::spawn(async move {
        let env = env(&shared);
        let store = Arc::clone(&shared.store);
        let task_shared = Arc::clone(&shared);
        let task_chat = chat.clone();
        let task_cancel = Arc::clone(&cancel);
        let outcome = tokio::task::spawn_blocking(move || {
            let mut on_path = |record: &WorkspaceRecord| {
                task_shared
                    .workspaces
                    .set_path(&task_chat, record.path.clone());
                broadcast(&task_shared, &params_of(&task_chat, record));
            };
            workspace::prepare(
                &env,
                &store,
                &task_chat,
                &folder,
                attempts,
                &task_cancel,
                &mut on_path,
            )
        })
        .await;
        shared.workspaces.lock().remove(&chat);
        let _ = done_tx.send(true);
        match outcome {
            Ok(Prepared::Done(record)) => {
                tracing::info!(chat = %chat, state = ?record.state, "the chat's workspace is prepared");
                broadcast(&shared, &params_of(&chat, &record));
            }
            Ok(Prepared::Cancelled) => {
                tracing::info!(chat = %chat, "the chat's clone was cancelled");
            }
            Err(e) => {
                tracing::warn!(chat = %chat, error = %e, "preparing the chat's workspace panicked");
            }
        }
    });
}

/// At a run start: makes a clone for a chat that has none yet, re-checks a read-only reason, retries a first failure, and waits while the clone is made; a Stop ends the wait (W1, W7, N2).
pub async fn ensure_for_run(
    shared: &Arc<Shared>,
    chat: &ChatId,
    folder: &str,
    cancel: &CancelToken,
) {
    if !shared.workspaces.is_preparing(chat) {
        let store = Arc::clone(&shared.store);
        let target = chat.clone();
        let record = tokio::task::spawn_blocking(move || store.read_workspace(&target))
            .await
            .ok()
            .and_then(Result::ok);
        let attempts = match record {
            None => None,
            Some(None) => Some(0),
            Some(Some(r)) => match r.state {
                WorkspaceState::ReadOnly => Some(r.attempts),
                WorkspaceState::Failed if r.attempts < MAX_ATTEMPTS => Some(r.attempts),
                _ => None,
            },
        };
        if let Some(attempts) = attempts {
            start(shared, chat, folder, attempts);
        }
    }
    let Some((mut done, _)) = shared.workspaces.preparing(chat) else {
        return;
    };
    tokio::select! {
        _ = done.wait_for(|d| *d) => {}
        () = cancel.cancelled() => {}
    }
}

/// The chat's current `chat.workspace` line, for a new subscriber (S2); `None` for a chat with no workspace yet. Blocking.
pub fn current_line(hub: &WorkspaceHub, store: &Store, chat: &ChatId) -> Option<String> {
    if let Some((_, path)) = hub.preparing(chat) {
        return Some(line(&preparing_params(chat, path)));
    }
    let record = store.read_workspace(chat).ok()??;
    Some(line(&params_of(chat, &record)))
}

/// The chat's workspace state for `chat.list` and `chat.get` (PR1). Blocking.
pub fn state_of(hub: &WorkspaceHub, store: &Store, chat: &ChatId) -> Option<WorkspaceState> {
    if hub.is_preparing(chat) {
        return Some(WorkspaceState::Preparing);
    }
    store.read_workspace(chat).ok().flatten().map(|r| r.state)
}
