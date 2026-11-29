//! Walking a folder for `list` and `search` (P1.4 R2, G7, G8, H17, H18,
//! H22, H24).
//!
//! - Ignore rules: inside a git repo, `.gitignore` files (the folder's and
//!   its parents'), `.git/info/exclude` and the global excludes file; outside
//!   one, `.gitignore` files alone. `includeIgnored` turns them all off.
//!   Matching is case-insensitive, as git's is on Windows. Rules from
//!   outside the folder are only applied, never shown (G8).
//! - `.git` is always skipped; other dotfiles are not hidden.
//! - Junctions and symbolic links are yielded as links and never followed
//!   (G7); other reparse points (cloud placeholders) are walked normally.
//! - Secret folders and svapna home are yielded once and not descended
//!   into (H18).
//! - The walk is lazy and in sorted order, component by component with case
//!   folding (H24), so callers stop it as soon as their cap is reached.

use std::cmp::Ordering;
use std::ffi::OsStr;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use ignore::WalkBuilder;

use super::paths::{Sandbox, is_secret_name};

/// What a walk honours.
#[derive(Debug, Clone, Default)]
pub struct WalkSettings {
    /// `includeIgnored`: turn every ignore rule off (`.git` is still
    /// skipped).
    pub include_ignored: bool,
    /// The global git excludes file, when one applies (H22).
    pub global_excludes: Option<PathBuf>,
}

/// What an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// A file.
    File,
    /// A folder.
    Folder,
    /// A junction or symbolic link, not followed.
    Link,
}

/// One entry of a walk.
#[derive(Debug, Clone)]
pub struct WalkEntry {
    /// Its path: the walk root joined with names read from folders, so a
    /// final path (the walk never crosses a link).
    pub path: PathBuf,
    /// Its path relative to the chat folder, with forward slashes.
    pub rel: String,
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: EntryKind,
    /// How deep below the walk root (1 for the root's children).
    pub depth: usize,
    /// Whether it is secret or svapna home (R4, F3, H18, H19).
    pub secret: bool,
}

/// The sort order of names (H24): case-folded first, then as written.
#[must_use]
pub fn compare_names(a: &OsStr, b: &OsStr) -> Ordering {
    let (a, b) = (a.to_string_lossy(), b.to_string_lossy());
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(&b))
}

/// Whether `folder` is inside a git repo: it or a parent holds `.git`.
fn in_git_repo(folder: &Path) -> bool {
    folder
        .ancestors()
        .any(|dir| dir.join(".git").try_exists().unwrap_or(false))
}

/// Walks below `root` (a folder inside the sandbox, as a final path),
/// calling `visit` for each entry in sorted order until it breaks. Entries
/// that cannot be read are skipped; the count of them is returned.
pub fn walk(
    sandbox: &Sandbox,
    root: &Path,
    settings: &WalkSettings,
    stop: super::Stop<'_>,
    mut visit: impl FnMut(WalkEntry) -> ControlFlow<()>,
) -> usize {
    let Some(folder) = sandbox.folder() else {
        return 0;
    };
    let in_repo = in_git_repo(folder);
    let rules = !settings.include_ignored;
    let mut builder = WalkBuilder::new(root);
    builder
        .standard_filters(false)
        .hidden(false)
        .ignore(false)
        .follow_links(false)
        .git_global(false)
        .git_ignore(rules)
        .git_exclude(rules && in_repo)
        .parents(rules)
        .require_git(in_repo)
        .ignore_case_insensitive(true)
        .current_dir(folder)
        .sort_by_file_name(compare_names);
    if rules
        && in_repo
        && let Some(excludes) = &settings.global_excludes
        && excludes.is_file()
    {
        // A partial error (one bad glob) still applies the rest.
        let _ = builder.add_ignore(excludes);
    }
    let filter_sandbox = sandbox.clone();
    builder.filter_entry(move |entry| {
        if entry.depth() == 0 {
            return true;
        }
        if entry.file_name().eq_ignore_ascii_case(".git") {
            return false;
        }
        // H18: secret folders and svapna home are shown, not entered.
        entry.path().parent().is_none_or(|parent| {
            let name = parent.file_name().map(|n| n.to_string_lossy().into_owned());
            let parent_is_root = entry.depth() == 1;
            parent_is_root
                || !(name.is_some_and(|n| is_secret_name(&n)) || filter_sandbox.in_home(parent))
        })
    });
    let mut unreadable = 0;
    for result in builder.build() {
        // P1.5 S2: a Stop is seen at least once per entry.
        if stop() {
            break;
        }
        let Ok(entry) = result else {
            unreadable += 1;
            continue;
        };
        if entry.depth() == 0 {
            continue;
        }
        let Some(file_type) = entry.file_type() else {
            continue;
        };
        let depth = entry.depth();
        let kind = if file_type.is_symlink() {
            EntryKind::Link
        } else if file_type.is_dir() {
            EntryKind::Folder
        } else {
            EntryKind::File
        };
        let path = entry.into_path();
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let secret = sandbox.readable(&path).is_err();
        let rel = sandbox.relative(&path);
        let walk_entry = WalkEntry {
            path,
            rel,
            name,
            kind,
            depth,
            secret,
        };
        if visit(walk_entry).is_break() {
            break;
        }
    }
    unreadable
}
