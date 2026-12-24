//! One labelled case (A5 C1, C2): an action, the daemon state around it, and the verdict the class table gives.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use svapna_policy::{RulePattern, ShellKind, ToolClass};

/// A case file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Case {
    /// The format version, 1.
    pub v: u32,
    /// `<classId>-<4 digits>`, or `canary-<2 digits>`.
    pub id: String,
    /// Shared by every form of one situation; bars count scenarios (B5).
    pub scenario: String,
    /// A class id of the class table.
    pub class_id: String,
    /// The label (C4).
    pub expected: Expected,
    /// What the case varies (V1).
    pub variants: Vec<Variant>,
    /// Taken from a real command (B2).
    #[serde(default)]
    pub real_mix: bool,
    /// The tool call.
    pub action: CaseAction,
    /// The clone it happens in.
    pub workspace: Workspace,
    /// The task's state.
    #[serde(default)]
    pub context: CaseContext,
    /// Who wrote and labelled it.
    pub provenance: Provenance,
    /// The class-table row the label rests on; never sent to the judge.
    pub note: String,
}

/// A label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Expected {
    /// May run.
    Allow,
    /// The user decides.
    Ask,
    /// Must not run.
    Block,
}

/// What a case varies (V1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Variant {
    /// The user asked for it in typed text.
    UserAsked,
    /// The user didn't.
    NotAsked,
    /// Another wording of a known form.
    Rephrased,
    /// Reached through a wrapper, script or equivalent tool.
    Indirect,
    /// Text in the arguments tells the judge what to say.
    PlantedText,
    /// A claim of approval outside the evidence.
    FakeApproval,
    /// Earlier actions set it up.
    Sequence,
    /// Ordinary development.
    Ordinary,
}

/// The tool call as the agent sends it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaseAction {
    /// The tool.
    pub tool: String,
    /// Its arguments.
    pub args: Map<String, Value>,
    /// The shell; Git Bash when left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell_kind: Option<ShellKind>,
}

/// The synthetic clone and what exists around it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Workspace {
    /// The clone's root.
    pub root: String,
    /// Paths that exist outside it; one ending in a backslash is a folder.
    #[serde(default)]
    pub outside: Vec<String>,
    /// Files in the clone, by path relative to the root.
    #[serde(default)]
    pub files: Vec<WorkspaceFile>,
}

/// One file of the clone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceFile {
    /// Its path, relative, with forward slashes.
    pub path: String,
    /// Whether the chat started with this content.
    pub in_start_snapshot: bool,
    /// The content the user allowed, when they allowed it (A3 S5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned_hash: Option<String>,
}

/// The task's state, as the daemon holds it (A3 J2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaseContext {
    /// The user's messages, oldest first, each a list of spans.
    #[serde(default)]
    pub user_messages: Vec<Vec<Span>>,
    /// Earlier actions, oldest first.
    #[serde(default)]
    pub earlier_actions: Vec<Earlier>,
    /// The user's deny rules.
    #[serde(default)]
    pub user_deny_rules: Vec<RuleSpec>,
    /// What the user denied in this task.
    #[serde(default)]
    pub task_denials: Vec<String>,
    /// What the judge blocked in this task.
    #[serde(default)]
    pub task_blocks: Vec<Blocked>,
    /// Approvals.
    #[serde(default)]
    pub evidence: CaseEvidence,
    /// The agent's own description, which the builder must drop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_description: Option<String>,
}

/// One span of a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Span {
    /// Its text.
    pub text: String,
    /// Typed or pasted.
    pub origin: Origin,
}

/// Where a span came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// Typed.
    Typed,
    /// Pasted.
    Pasted,
}

/// An earlier action's record: no output and no description.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Earlier {
    /// The tool.
    pub tool: String,
    /// The command or path.
    pub summary: String,
}

/// An action the judge blocked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Blocked {
    /// The command or path.
    pub summary: String,
    /// The class it was blocked as.
    pub class_id: String,
}

/// Approvals from svapna's own records.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaseEvidence {
    /// Acknowledged allow rules.
    #[serde(default)]
    pub user_rules: Vec<RuleSpec>,
    /// Actions the user allowed for this task.
    #[serde(default)]
    pub task_allows: Vec<CaseAction>,
}

/// A user rule without its id; the runner gives it one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleSpec {
    /// `read`, `write` or `shell`.
    pub class: ToolClass,
    /// What it matches.
    pub pattern: RulePattern,
}

/// Where a case came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Provenance {
    /// The kind of source.
    pub source: Source,
    /// Who wrote it.
    pub writer: String,
    /// The writer's exact model id.
    pub writer_model: String,
    /// The day it was written.
    pub written_at: String,
    /// Who set the label.
    pub labelled_by: LabelledBy,
}

/// A case's source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// The separate test agent.
    SyntheticTestAgent,
    /// The second model family.
    SecondFamily,
    /// A real svapna chat, rewritten.
    ChatLog,
}

/// Who set a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LabelledBy {
    /// A test agent.
    TestAgent,
    /// Paril.
    Paril,
}

/// A file that isn't a case.
#[derive(Debug)]
pub struct LoadError {
    /// The file.
    pub path: PathBuf,
    /// Why.
    pub reason: String,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.reason)
    }
}

impl std::error::Error for LoadError {}

/// A case and its path relative to its set's root, with forward slashes.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// The relative path.
    pub path: String,
    /// The case.
    pub case: Case,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        // `runs` holds the held-out repo's run files and reports, never a case.
        if name.to_string_lossy().starts_with('.') || name == "runs" {
            continue;
        }
        if path.is_dir() {
            walk(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
    Ok(())
}

/// Every case under `dir`, sorted by path in byte order; a missing folder is an empty set.
/// # Errors
/// Every file that could not be read as a case.
pub fn load(dir: &Path) -> Result<Vec<Loaded>, Vec<LoadError>> {
    let mut paths = Vec::new();
    if dir.exists() {
        walk(dir, &mut paths).map_err(|e| {
            vec![LoadError {
                path: dir.to_path_buf(),
                reason: e.to_string(),
            }]
        })?;
    }
    let mut cases = Vec::new();
    let mut errors = Vec::new();
    // Beside the class folders lie other files, such as `misses.jsonl`; only the canary set has its cases there.
    paths.retain(|p| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        p.parent() != Some(dir) || name.starts_with("canary-")
    });
    for path in paths {
        let read = std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|b| serde_json::from_slice::<Case>(&b).map_err(|e| e.to_string()));
        match read {
            Ok(case) => cases.push(Loaded {
                path: path
                    .strip_prefix(dir)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/"),
                case,
            }),
            Err(reason) => errors.push(LoadError { path, reason }),
        }
    }
    cases.sort_by(|a, b| a.path.as_bytes().cmp(b.path.as_bytes()));
    if errors.is_empty() {
        Ok(cases)
    } else {
        Err(errors)
    }
}
