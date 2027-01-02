//! `task.changes` and `task.diff` (b4 DM): they only read, off the main threads and one after another per window, and no path or text goes to a log.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value};
use svapna_agent::gate::GateBook;
use svapna_agent::permit;
use svapna_agent::task::{FINISHED_TYPE, start_commit_of};
use svapna_agent::workspace::{self, TaskSpan, WorkspaceError};
use svapna_policy::{Action, Context, Decision, Engine, Mode, ReasonKind, ToolClass};
use svapna_protocol::{
    HiddenWhy, InvalidParamsReason, RulesState, TaskChangesParams, TaskChangesResult,
    TaskDiffParams, method,
};
use svapna_store::{ChatId, Store};
use tokio::sync::oneshot;

use crate::chats::{ChatError, blocking, known, params_as};
use crate::conn::Shared;
use crate::finding::{Running, answered, place_of};
use crate::workspaces;

/// The most files one answer has (DM1).
const MOST_FILES: usize = 100;

/// The place in one connection's line of reads: each waits for the one before it.
#[derive(Default)]
pub struct Line {
    last: Option<oneshot::Receiver<()>>,
}

impl Line {
    /// Runs `read` after every read asked for before it.
    fn after<T: Send + 'static>(
        &mut self,
        read: impl Future<Output = Result<T, ChatError>> + Send + 'static,
    ) -> impl Future<Output = Result<T, ChatError>> + Send + 'static {
        let (done, next) = oneshot::channel::<()>();
        let before = self.last.replace(next);
        async move {
            let _done = done;
            if let Some(before) = before {
                // Ends with an error, when the read before it is dropped.
                let _ = before.await;
            }
            read.await
        }
    }
}

/// Starts one of the two methods; `None` for any other.
pub fn start(
    shared: &Arc<Shared>,
    line: &mut Line,
    name: &str,
    params: Option<&Value>,
) -> Option<(&'static str, Running)> {
    let shared = Arc::clone(shared);
    let (name, running) = match name {
        method::TASK_CHANGES => (
            method::TASK_CHANGES,
            params_as(params).map(|p| answered(line.after(changes(shared, p)))),
        ),
        method::TASK_DIFF => (
            method::TASK_DIFF,
            params_as(params).map(|p| answered(line.after(diff(shared, p)))),
        ),
        _ => return None,
    };
    let running = running.unwrap_or_else(|e| Box::pin(async { Err(e) }));
    Some((name, running))
}

fn no_change() -> ChatError {
    ChatError::Reason(InvalidParamsReason::NoChange)
}

/// The two ends of the task's change: its commit, or the tree of the gate card that waits (DM1, DM4).
fn span_of(store: &Store, chat: &ChatId, task: &str) -> Result<TaskSpan, ChatError> {
    let tasks = store.read_tasks(chat)?;
    let text = |record: &Map<String, Value>, key: &str| {
        record.get(key).and_then(Value::as_str).map(str::to_owned)
    };
    let finished = tasks.iter().rev().find(|r| {
        r.get("type").and_then(Value::as_str) == Some(FINISHED_TYPE)
            && r.get("taskId").and_then(Value::as_str) == Some(task)
    });
    if let Some(record) = finished {
        return text(record, "commit")
            .map(TaskSpan::Commit)
            .ok_or_else(no_change);
    }
    let mut book = GateBook::default();
    store.scan_messages(chat, |record| {
        book.apply(&record);
        ControlFlow::Continue(())
    })?;
    let tree = book.held_tree(task).ok_or_else(no_change)?;
    let start = start_commit_of(&tasks, task).ok_or_else(no_change)?;
    Ok(TaskSpan::Held {
        start,
        tree: tree.id.clone(),
    })
}

/// The top of the user's repository, when `folder` is its subfolder `start`.
fn own_root(folder: &Path, start: &str) -> PathBuf {
    let depth = start.split('/').filter(|part| !part.is_empty()).count();
    folder
        .ancestors()
        .nth(depth)
        .unwrap_or(folder)
        .to_path_buf()
}

