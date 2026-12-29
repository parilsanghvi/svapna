//! A chat's workspace record, `chats/<id>/workspace.json`, and the clone folders waiting to be deleted, `workspaces/pending-delete.json` (P2.2 B1, B3, X3, Y9).

use std::path::Path;
use std::sync::PoisonError;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use svapna_protocol::{
    CopyReport, InstallResult, ReadOnlyReason, WorkspaceKind, WorkspaceStage, WorkspaceState,
};

use crate::chat::whole_file_json;
use crate::error::StoreError;
use crate::fsx;
use crate::ids::ChatId;
use crate::jsonl::SCHEMA_VERSION;
use crate::layout::{chat_dir, pending_delete_path, workspace_path};
use crate::store::Store;

/// The newest `workspace.json` format, written only for a record with an O2 field (O2 D2).
const WORKSPACE_VERSION: u64 = 2;

/// The git identity read from the checkout's config; a field git had no value for is `None` (P2.2 K3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitIdentity {
    /// `author.name`, else `user.name`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_name: Option<String>,
    /// `author.email`, else `user.email`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_email: Option<String>,
    /// `committer.name`, else `user.name`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committer_name: Option<String>,
    /// `committer.email`, else `user.email`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committer_email: Option<String>,
}

/// The values svapna wrote into the clone's `.git/config`, so it can write it again byte for byte (P2.2 W4, G5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloneConfig {
    /// `core.autocrlf`, copied from the checkout's effective value (`true`, `false` or `input`); `None` when the checkout sets none, and then left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autocrlf: Option<String>,
    /// `core.eol`, copied from the checkout's effective value (`lf`, `crlf` or `native`); `None` when the checkout sets none, and then left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eol: Option<String>,
    /// `extensions.objectformat`, only for a SHA-256 repo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_format: Option<String>,
}

/// A chat's `workspace.json` (P2.2 B1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRecord {
    /// A clone, or the picked folder read-only.
    pub kind: WorkspaceKind,
    /// The workspace state (S1).
    pub state: WorkspaceState,
    /// The clone's folder, directly under `svwt`; absent once a failed attempt's folder is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The checkout's top-level folder, as git spells it (T1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkout: Option<String>,
    /// The picked folder's place in the clone, relative, `/`-separated; empty for the root (T3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_folder: Option<String>,
    /// The checkout's branch at creation; `None` when detached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_branch: Option<String>,
    /// The checkout's HEAD commit at creation (T4); `None` for a repo with no commits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_commit: Option<String>,
    /// svapna's first commit in the clone, or the base commit when nothing was copied (T5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline_commit: Option<String>,
    /// The identity read at creation, used when the checkout can't be read at commit time (K3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<GitIdentity>,
    /// When the record was first written, RFC 3339 in UTC.
    pub created_at: String,
    /// What copy-in did (C5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<CopyReport>,
    /// Why the chat is read-only (N1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<ReadOnlyReason>,
    /// Plain copy for a read-only, failed or damaged chat (N1, W7, G4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// `git --version`'s output when the record was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_version: Option<String>,
    /// Failed attempts to make the clone; a second failure leaves the chat `failed` (W7, Y9).
    #[serde(default)]
    pub attempts: u32,
    /// What svapna wrote into `.git/config` (W4, G5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clone_config: Option<CloneConfig>,
    /// What svapna wrote into `.git/info/exclude` (W4, Y1, G5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude: Option<String>,
    /// The ignored items copied into the clone, normalised and repo-relative (O2 I12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copied_items: Option<Vec<String>>,
    /// `installing` while the project's install runs (O2 D1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<WorkspaceStage>,
    /// The hash of the config the running install came from, for the record of one cut off (O2 D1, D4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_hash: Option<String>,
    /// The commit of what the install changed; `None` when there is none (O2 C2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_commit: Option<String>,
    /// How the install ended, or why it didn't run (O2 P3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install: Option<InstallResult>,
}

impl WorkspaceRecord {
    /// A record of `kind` in `state`, with nothing else known yet.
    #[must_use]
    pub fn new(kind: WorkspaceKind, state: WorkspaceState, created_at: String) -> Self {
        Self {
            kind,
            state,
            path: None,
            checkout: None,
            start_folder: None,
            source_branch: None,
            base_commit: None,
            baseline_commit: None,
            identity: None,
            created_at,
            report: None,
            reason: None,
            message: None,
            git_version: None,
            attempts: 0,
            clone_config: None,
            exclude: None,
            copied_items: None,
            stage: None,
            config_hash: None,
            install_commit: None,
            install: None,
        }
    }

    /// Where a chat's work starts with no earlier task commit: the install commit, else the baseline (O2 E1, E2).
    #[must_use]
    pub fn start_base(&self) -> Option<&str> {
        self.install_commit
            .as_deref()
            .or(self.baseline_commit.as_deref())
    }

    /// The format version the record is written with (O2 D2).
    fn version(&self) -> u64 {
        let ignored = self.report.as_ref().is_some_and(|r| r.ignored.is_some());
        if ignored
            || self.copied_items.is_some()
            || self.stage.is_some()
            || self.config_hash.is_some()
            || self.install_commit.is_some()
            || self.install.is_some()
        {
            WORKSPACE_VERSION
        } else {
            SCHEMA_VERSION
        }
    }
}

