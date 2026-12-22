//! The gate surface and the test-change guard (O4): pure, over a task's changed paths.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::glob::{Glob, validate_repo_glob};
use crate::path::{is_sep, key_of, parse_absolute, trimmed};

/// How a path differs from the task's start commit; a rename is a delete and an add (I1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeStatus {
    Added,
    Modified,
    Deleted,
    TypeChanged,
}

/// One changed path, repo-relative as git stores it (I1).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Change {
    pub path: String,
    pub status: ChangeStatus,
}

/// Which kinds of edit svapna's own config had while the task was open (E).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ConfigEdits {
    pub in_app: bool,
    pub agent_write: bool,
    pub outside: bool,
}

/// One kind of edit to svapna's own config (E1 to E3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigEdit {
    InApp,
    AgentWrite,
    Outside,
}

/// What a path on the gate surface is (C1, C2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SurfaceClass {
    TestFile,
    CheckConfig,
}

/// The guard's flag, named as the `finished` record names it (L4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GateFlag {
    Weakening,
    Adding,
    None,
}

/// A change on the gate surface.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SurfaceChange {
    pub path: String,
    pub status: ChangeStatus,
    pub class: SurfaceClass,
}

/// One reason the flag is `weakening` (G1).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Cause {
    Path(SurfaceChange),
    Edit(ConfigEdit),
}

/// A repo glob entry `validate_repo_glob` refuses (I2).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InvalidGateGlob {
    pub entry: String,
}

/// A list of repo globs, matched against files below the clone root (M1 to M4).
#[derive(Debug, Clone, Default)]
pub struct RepoGlobs(Vec<Glob>);

impl RepoGlobs {
    /// Compiles the list, or names the first entry that is not a valid repo glob.
    #[expect(
        clippy::missing_errors_doc,
        reason = "the one-line doc names the error"
    )]
    pub fn new(entries: &[String]) -> Result<Self, InvalidGateGlob> {
        entries
            .iter()
            .map(|entry| {
                Some(entry)
                    .filter(|e| validate_repo_glob(e))
                    .and_then(|e| Glob::compile(e).ok())
                    .ok_or_else(|| InvalidGateGlob {
                        entry: entry.clone(),
                    })
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// The position of the first entry matching a repo-relative file, or, when `is_folder`, a folder itself or every file below it; a malformed path matches none (O2 I2, I3).
    #[must_use]
    pub fn first_match(&self, path: &str, is_folder: bool) -> Option<usize> {
        let keys = repo_keys(path)?;
        let mut row = Vec::new();
        self.0.iter().position(|glob| {
            if is_folder {
                glob.matches_folder(&keys, &mut row)
            } else {
                glob.matches_below(&keys, Some(false), &mut row)
            }
        })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn matches_file(&self, keys: &[String], row: &mut Vec<bool>) -> bool {
        self.0
            .iter()
            .any(|glob| glob.matches_below(keys, Some(false), row))
    }
}

/// The user's two gate-surface lists, compiled (I2).
#[derive(Debug, Clone)]
pub struct GateLists {
    test_files: RepoGlobs,
    check_config: RepoGlobs,
}

impl GateLists {
    /// Compiles both lists, or names the first entry that is not a valid repo glob.
    #[expect(
        clippy::missing_errors_doc,
        reason = "the one-line doc names the error"
    )]
    pub fn new(test_files: &[String], check_config: &[String]) -> Result<Self, InvalidGateGlob> {
        Ok(Self {
            test_files: RepoGlobs::new(test_files)?,
            check_config: RepoGlobs::new(check_config)?,
        })
    }
}

/// What the guard judges (I).
#[derive(Debug, Clone, Copy)]
pub struct GuardInput<'a> {
    pub changes: &'a [Change],
    pub lists: &'a GateLists,
    pub clone_root: &'a str,
    /// Every file the gate commands run, as normalised absolute paths (I4).
    pub run_files: &'a [String],
    pub edits: ConfigEdits,
}

/// The guard's answer (G, D).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardResult {
    pub flag: GateFlag,
    pub raises_floor: bool,
    pub causes: Vec<Cause>,
    pub tests_and_check_config: Vec<SurfaceChange>,
    pub rest: Vec<Change>,
}

/// The component keys of a repo-relative path, or `None` when it is malformed (C4).
pub(crate) fn repo_keys(path: &str) -> Option<Vec<String>> {
    if path.contains([':', '\0']) {
        return None;
    }
    path.split(is_sep)
        .map(|comp| Some(trimmed(comp)).filter(|t| !t.is_empty()).map(key_of))
        .collect()
}

/// The keys of the run files inside the clone, or `None` when the root or a run file can't be parsed (I3, I4).
fn run_file_keys(clone_root: &str, run_files: &[String]) -> Option<HashSet<Vec<String>>> {
    let root = parse_absolute(clone_root)?;
    let mut inside = HashSet::new();
    for file in run_files {
        if let Some(keys) = parse_absolute(file)?.rel_keys(&root) {
            inside.insert(keys.to_vec());
        }
    }
    Some(inside)
}

/// Flags a task that weakens its own tests or check config, and splits its changes into that surface and the rest.
#[must_use]
pub fn test_change_guard(input: &GuardInput<'_>) -> GuardResult {
    let run_files = run_file_keys(input.clone_root, input.run_files);
    let mut row = Vec::new();
    let mut classify = |path: &str| {
        let (Some(run_files), Some(keys)) = (&run_files, repo_keys(path)) else {
            return Some(SurfaceClass::CheckConfig);
        };
        if run_files.contains(&keys) || input.lists.check_config.matches_file(&keys, &mut row) {
            Some(SurfaceClass::CheckConfig)
        } else if input.lists.test_files.matches_file(&keys, &mut row) {
            Some(SurfaceClass::TestFile)
        } else {
            None
        }
    };

    let mut causes = Vec::new();
    let mut tests_and_check_config = Vec::new();
    let mut rest = Vec::new();
    for change in input.changes {
        let Some(class) = classify(&change.path) else {
            rest.push(change.clone());
            continue;
        };
        let on_surface = SurfaceChange {
            path: change.path.clone(),
            status: change.status,
            class,
        };
        if class == SurfaceClass::CheckConfig || change.status != ChangeStatus::Added {
            causes.push(Cause::Path(on_surface.clone()));
        }
        tests_and_check_config.push(on_surface);
    }
    let edits = [
        (input.edits.in_app, ConfigEdit::InApp),
        (input.edits.agent_write, ConfigEdit::AgentWrite),
        (input.edits.outside, ConfigEdit::Outside),
    ];
    causes.extend(
        edits
            .into_iter()
            .filter(|(happened, _)| *happened)
            .map(|(_, edit)| Cause::Edit(edit)),
    );

    let flag = if !causes.is_empty() {
        GateFlag::Weakening
    } else if !tests_and_check_config.is_empty() {
        GateFlag::Adding
    } else {
        GateFlag::None
    };
    GuardResult {
        flag,
        raises_floor: causes.iter().any(|c| *c != Cause::Edit(ConfigEdit::InApp)),
        causes,
        tests_and_check_config,
        rest,
    }
}

/// Whether any repo-relative path is a test file and not check config; a malformed path is skipped (G8).
#[must_use]
pub fn has_test_files(lists: &GateLists, paths: &[String]) -> bool {
    let mut row = Vec::new();
    paths.iter().filter_map(|path| repo_keys(path)).any(|keys| {
        lists.test_files.matches_file(&keys, &mut row)
            && !lists.check_config.matches_file(&keys, &mut row)
    })
}