/// What the user's rules say about reading a changed file (CV9).
pub struct Rules {
    view: svapna_agent::RulesView,
    /// None when no deny rule is about reading; else with the roots of the private copy and of the user's own folder, which a rule can name in full.
    judge: Option<(Engine, Context, [PathBuf; 2])>,
}

impl Rules {
    /// The rules of the chat's project, as they are now. Blocking.
    pub fn of(shared: &Shared, chat: &ChatId) -> Result<Self, ChatError> {
        let place = place_of(shared, chat)?;
        let view = shared.rules.current(&place.project);
        let denies = view
            .rules
            .rules()
            .iter()
            .any(|r| r.verdict == Decision::Deny && r.class == ToolClass::Read);
        let judge = denies.then(|| {
            let profile = svapna_winsys::folders::profile_dir().unwrap_or_default();
            let shell = crate::conn::shell_of(shared);
            let context =
                permit::context(&place.root, &place.start, &shared.home, &profile, &shell);
            let own = own_root(&place.folder, &place.start);
            (Engine::new(), context, [place.root, own])
        });
        Ok(Self { view, judge })
    }

    pub fn hidden(&self, path: &str) -> Option<HiddenWhy> {
        if self.view.state == RulesState::Unreadable {
            return Some(HiddenWhy::RulesUnreadable);
        }
        let (engine, context, roots) = self.judge.as_ref()?;
        let is_denied = roots.iter().any(|root| {
            let action = Action::Read {
                path: permit::start_folder(root, path)
                    .to_string_lossy()
                    .into_owned(),
            };
            permit::judge(engine, &action, Mode::Ask, &self.view, context)
                .reasons
                .iter()
                .any(|r| r.kind == ReasonKind::UserDeny)
        });
        is_denied.then_some(HiddenWhy::DenyRule)
    }
}

/// A failed read; git's own words can hold a path, so only its kind is logged (DM3).
fn failed(chat: &ChatId, error: &WorkspaceError) -> ChatError {
    let (kind, answer) = match error {
        WorkspaceError::NoClone | WorkspaceError::Damaged { .. } | WorkspaceError::Unclaimed(_) => {
            (
                "the private copy can't be used",
                ChatError::Reason(InvalidParamsReason::ReadOnly),
            )
        }
        _ => ("git failed", ChatError::Internal),
    };
    tracing::warn!(chat = %chat, kind, "a task's change could not be read");
    answer
}

async fn changes(
    shared: Arc<Shared>,
    params: TaskChangesParams,
) -> Result<TaskChangesResult, ChatError> {
    let chat = ChatId::parse(&params.chat_id).map_err(|_| ChatError::InvalidParams)?;
    known(&shared, &chat).await?;
    blocking(move || {
        let span = span_of(&shared.store, &chat, &params.task_id)?;
        let rules = Rules::of(&shared, &chat)?;
        let from = usize::try_from(params.from).unwrap_or(usize::MAX);
        let (files, total) = workspace::task_changes(
            &workspaces::env(&shared),
            &shared.store,
            &chat,
            &span,
            (from, MOST_FILES),
            &|path| rules.hidden(path),
        )
        .map_err(|e| failed(&chat, &e))?;
        Ok(TaskChangesResult {
            files,
            total: u32::try_from(total).unwrap_or(u32::MAX),
        })
    })
    .await?
}

async fn diff(
    shared: Arc<Shared>,
    params: TaskDiffParams,
) -> Result<svapna_protocol::ReviewDiffResult, ChatError> {
    let chat = ChatId::parse(&params.chat_id).map_err(|_| ChatError::InvalidParams)?;
    known(&shared, &chat).await?;
    blocking(move || {
        let span = span_of(&shared.store, &chat, &params.task_id)?;
        let rules = Rules::of(&shared, &chat)?;
        workspace::task_diff(
            &workspaces::env(&shared),
            &shared.store,
            &chat,
            &span,
            &params.path,
            params.reveal == Some(true),
            &|path| rules.hidden(path),
        )
        .map_err(|e| failed(&chat, &e))?
        .ok_or(ChatError::Reason(InvalidParamsReason::UnknownPath))
    })
    .await?
}