#[derive(Serialize)]
struct RecordLine<'a> {
    v: u64,
    #[serde(flatten)]
    record: &'a WorkspaceRecord,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct PendingFile {
    v: u64,
    paths: Vec<String>,
}

/// Checks a whole file's `v` (R1, S6).
fn check_version(file: &Path, value: &Value, newest: u64) -> Result<(), StoreError> {
    match value.get("v").and_then(Value::as_u64) {
        Some(v) if v > newest => Err(StoreError::NewerFormat {
            file: file.to_path_buf(),
            version: v,
        }),
        Some(v) if v >= 1 => Ok(()),
        _ => Err(StoreError::damaged(file, "missing or invalid v")),
    }
}

/// Decodes `workspace.json`; damaged or newer is a typed error (B1, P1.2 S6).
pub(crate) fn decode_workspace(file: &Path, bytes: &[u8]) -> Result<WorkspaceRecord, StoreError> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|_| StoreError::damaged(file, "not valid JSON"))?;
    check_version(file, &value, WORKSPACE_VERSION)?;
    let record: WorkspaceRecord = serde_json::from_value(value)
        .map_err(|_| StoreError::damaged(file, "a field is missing or has the wrong type"))?;
    let path_ok = record
        .path
        .as_deref()
        .is_none_or(|p| Path::new(p).is_absolute());
    if !path_ok {
        return Err(StoreError::damaged(file, "path is not absolute"));
    }
    Ok(record)
}

#[expect(
    clippy::missing_errors_doc,
    reason = "each method's one-line doc names its failures"
)]
impl Store {
    /// Reads `workspace.json`; `None` for a chat that has none yet, an error when it is damaged or newer (B1).
    pub fn read_workspace(&self, id: &ChatId) -> Result<Option<WorkspaceRecord>, StoreError> {
        let file = workspace_path(self.root(), id);
        match fsx::read_file(&file)? {
            Some(bytes) => decode_workspace(&file, &bytes).map(Some),
            None => Ok(None),
        }
    }

    /// Writes `workspace.json` whole (P1.2 R5); [`StoreError::ChatNotFound`] once the chat is deleted.
    pub fn write_workspace(&self, id: &ChatId, record: &WorkspaceRecord) -> Result<(), StoreError> {
        let slot = self.chat_slot(id);
        let _guard = slot.lock().unwrap_or_else(PoisonError::into_inner);
        if !chat_dir(self.root(), id).is_dir() {
            return Err(StoreError::ChatNotFound(id.clone()));
        }
        let line = RecordLine {
            v: record.version(),
            record,
        };
        fsx::write_whole_file(&workspace_path(self.root(), id), &whole_file_json(&line))
    }

    /// The clone folders waiting to be deleted (X3); a missing file is an empty list, a damaged one an error.
    pub fn read_pending_deletes(&self) -> Result<Vec<String>, StoreError> {
        let _guard = self
            .pending_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        self.read_pending_held()
    }

    fn read_pending_held(&self) -> Result<Vec<String>, StoreError> {
        let file = pending_delete_path(self.root());
        let Some(bytes) = fsx::read_file(&file)? else {
            return Ok(Vec::new());
        };
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|_| StoreError::damaged(&file, "not valid JSON"))?;
        check_version(&file, &value, SCHEMA_VERSION)?;
        let raw: PendingFile = serde_json::from_value(value)
            .map_err(|_| StoreError::damaged(&file, "a field is missing or has the wrong type"))?;
        Ok(raw.paths)
    }

    fn write_pending_held(&self, paths: Vec<String>) -> Result<(), StoreError> {
        let file = pending_delete_path(self.root());
        if paths.is_empty() {
            return fsx::remove_file(&file);
        }
        let body = PendingFile {
            v: SCHEMA_VERSION,
            paths,
        };
        fsx::write_whole_file(&file, &whole_file_json(&body))
    }

    /// Records a clone folder to delete, before the delete starts (X3, Y9); a damaged file is replaced.
    pub fn add_pending_delete(&self, path: &str) -> Result<(), StoreError> {
        let _guard = self
            .pending_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut paths = match self.read_pending_held() {
            Ok(paths) => paths,
            Err(e) => {
                tracing::warn!(error = %e, "pending-delete.json could not be read; it is replaced");
                Vec::new()
            }
        };
        if !paths.iter().any(|p| p.eq_ignore_ascii_case(path)) {
            paths.push(path.to_owned());
        }
        self.write_pending_held(paths)
    }

    /// Drops a clone folder from the list once it is gone (X3).
    pub fn remove_pending_delete(&self, path: &str) -> Result<(), StoreError> {
        let _guard = self
            .pending_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut paths = self.read_pending_held()?;
        let before = paths.len();
        paths.retain(|p| !p.eq_ignore_ascii_case(path));
        if paths.len() == before {
            return Ok(());
        }
        self.write_pending_held(paths)
    }
}
