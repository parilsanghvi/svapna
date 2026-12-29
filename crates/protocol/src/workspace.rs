//! Chat clones on the wire (P2.2 S1, S2, C5, N1, X1, PR1).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::catch_up::BranchAt;
use crate::gate::GateChange;

/// A chat's workspace state (P2.2 S1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WorkspaceState {
    /// The clone is being made; a run waits for it (W1).
    Preparing,
    /// The clone is made.
    Ready,
    /// The folder gets no clone; the chat works read-only on it (N1).
    ReadOnly,
    /// Making the clone failed; the chat works read-only on the picked folder (W7).
    Failed,
    /// The clone's git state can't be trusted any more (G4).
    Damaged,
}

/// What a preparation is doing, shown while it can take minutes (O2 P1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WorkspaceStage {
    /// The project's install command runs.
    Installing,
}

/// How a clone's install ended (O2 J8, P3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum InstallOutcome {
    /// It exited with code 0.
    Passed,
    /// It exited with another code, or left a process that could not be stopped.
    Failed,
    /// It ran past its time limit.
    TimedOut,
    /// It never started.
    CouldNotStart,
    /// The user stopped it.
    Stopped,
    /// The daemon ended while it ran.
    CutOff,
    /// svapna did not run it.
    NotRun,
}

/// Why an install failed, could not start or was not run (O2 P3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum InstallReason {
    /// `failed`: a process it started could not be stopped.
    JobNotEmpty,
    /// `couldNotStart`: the keys svapna holds could not be read.
    KeysUnreadable,
    /// `couldNotStart`: the command is too long for Windows.
    CommandTooLong,
    /// `couldNotStart`: the shell is gone.
    NoShell,
    /// `couldNotStart`: Windows did not start the shell.
    LaunchFailed,
    /// `notRun`: the project config could not be used.
    ConfigHeld,
    /// `notRun`: the chat was in Auto; only older records hold it (O2 P3).
    AutoPending,
}

/// A clone's install, in the workspace record and on the wire (O2 P3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallResult {
    /// How it ended.
    pub outcome: InstallOutcome,
    /// Why, where the outcome alone doesn't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<InstallReason>,
    /// Its exit code, when it exited by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// How long it ran, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number | null")]
    pub duration_ms: Option<u64>,
    /// What its commit changed, at most 1,000 paths.
    pub changed: Vec<GateChange>,
    /// Paths left out of `changed`.
    #[ts(type = "number")]
    pub changed_more: u64,
    /// What was put back or removed after it didn't pass, at most 1,000 paths.
    pub reset: Vec<GateChange>,
    /// Paths left out of `reset`.
    #[ts(type = "number")]
    pub reset_more: u64,
    /// The flags the commit or the reset raised (O2 C4).
    pub flags: Vec<TaskFlag>,
}

/// A flag on a task commit or discard, recorded and never fixed silently (P2.2 K6, D2, Y3, Y4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TaskFlag {
    /// The clone's HEAD at close was not the task start commit.
    AgentCommitsFolded,
    /// HEAD was not `svapna/<short>`.
    BranchSwitched,
    /// The task start commit was not an ancestor of HEAD.
    HistoryRewritten,
    /// svapna's config, excludes or attributes file had to be put back (G5, Y15).
    ConfigRestored,
    /// The `.git` checks failed (G4).
    GitDirCheckFailed,
    /// A nested repository was left out (G6, Y4).
    NestedRepoSkipped,
    /// A link or hard-linked file was left out (G7, Y3, Y4).
    LinkSkipped,
    /// A copied ignored file that is no longer ignored was left out (O2 I12).
    CopiedPathLeftOut,
}

/// Whether a chat has a clone or works read-only on the picked folder (P2.2 B1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WorkspaceKind {
    /// The chat's own clone.
    Clone,
    /// The picked folder, read-only.
    ReadOnly,
}

