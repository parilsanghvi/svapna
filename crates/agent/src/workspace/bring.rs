//! Bringing finished work back to the user's checkout (P2.8): which tasks and in what order, the records, the per-checkout lock, the repair after a crash and the backups' 30 days.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};
use svapna_protocol::{BringBackHeldReason, ChatEvent, TaskClosedAs};
use svapna_store::{ChatId, Store, StoreError, rfc3339_utc};

use super::apply::{self, Change, Consent, Plan};
use super::checks;
use super::commit::InClone;
use super::fsops::{path_key, remove_entry};
use super::place;
use super::{WorkspaceEnv, WorkspaceError};
use crate::task::FINISHED_TYPE;

/// `tasks.jsonl`'s record of a write about to start (W1).
pub const STARTED_TYPE: &str = "bringBackStarted";
/// `tasks.jsonl`'s record of tasks brought back (W3).
pub const BROUGHT_TYPE: &str = "broughtBack";
/// `tasks.jsonl`'s record of tasks held in the clone (H1).
pub const HELD_TYPE: &str = "bringBackHeld";
/// How long backups are kept (W4).
pub const BACKUP_DAYS: u64 = 30;

/// What starts a bring-back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger<'a> {
    /// B1: the task just reached its commit point; only a done task goes, and only when no earlier task waits.
    Closed(&'a str),
    /// H3: the user's "Bring back now": every waiting task, G7's risky paths allowed.
    Click,
    /// O6 A3: the user's Bring back on a review card: exactly its tasks, G7's risky paths allowed only when the card showed them.
    Answered {
        /// The card's tasks, in order.
        task_ids: &'a [String],
        /// The risky paths the card showed.
        consented_risky_paths: &'a [String],
    },
}

/// Why tasks were held (H1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// The tasks held, in order.
    pub task_ids: Vec<String>,
    /// Why.
    pub reason: BringBackHeldReason,
    /// The paths the reason names.
    pub paths: Vec<String>,
    /// For `checkoutNotReady`, what is wrong, as plain copy.
    pub detail: Option<String>,
    /// Where current bytes were saved before a restore (Q2).
    pub saved_to: Option<String>,
    /// R1.1: the chat's last bring-back record already says this, so nothing was stored and no event goes out.
    pub repeat: bool,
}

/// How a bring-back ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing waited to be brought back.
    Nothing,
    /// The changes are in the checkout (W3).
    Brought {
        /// The tasks, in order.
        task_ids: Vec<String>,
        /// The paths written or removed.
        paths: Vec<String>,
        /// The checkout's branch; `None` when detached.
        branch: Option<String>,
    },
    /// Nothing was written, or everything was put back (H1).
    Held(Held),
}

impl Outcome {
    /// The chat event to store for it.
    #[must_use]
    pub fn event(&self) -> Option<ChatEvent> {
        match self {
            Self::Nothing => None,
            Self::Brought {
                task_ids,
                paths,
                branch,
            } => Some(ChatEvent::TaskBroughtBack {
                task_ids: task_ids.clone(),
                paths: paths.clone(),
                branch: branch.clone(),
            }),
            Self::Held(h) if h.repeat => None,
            Self::Held(h) => Some(ChatEvent::TaskBringBackHeld {
                task_ids: h.task_ids.clone(),
                reason: h.reason,
                paths: h.paths.clone(),
                detail: h.detail.clone(),
                saved_to: h.saved_to.clone(),
            }),
        }
    }
}

/// Why a bring-back did not run.
#[derive(Debug)]
pub enum BringError {
    /// The chat has no ready clone (B3).
    ReadOnly,
    /// The clone could not be read or trusted.
    Workspace(WorkspaceError),
    /// A store failure.
    Store(StoreError),
}

impl std::fmt::Display for BringError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReadOnly => f.write_str("the chat has no clone"),
            Self::Workspace(e) => e.fmt(f),
            Self::Store(e) => e.fmt(f),
        }
    }
}

