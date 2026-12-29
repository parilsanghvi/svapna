//! What O4's guard is given and how its answer is recorded (W1, W2, W4).

use std::collections::HashSet;
use std::path::Path;

use svapna_policy::{
    Action, Cause, Change, ChangeStatus as PolicyStatus, ConfigEdit, ConfigEdits, Context, Engine,
    EntryKind, GateFlag as PolicyFlag, GateLists, GuardInput, GuardResult, Input, Mode, PathFacts,
    ResolveError, Resolver, RuleSet, SurfaceClass, has_test_files, test_change_guard,
};
use svapna_protocol::{
    GateCause, GateConfigEdit, GateFlag, GatePathStatus, GateSurface, GateSurfaceClass,
    ProjectCheck, ProjectConfig,
};
use svapna_winsys::fsinfo;

use crate::permit::{self, FsResolver};
use crate::shell::Shell;
use crate::workspace::{ChangeStatus, ChangedPath};

/// What the guard's call needs (W1, W2).
#[derive(Debug, Clone, Copy)]
pub struct SurfaceInput<'a> {
    /// The permission engine.
    pub engine: &'a Engine,
    /// The shell the checks run in.
    pub shell: &'a Shell,
    /// The clone's root.
    pub root: &'a Path,
    /// svapna home.
    pub home: &'a Path,
    /// The user profile folder.
    pub profile: &'a Path,
    /// The run's config.
    pub config: &'a ProjectConfig,
    /// T1's changes against the start commit.
    pub changes: &'a [ChangedPath],
    /// The config-edit facts.
    pub edits: ConfigEdits,
}

/// Paths as they are written, no link followed (O4 Z1).
#[derive(Debug, Clone, Copy)]
struct AsWritten;

impl Resolver for AsWritten {
    fn facts(&self, path: &str) -> Result<PathFacts, ResolveError> {
        let path = Path::new(path);
        let remote_link = fsinfo::is_on_remote_drive(path);
        if !remote_link && std::fs::symlink_metadata(path).is_err() {
            return Ok(PathFacts::missing());
        }
        let folder = !remote_link
            && fsinfo::entry_info(path).is_ok_and(|i| i.is_directory() && !i.is_name_surrogate());
        Ok(PathFacts {
            kind: if folder {
                EntryKind::Folder
            } else {
                EntryKind::File
            },
            is_link: false,
            final_path: None,
            remote_link,
            hard_links: 1,
        })
    }
}

/// A commit's files as the engine sees them, never the live disk (O6 I5); with no listing, every path below the root is a file, so whatever a check names counts.
#[derive(Debug)]
struct CommitView {
    root: String,
    listed: Option<(HashSet<String>, HashSet<String>)>,
}

