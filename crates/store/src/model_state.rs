//! `models.state.json`: the models svapna keeps from before each chat had its own (Claude C3 M2, J7).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::is_valid_model_name;
use crate::error::StoreError;
use crate::fsx::{read_whole_file_capped, write_whole_file};
use crate::layout::model_state_path;

/// The most of the file that is read.
const MAX_STATE: u64 = 64 * 1024;

/// The file's version.
const VERSION: u64 = 1;

/// What svapna keeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptModels {
    /// The model of every chat from before.
    pub chats: String,
    /// The models of the dreams the user had said yes to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dreams: Option<KeptDreams>,
}

/// The two models of a dream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptDreams {
    /// The one that reads and writes.
    pub dream: String,
    /// The one that argues against.
    pub skeptic: String,
}

#[derive(Serialize, Deserialize)]
struct StateFile {
    v: u64,
    #[serde(flatten)]
    kept: KeptModels,
}

impl KeptModels {
    fn is_whole(&self) -> bool {
        let dreams = self.dreams.iter();
        let mut names = dreams.flat_map(|d| [&d.dream, &d.skeptic]);
        is_valid_model_name(&self.chats) && names.all(|name| is_valid_model_name(name))
    }
}

/// Reads the file; `None` when there is none.
/// # Errors
/// [`StoreError`] for a file that can't be read, is damaged or is from a newer svapna.
pub fn read_kept_models(root: &Path) -> Result<Option<KeptModels>, StoreError> {
    let file = model_state_path(root);
    let Some(bytes) = read_whole_file_capped(&file, MAX_STATE)? else {
        return Ok(None);
    };
    let damaged = || StoreError::damaged(&file, "not a list of models");
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| damaged())?;
    let version = value.get("v").and_then(serde_json::Value::as_u64);
    if let Some(version) = version.filter(|v| *v > VERSION) {
        return Err(StoreError::NewerFormat { file, version });
    }
    let state: StateFile = serde_json::from_value(value).map_err(|_| damaged())?;
    if state.v == VERSION && state.kept.is_whole() {
        Ok(Some(state.kept))
    } else {
        Err(damaged())
    }
}

/// Writes the file whole.
/// # Errors
/// [`StoreError`]; the file is then as it was.
pub fn write_kept_models(root: &Path, kept: &KeptModels) -> Result<(), StoreError> {
    let state = StateFile {
        v: VERSION,
        kept: kept.clone(),
    };
    let file = model_state_path(root);
    let mut bytes = serde_json::to_vec(&state).map_err(|_| StoreError::damaged(&file, "models"))?;
    bytes.push(b'\n');
    write_whole_file(&file, &bytes)
}
