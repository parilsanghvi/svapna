//! Bringing finished work back to the user's checkout (P2.8): which tasks and in what order, the records, the per-checkout lock, the repair after a crash and the backups' 30 days.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};
use svapna_protocol::{
    BranchAt, BringBackChoice, BringBackClash, BringBackHeldReason, BringBackKeep, ChatEvent,
    HarnessNoteKind, TaskClosedAs,
};
use svapna_store::{ChatId, Store, StoreError, rfc3339_utc};

use super::apply::{self, Change, Consent, Hold, Plan};
use super::branch::{self, ChatBranch, held_branch};
use super::catch_up;
use super::checks;
use super::choose::{self, Decided, Look};
use super::commit::{InClone, clear_dead_locks};
use super::fsops::{path_key, remove_entry};
use super::git::Git;
use super::keep::{self, KEPT_REF};
use super::place;
use super::{WorkspaceEnv, WorkspaceError};
use crate::task::FINISHED_TYPE;

/// `tasks.jsonl`'s record of a write about to start (W1).
pub const STARTED_TYPE: &str = "bringBackStarted";
/// `tasks.jsonl`'s record of tasks brought back (W3).
pub const BROUGHT_TYPE: &str = "broughtBack";
/// `tasks.jsonl`'s record of tasks held in the clone (H1).
pub const HELD_TYPE: &str = "bringBackHeld";
/// The `broughtBack` field naming the kept commit, when one was made (#304 K5).
const BASE_FIELD: &str = "base";
/// The `bringBackStarted` field naming it before the branch moves (#304 R1).
const KEPT_COMMIT_FIELD: &str = "keptCommit";
/// The checkout's commit right before the write, in both records (V2.5 D2 MB1).
const HEAD_FIELD: &str = "headCommit";
/// The `bringBackHeld` fields for `otherBranch` (catch-up B5).
const FOLDER_BRANCH_FIELD: &str = "folderBranch";
const CHAT_BRANCH_FIELD: &str = "chatBranch";
const BRANCH_GONE_FIELD: &str = "chatBranchGone";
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
    /// For `clash`: the files to choose a version of (#304 C2).
    pub clashes: Option<Vec<BringBackClash>>,
    /// For `clash`: how many files the change has.
    pub total: Option<u32>,
    /// For `clash`: how many files would be written apart from the clashes.
    pub others: Option<u32>,
    /// For `otherBranch`: where the folder is, and the chat's branch (catch-up B5).
    pub branches: Option<(BranchAt, BranchAt)>,
    /// For `otherBranch`: the folder's repo has no such chat's branch any more.
    pub branch_gone: bool,
    /// R1.1: the chat's last bring-back record already says this, so nothing was stored and no event goes out.
    pub repeat: bool,
}

/// What the user's choices did to a brought-back change (#304).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    /// The paths they kept their own version of.
    pub kept: Vec<String>,
    /// Of those, the ones the private copy never gets (K6).
    pub kept_hidden: Vec<String>,
    /// Of `kept`, the ones the user had deleted.
    pub kept_deleted: Vec<String>,
    /// The paths where their own version was replaced and backed up (V5).
    pub replaced: Vec<String>,
    /// The folder with the replaced versions, and until when it is kept.
    pub backup: Option<(String, String)>,
    /// Nothing was written to the folder (K9).
    pub nothing_written: bool,
}

impl Chosen {
    /// K7's note for the agent, on the change's last task; `None` when nothing was kept.
    fn note(&self, task_ids: &[String]) -> Option<ChatEvent> {
        if self.kept.is_empty() {
            return None;
        }
        let hidden = |path: &&String| self.kept_hidden.contains(path);
        let told = |path| (String::as_str(path), self.kept_deleted.contains(path));
        let taken = self.kept.iter().filter(|p| !hidden(p));
        Some(ChatEvent::HarnessNote {
            task_id: task_ids.last()?.clone(),
            text: crate::history::kept_note(
                taken.map(told),
                self.kept.iter().filter(hidden).map(told),
            ),
            kind: Some(HarnessNoteKind::Kept),
        })
    }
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
        /// What the user's choices left (#304).
        chosen: Chosen,
    },
    /// Nothing was written, or everything was put back (H1).
    Held(Held),
}

impl Outcome {
    /// The chat events to store for it: its own, then the note about what the user kept (#304 K7).
    #[must_use]
    pub fn events(&self) -> Vec<ChatEvent> {
        let note = match self {
            Self::Brought {
                task_ids, chosen, ..
            } => chosen.note(task_ids),
            _ => None,
        };
        self.event().into_iter().chain(note).collect()
    }

    /// The chat event to store for it.
    #[must_use]
    pub fn event(&self) -> Option<ChatEvent> {
        match self {
            Self::Nothing => None,
            Self::Brought {
                task_ids,
                paths,
                branch,
                chosen,
            } => Some(brought_event(
                task_ids.clone(),
                paths.clone(),
                branch.clone(),
                chosen,
            )),
            Self::Held(h) if h.repeat => None,
            Self::Held(h) => Some(ChatEvent::TaskBringBackHeld {
                task_ids: h.task_ids.clone(),
                reason: h.reason,
                paths: h.paths.clone(),
                detail: h.detail.clone(),
                saved_to: h.saved_to.clone(),
                clashes: h.clashes.clone(),
                total: h.total,
                others: h.others,
                folder_branch: h.branches.as_ref().map(|(folder, _)| folder.clone()),
                chat_branch: h.branches.as_ref().map(|(_, chat)| chat.clone()),
                chat_branch_gone: h.branch_gone,
            }),
        }
    }
}

