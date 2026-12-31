//! The saved tool list of each server (V2.6 MCP2 L4): one file each in svapna's folder, full of the server's words.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use svapna_protocol::{ToolServerConnection, ToolServerFailure};
use svapna_store::{is_lowercase_uuid, layout, read_whole_file_capped, write_file_whole};

use crate::tools::{MAX_LIST_JSON_BYTES, ToolList};

const VERSION: u32 = 1;
/// The list with its descriptions, and room for the rest of the file.
const MAX_FILE_BYTES: u64 = 2 * MAX_LIST_JSON_BYTES as u64;

/// What svapna knows of a server from the last time it was asked.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedList {
    v: u32,
    /// The entry this was read for.
    fingerprint: String,
    /// When the list was read.
    #[serde(default)]
    pub read_at: Option<String>,
    /// The list; `None` while no reading worked.
    #[serde(default)]
    pub list: Option<ToolList>,
    /// Why the last reading failed.
    #[serde(default)]
    pub failure: Option<ToolServerFailure>,
}

impl SavedList {
    /// For the app: the numbers and the failure, never a tool's words.
    #[must_use]
    pub fn connection(&self) -> ToolServerConnection {
        let list = self.list.as_ref();
        ToolServerConnection {
            read_at: self.read_at.clone(),
            tools: list.map_or(0, |l| u32::try_from(l.tools.len()).unwrap_or(u32::MAX)),
            left_out: list.map_or(0, |l| l.left_out),
            failure: self.failure.clone(),
        }
    }
}

/// The folder with the saved lists.
#[derive(Debug, Clone)]
pub(crate) struct SavedLists {
    home: PathBuf,
}

impl SavedLists {
    pub(crate) fn new(home: &Path) -> Self {
        Self {
            home: home.to_owned(),
        }
    }

    fn path(&self, server_id: &str) -> Option<PathBuf> {
        is_lowercase_uuid(server_id).then(|| layout::tool_list_path(&self.home, server_id))
    }

    /// What is saved for this entry; a list of another state of the entry counts as none.
    pub(crate) fn read(&self, server_id: &str, fingerprint: &str) -> Option<SavedList> {
        let bytes = read_whole_file_capped(&self.path(server_id)?, MAX_FILE_BYTES).ok()??;
        let saved: SavedList = serde_json::from_slice(&bytes).ok()?;
        (saved.v == VERSION && saved.fingerprint == fingerprint).then_some(saved)
    }

    /// Saves a list that was read, or adds the failure to the one that is there.
    pub(crate) fn write(
        &self,
        server_id: &str,
        fingerprint: &str,
        at: String,
        outcome: Result<ToolList, ToolServerFailure>,
    ) {
        let saved = match outcome {
            Ok(list) => SavedList {
                v: VERSION,
                fingerprint: fingerprint.to_owned(),
                read_at: Some(at),
                list: Some(list),
                failure: None,
            },
            Err(failure) => SavedList {
                v: VERSION,
                fingerprint: fingerprint.to_owned(),
                failure: Some(failure),
                ..self.read(server_id, fingerprint).unwrap_or_default()
            },
        };
        let Some(path) = self.path(server_id) else {
            return;
        };
        let written = std::fs::create_dir_all(layout::tool_lists_dir(&self.home))
            .map_err(|e| e.to_string())
            .and_then(|()| serde_json::to_vec(&saved).map_err(|e| e.to_string()))
            .and_then(|bytes| write_file_whole(&path, &bytes).map_err(|e| e.to_string()));
        if let Err(error) = written {
            tracing::warn!(error, "a tool list could not be saved");
        }
    }

    /// Deletes the lists of servers that are gone.
    pub(crate) fn keep_only(&self, server_ids: &[String]) {
        let Ok(entries) = std::fs::read_dir(layout::tool_lists_dir(&self.home)) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_stem().and_then(|name| name.to_str());
            if name.is_some_and(|name| {
                is_lowercase_uuid(name) && !server_ids.iter().any(|id| id == name)
            }) {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}
