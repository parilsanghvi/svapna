//! Chat clones and their git mechanics (P2.2): making a chat's clone with the user's changes copied in, read-only reasons, the task commit and discard, and deleting a clone only when no work would be lost.

mod apply;
mod branch;
mod bring;
mod catch_look;
mod catch_store;
mod catch_up;
mod checks;
mod choose;
mod commit;
mod delete;
mod fsops;
mod git;
mod guard;
mod ignored;
mod install;
mod keep;
mod patches;
mod place;
mod prepare;
pub mod review;
pub mod scripts;
mod walk;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use svapna_store::{GitIdentity, StoreError, WorkspaceRecord};

pub(crate) use bring::base_of;
pub use bring::{
    BACKUP_DAYS, BROUGHT_TYPE, BringError, HELD_TYPE, Held, Outcome as BringOutcome, STARTED_TYPE,
    Trigger as BringTrigger, bring_back, bring_back_unasked, bring_back_with, brought_back_tasks,
    check_choices, missing_events, repair as repair_bring_back, sweep_backups,
};
pub(crate) use catch_up::NOTE_FIELDS;
pub use catch_up::{
    CAUGHT_UP_TYPE, CatchUp, FOLDER_BRANCH_TYPE, Limits as CatchUpLimits, MOVED_TYPE, MoveRefused,
    Request as CatchUpRequest, SKIPPED_TYPE, StoreNote, TAKING_TYPE, catch_up, chat_branch,
    held_can_go, move_chat, repair_catch_up,
};
pub use checks::{MIN_GIT_VERSION, read_only_message};
pub(crate) use commit::is_svapna_trailer;
pub use commit::{
    TakenTree, changed_between, clear_stale_locks, commit_taken, commit_task, discard_task,
    files_at, has_changes, take_tree,
};
pub use delete::{
    DeleteOutcome, Unbrought, check_unbrought, checkout_opens, delete_clone_folder,
    drop_pending_delete, recover_at_start, sweep_pending_deletes, validate_clone_folder,
};
pub(crate) use fsops::same_path;
pub use install::InstallServices;
pub(crate) use patches::changed_text;
pub use patches::{HiddenByRules, TaskSpan, review_diff, task_changes, task_diff};
pub use prepare::{
    MAX_ATTEMPTS, PrepareRequest, Prepared, ReadConfig, clone_check, init_repo, prepare,
    prepare_clone,
};

/// The `tasks.jsonl` field holding a task's start commit (T6, B2), written by P2.5.
pub const TASK_START_COMMIT_FIELD: &str = "startCommit";
/// The `tasks.jsonl` field holding a closed task's commit, `null` when it made none (B2), written by P2.5.
pub const TASK_COMMIT_FIELD: &str = "commit";
/// The `tasks.jsonl` field holding a task commit's patch id (K4, K7), written by P2.5.
pub const TASK_PATCH_ID_FIELD: &str = "patchId";

/// The folder clones live in under the user profile (W2, D13).
pub const CLONES_FOLDER: &str = "svwt";

/// What the workspace operations need from the daemon.
#[derive(Debug, Clone)]
pub struct WorkspaceEnv {
    /// git's absolute path (P1.2 S27); `None` when git is missing.
    pub git: Option<PathBuf>,
    /// svapna home: the git calls' working folder and svapna's own files.
    pub home: PathBuf,
    /// `%USERPROFILE%\svwt` (W2).
    pub clones_root: PathBuf,
    /// The user's global git excludes file (P1.4 H22).
    pub global_excludes: Option<PathBuf>,
}

impl WorkspaceEnv {
    fn runner(&self) -> Option<git::Git> {
        let located = git::Git::new(
            self.git.clone()?,
            self.home.clone(),
            svapna_store::layout::no_hooks_dir(&self.home),
            self.global_excludes.clone(),
        );
        Some(located.behind_launcher())
    }

    fn tmp(&self) -> PathBuf {
        svapna_store::layout::workspaces_tmp_dir(&self.home)
    }
}

pub use svapna_protocol::TaskFlag;

/// A path's change against the task start commit (K4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeStatus {
    /// New.
    Added,
    /// Changed content.
    Modified,
    /// Removed.
    Deleted,
    /// Changed kind, such as a file becoming a link entry.
    TypeChanged,
}

/// One changed path (K4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedPath {
    /// The repo-relative path, forward slashes.
    pub path: String,
    /// How it changed.
    pub status: ChangeStatus,
}

/// Why a work-tree path was left out of a commit or discard (G6, G7, Y3, Y5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SkipKind {
    /// A nested repository.
    NestedRepo,
    /// A junction or symbolic link.
    Link,
    /// A file with more than one hard link.
    HardLink,
    /// An online-only cloud placeholder.
    OnlineOnly,
}

/// One left-out path (K4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedPath {
    /// The repo-relative path, forward slashes.
    pub path: String,
    /// Why.
    pub reason: SkipKind,
}

/// An identity field that fell back to svapna's default (K3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IdentityFallback {
    /// `svapna`.
    AuthorName,
    /// `svapna@localhost.invalid`.
    AuthorEmail,
    /// `svapna`.
    CommitterName,
    /// `svapna@localhost.invalid`.
    CommitterEmail,
}

