//! Deleting a chat's clone: the unbrought-work check, deletes that remove links as links, and the validated start-up sweep (P2.2 X1 to X3, Y9, Y10, M5).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use svapna_protocol::{WorkspaceStage, WorkspaceState};
use svapna_store::{ChatId, Store, StoreError};
use svapna_winsys::fsinfo;

use super::commit::{InClone, PATCH_DIFF};
use super::fsops::{TempFile, is_link, path_key, remove_entry, same_path};
use super::git::{At, Call};
use super::ignored::is_staging_name;
use super::install::{Job, Settled, cut_off};
use super::prepare::{discard_folder, failed, save};
use super::{
    SkipKind, TASK_COMMIT_FIELD, TASK_PATCH_ID_FIELD, TASK_START_COMMIT_FIELD, WorkspaceEnv,
};

/// More commits than this in the checkout and the check gives up, keeping the clone (X2).
const MAX_SCANNED_COMMITS: u64 = 10_000;

/// The unbrought-work check's answer (X2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unbrought {
    /// Every task commit is in the checkout and nothing is uncommitted: the clone can go.
    Clear,
    /// The clone holds work Paril hasn't taken yet.
    Kept {
        /// Task commits with no matching patch id in the checkout.
        commits: Vec<String>,
        /// Changes against the open task's start commit.
        uncommitted: bool,
    },
    /// The check could not finish, so the clone is kept.
    Unknown(String),
}

/// How deleting a clone folder ended (X3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteOutcome {
    /// The folder is gone.
    Deleted,
    /// A lock outlasted the retries; it is in `pending-delete.json` for the next start.
    Pending,
    /// The path is not a real clone folder directly under `svwt`, so nothing was touched (Y10).
    Refused(String),
}

/// One task commit from the records (B2).
struct TaskCommit {
    commit: String,
    patch_id: Option<String>,
}

/// The task commits, and the commit the clone's work tree should equal: the open task's start commit, else the last recorded result, else the baseline (T6, X2).
fn read_records(
    tasks: &[serde_json::Map<String, Value>],
    baseline: Option<&str>,
) -> (Vec<TaskCommit>, Option<String>) {
    let mut commits = Vec::new();
    // P2.8 X1: a task with a `broughtBack` record counts as brought back.
    let brought = super::bring::brought_back_tasks(tasks);
    let mut open: HashMap<String, String> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut last_result: Option<Option<String>> = None;
    // A catch-up's own commit holds only the user's edits, never a task's work (catch-up K2).
    let is_taking = |r: &&serde_json::Map<String, Value>| {
        super::bring::type_of(r) == Some(super::catch_up::TAKING_TYPE)
    };
    for record in tasks.iter().filter(|r| !is_taking(r)) {
        if let Some(base) = super::bring::base_of(record) {
            last_result = Some(Some(base.to_owned()));
        }
        let Some(task) = record.get("taskId").and_then(Value::as_str) else {
            continue;
        };
        if let Some(start) = record.get(TASK_START_COMMIT_FIELD).and_then(Value::as_str) {
            open.insert(task.to_owned(), start.to_owned());
            order.retain(|t| t != task);
            order.push(task.to_owned());
        }
        if let Some(commit) = record.get(TASK_COMMIT_FIELD) {
            let start = open.remove(task);
            order.retain(|t| t != task);
            match commit.as_str() {
                Some(c) if brought.contains(task) => last_result = Some(Some(c.to_owned())),
                Some(c) => {
                    commits.push(TaskCommit {
                        commit: c.to_owned(),
                        patch_id: record
                            .get(TASK_PATCH_ID_FIELD)
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                    });
                    last_result = Some(Some(c.to_owned()));
                }
                None => last_result = Some(start),
            }
        }
    }
    let reference = order
        .last()
        .and_then(|t| open.get(t).cloned())
        .or_else(|| last_result.flatten())
        .or_else(|| baseline.map(str::to_owned));
    (commits, reference)
}

/// Whether git opens the checkout; the error says why not (X2, G2).
fn probe_checkout(op: &InClone<'_>, checkout: &Path) -> Result<(), String> {
    let probe = op
        .call(
            At::Checkout(checkout),
            Call::new(["rev-parse", "--git-dir"]),
        )
        .map_err(|e| format!("the checkout can't be read: {e}"))?;
    if probe.ok {
        Ok(())
    } else {
        Err("the checkout is gone or git refuses it".to_owned())
    }
}