/// Why a folder gets no clone (P2.2 N1, Y6, Y7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReadOnlyReason {
    /// The folder is not in a git repo.
    NotGit,
    /// No git binary was found (P1.2 S28).
    GitMissing,
    /// git refused the repo (P1.2 S28).
    GitRefused,
    /// Its git data leads somewhere svapna doesn't follow (P1.2 S28).
    NotLocal,
    /// git is older than the minimum version (G8).
    GitTooOld,
    /// The checkout is mid-merge, mid-rebase, mid-cherry-pick or mid-revert, or has unmerged entries.
    MidOperation,
    /// The base commit has submodules.
    Submodules,
    /// The repo uses Git LFS or another filter driver.
    Filters,
    /// The checkout is a shallow or partial clone.
    ShallowOrPartial,
    /// The picked folder is inside a chat clone.
    InsideClones,
    /// git trusts the checkout only through the user's `safe.directory` (Y6).
    SafeDirectoryOnly,
    /// A bare repo, or a folder inside a `.git` folder (Y7).
    UnsupportedRepo,
}

/// Why copy-in or the ignored copy left an entry out (P2.2 C2, C3, Y3, Y5; O2 I4, I6, I9, I10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CopySkipReason {
    /// Its name matches a secret rule.
    Secret,
    /// A junction or symbolic link is in its path, on either side.
    Link,
    /// The file has more than one hard link.
    HardLink,
    /// A nested repository.
    NestedRepo,
    /// A staged submodule entry.
    Submodule,
    /// The file stayed locked for 2 seconds.
    Locked,
    /// An online-only cloud placeholder, which reading would download.
    OnlineOnly,
    /// An ignored item that would take the ignored copy past its size cap (O2 I9).
    SizeCap,
    /// An ignored item that would take the ignored copy past its file cap (O2 I9).
    CountCap,
    /// The clone would not ignore it (O2 I6).
    NotIgnored,
    /// The ignored item being copied when the copy's time ran out (O2 I10).
    CopyStopped,
    /// An ignored item with a file that could not be read or written (O2 I10).
    IoError,
    /// svapna copied it at the chat's start as an ignored file, and git tracks it by now (catch-up L8).
    CopiedItem,
}

/// One entry copy-in or the ignored copy left out (P2.2 C2, C5; O2 I11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CopySkip {
    /// The path relative to the checkout's top-level folder, with forward slashes.
    pub path: String,
    /// Why it was left out.
    pub reason: CopySkipReason,
    /// The files a scan found in an ignored item a cap or the time limit left out, at least (O2 I11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number | null")]
    pub files: Option<u64>,
    /// Those files' total size in bytes, at least (O2 I11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number | null")]
    pub bytes: Option<u64>,
}

impl CopySkip {
    /// A skip with no file count or size.
    #[must_use]
    pub fn new(path: String, reason: CopySkipReason) -> Self {
        Self {
            path,
            reason,
            files: None,
            bytes: None,
        }
    }
}

/// What copying the project's listed ignored files did (O2 I11).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IgnoredCopyReport {
    /// Files copied.
    #[ts(type = "number")]
    pub copied: u64,
    /// Total bytes copied.
    #[ts(type = "number")]
    pub bytes: u64,
    /// True when the project config could not be used, so nothing was copied (O2 F2).
    pub held: bool,
    /// True when the copy's time limit stopped it (O2 I10).
    pub timed_out: bool,
    /// True when git could not list the ignored files, so nothing was looked at (O2 I10).
    #[serde(default)]
    pub list_failed: bool,
    /// What was left out, in copy order, at most 1,000 entries.
    pub skipped: Vec<CopySkip>,
    /// Items a cap left out.
    #[ts(type = "number")]
    pub cap_skipped: u64,
    /// Entries left out of `skipped`.
    #[ts(type = "number")]
    pub more: u64,
}