impl From<StoreError> for BringError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

impl From<WorkspaceError> for BringError {
    fn from(e: WorkspaceError) -> Self {
        match e {
            WorkspaceError::Store(e) => Self::Store(e),
            other => Self::Workspace(other),
        }
    }
}

/// Q3: one bring-back at a time per checkout, keyed by its final path, across chats.
static CHECKOUT_LOCKS: Mutex<BTreeMap<String, Arc<Mutex<()>>>> = Mutex::new(BTreeMap::new());

fn checkout_lock(checkout: &Path) -> Arc<Mutex<()>> {
    let key = path_key(checkout);
    let mut locks = CHECKOUT_LOCKS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    Arc::clone(locks.entry(key).or_default())
}

pub(super) fn type_of(record: &Map<String, Value>) -> Option<&str> {
    record.get("type").and_then(Value::as_str)
}

pub(super) fn ids_of(record: &Map<String, Value>) -> Vec<String> {
    strings_of(record, "taskIds")
}

pub(super) fn strings_of(record: &Map<String, Value>, field: &str) -> Vec<String> {
    record
        .get(field)
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
}

/// Every task a `broughtBack` record names (W3, X1).
#[must_use]
pub fn brought_back_tasks(tasks: &[Map<String, Value>]) -> HashSet<String> {
    tasks
        .iter()
        .filter(|r| type_of(r) == Some(BROUGHT_TYPE))
        .flat_map(ids_of)
        .collect()
}

/// One closed task with its commit, from its `finished` mirror.
#[derive(Debug, Clone)]
pub(super) struct Finished {
    pub(super) task_id: String,
    pub(super) closed_as: TaskClosedAs,
    pub(super) commit: Option<String>,
}

fn finished_tasks(tasks: &[Map<String, Value>]) -> Vec<Finished> {
    let mut out: Vec<Finished> = Vec::new();
    for record in tasks.iter().filter(|r| type_of(r) == Some(FINISHED_TYPE)) {
        let Some(task_id) = record.get("taskId").and_then(Value::as_str) else {
            continue;
        };
        if out.iter().any(|f| f.task_id == task_id) {
            continue;
        }
        let closed_as = record
            .get("closedAs")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or(TaskClosedAs::Done);
        out.push(Finished {
            task_id: task_id.to_owned(),
            closed_as,
            commit: record
                .get("commit")
                .and_then(Value::as_str)
                .map(str::to_owned),
        });
    }
    out
}

/// B2, B4: the last brought-back commit (the baseline for none), and the committed tasks after it not brought back, in order.
pub(super) fn waiting(
    tasks: &[Map<String, Value>],
    baseline: Option<&str>,
) -> (Option<String>, Vec<Finished>) {
    let brought = brought_back_tasks(tasks);
    let finished: Vec<Finished> = finished_tasks(tasks)
        .into_iter()
        .filter(|f| f.commit.is_some())
        .collect();
    let last = finished.iter().rposition(|f| brought.contains(&f.task_id));
    let from = last
        .and_then(|i| finished[i].commit.clone())
        .or_else(|| baseline.map(str::to_owned));
    let rest = finished
        .into_iter()
        .skip(last.map_or(0, |i| i + 1))
        .filter(|f| !brought.contains(&f.task_id))
        .collect();
    (from, rest)
}

pub(super) fn now_text(store: &Store) -> String {
    rfc3339_utc(store.clock().now())
}

fn held_record(store: &Store, held: &Held) -> Map<String, Value> {
    let mut record = to_map(json!({
        "type": HELD_TYPE,
        "taskIds": held.task_ids,
        "reason": held.reason,
        "paths": held.paths,
        "at": now_text(store),
    }));
    if let Some(detail) = &held.detail {
        record.insert("detail".to_owned(), Value::from(detail.as_str()));
    }
    if let Some(saved) = &held.saved_to {
        record.insert("savedTo".to_owned(), Value::from(saved.as_str()));
    }
    record
}