fn brought_event(
    task_ids: Vec<String>,
    paths: Vec<String>,
    branch: Option<String>,
    chosen: &Chosen,
) -> ChatEvent {
    let some = |list: &Vec<String>| (!list.is_empty()).then(|| list.clone());
    let (dir, until) = chosen.backup.clone().unzip();
    ChatEvent::TaskBroughtBack {
        task_ids,
        paths,
        branch,
        kept: some(&chosen.kept),
        replaced: some(&chosen.replaced),
        backup_dir: dir,
        backup_until: until,
        nothing_written: chosen.nothing_written.then_some(true),
    }
}

/// Why a bring-back did not run.
#[derive(Debug)]
pub enum BringError {
    /// The chat has no ready clone (B3).
    ReadOnly,
    /// A choice names a path that isn't in the change, or one twice (#304 P3).
    BadChoice,
    /// "Keep mine" while a task is open (#304 K4).
    KeepNeedsAll,
    /// The clone could not be read or trusted.
    Workspace(WorkspaceError),
    /// A store failure.
    Store(StoreError),
}

impl std::fmt::Display for BringError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReadOnly => f.write_str("the chat has no clone"),
            Self::BadChoice => f.write_str("a choice doesn't fit the change"),
            Self::KeepNeedsAll => f.write_str("a task is open"),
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

pub(super) fn checkout_lock(checkout: &Path) -> Arc<Mutex<()>> {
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

/// The kept commit of a `broughtBack` record or the commit of a `caughtUp` one, which the next change and task start from (#304 K5, catch-up K2).
pub(crate) fn base_of(record: &Map<String, Value>) -> Option<&str> {
    record
        .get(BASE_FIELD)
        .filter(|_| {
            matches!(
                type_of(record),
                Some(BROUGHT_TYPE | catch_up::CAUGHT_UP_TYPE)
            )
        })
        .and_then(Value::as_str)
}

/// What svapna last saw in the folder: the last base stored, by order, and its record; the start for none (catch-up words).
pub(super) fn latest_base<'t>(
    tasks: &'t [Map<String, Value>],
    start: Option<&str>,
) -> (Option<String>, Option<&'t Map<String, Value>>) {
    let commits: BTreeMap<String, String> = finished_tasks(tasks)
        .into_iter()
        .filter_map(|f| Some((f.task_id, f.commit?)))
        .collect();
    tasks
        .iter()
        .rev()
        .find_map(|r| {
            let commit = match base_of(r) {
                Some(base) => Some(base.to_owned()),
                None if type_of(r) == Some(BROUGHT_TYPE) => ids_of(r)
                    .iter()
                    .rev()
                    .find_map(|id| commits.get(id).cloned()),
                None => None,
            };
            commit.map(|commit| (Some(commit), Some(r)))
        })
        .unwrap_or_else(|| (start.map(str::to_owned), None))
}

/// B2, B4: the latest base, and the committed tasks after the last one brought back that aren't in the folder, in order.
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
    let (from, _) = latest_base(tasks, baseline);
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
    if let Some(clashes) = &held.clashes {
        record.insert("clashes".to_owned(), json!(clashes));
        record.insert("total".to_owned(), json!(held.total));
        record.insert("others".to_owned(), json!(held.others));
    }
    if let Some((folder, chat)) = &held.branches {
        record.insert(FOLDER_BRANCH_FIELD.to_owned(), json!(folder));
        record.insert(CHAT_BRANCH_FIELD.to_owned(), json!(chat));
        record.insert(BRANCH_GONE_FIELD.to_owned(), json!(held.branch_gone));
    }
    record
}

fn clashes_of(record: &Map<String, Value>) -> Option<Vec<BringBackClash>> {
    let clashes = record.get("clashes").filter(|v| !v.is_null())?;
    serde_json::from_value(clashes.clone()).ok()
}

fn count_of(record: &Map<String, Value>, field: &str) -> Option<u32> {
    record
        .get(field)
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
}

fn non_empty(text: Option<&str>) -> Option<&str> {
    text.filter(|t| !t.is_empty())
}

fn is_gone(record: &Map<String, Value>) -> bool {
    record.get(BRANCH_GONE_FIELD).and_then(Value::as_bool) == Some(true)
}