/// What copy-in did (P2.2 C5).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CopyReport {
    /// Files copied from the checkout's working tree.
    #[ts(type = "number")]
    pub copied: u64,
    /// Tracked files deleted in the clone because they are missing from the checkout.
    #[ts(type = "number")]
    pub deleted: u64,
    /// Total bytes copied.
    #[ts(type = "number")]
    pub bytes: u64,
    /// Every entry left out, with its reason.
    pub skipped: Vec<CopySkip>,
    /// The ignored copy; absent when the project lists no ignored files (O2 I11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ignored: Option<IgnoredCopyReport>,
}

/// Params of the `chat.workspace` notification (P2.2 S2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatWorkspaceParams {
    /// The chat.
    pub chat_id: String,
    /// Its workspace state.
    pub state: WorkspaceState,
    /// A clone or the read-only picked folder.
    pub kind: WorkspaceKind,
    /// The clone's folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The clone's branch, `svapna/<short chat id>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The picked folder's place in the clone, relative; empty for the clone's root (T3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_folder: Option<String>,
    /// The checkout's branch when the clone was made; absent when detached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_branch: Option<String>,
    /// The commit the clone was made at; absent for a repo with no commits (T4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_commit: Option<String>,
    /// What copy-in did (C5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<CopyReport>,
    /// Why the chat is read-only (N1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<ReadOnlyReason>,
    /// Plain copy for the user: the read-only reason, the failure or the damage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// What the preparation is doing, while the install runs (O2 P1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<WorkspaceStage>,
    /// The commit of what the install changed (O2 C2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_commit: Option<String>,
    /// How the project's install ended, or why it didn't run (O2 P3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install: Option<InstallResult>,
    /// The branch the chat belongs to, once its clone is ready (catch-up A6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_branch: Option<BranchAt>,
    /// The branch the folder was on when svapna last read it; absent before the first read (catch-up A6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_branch: Option<BranchAt>,
    /// Whether changes from the folder are being taken in for more than a second (catch-up A2).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub catching_up: bool,
}

/// Params of `chat.delete` (P2.2 X1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatDeleteParams {
    /// The chat to delete.
    pub chat_id: String,
    /// Delete only a chat that was never used (UI-2 UC3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_unused: Option<bool>,
    /// The memories to delete with it, of those the preview lists (V2.5 D10a CD1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memories: Option<Vec<String>>,
    /// The waiting items to drop with it, of those the preview lists (V2.5 D10a CD1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<String>>,
}

/// Result of `chat.delete` (P2.2 X1, X2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatDeleteResult {
    /// True when this call removed the chat (UI-2 UC3).
    pub deleted: bool,
    /// True when the chat's clone was deleted, or will be at the next daemon start (X3).
    pub clone_deleted: bool,
    /// The clone kept because it holds work not brought back, or because the check could not finish (X2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_path: Option<String>,
    /// The kept clone's task commits not found in the checkout (X2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unbrought_commits: Option<Vec<String>>,
    /// Whether the kept clone has changes against the open task's start commit (X2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uncommitted_changes: Option<bool>,
    /// Why the clone was kept, with `keptPath` (X2, X3, Y10, Y14 on Q13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_reason: Option<KeptReason>,
}

/// Why `chat.delete` kept a clone (X2, X3, Y10, Y14 on Q13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum KeptReason {
    /// It holds task commits not brought back, or uncommitted changes (X2).
    UnbroughtWork,
    /// The unbrought-work check could not finish: the checkout is gone or refused, the base commit is missing, the scan is too long or timed out (X2).
    CheckUnfinished,
    /// Its git state can't be trusted for the check: the workspace is `damaged` (G4, S1).
    Untrusted,
    /// The folder is not a real folder directly under `svwt`, so svapna touches nothing there (Y10).
    UnexpectedPath,
}

/// Params of the `chat.deleted` notification (P2.2 PR1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatDeletedParams {
    /// The deleted chat.
    pub chat_id: String,
}