/// Whether the project folder the chat's clone was made from is there and git opens it (UI-2 UC4). Blocking.
#[must_use]
pub fn checkout_opens(env: &WorkspaceEnv, store: &Store, chat: &ChatId) -> bool {
    let Ok(op) = InClone::open(env, store, chat) else {
        return false;
    };
    op.record
        .checkout
        .as_deref()
        .is_some_and(|checkout| probe_checkout(&op, Path::new(checkout)).is_ok())
}

/// The patch ids of every commit on the checkout's local and remote-tracking branches after `base`, read only (X2, G2, K7).
fn checkout_patch_ids(
    op: &InClone<'_>,
    checkout: &Path,
    base: Option<&str>,
) -> Result<HashSet<String>, String> {
    let at = At::Checkout(checkout);
    probe_checkout(op, checkout)?;
    let mut range = vec!["--branches".to_owned(), "--remotes".to_owned()];
    if let Some(base) = base {
        let present = op
            .call(
                at,
                Call::new(["cat-file", "-e", &format!("{base}^{{commit}}")]),
            )
            .map_err(|e| e.to_string())?;
        if !present.ok {
            return Err("the base commit is missing from the checkout".to_owned());
        }
        range.push("--not".to_owned());
        range.push(base.to_owned());
    }
    let mut count = vec!["rev-list".to_owned(), "--count".to_owned()];
    count.extend(range.iter().cloned());
    let counted = op.call(at, Call::new(&count)).map_err(|e| e.to_string())?;
    if !counted.ok {
        return Err(format!(
            "the checkout's commits can't be counted: {}",
            counted.first_error()
        ));
    }
    let n: u64 = counted.text().parse().unwrap_or(u64::MAX);
    if n > MAX_SCANNED_COMMITS {
        return Err(format!("{n} commits would have to be scanned"));
    }
    if n == 0 {
        return Ok(HashSet::new());
    }
    let log = TempFile::new(&op.env.tmp(), b"").map_err(|e| e.to_string())?;
    let mut args = vec![
        "log".to_owned(),
        "--no-show-signature".to_owned(),
        "--diff-merges=off".to_owned(),
        "--format=commit %H".to_owned(),
    ];
    args.extend(PATCH_DIFF.iter().map(|a| (*a).to_owned()));
    args.extend(range);
    let out = op
        .call(
            at,
            Call::new(&args)
                .config("core.quotePath=true")
                .config("diff.suppressBlankEmpty=false")
                .config("core.attributesFile=NUL")
                .stdout(log.path()),
        )
        .map_err(|e| e.to_string())?;
    if !out.ok {
        return Err(format!(
            "the checkout's history can't be read: {}",
            out.first_error()
        ));
    }
    let ids = op
        .call(
            At::Nowhere,
            Call::new(["patch-id", "--verbatim"]).stdin(log.path()),
        )
        .map_err(|e| e.to_string())?;
    if !ids.ok {
        return Err("the checkout's patch ids can't be computed".to_owned());
    }
    Ok(ids
        .text()
        .lines()
        .filter_map(|l| l.split_whitespace().next().map(str::to_owned))
        .collect())
}

