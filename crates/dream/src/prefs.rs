//! The preferences box: its text as it was sent, and which of its lines made which item (D9 M2).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use svapna_memory::NodeId;
use svapna_protocol::{SpanOrigin, UserMessageSpan};
use svapna_store::ProjectId;
use svapna_store::layout::PREFERENCES_SUFFIX;

use crate::error::DreamError;
use crate::files::{Dir, Folders, object, versioned};
use crate::text;

/// The most a box's file may hold.
const BOX_CAP: u64 = 256 * 1024;

/// A typed line and its item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BoxLine {
    pub(crate) text: String,
    #[serde(with = "text")]
    pub(crate) item: NodeId,
}

/// One project's box after its `v`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BoxFile {
    #[serde(with = "text")]
    pub(crate) project: ProjectId,
    pub(crate) spans: Vec<UserMessageSpan>,
    pub(crate) lines: Vec<BoxLine>,
}

fn file_name(project: &ProjectId) -> String {
    format!("{project}{PREFERENCES_SUFFIX}")
}

impl BoxFile {
    /// The project's box, if it was ever saved.
    pub(crate) fn read(
        folders: &Folders<'_>,
        project: &ProjectId,
    ) -> Result<Option<Self>, DreamError> {
        let name = file_name(project);
        let Some((bytes, _)) = folders.read(&Dir::Projects, &name, BOX_CAP)? else {
            return Ok(None);
        };
        let path = folders.path(&Dir::Projects, &name);
        serde_json::from_value(Value::Object(object(&path, &bytes)?))
            .ok()
            .filter(|found: &Self| found.project == *project)
            .map(Some)
            .ok_or_else(|| DreamError::damaged(&path))
    }

    /// Writes it whole.
    /// # Errors
    /// `TooLarge` with nothing written, and what a write fails with.
    pub(crate) fn write(&self, folders: &Folders<'_>) -> Result<(), DreamError> {
        let name = file_name(&self.project);
        let path = folders.path(&Dir::Projects, &name);
        let bytes = versioned(&path, self)?;
        if bytes.len() as u64 > BOX_CAP {
            return Err(DreamError::TooLarge { path });
        }
        folders.write(&Dir::Projects, &name, &bytes)
    }
}

/// The projects that have a box.
pub(crate) fn boxes(folders: &Folders<'_>) -> Result<Vec<ProjectId>, DreamError> {
    let names = folders.list(&Dir::Projects)?;
    let project = |name: &String| ProjectId::parse(name.strip_suffix(PREFERENCES_SUFFIX)?).ok();
    Ok(names.iter().filter_map(project).collect())
}

/// One line of a box.
#[derive(Debug)]
pub(crate) struct Line {
    /// Its place, from 1.
    pub(crate) number: usize,
    /// Its text without outer spaces.
    pub(crate) text: String,
    /// Whether the user typed every character of it.
    pub(crate) typed: bool,
    /// Where it ends in the box's whole text.
    pub(crate) end: usize,
}

/// The box's whole text.
pub(crate) fn whole(spans: &[UserMessageSpan]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

/// The box's lines, the empty ones left out.
pub(crate) fn lines(spans: &[UserMessageSpan]) -> Vec<Line> {
    let mut found = Vec::new();
    let (mut number, mut end) = (1, 0);
    let (mut text, mut typed) = (String::new(), true);
    let ended = spans
        .iter()
        .flat_map(|span| span.text.chars().map(|c| (c, span.origin)))
        .chain([('\n', SpanOrigin::Typed)]);
    for (c, origin) in ended {
        if c != '\n' {
            text.push(c);
            typed &= origin == SpanOrigin::Typed;
            end += c.len_utf8();
            continue;
        }
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            found.push(Line {
                number,
                text: trimmed.to_owned(),
                typed,
                end,
            });
        }
        (number, end, typed) = (number + 1, end + 1, true);
        text.clear();
    }
    found
}