fn non_empty(text: Option<&str>) -> Option<&str> {
    text.filter(|t| !t.is_empty())
}

/// R1.1; a Bring back answer since the last hold has no outcome yet, so its hold is no repeat (O6 A4).
fn repeats_last(tasks: &[Map<String, Value>], held: &Held) -> bool {
    let last = tasks.iter().rfind(|r| {
        matches!(type_of(r), Some(STARTED_TYPE | BROUGHT_TYPE | HELD_TYPE))
            || super::review::answers_bring_back(r)
    });
    let Some(last) = last.filter(|r| type_of(r) == Some(HELD_TYPE)) else {
        return false;
    };
    let reason: Option<BringBackHeldReason> = last
        .get("reason")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok());
    ids_of(last) == held.task_ids
        && reason == Some(held.reason)
        && strings_of(last, "paths") == held.paths
        && non_empty(last.get("detail").and_then(Value::as_str))
            == non_empty(held.detail.as_deref())
        && last.get("savedTo").is_none_or(Value::is_null)
        && held.saved_to.is_none()
}

fn store_held(
    store: &Store,
    chat: &ChatId,
    mut held: Held,
    may_repeat: bool,
) -> Result<Outcome, StoreError> {
    if may_repeat && repeats_last(&store.read_tasks(chat)?, &held) {
        held.repeat = true;
        return Ok(Outcome::Held(held));
    }
    store.append_task(chat, &held_record(store, &held))?;
    Ok(Outcome::Held(held))
}

fn store_brought(
    store: &Store,
    chat: &ChatId,
    task_ids: Vec<String>,
    changes: &[Change],
    branch: Option<String>,
) -> Result<Outcome, StoreError> {
    let paths: Vec<String> = changes.iter().map(|c| c.path.clone()).collect();
    let hashes: Map<String, Value> = changes
        .iter()
        .map(|c| {
            (
                c.path.clone(),
                c.after.clone().map_or(Value::Null, Value::from),
            )
        })
        .collect();
    store.append_task(
        chat,
        &to_map(json!({
            "type": BROUGHT_TYPE,
            "taskIds": task_ids,
            "branch": branch,
            "paths": paths,
            "hashes": hashes,
            "at": now_text(store),
        })),
    )?;
    Ok(Outcome::Brought {
        task_ids,
        paths,
        branch,
    })
}

/// A held outcome with no paths or extras.
fn held(task_ids: Vec<String>, reason: BringBackHeldReason, paths: Vec<String>) -> Held {
    Held {
        task_ids,
        reason,
        paths,
        detail: None,
        saved_to: None,
        repeat: false,
    }
}

/// P2.8: brings the chat's waiting tasks into its checkout, or holds them with the reason; every record is in `tasks.jsonl` before this returns. Blocking.
/// # Errors
/// [`BringError::ReadOnly`] for a chat with no ready clone (B3); a clone or store failure.
pub fn bring_back(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    trigger: Trigger<'_>,
) -> Result<Outcome, BringError> {
    super::timed(
        chat,
        "bring_back",
        || bring_back_inner(env, store, chat, trigger),
        |result| if result.is_ok() { "ok" } else { "error" },
    )
}