/// Whether a hold names the same two branches as the record.
fn same_branches(record: &Map<String, Value>, held: Option<&(BranchAt, BranchAt)>) -> bool {
    let stored =
        held_branch(record, FOLDER_BRANCH_FIELD).zip(held_branch(record, CHAT_BRANCH_FIELD));
    match (&stored, held) {
        (Some((folder, chat)), Some((now, own))) => {
            branch::same(folder, now) && branch::same(chat, own)
        }
        (None, None) => true,
        _ => false,
    }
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
        && clashes_of(last) == held.clashes
        && count_of(last, "total") == held.total
        && count_of(last, "others") == held.others
        && same_branches(last, held.branches.as_ref())
        && is_gone(last) == held.branch_gone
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

/// Stores the record that closes a `bringBackStarted`, and whether it is on the disk, so that the backups and the ref may go (issue 340 FS5).
fn close(store: &Store, chat: &ChatId, record: &Map<String, Value>) -> Result<bool, StoreError> {
    store.append_task(chat, record)?;
    let flushed = store.flush_tasks(chat);
    if let Err(e) = &flushed {
        tracing::warn!(chat = %chat, error = %e, "the end of a bring-back isn't on the disk yet; its backups stay until the next start");
    }
    Ok(flushed.is_ok())
}

/// As [`store_held`], for a hold that closes a `bringBackStarted`; whether it is on the disk (issue 340 FS5).
fn close_held(store: &Store, chat: &ChatId, held: Held) -> Result<(Outcome, bool), StoreError> {
    let on_disk = close(store, chat, &held_record(store, &held))?;
    Ok((Outcome::Held(held), on_disk))
}

/// What a finished write left, from the plan or from its `bringBackStarted` record.
struct Finish<'a> {
    task_ids: Vec<String>,
    /// The paths written, with their postimages.
    written: &'a [Change],
    /// The paths that already held the change.
    done: &'a [Change],
    branch: Option<String>,
    /// The checkout's commit right before the write (V2.5 D2 MB1).
    head: Option<String>,
    chosen: Chosen,
    /// The kept commit, when one was made.
    base: Option<String>,
}

/// The `broughtBack` record of a finished write, and its outcome.
fn brought(store: &Store, end: Finish<'_>) -> (Map<String, Value>, Outcome) {
    let mut all: Vec<&Change> = end.written.iter().chain(end.done).collect();
    all.sort_by(|a, b| a.path.cmp(&b.path));
    let paths: Vec<String> = all.iter().map(|c| c.path.clone()).collect();
    let hashes: Map<String, Value> = all
        .iter()
        .map(|c| {
            (
                c.path.clone(),
                c.after.clone().map_or(Value::Null, Value::from),
            )
        })
        .collect();
    let mut record = to_map(json!({
        "type": BROUGHT_TYPE,
        "taskIds": end.task_ids,
        "branch": end.branch,
        (HEAD_FIELD): end.head,
        "paths": paths,
        "hashes": hashes,
        "at": now_text(store),
    }));
    let chosen = &end.chosen;
    for (field, list) in [
        ("kept", &chosen.kept),
        ("keptHidden", &chosen.kept_hidden),
        ("keptDeleted", &chosen.kept_deleted),
        ("replaced", &chosen.replaced),
    ] {
        if !list.is_empty() {
            record.insert(field.to_owned(), json!(list));
        }
    }
    if let Some((dir, until)) = &chosen.backup {
        record.insert("backupDir".to_owned(), json!(dir));
        record.insert("backupUntil".to_owned(), json!(until));
    }
    if chosen.nothing_written {
        record.insert("nothingWritten".to_owned(), json!(true));
    }
    if let Some(base) = &end.base {
        record.insert(BASE_FIELD.to_owned(), json!(base));
    }
    let outcome = Outcome::Brought {
        task_ids: end.task_ids,
        paths,
        branch: end.branch,
        chosen: end.chosen,
    };
    (record, outcome)
}

/// The choices' outcome as a stored record has it.
fn chosen_of(record: &Map<String, Value>) -> Chosen {
    let text = |field: &str| record.get(field).and_then(Value::as_str).map(str::to_owned);
    Chosen {
        kept: strings_of(record, "kept"),
        kept_hidden: strings_of(record, "keptHidden"),
        kept_deleted: strings_of(record, "keptDeleted"),
        replaced: strings_of(record, "replaced"),
        backup: text("backupDir").zip(text("backupUntil")),
        nothing_written: record.get("nothingWritten") == Some(&Value::Bool(true)),
    }
}

/// A held outcome with no paths or extras.
fn held(task_ids: Vec<String>, reason: BringBackHeldReason, paths: Vec<String>) -> Held {
    Held {
        task_ids,
        reason,
        paths,
        detail: None,
        saved_to: None,
        clashes: None,
        total: None,
        others: None,
        branches: None,
        branch_gone: false,
        repeat: false,
    }
}