/// What `commit_task` did (K4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitResult {
    /// The task commit; `None` when nothing changed (M6).
    pub commit: Option<String>,
    /// Its patch id (K7).
    pub patch_id: Option<String>,
    /// Every changed path against the task start commit.
    pub changed: Vec<ChangedPath>,
    /// The paths left out (G6, G7, Y3, Y5).
    pub skipped: Vec<SkippedPath>,
    /// K6's flags.
    pub flags: Vec<TaskFlag>,
    /// Identity fields that fell back to svapna's defaults (K3).
    pub identity_fallbacks: Vec<IdentityFallback>,
}

/// What `discard_task` did (D1, D2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscardResult {
    /// Untracked, non-ignored entries removed, nested repositories and links included.
    pub removed: Vec<String>,
    /// Every path the discard put back or removed against the task start commit, links and nested repositories left out (P2.5 X4).
    pub changed: Vec<ChangedPath>,
    /// The flags of K6.
    pub flags: Vec<TaskFlag>,
}

/// Why a commit or discard did not happen.
#[derive(Debug)]
pub enum WorkspaceError {
    /// The chat has no ready clone.
    NoClone,
    /// The clone's `.git` or a recorded commit failed G4's checks; the workspace is now `damaged` (S1), with this record.
    Damaged {
        /// What failed.
        reason: String,
        /// The flags so far, `gitDirCheckFailed` among them.
        flags: Vec<TaskFlag>,
        /// The record as now written.
        record: Box<WorkspaceRecord>,
    },
    /// A check failed in a read that holds no claim on the chat; nothing was written.
    Unclaimed(String),
    /// Cancelled before the branch moved; nothing changed (Y13).
    Cancelled,
    /// A git call hit its timeout; the branch is as it was (K1, D2).
    Timeout {
        /// The flags so far.
        flags: Vec<TaskFlag>,
    },
    /// git failed.
    Git(String),
    /// A file operation failed.
    Io(String),
    /// The store failed.
    Store(StoreError),
}

impl std::fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoClone => f.write_str("the chat has no clone"),
            Self::Damaged { reason, .. } => write!(f, "the clone can't be trusted: {reason}"),
            Self::Unclaimed(reason) => {
                write!(
                    f,
                    "the clone failed a check, and the chat is not claimed: {reason}"
                )
            }
            Self::Cancelled => f.write_str("cancelled"),
            Self::Timeout { .. } => f.write_str("a git call timed out"),
            Self::Git(e) | Self::Io(e) => f.write_str(e),
            Self::Store(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for WorkspaceError {}

impl From<StoreError> for WorkspaceError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

/// `svapna/<short chat id>` (W3).
#[must_use]
pub fn branch_name(chat: &svapna_store::ChatId) -> String {
    format!("svapna/{}", chat.short())
}

/// The identity a commit uses, field by field with K3's fallbacks, and which fields fell back.
fn resolve_identity(identity: &GitIdentity) -> ([String; 4], Vec<IdentityFallback>) {
    let mut fallbacks = Vec::new();
    let mut pick = |value: &Option<String>, fallback: &str, which: IdentityFallback| {
        if let Some(v) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
            v.to_owned()
        } else {
            fallbacks.push(which);
            fallback.to_owned()
        }
    };
    let name = "svapna";
    let email = "svapna@localhost.invalid";
    let out = [
        pick(&identity.author_name, name, IdentityFallback::AuthorName),
        pick(&identity.author_email, email, IdentityFallback::AuthorEmail),
        pick(
            &identity.committer_name,
            name,
            IdentityFallback::CommitterName,
        ),
        pick(
            &identity.committer_email,
            email,
            IdentityFallback::CommitterEmail,
        ),
    ];
    (out, fallbacks)
}

/// Of `changes`, the paths P2.8 G7 names, with the checkout's `core.hooksPath` as it is now (O6 I2). Blocking.
pub(crate) fn risky_paths(
    env: &WorkspaceEnv,
    checkout: Option<&str>,
    changes: &[ChangedPath],
) -> Vec<String> {
    if changes.is_empty() {
        return Vec::new();
    }
    apply::risky_paths(
        env.runner().as_ref(),
        checkout.map(Path::new),
        changes.iter().map(|c| c.path.as_str()),
    )
}

/// The clone's root for a ready clone record.
fn clone_root(record: &WorkspaceRecord) -> Option<&Path> {
    record.path.as_deref().map(Path::new)
}

/// Runs one public operation and writes its `workspace timing` line (perf Z0.2).
fn timed<T>(
    chat: &svapna_store::ChatId,
    op: &'static str,
    run: impl FnOnce() -> T,
    outcome: impl FnOnce(&T) -> &'static str,
) -> T {
    let start = Instant::now();
    let before = git::starts();
    let (result, slowest) = git::slowest_in(run);
    let ms = |took: Duration| u64::try_from(took.as_millis()).unwrap_or(u64::MAX);
    let duration_ms = ms(start.elapsed());
    tracing::info!(
        chat = %chat,
        op,
        duration_ms,
        git_calls = git::starts() - before,
        slowest_git = slowest.as_ref().map(|s| s.call.as_str()),
        slowest_git_ms = slowest.as_ref().map(|s| ms(s.took)),
        outcome = outcome(&result),
        "workspace timing"
    );
    result
}