fn bring_back_inner(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    trigger: Trigger<'_>,
) -> Result<Outcome, BringError> {
    let record = store.read_workspace(chat)?;
    let Some(ready) = crate::task::ready_clone(record.as_ref()) else {
        return Err(BringError::ReadOnly);
    };
    let Some(checkout) = ready.checkout.clone().map(PathBuf::from) else {
        return Err(BringError::ReadOnly);
    };
    let lock = checkout_lock(&checkout);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let tasks = store.read_tasks(chat)?;
    let (from, waiting) = waiting(&tasks, ready.start_base());
    let (task_ids, consent): (Vec<String>, Consent<'_>) = match trigger {
        Trigger::Closed(task_id) => {
            let Some(pos) = waiting.iter().position(|f| f.task_id == task_id) else {
                return Ok(Outcome::Nothing);
            };
            if waiting[pos].closed_as != TaskClosedAs::Done {
                return Ok(Outcome::Nothing);
            }
            if pos > 0 {
                // Q1: an earlier held or abandoned task holds this one; nothing goes without a click.
                return Ok(store_held(
                    store,
                    chat,
                    held(
                        vec![task_id.to_owned()],
                        BringBackHeldReason::EarlierNotBroughtBack,
                        Vec::new(),
                    ),
                    true,
                )?);
            }
            (vec![task_id.to_owned()], Consent::None)
        }
        Trigger::Click => {
            if waiting.is_empty() {
                return Ok(Outcome::Nothing);
            }
            (
                waiting.iter().map(|f| f.task_id.clone()).collect(),
                Consent::All,
            )
        }
        Trigger::Answered {
            task_ids,
            consented_risky_paths,
        } => {
            let first = waiting.iter().take(task_ids.len()).map(|f| &f.task_id);
            if task_ids.is_empty() || !first.eq(task_ids) {
                tracing::warn!(chat = %chat, "a review card's tasks are not the first ones waiting, so nothing is brought back");
                return Ok(Outcome::Nothing);
            }
            (task_ids.to_vec(), Consent::Paths(consented_risky_paths))
        }
    };
    let to = waiting
        .iter()
        .filter(|f| task_ids.contains(&f.task_id))
        .filter_map(|f| f.commit.clone())
        .next_back()
        .ok_or(BringError::ReadOnly)?;
    let mut op = InClone::open(env, store, chat)?;
    let mut needed: Vec<&str> = vec![to.as_str()];
    needed.extend(from.as_deref());
    op.guard(&needed)?;
    let outcome = attempt(
        &op,
        store,
        chat,
        &checkout,
        from.as_deref(),
        &to,
        task_ids,
        consent,
    )?;
    sweep_backups(store);
    Ok(outcome)
}

/// G1 to G7, then W1 to W3 for one change.
#[expect(
    clippy::too_many_arguments,
    reason = "one attempt's inputs, each used once"
)]
fn attempt(
    op: &InClone<'_>,
    store: &Store,
    chat: &ChatId,
    checkout: &Path,
    from: Option<&str>,
    to: &str,
    task_ids: Vec<String>,
    consent: Consent<'_>,
) -> Result<Outcome, BringError> {
    let plan = match apply::check(op, checkout, from, to, consent)? {
        Ok(plan) => plan,
        Err(hold) => {
            return Ok(store_held(
                store,
                chat,
                Held {
                    task_ids,
                    reason: hold.reason,
                    paths: hold.paths,
                    detail: hold.detail,
                    saved_to: None,
                    repeat: false,
                },
                true,
            )?);
        }
    };
    let backup = new_backup_dir(store, chat);
    let plan = match apply::back_up(op, plan, &backup)? {
        Ok(plan) => plan,
        Err(paths) => {
            let _ = remove_entry(&backup);
            return Ok(store_held(
                store,
                chat,
                held(task_ids, BringBackHeldReason::ChangedSince, paths),
                true,
            )?);
        }
    };
    store.append_task(chat, &started_record(store, &task_ids, &plan, &backup))?;
    if let Some((reason, paths)) = apply::restat(&plan) {
        let _ = remove_entry(&backup);
        return Ok(store_held(
            store,
            chat,
            held(task_ids, reason, paths),
            false,
        )?);
    }
    match place::write(op, &plan, &backup) {
        Ok(()) => {
            let branch = apply::branch_with(&op.git, &plan.top);
            Ok(store_brought(store, chat, task_ids, &plan.changes, branch)?)
        }
        Err(why) => {
            tracing::info!(chat = %chat, reason = %why, "a bring-back did not apply; the checkout is put back");
            let saved = place::restore_with(&op.git, &plan, &backup);
            Ok(store_held(
                store,
                chat,
                Held {
                    task_ids,
                    reason: BringBackHeldReason::ApplyFailed,
                    paths: plan.changes.iter().map(|c| c.path.clone()).collect(),
                    detail: None,
                    saved_to: saved,
                    repeat: false,
                },
                false,
            )?)
        }
    }
}