fn view_key(path: &str) -> String {
    path.replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

impl CommitView {
    fn of(root: &str, files: Option<&[String]>) -> Self {
        Self {
            root: view_key(root),
            listed: files.map(|files| {
                let keys: HashSet<String> = files.iter().map(|f| view_key(f)).collect();
                let folders = keys
                    .iter()
                    .flat_map(|f| f.match_indices('\\').map(|(at, _)| f[..at].to_owned()))
                    .collect();
                (keys, folders)
            }),
        }
    }

    fn kind(&self, path: &str) -> EntryKind {
        let path = view_key(path);
        if self.root == path || self.root.starts_with(&format!("{path}\\")) {
            return EntryKind::Folder;
        }
        let Some(rel) = path
            .strip_prefix(&self.root)
            .and_then(|p| p.strip_prefix('\\'))
        else {
            return EntryKind::Missing;
        };
        match &self.listed {
            Some((_, folders)) if folders.contains(rel) => EntryKind::Folder,
            Some((files, _)) if !files.contains(rel) => EntryKind::Missing,
            _ => EntryKind::File,
        }
    }
}

impl Resolver for CommitView {
    fn facts(&self, path: &str) -> Result<PathFacts, ResolveError> {
        Ok(match self.kind(path) {
            EntryKind::Missing => PathFacts::missing(),
            kind => PathFacts {
                kind,
                is_link: false,
                final_path: None,
                remote_link: false,
                hard_links: 1,
            },
        })
    }
}

/// W2: every file the check would run, as resolved and as the command names it, or as `commit` holds it; nothing is held or hashed.
fn run_files(
    input: &SurfaceInput<'_>,
    commit: Option<&CommitView>,
    check: &ProjectCheck,
    out: &mut Vec<String>,
) {
    let folder = super::folder_rel(&check.folder);
    let at_root = permit::context(input.root, "", input.home, input.profile, input.shell);
    let as_written = Context {
        start_folder: Some(
            permit::start_folder(Path::new(&at_root.workspace), &folder)
                .to_string_lossy()
                .into_owned(),
        ),
        ..at_root
    };
    let action = Action::Shell {
        command: check.command.clone(),
        shell_kind: input.shell.kind,
    };
    let rules = RuleSet::new(Vec::new());
    let resolved;
    let passes: Vec<(&dyn Resolver, &Context)> = if let Some(view) = commit {
        vec![(view, &as_written)]
    } else {
        resolved = permit::context(input.root, &folder, input.home, input.profile, input.shell);
        vec![(&FsResolver, &resolved), (&AsWritten, &as_written)]
    };
    for (resolver, context) in passes {
        let verdict = input.engine.evaluate(&Input {
            action: &action,
            mode: Mode::Auto,
            rules: &rules,
            context,
            resolver,
            known_run: None,
        });
        for command in verdict.shell.into_iter().flat_map(|r| r.commands) {
            for file in command.runs_file.into_iter().chain(command.run_files) {
                if !out.contains(&file) {
                    out.push(file);
                }
            }
        }
    }
}

fn lists(config: &ProjectConfig) -> Option<GateLists> {
    GateLists::new(&config.test_files, &config.check_config)
        .inspect_err(|_| tracing::error!("a gate-surface glob could not be used"))
        .ok()
}

/// A change as the guard and the completion judge take it.
pub(super) fn policy_change(change: &ChangedPath) -> Change {
    Change {
        path: change.path.clone(),
        status: policy_status(change.status),
    }
}

fn policy_status(status: ChangeStatus) -> PolicyStatus {
    match status {
        ChangeStatus::Added => PolicyStatus::Added,
        ChangeStatus::Modified => PolicyStatus::Modified,
        ChangeStatus::Deleted => PolicyStatus::Deleted,
        ChangeStatus::TypeChanged => PolicyStatus::TypeChanged,
    }
}

/// W1: O4's guard on T1's changes; `None` when it could not be asked.
#[must_use]
pub fn guard(input: &SurfaceInput<'_>) -> Option<GuardResult> {
    ask(input, |_| None)
}

/// O6 I5: the guard where no gate ran, on a commit whose files are `files`, `None` when they could not be listed.
#[must_use]
pub fn guard_at_commit(input: &SurfaceInput<'_>, files: Option<&[String]>) -> Option<GuardResult> {
    ask(input, |root| Some(CommitView::of(root, files)))
}

fn ask(
    input: &SurfaceInput<'_>,
    view: impl FnOnce(&str) -> Option<CommitView>,
) -> Option<GuardResult> {
    let lists = lists(input.config)?;
    let root = permit::context(input.root, "", input.home, input.profile, input.shell).workspace;
    let view = view(&root);
    let mut files = Vec::new();
    for check in input.config.test.iter().chain(&input.config.constraint) {
        run_files(input, view.as_ref(), check, &mut files);
    }
    let changes: Vec<Change> = input.changes.iter().map(policy_change).collect();
    Some(test_change_guard(&GuardInput {
        changes: &changes,
        lists: &lists,
        clone_root: &root,
        run_files: &files,
        edits: input.edits,
    }))
}

/// W4: whether the start commit's `files` hold a test file.
#[must_use]
pub fn test_files_at_start(config: &ProjectConfig, files: &[String]) -> Option<bool> {
    Some(has_test_files(&lists(config)?, files))
}

/// The guard's answer on the wire (P2).
#[must_use]
pub fn surface_wire(result: &GuardResult) -> GateSurface {
    GateSurface {
        flag: match result.flag {
            PolicyFlag::Weakening => GateFlag::Weakening,
            PolicyFlag::Adding => GateFlag::Adding,
            PolicyFlag::None => GateFlag::None,
        },
        causes: result.causes.iter().map(cause_wire).collect(),
    }
}

fn cause_wire(cause: &Cause) -> GateCause {
    match cause {
        Cause::Path(change) => GateCause::Path {
            path: change.path.clone(),
            status: match change.status {
                PolicyStatus::Added => GatePathStatus::Added,
                PolicyStatus::Modified => GatePathStatus::Modified,
                PolicyStatus::Deleted => GatePathStatus::Deleted,
                PolicyStatus::TypeChanged => GatePathStatus::TypeChanged,
            },
            class: match change.class {
                SurfaceClass::TestFile => GateSurfaceClass::TestFile,
                SurfaceClass::CheckConfig => GateSurfaceClass::CheckConfig,
            },
        },
        Cause::Edit(edit) => GateCause::Edit {
            edit: match edit {
                ConfigEdit::InApp => GateConfigEdit::InApp,
                ConfigEdit::AgentWrite => GateConfigEdit::AgentWrite,
                ConfigEdit::Outside => GateConfigEdit::Outside,
            },
        },
    }
}

/// A changed path on the wire (T3).
pub(crate) fn change_wire(change: &ChangedPath) -> svapna_protocol::GateChange {
    svapna_protocol::GateChange {
        path: change.path.clone(),
        status: match change.status {
            ChangeStatus::Added => GatePathStatus::Added,
            ChangeStatus::Modified => GatePathStatus::Modified,
            ChangeStatus::Deleted => GatePathStatus::Deleted,
            ChangeStatus::TypeChanged => GatePathStatus::TypeChanged,
        },
    }
}
