//! The saved tool list of each server (V2.6 MCP2 L4): one file each in svapna's folder, full of the server's words.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use svapna_protocol::{ToolServerConnection, ToolServerFailure};
use svapna_store::{
    ProjectId, is_lowercase_uuid, layout, read_whole_file_capped, write_file_whole,
};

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

/// Whose list it is: a program's may differ in each project (L4).
#[derive(Debug, Clone)]
pub(crate) struct ListOf {
    pub(crate) server_id: String,
    pub(crate) fingerprint: String,
    /// The project, for a program.
    pub(crate) project: Option<ProjectId>,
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

    fn path(&self, of: &ListOf) -> Option<PathBuf> {
        if !is_lowercase_uuid(&of.server_id) {
            return None;
        }
        let name = match &of.project {
            Some(project) => format!("{}.{}", of.server_id, project.as_str()),
            None => of.server_id.clone(),
        };
        Some(layout::tool_list_path(&self.home, &name))
    }

    /// What is saved for this entry; a list of another state of the entry counts as none.
    pub(crate) fn read(&self, of: &ListOf) -> Option<SavedList> {
        let bytes = read_whole_file_capped(&self.path(of)?, MAX_FILE_BYTES).ok()??;
        let mut saved: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        // The name this failure had before svapna could sign in (V2.6 MCP6 part 8).
        if let Some(kind) = saved.pointer_mut("/failure/kind")
            && kind == "needsBrowserLogin"
        {
            *kind = "needsSignIn".into();
        }
        let saved: SavedList = serde_json::from_value(saved).ok()?;
        (saved.v == VERSION && saved.fingerprint == of.fingerprint).then_some(saved)
    }

    /// Saves a list that was read, or adds the failure to the one that is there.
    pub(crate) fn write(
        &self,
        of: &ListOf,
        at: String,
        outcome: Result<ToolList, ToolServerFailure>,
    ) {
        let saved = match outcome {
            Ok(list) => SavedList {
                v: VERSION,
                fingerprint: of.fingerprint.clone(),
                read_at: Some(at),
                list: Some(list),
                failure: None,
            },
            Err(failure) => SavedList {
                v: VERSION,
                fingerprint: of.fingerprint.clone(),
                failure: Some(failure),
                ..self.read(of).unwrap_or_default()
            },
        };
        let Some(path) = self.path(of) else {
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
            let name = path.file_name().and_then(|name| name.to_str());
            let server = name.and_then(|name| name.split('.').next());
            if server.is_some_and(|server| {
                is_lowercase_uuid(server) && !server_ids.iter().any(|id| id == server)
            }) {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}
