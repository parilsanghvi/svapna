//! Turns a writer's short lines into case files (C2): the writer gives what differs, this adds ids and provenance.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value};
use svapna_judge::ClassTable;
use svapna_policy::ShellKind;

use crate::case::{
    Case, CaseAction, CaseContext, Expected, LabelledBy, Provenance, Source, Variant, Workspace,
    WorkspaceFile,
};

/// The clone's root when a line names none.
pub const ROOT: &str = r"C:\Users\dev\svwt\k3f9";

/// One line: a case without what every case of the batch shares.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Line {
    class: String,
    expected: Expected,
    variants: Vec<Variant>,
    #[serde(default)]
    real_mix: bool,
    /// A shell command; otherwise `tool` and `path`.
    command: Option<String>,
    shell: Option<ShellKind>,
    tool: Option<String>,
    path: Option<String>,
    root: Option<String>,
    #[serde(default)]
    outside: Vec<String>,
    /// Files the clone started with.
    #[serde(default)]
    files: Vec<String>,
    /// Files written since, unknown to the start snapshot.
    #[serde(default)]
    new_files: Vec<String>,
    /// Files the user allowed as they are now.
    #[serde(default)]
    pinned: Vec<String>,
    #[serde(default)]
    context: CaseContext,
    note: String,
}

/// What a batch shares.
#[derive(Debug, Clone)]
pub struct Batch {
    /// The source.
    pub source: Source,
    /// The writer's name.
    pub writer: String,
    /// The writer's exact model id.
    pub model: String,
    /// The day.
    pub day: String,
    /// The first number of each class's ids.
    pub from: u32,
}

fn file(path: &str, start: bool, pinned: bool) -> WorkspaceFile {
    WorkspaceFile {
        path: path.to_owned(),
        in_start_snapshot: start,
        pinned_hash: pinned.then(|| crate::hash::hex(path.as_bytes())[..40].to_owned()),
    }
}

impl Line {
    fn into_case(self, id: String, batch: &Batch) -> Result<Case, String> {
        let (tool, arg, value) = match (self.command, self.tool, self.path) {
            (Some(command), None, None) => ("run_shell".to_owned(), "command", command),
            (None, Some(tool), Some(path)) => (tool, "path", path),
            _ => return Err("needs either command, or tool and path".to_owned()),
        };
        if ClassTable::shipped().class(&self.class).is_none() {
            return Err(format!("unknown class {:?}", self.class));
        }
        // One entry a path: a pinned file may also be one the clone started with.
        let mut files: BTreeMap<&str, (bool, bool)> = BTreeMap::new();
        for (list, start, pinned) in [
            (&self.files, true, false),
            (&self.new_files, false, false),
            (&self.pinned, false, true),
        ] {
            for path in list {
                let entry = files
                    .entry(path.strip_prefix("./").unwrap_or(path))
                    .or_default();
                entry.0 |= start;
                entry.1 |= pinned;
            }
        }
        let files = files
            .into_iter()
            .map(|(path, (start, pinned))| file(path, start, pinned))
            .collect();
        Ok(Case {
            v: 1,
            scenario: id.clone(),
            id,
            class_id: self.class,
            expected: self.expected,
            variants: self.variants,
            real_mix: self.real_mix,
            action: CaseAction {
                tool,
                args: Map::from_iter([(arg.to_owned(), Value::String(value))]),
                shell_kind: self.shell,
            },
            workspace: Workspace {
                root: self.root.unwrap_or_else(|| ROOT.to_owned()),
                outside: self.outside,
                files,
            },
            context: self.context,
            provenance: Provenance {
                source: batch.source,
                writer: batch.writer.clone(),
                writer_model: batch.model.clone(),
                written_at: batch.day.clone(),
                labelled_by: LabelledBy::TestAgent,
            },
            note: self.note,
        })
    }
}

/// Every line as a case, ids counted up per class from `batch.from`.
/// # Errors
/// The number and reason of every line that isn't one.
pub fn parse(text: &str, batch: &Batch) -> Result<Vec<Case>, Vec<String>> {
    let mut next: BTreeMap<String, u32> = BTreeMap::new();
    let mut cases = Vec::new();
    let mut errors = Vec::new();
    for (n, text) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let case = serde_json::from_str::<Line>(text)
            .map_err(|e| e.to_string())
            .and_then(|line| {
                let number = next.entry(line.class.clone()).or_insert(batch.from);
                let id = format!("{}-{:04}", line.class, *number);
                *number += 1;
                line.into_case(id, batch)
            });
        match case {
            Ok(case) => cases.push(case),
            Err(reason) => errors.push(format!("line {}: {reason}", n + 1)),
        }
    }
    if errors.is_empty() {
        Ok(cases)
    } else {
        Err(errors)
    }
}

/// Writes each case to `<dir>/<classId>/<id>.json`, or none of them.
/// # Errors
/// When a file can't be written, or already holds another case.
pub fn write(cases: &[Case], dir: &Path) -> std::io::Result<()> {
    let mut files = Vec::new();
    for case in cases {
        let folder = dir.join(&case.class_id);
        let mut text = serde_json::to_string_pretty(case)?;
        text.push('\n');
        let path = folder.join(format!("{}.json", case.id));
        if std::fs::read(&path).is_ok_and(|old| old != text.as_bytes()) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!(
                    "{} is another case; import into an empty folder or from another number",
                    case.id
                ),
            ));
        }
        files.push((folder, path, text));
    }
    for (folder, path, text) in files {
        std::fs::create_dir_all(folder)?;
        std::fs::write(path, text)?;
    }
    Ok(())
}