fn started_record(
    store: &Store,
    task_ids: &[String],
    plan: &Plan,
    backup: &Path,
) -> Map<String, Value> {
    to_map(json!({
        "type": STARTED_TYPE,
        "taskIds": task_ids,
        "paths": plan.changes.iter().map(|c| c.path.clone()).collect::<Vec<_>>(),
        "checkout": plan.top.to_string_lossy(),
        "backup": backup.to_string_lossy(),
        "changes": plan.changes.iter().map(Change::to_json).collect::<Vec<_>>(),
        "created": plan.created,
        "at": now_text(store),
    }))
}

fn millis(t: SystemTime) -> u128 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// `workspaces\backups\<millis>-<chat short>-<uuid>\` (W4).
fn new_backup_dir(store: &Store, chat: &ChatId) -> PathBuf {
    svapna_store::layout::backups_dir(store.root()).join(format!(
        "{}-{}-{}",
        millis(store.clock().now()),
        chat.short(),
        uuid::Uuid::now_v7().simple()
    ))
}

/// W4: deletes backup folders older than 30 days by the time in their name; best effort.
pub fn sweep_backups(store: &Store) {
    let dir = svapna_store::layout::backups_dir(store.root());
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    let now = millis(store.clock().now());
    let keep = Duration::from_secs(BACKUP_DAYS * 24 * 60 * 60).as_millis();
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(made) = name.split('-').next().and_then(|m| m.parse::<u128>().ok()) else {
            continue;
        };
        if now.saturating_sub(made) > keep
            && let Err(e) = remove_entry(&entry.path())
        {
            tracing::warn!(path = %entry.path().display(), error = %e, "an old backup could not be deleted");
        }
    }
}

/// The last `bringBackStarted` with no later `broughtBack` or `bringBackHeld` for its tasks (W5).
fn unfinished(tasks: &[Map<String, Value>]) -> Option<&Map<String, Value>> {
    let (pos, started) = tasks
        .iter()
        .enumerate()
        .rfind(|(_, r)| type_of(r) == Some(STARTED_TYPE))?;
    let ids = ids_of(started);
    let ended = tasks[pos + 1..]
        .iter()
        .any(|r| matches!(type_of(r), Some(BROUGHT_TYPE | HELD_TYPE)) && ids_of(r) == ids);
    (!ended).then_some(started)
}

