//! Auto mode's files: each project's notice acknowledgement and each chat's kept script copies (A3 M4, S7).

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::clock::rfc3339_utc;
use crate::error::StoreError;
use crate::fsx;
use crate::ids::{ChatId, ProjectId};
use crate::layout::{auto_dir, auto_notice_path, chat_scripts_dir};
use crate::store::Store;

/// The notice file's schema version (A3 M4).
const NOTICE_V: u64 = 1;

/// The largest script copy kept (A3 S7).
pub const MAX_SCRIPT_COPY: usize = 10 * 1024 * 1024;

fn is_blob_id(blob: &str) -> bool {
    matches!(blob.len(), 40 | 64)
        && blob
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Store {
    /// The notice version a project acknowledged; a missing, damaged or newer-format file is none (A3 M4).
    #[must_use]
    pub fn read_auto_notice(&self, project: &ProjectId) -> Option<u32> {
        let file = auto_notice_path(self.root(), project);
        let bytes = fsx::read_file(&file).ok()??;
        let value: Value = serde_json::from_slice(&bytes).ok()?;
        if value.get("v").and_then(Value::as_u64) != Some(NOTICE_V) {
            return None;
        }
        value.get("acknowledgedAt").and_then(Value::as_str)?;
        value
            .get("noticeVersion")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
    }

    /// Every project's acknowledged notice version, read once at daemon start (A3 M4).
    #[must_use]
    pub fn read_auto_notices(&self) -> Vec<(ProjectId, u32)> {
        let Ok(entries) = fs::read_dir(auto_dir(self.root())) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(id) = name
                .to_str()
                .and_then(|n| n.strip_suffix(".json"))
                .and_then(|n| ProjectId::parse(n).ok())
            else {
                continue;
            };
            if let Some(version) = self.read_auto_notice(&id) {
                out.push((id, version));
            }
        }
        out
    }

    /// Writes a project's acknowledgement as a whole file (A3 M4, M5).
    /// # Errors
    /// Fails if the file can't be written.
    pub fn write_auto_notice(&self, project: &ProjectId, version: u32) -> Result<(), StoreError> {
        let dir = auto_dir(self.root());
        fs::create_dir_all(&dir).map_err(|e| StoreError::io(&dir, e))?;
        let body = json!({
            "v": NOTICE_V,
            "noticeVersion": version,
            "acknowledgedAt": rfc3339_utc(self.now()),
        });
        let mut bytes = serde_json::to_vec(&body).unwrap_or_default();
        bytes.push(b'\n');
        fsx::write_whole_file(&auto_notice_path(self.root(), project), &bytes)
    }

    /// Where a chat's copy of a script blob is kept, for a well-formed blob id (A3 S7).
    #[must_use]
    pub fn script_copy_path(&self, chat: &ChatId, blob: &str) -> Option<PathBuf> {
        is_blob_id(blob).then(|| chat_scripts_dir(self.root(), chat).join(blob))
    }

    /// Keeps a copy of a script shown on a prompt, unless one is there already or it is over 10 MiB (A3 S7).
    /// # Errors
    /// Fails if the copy can't be written.
    pub fn keep_script_copy(
        &self,
        chat: &ChatId,
        blob: &str,
        bytes: &[u8],
    ) -> Result<(), StoreError> {
        if bytes.len() > MAX_SCRIPT_COPY {
            return Ok(());
        }
        let Some(file) = self.script_copy_path(chat, blob) else {
            return Ok(());
        };
        if file.is_file() {
            return Ok(());
        }
        let dir = chat_scripts_dir(self.root(), chat);
        fs::create_dir_all(&dir).map_err(|e| StoreError::io(&dir, e))?;
        fsx::write_whole_file(&file, bytes)
    }

    /// A kept script copy, or `None` when there is none (A3 S7, S8).
    #[must_use]
    pub fn read_script_copy(&self, chat: &ChatId, blob: &str) -> Option<Vec<u8>> {
        let file = self.script_copy_path(chat, blob)?;
        fsx::read_file(&file).ok().flatten()
    }
}