/// A check's hold on the tasks it stopped.
fn held_by(task_ids: Vec<String>, hold: Hold) -> Held {
    let clash = hold.clash;
    Held {
        detail: hold.detail,
        total: clash.as_ref().map(|c| c.total),
        others: clash.as_ref().map(|c| c.others),
        clashes: clash.map(|c| c.list),
        branches: hold.branches.map(|b| *b),
        branch_gone: hold.branch_gone,
        ..held(task_ids, hold.reason, hold.paths)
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
    bring_back_with(env, store, chat, trigger, &[])
}

/// As [`bring_back`], with the user's version choices for clashing files (#304 P1). Blocking.
/// # Errors
/// As for [`bring_back`].
pub fn bring_back_with(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    trigger: Trigger<'_>,
    choices: &[BringBackChoice],
) -> Result<Outcome, BringError> {
    let unasked = matches!(trigger, Trigger::Closed(_));
    super::timed(
        chat,
        "bring_back",
        || bring_back_inner(env, store, chat, trigger, choices, unasked),
        |result| if result.is_ok() { "ok" } else { "error" },
    )
}

/// As [`bring_back`] for a trigger nobody waits on an answer for, so a failure holds the tasks (pol0 HF1). Blocking.
/// # Errors
/// As for [`bring_back`], when the tasks can't be held for it either (HF3, HF4).
pub fn bring_back_unasked(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    trigger: Trigger<'_>,
) -> Result<Outcome, BringError> {
    super::timed(
        chat,
        "bring_back",
        || bring_back_inner(env, store, chat, trigger, &[], true),
        |result| if result.is_ok() { "ok" } else { "error" },
    )
}

/// P3 and K4, before a press with choices stores anything; `task_open` is whether the chat has an open task. Blocking.
/// # Errors
/// [`BringError::BadChoice`] or [`BringError::KeepNeedsAll`]; else as for [`bring_back`].
pub fn check_choices(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    choices: &[BringBackChoice],
    task_open: bool,
) -> Result<(), BringError> {
    if choices.is_empty() {
        return Ok(());
    }
    let record = store.read_workspace(chat)?;
    let ready = crate::task::ready_clone(record.as_ref()).ok_or(BringError::ReadOnly)?;
    let (from, waiting) = waiting(&store.read_tasks(chat)?, ready.start_base());
    let to = waiting
        .iter()
        .rev()
        .find_map(|f| f.commit.as_deref())
        .ok_or(BringError::BadChoice)?;
    let (changes, _) = super::commit::whole_change(env, store, chat, from.as_deref(), to)?;
    let paths: HashSet<String> = changes.into_iter().map(|c| c.path).collect();
    if !choose::all_named(choices, &paths) {
        return Err(BringError::BadChoice);
    }
    if task_open && choices.iter().any(|c| c.keep == BringBackKeep::Mine) {
        return Err(BringError::KeepNeedsAll);
    }
    Ok(())
}

fn bring_back_inner(
    env: &WorkspaceEnv,
    store: &Store,
    chat: &ChatId,
    trigger: Trigger<'_>,
    choices: &[BringBackChoice],
    unasked: bool,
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
    let failed_for = unasked.then(|| task_ids.clone());
    let attempt = || {
        let mut op = InClone::open(env, store, chat)?;
        let mut needed: Vec<&str> = vec![to.as_str()];
        needed.extend(from.as_deref());
        op.guard(&needed)?;
        Attempt {
            op: &mut op,
            store,
            chat,
            checkout: &checkout,
            chat_branch: ChatBranch::of(&tasks, ready),
            task_ids,
        }
        .run(from.as_deref(), &to, consent, choices)
    };
    let outcome = match (attempt(), failed_for) {
        (Err(e), Some(task_ids)) if can_hold(&e) => {
            let changes = super::commit::whole_change(env, store, chat, from.as_deref(), &to);
            let paths = changes.map(|(c, _)| c.into_iter().map(|c| c.path).collect());
            hold_failed(store, chat, task_ids, paths.unwrap_or_default(), e)?
        }
        (result, _) => result?,
    };
    sweep_backups(store);
    Ok(outcome)
}

/// Whether a failed bring-back can be tried again from the held line: a private copy that is damaged or gone has its own notice (pol0 HF3).
fn can_hold(e: &BringError) -> bool {
    match e {
        BringError::Store(_) => true,
        BringError::Workspace(e) => !matches!(
            e,
            WorkspaceError::NoClone
                | WorkspaceError::Damaged { .. }
                | WorkspaceError::Unclaimed(_)
                | WorkspaceError::Cancelled
        ),
        _ => false,
    }
}

/// Holds the tasks of a bring-back that failed with no one waiting for its answer; the failure itself when that can't be stored either (pol0 HF1, HF4).
fn hold_failed(
    store: &Store,
    chat: &ChatId,
    task_ids: Vec<String>,
    paths: Vec<String>,
    why: BringError,
) -> Result<Outcome, BringError> {
    let failed = held(task_ids, BringBackHeldReason::ApplyFailed, paths);
    match store_held(store, chat, failed, true) {
        Ok(outcome) => {
            tracing::warn!(chat = %chat, error = %why, "a finished task could not be brought back, so it is held");
            Ok(outcome)
        }
        Err(_) => Err(why),
    }
}

/// One bring-back of one change, under the checkout's lock.
struct Attempt<'o, 'e> {
    op: &'o mut InClone<'e>,
    store: &'o Store,
    chat: &'o ChatId,
    checkout: &'o Path,
    chat_branch: ChatBranch,
    task_ids: Vec<String>,
}

/// Everything R1's first step made.
struct Ready {
    plan: Plan,
    done: Vec<Change>,
    chosen: Chosen,
    kept_commit: Option<String>,
}

/// Why R1's first step made nothing.
enum NotReady {
    Hold(Hold),
    /// A file changed under the bring-back; always stored, also when the hold is the same as before (R2).
    Moved(Hold),
    Failed(WorkspaceError),
}

impl From<WorkspaceError> for NotReady {
    fn from(e: WorkspaceError) -> Self {
        Self::Failed(e)
    }
}

impl Attempt<'_, '_> {
    fn hold(self, hold: Hold, may_repeat: bool) -> Result<Outcome, BringError> {
        Ok(store_held(
            self.store,
            self.chat,
            held_by(self.task_ids, hold),
            may_repeat,
        )?)
    }

    /// Where the folder is, or the hold when it left the chat's branch (catch-up B5, B7).
    fn on_branch(&self) -> Result<BranchAt, Hold> {
        apply::on_branch(&self.op.git, self.checkout, &self.chat_branch)
    }

    /// The checks, the choices, then R1.
    fn run(
        mut self,
        from: Option<&str>,
        to: &str,
        consent: Consent<'_>,
        choices: &[BringBackChoice],
    ) -> Result<Outcome, BringError> {
        let checked =
            match apply::check(self.op, self.checkout, &self.chat_branch, from, to, consent)? {
                Ok(checked) => checked,
                Err(hold) => return self.hold(hold, true),
            };
        let decided = match Look::take(self.op, &checked).and_then(|look| look.decide(choices)) {
            Ok(decided) => decided,
            Err(hold) => return self.hold(hold, true),
        };
        if decided.write.is_empty() && decided.kept.is_empty() {
            let BranchAt {
                branch,
                head_commit: head,
            } = checked.folder;
            let end = Finish {
                task_ids: self.task_ids,
                written: &[],
                done: &decided.done,
                branch,
                head,
                chosen: Chosen::default(),
                base: None,
            };
            let (record, outcome) = brought(self.store, end);
            self.store.append_task(self.chat, &record)?;
            return Ok(outcome);
        }
        let backup = new_backup_dir(self.store, self.chat);
        let ready = match self.prepare(&checked, decided, &backup) {
            Ok(ready) => ready,
            Err(stop) => {
                self.give_up(&backup);
                return match stop {
                    NotReady::Hold(hold) => self.hold(hold, true),
                    NotReady::Moved(hold) => {
                        let hold = self.on_branch().err().unwrap_or(hold);
                        self.hold(hold, false)
                    }
                    NotReady::Failed(e) => Err(e.into()),
                };
            }
        };
        let folder = match self.on_branch() {
            Ok(folder) => folder,
            Err(hold) => {
                self.give_up(&backup);
                return self.hold(hold, false);
            }
        };
        let mut started = self.started_record(&ready, choices, to, &backup);
        started.insert(HEAD_FIELD.to_owned(), json!(folder.head_commit));
        if let Err(e) = self.store_start(&started) {
            return self.not_started(&ready, &backup, e);
        }
        let moved = apply::restat(&ready.plan);
        let BranchAt {
            branch,
            head_commit: head,
        } = match self.on_branch() {
            Ok(folder) => folder,
            Err(hold) => return self.hold_started(hold, &backup),
        };
        if !moved.is_empty() {
            let hold =
                Look::take(self.op, &checked).map_or_else(|hold| hold, |look| look.again(moved));
            return self.hold_started(hold, &backup);
        }
        if let Err(why) = place::write(self.op, &ready.plan, &backup) {
            tracing::info!(chat = %self.chat, reason = %why, "a bring-back did not apply; the checkout is put back");
            return self.put_back(&ready.plan, &backup, BringBackHeldReason::ApplyFailed);
        }
        if let Some(kept) = &ready.kept_commit
            && let Err(e) = keep::move_to(self.op, Some(kept), &ready.chosen.kept)
        {
            tracing::warn!(chat = %self.chat, error = %e, "the private copy could not take the kept files; everything is put back");
            self.move_back(to, &ready.chosen.kept);
            return self.put_back(&ready.plan, &backup, BringBackHeldReason::ApplyFailed);
        }
        let end = Finish {
            task_ids: self.task_ids,
            written: &ready.plan.changes,
            done: &ready.done,
            branch,
            head,
            chosen: ready.chosen,
            base: ready.kept_commit,
        };
        let has_ref = end.base.is_some();
        let (record, outcome) = brought(self.store, end);
        if close(self.store, self.chat, &record)? && has_ref {
            keep::drop_ref(self.op, KEPT_REF);
        }
        Ok(outcome)
    }

    /// Holds the tasks when the start record is stored but nothing is written yet.
    fn hold_started(mut self, hold: Hold, backup: &Path) -> Result<Outcome, BringError> {
        let stopped = held_by(std::mem::take(&mut self.task_ids), hold);
        let (outcome, on_disk) = close_held(self.store, self.chat, stopped)?;
        if on_disk {
            self.give_up(backup);
        }
        Ok(outcome)
    }

    /// The messages, then the start record, on the disk (issue 340 FS1).
    fn store_start(&self, started: &Map<String, Value>) -> Result<(), StoreError> {
        self.store.flush_messages(self.chat)?;
        self.store.append_task_flushed(self.chat, started)
    }

    /// Nothing is written; a start record still in the file is closed by a hold, else the next start's repair needs the backups (issue 340 FS2, FS3).
    fn not_started(
        mut self,
        ready: &Ready,
        backup: &Path,
        why: StoreError,
    ) -> Result<Outcome, BringError> {
        if !matches!(why, StoreError::LeftBehind { .. }) {
            self.give_up(backup);
            return Err(why.into());
        }
        let paths = ready.plan.changes.iter().map(|c| c.path.clone()).collect();
        let held = held(
            std::mem::take(&mut self.task_ids),
            BringBackHeldReason::ApplyFailed,
            paths,
        );
        match close_held(self.store, self.chat, held) {
            Ok((outcome, on_disk)) => {
                tracing::warn!(chat = %self.chat, error = %why, "a bring-back could not start");
                if on_disk {
                    self.give_up(backup);
                }
                Ok(outcome)
            }
            Err(e) => {
                tracing::error!(chat = %self.chat, error = %e, "a bring-back that could not start could not be held either");
                Err(why.into())
            }
        }
    }

    /// R1's first step: the backups and the kept commit; nothing of the user's changes.
    fn prepare(
        &self,
        checked: &apply::Checked,
        decided: Decided,
        backup: &Path,
    ) -> Result<Ready, NotReady> {
        let again = |moved: Vec<String>| -> NotReady {
            NotReady::Moved(
                Look::take(self.op, checked).map_or_else(|hold| hold, |look| look.again(moved)),
            )
        };
        let hidden = keep::hidden(self.op, &checked.top, &decided.kept)?;
        let mut plan = choose::plan(self.op, checked, decided.write, decided.overruled)?;
        match apply::back_up(self.op, &mut plan, backup)? {
            Ok(moved) if moved.is_empty() => {}
            Ok(moved) => return Err(again(moved)),
            Err(hold) => return Err(NotReady::Hold(hold)),
        }
        let kept_commit = match keep::commit(self.op, checked, &decided.kept, &hidden, backup) {
            Ok(made) => made,
            Err(keep::Stop::Moved(moved)) => return Err(again(moved)),
            Err(keep::Stop::Hold(hold)) => return Err(NotReady::Hold(hold)),
            Err(keep::Stop::Failed(e)) => return Err(NotReady::Failed(e)),
        };
        let kept_deleted = decided
            .kept
            .iter()
            .filter(|k| k.mine.is_none())
            .map(|k| k.change.path.clone())
            .collect();
        let kept: Vec<String> = decided.kept.into_iter().map(|k| k.change.path).collect();
        let until = self.store.clock().now() + Duration::from_secs(BACKUP_DAYS * 24 * 60 * 60);
        let chosen = Chosen {
            kept_hidden: kept
                .iter()
                .filter(|p| hidden.contains(*p))
                .cloned()
                .collect(),
            kept_deleted,
            nothing_written: !kept.is_empty() && plan.changes.is_empty(),
            kept,
            backup: (!decided.replaced.is_empty()).then(|| {
                let files = backup.join("files");
                (files.to_string_lossy().into_owned(), rfc3339_utc(until))
            }),
            replaced: decided.replaced,
        };
        Ok(Ready {
            plan,
            done: decided.done,
            chosen,
            kept_commit,
        })
    }

    /// Drops what R1's first step made for a write that never began.
    fn give_up(&self, backup: &Path) {
        let _ = remove_entry(backup);
        #[cfg(feature = "test-support")]
        crate::seams::bring(crate::seams::BringStep::BackupsGone);
        if keep::has_ref(&self.op.root, KEPT_REF) {
            keep::drop_ref(self.op, KEPT_REF);
        }
    }

    /// The private copy back at the task commit, or damaged when that fails too (R2).
    fn move_back(&mut self, to: &str, kept: &[String]) {
        if let Err(e) = keep::move_to(self.op, Some(to), kept) {
            tracing::warn!(chat = %self.chat, error = %e, "the private copy could not be put back");
            let _ = self
                .op
                .damage(format!("its files could not be put back: {e}"));
        }
    }

    /// The folder put back and the tasks held (W2, R2).
    fn put_back(
        self,
        plan: &Plan,
        backup: &Path,
        reason: BringBackHeldReason,
    ) -> Result<Outcome, BringError> {
        let saved_to = place::restore_with(&self.op.git, plan, backup, false);
        let paths = plan.changes.iter().map(|c| c.path.clone()).collect();
        let held = Held {
            saved_to,
            ..held(self.task_ids, reason, paths)
        };
        let (outcome, on_disk) = close_held(self.store, self.chat, held)?;
        if on_disk && keep::has_ref(&self.op.root, KEPT_REF) {
            keep::drop_ref(self.op, KEPT_REF);
        }
        Ok(outcome)
    }

    fn started_record(
        &self,
        ready: &Ready,
        choices: &[BringBackChoice],
        to: &str,
        backup: &Path,
    ) -> Map<String, Value> {
        let plan = &ready.plan;
        let list = |changes: &[Change]| changes.iter().map(Change::to_json).collect::<Vec<_>>();
        let mut record = to_map(json!({
            "type": STARTED_TYPE,
            "taskIds": self.task_ids,
            "paths": plan.changes.iter().map(|c| c.path.clone()).collect::<Vec<_>>(),
            "checkout": plan.top.to_string_lossy(),
            "backup": backup.to_string_lossy(),
            "changes": list(&plan.changes),
            "created": plan.created,
            "at": now_text(self.store),
        }));
        if !ready.done.is_empty() {
            record.insert("done".to_owned(), json!(list(&ready.done)));
        }
        if !choices.is_empty() {
            let chosen = &ready.chosen;
            record.insert("choices".to_owned(), json!(choices));
            record.insert("kept".to_owned(), json!(chosen.kept));
            record.insert("keptHidden".to_owned(), json!(chosen.kept_hidden));
            record.insert("keptDeleted".to_owned(), json!(chosen.kept_deleted));
            record.insert("replaced".to_owned(), json!(chosen.replaced));
            record.insert("nothingWritten".to_owned(), json!(chosen.nothing_written));
            if let Some((dir, until)) = &chosen.backup {
                record.insert("backupDir".to_owned(), json!(dir));
                record.insert("backupUntil".to_owned(), json!(until));
            }
        }
        if let Some(kept) = &ready.kept_commit {
            record.insert(KEPT_COMMIT_FIELD.to_owned(), json!(kept));
            record.insert("taskCommit".to_owned(), json!(to));
        }
        record
    }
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
pub(super) fn unfinished(tasks: &[Map<String, Value>]) -> Option<&Map<String, Value>> {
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

/// Whether any task record follows the last `bringBackStarted`.
fn later_task(tasks: &[Map<String, Value>]) -> bool {
    tasks
        .iter()
        .rev()
        .take_while(|r| type_of(r) != Some(STARTED_TYPE))
        .any(|r| {
            !matches!(
                type_of(r),
                Some(
                    BROUGHT_TYPE
                        | HELD_TYPE
                        | catch_up::SKIPPED_TYPE
                        | catch_up::FOLDER_BRANCH_TYPE
                        | catch_up::MOVED_TYPE
                )
            )
        })
}

/// The changes a `bringBackStarted` record lists in `field`.
fn changes_of(started: &Map<String, Value>, field: &str) -> Vec<Change> {
    let list = started.get(field).and_then(Value::as_array);
    let list = list.into_iter().flatten();
    list.filter_map(Change::from_json).collect()
}

/// W5: finishes a write cut off by a crash: `broughtBack` when every path holds its postimage, else everything put back and the tasks held `interrupted`. Blocking.
/// # Errors
/// A store failure.
pub fn repair(env: &WorkspaceEnv, store: &Store, chat: &ChatId) -> Result<Outcome, BringError> {
    let tasks = store.read_tasks(chat)?;
    let Some(started) = unfinished(&tasks).cloned() else {
        drop_stray_ref(env, store, chat)?;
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
    let plan = Plan {
        top: top.clone(),
        changes: changes_of(&started, "changes"),
        created: strings_of(&started, "created"),
        patch: None,
        bases: None,
        overruled: HashSet::new(),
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
    let (branch, elsewhere) = branch_at_write(&git, &top, store, chat, &tasks)?;
    let text = |field: &str| started.get(field).and_then(Value::as_str);
    let kept = strings_of(&started, "kept");
    // A task that ran since has its commit on the branch, so the private copy is left as it is.
    let outrun = later_task(&tasks);
    let mut op = match text(KEPT_COMMIT_FIELD).filter(|_| !outrun) {
        Some(commit) => match open_guarded(env, store, chat, commit) {
            Ok(op) => Some((op, commit)),
            Err(e) => {
                tracing::warn!(chat = %chat, error = %e, "the private copy can't take the kept files after a restart");
                None
            }
        },
        None => None,
    };
    let lost_copy = text(KEPT_COMMIT_FIELD).is_some() && op.is_none();
    let moved = op
        .as_ref()
        .is_some_and(|(op, commit)| keep::is_at(op, commit));
    if !lost_copy && (moved || place::verify_with(&git, &plan, &backup)) {
        let taken = op.as_ref().map_or(Ok(()), |(op, commit)| {
            keep::move_to(op, Some(commit), &kept)
        });
        match taken {
            Ok(()) => {
                let end = Finish {
                    task_ids,
                    written: &plan.changes,
                    done: &changes_of(&started, "done"),
                    branch,
                    head: text(HEAD_FIELD).map(str::to_owned),
                    chosen: chosen_of(&started),
                    base: text(KEPT_COMMIT_FIELD).map(str::to_owned),
                };
                let (record, outcome) = brought(store, end);
                if close(store, chat, &record)?
                    && let Some((op, _)) = &op
                {
                    keep::drop_ref(op, KEPT_REF);
                }
                return Ok(outcome);
            }
            Err(e) => {
                tracing::warn!(chat = %chat, error = %e, "the private copy could not take the kept files after a restart");
            }
        }
    }
    if let (Some((op, _)), Some(to)) = (&mut op, text("taskCommit"))
        && let Err(e) = keep::move_to(op, Some(to), &kept)
    {
        let _ = op.damage(format!("its files could not be put back: {e}"));
    }
    let saved_to = place::restore_with(&git, &plan, &backup, elsewhere);
    let paths = plan.changes.iter().map(|c| c.path.clone()).collect();
    let held = Held {
        saved_to,
        ..held(task_ids, BringBackHeldReason::Interrupted, paths)
    };
    let (outcome, on_disk) = close_held(store, chat, held)?;
    if on_disk && let (Some((op, _)), Some(_)) = (&op, text("taskCommit")) {
        keep::drop_ref(op, KEPT_REF);
    }
    Ok(outcome)
}

/// The branch the chat's last write into the folder went to, and whether the folder is on another one by now.
fn branch_at_write(
    git: &Git,
    top: &Path,
    store: &Store,
    chat: &ChatId,
    tasks: &[Map<String, Value>],
) -> Result<(Option<String>, bool), StoreError> {
    let there = branch::read(git, top).ok().flatten();
    let began = tasks
        .iter()
        .rposition(|r| type_of(r) == Some(STARTED_TYPE))
        .unwrap_or(tasks.len());
    let record = store.read_workspace(chat)?;
    let chats = record.map(|record| ChatBranch::of(&tasks[..began], &record));
    Ok(match (chats, there) {
        (Some(chats), Some(there)) if chats.is(&there) => (there.branch, false),
        (Some(chats), _) => (chats.at.branch, true),
        (None, there) => (there.and_then(|at| at.branch), false),
    })
}

/// The chat's clone after a crash: git's own locks of then deleted, and checked to hold `commit`.
fn open_guarded<'a>(
    env: &'a WorkspaceEnv,
    store: &'a Store,
    chat: &'a ChatId,
    commit: &str,
) -> Result<InClone<'a>, WorkspaceError> {
    let mut op = InClone::open(env, store, chat)?;
    clear_dead_locks(&mut op)?;
    op.guard(&[commit])?;
    Ok(op)
}

/// R3: a kept commit's ref that no unfinished bring-back names is dropped.
fn drop_stray_ref(env: &WorkspaceEnv, store: &Store, chat: &ChatId) -> Result<(), BringError> {
    let record = store.read_workspace(chat)?;
    let root = crate::task::ready_clone(record.as_ref()).and_then(super::clone_root);
    if root.is_some_and(|root| keep::has_ref(root, KEPT_REF)) {
        let mut op = InClone::open(env, store, chat)?;
        clear_dead_locks(&mut op)?;
        op.guard(&[])?;
        keep::drop_ref(&op, KEPT_REF);
    }
    Ok(())
}

/// The event a `broughtBack` or `bringBackHeld` record stands for.
fn event_of_task_record(record: &Map<String, Value>) -> Option<ChatEvent> {
    let task_ids = ids_of(record);
    let paths = strings_of(record, "paths");
    let text = |field: &str| record.get(field).and_then(Value::as_str).map(str::to_owned);
    match type_of(record) {
        Some(BROUGHT_TYPE) => Some(brought_event(
            task_ids,
            paths,
            text("branch"),
            &chosen_of(record),
        )),
        Some(HELD_TYPE) => Some(ChatEvent::TaskBringBackHeld {
            task_ids,
            reason: record
                .get("reason")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())?,
            paths,
            detail: text("detail"),
            saved_to: text("savedTo"),
            clashes: clashes_of(record),
            total: count_of(record, "total"),
            others: count_of(record, "others"),
            folder_branch: held_branch(record, FOLDER_BRANCH_FIELD),
            chat_branch: held_branch(record, CHAT_BRANCH_FIELD),
            chat_branch_gone: is_gone(record),
        }),
        _ => None,
    }
}

/// For each task set no later record names, the event of its last `broughtBack` or `bringBackHeld` record when its last stored event differs (a crash between the two, R1.3), in `tasks.jsonl` order, then the notes about kept files that a crash kept out (#304 R3), then the last catch-up event when it is missing (catch-up R3).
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
    let taken = catch_up::last_event(&tasks);
    if last.is_empty() && taken.is_none() {
        return Ok(Vec::new());
    }
    let mut taken_stored = false;
    let mut stored: BTreeMap<Vec<String>, ChatEvent> = BTreeMap::new();
    let mut noted: HashSet<String> = HashSet::new();
    store.scan_messages(chat, |record| {
        if type_of(&record) == Some("harnessNote")
            && record.get("kind").and_then(Value::as_str) == Some("kept")
        {
            let task = record.get("taskId").and_then(Value::as_str);
            noted.extend(task.map(str::to_owned));
        }
        if type_of(&record).is_some_and(catch_up::is_event) {
            taken_stored |= crate::records::event_of_record_owned(record) == taken;
            return ControlFlow::Continue(());
        }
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
    let missing = tasks
        .iter()
        .filter(|r| type_of(r) == Some(BROUGHT_TYPE))
        .filter_map(|r| chosen_of(r).note(&ids_of(r)))
        .filter(|note| matches!(note, ChatEvent::HarnessNote { task_id, .. } if !noted.contains(task_id)));
    Ok(last
        .iter()
        .enumerate()
        .filter(|(i, (ids, event))| !superseded(*i, ids) && stored.get(ids) != Some(event))
        .map(|(_, (_, event))| event.clone())
        .chain(missing)
        .chain(taken.filter(|_| !taken_stored))
        .collect())
}

pub(super) fn to_map(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}