/// X2: whether the chat's clone holds task commits not brought back, or uncommitted changes; any doubt keeps it. Blocking.
pub fn check_unbrought(env: &WorkspaceEnv, store: &Store, chat: &ChatId) -> Unbrought {
    let mut op = match InClone::open(env, store, chat) {
        Ok(op) => op,
        Err(e) => return Unbrought::Unknown(e.to_string()),
    };
    let tasks = match store.read_tasks(chat) {
        Ok(tasks) => tasks,
        Err(StoreError::ChatNotFound(_)) => Vec::new(),
        Err(e) => return Unbrought::Unknown(e.to_string()),
    };
    let (commits, reference) = read_records(&tasks, op.record.start_base());
    let mut needed: Vec<&str> = reference.as_deref().into_iter().collect();
    needed.extend(commits.iter().map(|c| c.commit.as_str()));
    if let Err(e) = op.guard(&needed) {
        return Unbrought::Unknown(e.to_string());
    }
    let uncommitted = match op.stage(reference.as_deref()) {
        // Y14 on Q14: a link or nested repository left out of the tree is work the clone holds too, unless it is inside a copied item (O2 I12).
        Ok(staged) if staged.tree == staged.start_tree => {
            let left: Vec<String> = staged
                .skipped
                .into_iter()
                .filter(|s| {
                    matches!(
                        s.reason,
                        SkipKind::NestedRepo | SkipKind::Link | SkipKind::HardLink
                    )
                })
                .map(|s| s.path)
                .collect();
            match op.split_copied(left) {
                Ok((own, _)) => !own.is_empty(),
                Err(e) => return Unbrought::Unknown(e.to_string()),
            }
        }
        Ok(_) => true,
        Err(e) => return Unbrought::Unknown(e.to_string()),
    };
    let mut ids = Vec::with_capacity(commits.len());
    for task in &commits {
        let id = if let Some(id) = &task.patch_id {
            Some(id.clone())
        } else {
            {
                let parent = op
                    .call(
                        op.at(),
                        Call::new(["rev-parse", "-q", "--verify", &format!("{}^1", task.commit)]),
                    )
                    .ok()
                    .filter(|o| o.ok)
                    .map(|o| o.text());
                match op.patch_id(parent.as_deref(), &task.commit) {
                    Ok(id) => id,
                    Err(e) => return Unbrought::Unknown(e.to_string()),
                }
            }
        };
        ids.push((task.commit.clone(), id));
    }
    let mut unbrought = Vec::new();
    if !ids.is_empty() {
        let Some(checkout) = op.record.checkout.clone().map(PathBuf::from) else {
            return Unbrought::Unknown("the checkout is not recorded".to_owned());
        };
        let base = op.record.base_commit.clone();
        let found = match checkout_patch_ids(&op, &checkout, base.as_deref()) {
            Ok(found) => found,
            Err(e) => return Unbrought::Unknown(e),
        };
        for (commit, id) in ids {
            let brought = id.as_ref().is_some_and(|id| found.contains(id));
            if !brought && !unbrought.contains(&commit) {
                unbrought.push(commit);
            }
        }
    }
    if unbrought.is_empty() && !uncommitted {
        Unbrought::Clear
    } else {
        Unbrought::Kept {
            commits: unbrought,
            uncommitted,
        }
    }
}

#[expect(
    clippy::missing_errors_doc,
    reason = "the error says which check failed"
)]
/// Y10: the path is a real folder directly under the real `svwt` folder, checked on final paths.
pub fn validate_clone_folder(env: &WorkspaceEnv, path: &Path) -> Result<(), String> {
    let root_info = fsinfo::entry_info(&env.clones_root).map_err(|e| e.to_string())?;
    if !root_info.is_directory() || root_info.is_reparse_point() {
        return Err("svwt is not a real folder".to_owned());
    }
    let root = fsinfo::final_path(&env.clones_root).map_err(|e| e.to_string())?;
    let info = fsinfo::entry_info(path).map_err(|e| e.to_string())?;
    if !info.is_directory() || is_link(info) || info.is_reparse_point() {
        return Err("the clone path is not a real folder".to_owned());
    }
    let parent = path.parent().ok_or("the clone path has no parent")?;
    let parent_final = fsinfo::final_path(parent).map_err(|e| e.to_string())?;
    let final_path = fsinfo::final_path(path).map_err(|e| e.to_string())?;
    let directly_under = final_path.parent().is_some_and(|p| same_path(p, &root));
    if !same_path(&parent_final, &root) || !directly_under {
        return Err("the clone path is not directly under svwt".to_owned());
    }
    Ok(())
}

/// Deletes a clone folder already recorded in `pending-delete.json`, links as links; drops the record once gone (X3, Y9).
pub fn delete_clone_folder(env: &WorkspaceEnv, store: &Store, path: &Path) -> DeleteOutcome {
    if let Err(e) = validate_clone_folder(env, path) {
        if !super::fsops::exists(path) {
            let _ = store.remove_pending_delete(&path.to_string_lossy());
            return DeleteOutcome::Deleted;
        }
        return DeleteOutcome::Refused(e);
    }
    match remove_entry(path) {
        Ok(()) => {
            if let Err(e) = store.remove_pending_delete(&path.to_string_lossy()) {
                tracing::warn!(error = %e, "a deleted clone could not be dropped from pending-delete.json");
            }
            DeleteOutcome::Deleted
        }
        Err(e) => {
            tracing::warn!(path = %path.display(), error = %e, "a clone could not be deleted; it is deleted at the next start");
            DeleteOutcome::Pending
        }
    }
}

