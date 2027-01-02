//! A chat's queue of messages typed mid-answer: `chats/<id>/queue.json` (P1.6 Q2, Q3).

use std::path::PathBuf;
use std::sync::PoisonError;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use svapna_protocol::{ChatPicture, UserMessageSpan};

use crate::chat::whole_file_json;
use crate::error::StoreError;
use crate::fsx::{self, Op, retry};
use crate::ids::ChatId;
use crate::jsonl::SCHEMA_VERSION;
use crate::layout::{chat_dir, queue_path};
use crate::store::Store;

/// How the names of queue files that were set aside begin.
const ASIDE: &str = "queue.json.damaged-";

/// One queue entry, its spans exactly as composed (Q2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueEntry {
    /// The entry's id.
    pub queue_id: String,
    /// The spans.
    pub spans: Vec<UserMessageSpan>,
    /// Its pictures, in order (b8 ST5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<ChatPicture>,
}

/// A chat's queue: entries waiting for a boundary, and entries a stop returned (Q2, Q7).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatQueue {
    /// Pending, in order.
    pub pending: Vec<QueueEntry>,
    /// Returned, in order.
    pub returned: Vec<QueueEntry>,
}

impl ChatQueue {
    /// True when both lists are empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty() && self.returned.is_empty()
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct QueueFile {
    v: u64,
    pending: Vec<QueueEntry>,
    returned: Vec<QueueEntry>,
}

#[expect(
    clippy::missing_errors_doc,
    reason = "each method's one-line doc names its failures"
)]
impl Store {
    /// Reads `queue.json`; `None` when there is none, an error when it is damaged or newer (S6, R1).
    pub fn read_queue(&self, id: &ChatId) -> Result<Option<ChatQueue>, StoreError> {
        let file = queue_path(self.root(), id);
        let Some(bytes) = fsx::read_file(&file)? else {
            return Ok(None);
        };
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|_| StoreError::damaged(&file, "not valid JSON"))?;
        match value.get("v").and_then(Value::as_u64) {
            Some(v) if v > SCHEMA_VERSION => {
                return Err(StoreError::NewerFormat { file, version: v });
            }
            Some(v) if v >= 1 => {}
            _ => return Err(StoreError::damaged(&file, "missing or invalid v")),
        }
        let raw: QueueFile = serde_json::from_value(value)
            .map_err(|_| StoreError::damaged(&file, "a field is missing or has the wrong type"))?;
        let ok =
            |e: &QueueEntry| !e.queue_id.is_empty() && !e.spans.iter().any(|s| s.text.is_empty());
        if !raw.pending.iter().chain(&raw.returned).all(ok) {
            return Err(StoreError::damaged(&file, "an entry is malformed"));
        }
        Ok(Some(ChatQueue {
            pending: raw.pending,
            returned: raw.returned,
        }))
    }

    /// Writes `queue.json` atomically (R5); an empty queue removes the file.
    pub fn write_queue(&self, id: &ChatId, queue: &ChatQueue) -> Result<(), StoreError> {
        let slot = self.chat_slot(id);
        let _guard = slot.lock().unwrap_or_else(PoisonError::into_inner);
        if !chat_dir(self.root(), id).is_dir() {
            return Err(StoreError::ChatNotFound(id.clone()));
        }
        let file = queue_path(self.root(), id);
        if queue.is_empty() {
            return fsx::remove_file(&file);
        }
        let body = QueueFile {
            v: SCHEMA_VERSION,
            pending: queue.pending.clone(),
            returned: queue.returned.clone(),
        };
        fsx::write_whole_file(&file, &whole_file_json(&body))
    }

    /// Sets a damaged or newer `queue.json` aside as `queue.json.damaged-<unix ms>`.
    pub fn set_queue_aside(&self, id: &ChatId) -> Result<PathBuf, StoreError> {
        let slot = self.chat_slot(id);
        let _guard = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let file = queue_path(self.root(), id);
        let millis = self
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let aside = file.with_file_name(format!("{ASIDE}{millis}"));
        retry(Op::RenameOrDelete, || std::fs::rename(&file, &aside))
            .map_err(|e| e.into_store(&file))?;
        Ok(aside)
    }

    /// Whether a queue file of the chat was set aside; yes when that can't be told.
    #[must_use]
    pub fn has_queue_aside(&self, id: &ChatId) -> bool {
        let Some(Ok(entries)) = queue_path(self.root(), id).parent().map(std::fs::read_dir) else {
            return true;
        };
        entries.into_iter().any(|entry| {
            entry.map_or(true, |entry| {
                entry.file_name().to_string_lossy().starts_with(ASIDE)
            })
        })
    }
}
