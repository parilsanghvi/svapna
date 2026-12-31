//! The record beside the list (MCP1 R1): the last accepted text, revisions, the change being written and values still to be deleted.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use svapna_store::{StoreError, is_lowercase_uuid, read_whole_file_capped, write_file_whole};

use crate::kept::KeptId;

const RECORD_VERSION: u64 = 1;

/// The largest record (L4).
pub const MAX_RECORD_BYTES: usize = 8 * 1024 * 1024;

/// A change between its first step and its last (R6).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unfinished {
    /// The accepted text once it is done.
    pub accepted: String,
    /// The file's text once it is done; `None` when the change writes no file.
    pub file: Option<String>,
    pub revisions: BTreeMap<String, String>,
    /// Values the change writes, deleted if it is dropped.
    pub added: Vec<KeptId>,
    /// Values the accepted list no longer names, deleted once it is done.
    pub dropped: Vec<KeptId>,
}

/// What svapna remembers of the list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    v: u64,
    /// The last accepted text; `None` while nothing was accepted yet.
    pub accepted: Option<String>,
    /// A new id for each server at every change to anything but its switch (R5).
    pub revisions: BTreeMap<String, String>,
    pub unfinished: Option<Unfinished>,
    pub delete: Vec<KeptId>,
}

impl Default for Record {
    fn default() -> Self {
        Self {
            v: RECORD_VERSION,
            accepted: None,
            revisions: BTreeMap::new(),
            unfinished: None,
            delete: Vec::new(),
        }
    }
}

impl Record {
    /// Reads the record; one that is missing, damaged, too large or holds a text `is_list` refuses is an empty one (R1). An error means it is there and can't be opened now.
    pub fn read(path: &Path, is_list: impl Fn(&str) -> bool) -> Result<Self, StoreError> {
        let cap = u64::try_from(MAX_RECORD_BYTES).unwrap_or(u64::MAX);
        let Some(bytes) = read_whole_file_capped(path, cap)? else {
            return Ok(Self::default());
        };
        let read = (bytes.len() <= MAX_RECORD_BYTES)
            .then(|| serde_json::from_slice::<Self>(&bytes).ok())
            .flatten()
            .filter(|r| r.v == RECORD_VERSION && r.texts().all(&is_list) && r.ids_are_ours());
        Ok(read.unwrap_or_else(|| {
            tracing::warn!("the record of the tool servers is damaged; nothing counts as accepted");
            Self::default()
        }))
    }

    fn texts(&self) -> impl Iterator<Item = &str> {
        let unfinished = self.unfinished.iter().map(|u| u.accepted.as_str());
        self.accepted.as_deref().into_iter().chain(unfinished)
    }

    fn ids_are_ours(&self) -> bool {
        let unfinished = self
            .unfinished
            .iter()
            .flat_map(|u| u.added.iter().chain(&u.dropped));
        self.delete
            .iter()
            .chain(unfinished)
            .all(|id| is_lowercase_uuid(&id.server) && is_lowercase_uuid(&id.value))
    }

    /// Puts values on the delete list, each once.
    pub fn delete_later(&mut self, ids: Vec<KeptId>) {
        for id in ids {
            if !self.delete.contains(&id) {
                self.delete.push(id);
            }
        }
    }

    /// The record's bytes; `None` when they would pass the limit (L4).
    pub fn bytes(&self) -> Option<Vec<u8>> {
        serde_json::to_vec(self)
            .ok()
            .filter(|b| b.len() <= MAX_RECORD_BYTES)
    }

    /// Writes the record, on the disk when it returns.
    pub fn write(&self, path: &Path) -> Result<(), StoreError> {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        write_file_whole(path, &bytes)
    }
}