/// Drops a clone folder that stays from `pending-delete.json`, however its entry is spelled (UI-2 UC4); a list that can't be understood sweeps nothing.
/// # Errors
/// The list can't be read or written.
pub fn drop_pending_delete(store: &Store, path: &Path) -> Result<(), StoreError> {
    let paths = match store.read_pending_deletes() {
        Ok(paths) => paths,
        Err(StoreError::Damaged { .. } | StoreError::NewerFormat { .. }) => return Ok(()),
        Err(e) => return Err(e),
    };
    let kept = path_key(path);
    for entry in paths {
        if path_key(Path::new(&entry)) == kept {
            store.remove_pending_delete(&entry)?;
        }
    }
    Ok(())
}

/// Every clone path a live chat's record names; `None` if any record can't be read, since it could name any path (Y10).
fn live_paths(store: &Store) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for chat in store.list_chats().ok()? {
        match store.read_workspace(&chat) {
            Ok(Some(record)) => out.extend(record.path.map(|p| path_key(Path::new(&p)))),
            Ok(None) => {}
            Err(_) => return None,
        }
    }
    Some(out)
}

/// The start-up sweep: deletes recorded clone folders that are real folders directly under `svwt` and named by no live chat (X3, Y10). Blocking.
pub fn sweep_pending_deletes(env: &WorkspaceEnv, store: &Store) {
    let paths = match store.read_pending_deletes() {
        Ok(paths) => paths,
        Err(e) => {
            tracing::warn!(error = %e, "pending-delete.json could not be read; nothing is swept");
            return;
        }
    };
    if paths.is_empty() {
        return;
    }
    let Some(live) = live_paths(store) else {
        tracing::warn!(
            "a chat's workspace record could not be read; the clone sweep waits for the next start"
        );
        return;
    };
    for path in paths {
        if live.contains(&path_key(Path::new(&path))) {
            // UI-2 UC4: left in the list, it would take the work the chat makes later.
            if let Err(e) = store.remove_pending_delete(&path) {
                tracing::warn!(path = %path, error = %e, "a live chat's clone could not be dropped from pending-delete.json");
            }
            continue;
        }
        let folder = PathBuf::from(&path);
        match delete_clone_folder(env, store, &folder) {
            DeleteOutcome::Deleted | DeleteOutcome::Pending => {}
            DeleteOutcome::Refused(why) => {
                tracing::warn!(path = %path, reason = %why, "a recorded clone path was not deleted and is dropped from the list");
                let _ = store.remove_pending_delete(&path);
            }
        }
    }
}

/// Deletes the staging folders a crash left, whichever chat they were for: nothing is being copied yet (O2 L2).
fn discard_staging(env: &WorkspaceEnv, store: &Store) {
    let Ok(entries) = fs::read_dir(&env.clones_root) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_str().is_some_and(is_staging_name) {
            discard_folder(env, store, &entry.path());
        }
    }
}

/// At daemon start: a chat found `preparing` counts as a failed attempt, its partial folder recorded for the sweep; one whose install was cut off is put back to its baseline instead (W7, Y9; O2 R2). Blocking.
pub fn recover_at_start(env: &WorkspaceEnv, store: &Store) -> usize {
    let _ = fs::remove_dir_all(env.tmp());
    discard_staging(env, store);
    let Ok(chats) = store.list_chats() else {
        return 0;
    };
    let mut recovered = 0;
    for chat in chats {
        let Ok(Some(mut record)) = store.read_workspace(&chat) else {
            continue;
        };
        if record.state != WorkspaceState::Preparing {
            continue;
        }
        let mut why = "svapna was restarted while making it".to_owned();
        if record.stage == Some(WorkspaceStage::Installing) {
            let job = Job {
                env,
                store,
                chat: &chat,
                cancel: None,
            };
            match cut_off(job, record) {
                Settled::Failed(record_then, reason) => {
                    record = record_then;
                    why = reason;
                }
                Settled::Kept(kept) => {
                    save(store, &chat, &kept);
                    continue;
                }
                Settled::Cancelled | Settled::CutOff => continue,
            }
        }
        if let Some(path) = record.path.take()
            && let Err(e) = store.add_pending_delete(&path)
        {
            tracing::warn!(chat = %chat, error = %e, "a partial clone could not be recorded for deletion");
            record.path = Some(path);
            continue;
        }
        match store.write_workspace(&chat, &failed(record, &why)) {
            Ok(()) => recovered += 1,
            Err(e) => {
                tracing::warn!(chat = %chat, error = %e, "a preparing chat could not be marked failed");
            }
        }
    }
    recovered
}