/// W5: finishes a write cut off by a crash: `broughtBack` when every path holds its postimage, else everything put back and the tasks held `interrupted`. Blocking.
/// # Errors
/// A store failure.
pub fn repair(env: &WorkspaceEnv, store: &Store, chat: &ChatId) -> Result<Outcome, BringError> {
    let tasks = store.read_tasks(chat)?;
    let Some(started) = unfinished(&tasks).cloned() else {
        return Ok(Outcome::Nothing);
    };
    let task_ids = ids_of(&started);
    let Some(top) = started
        .get("checkout")
        .and_then(Value::as_str)
        .map(PathBuf::from)
    else {
        return Ok(Outcome::Nothing);
    };
    let backup = started
        .get("backup")
        .and_then(Value::as_str)
        .map_or_else(PathBuf::new, PathBuf::from);
    let changes: Vec<Change> = started
        .get("changes")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |a| {
            a.iter().filter_map(Change::from_json).collect()
        });
    let plan = Plan {
        top: top.clone(),
        changes,
        created: strings_of(&started, "created"),
        patch: None,
        drivers: Vec::new(),
    };
    let Some(git) = env.runner() else {
        tracing::warn!(chat = %chat, "git is missing, so an interrupted bring-back waits for the next start");
        return Ok(Outcome::Nothing);
    };
    let lock = checkout_lock(&top);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(drivers) = checks::read_driver_names(&git, &top) else {
        tracing::warn!(chat = %chat, "the checkout's config could not be read, so an interrupted bring-back waits for the next start");
        return Ok(Outcome::Nothing);
    };
    let plan = Plan { drivers, ..plan };
    if place::verify_with(&git, &plan, &backup) {
        let branch = apply::branch_with(&git, &top);
        return Ok(store_brought(store, chat, task_ids, &plan.changes, branch)?);
    }
    let saved = place::restore_with(&git, &plan, &backup);
    Ok(store_held(
        store,
        chat,
        Held {
            task_ids,
            reason: BringBackHeldReason::Interrupted,
            paths: plan.changes.iter().map(|c| c.path.clone()).collect(),
            detail: None,
            saved_to: saved,
            repeat: false,
        },
        false,
    )?)
}

/// The event a `broughtBack` or `bringBackHeld` record stands for.
fn event_of_task_record(record: &Map<String, Value>) -> Option<ChatEvent> {
    let task_ids = ids_of(record);
    let paths = strings_of(record, "paths");
    let text = |field: &str| record.get(field).and_then(Value::as_str).map(str::to_owned);
    match type_of(record) {
        Some(BROUGHT_TYPE) => Some(ChatEvent::TaskBroughtBack {
            task_ids,
            paths,
            branch: text("branch"),
        }),
        Some(HELD_TYPE) => Some(ChatEvent::TaskBringBackHeld {
            task_ids,
            reason: record
                .get("reason")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())?,
            paths,
            detail: text("detail"),
            saved_to: text("savedTo"),
        }),
        _ => None,
    }
}

/// For each task set no later record names, the event of its last `broughtBack` or `bringBackHeld` record when its last stored event differs (a crash between the two, R1.3), in `tasks.jsonl` order.
/// # Errors
/// A store failure.
pub fn missing_events(store: &Store, chat: &ChatId) -> Result<Vec<ChatEvent>, StoreError> {
    let tasks = store.read_tasks(chat)?;
    let mut last: Vec<(Vec<String>, ChatEvent)> = Vec::new();
    for record in &tasks {
        let Some(event) = event_of_task_record(record) else {
            continue;
        };
        let ids = ids_of(record);
        last.retain(|(known, _)| *known != ids);
        last.push((ids, event));
    }
    if last.is_empty() {
        return Ok(Vec::new());
    }
    let mut stored: BTreeMap<Vec<String>, ChatEvent> = BTreeMap::new();
    store.scan_messages(chat, |record| {
        if !matches!(
            type_of(&record),
            Some("taskBroughtBack" | "taskBringBackHeld")
        ) {
            return ControlFlow::Continue(());
        }
        if let Some(event) = crate::records::event_of_record_owned(record) {
            let ids = match &event {
                ChatEvent::TaskBroughtBack { task_ids, .. }
                | ChatEvent::TaskBringBackHeld { task_ids, .. } => task_ids.clone(),
                _ => return ControlFlow::Continue(()),
            };
            stored.insert(ids, event);
        }
        ControlFlow::Continue(())
    })?;
    let superseded = |i: usize, ids: &[String]| {
        last[i + 1..]
            .iter()
            .any(|(later, _)| later.iter().any(|id| ids.contains(id)))
    };
    Ok(last
        .iter()
        .enumerate()
        .filter(|(i, (ids, event))| !superseded(*i, ids) && stored.get(ids) != Some(event))
        .map(|(_, (_, event))| event.clone())
        .collect())
}

pub(super) fn to_map(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}
