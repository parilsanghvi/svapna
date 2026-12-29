//! The form of a code ref, and what a checkout said about one (M2 CR, GR6).

use std::collections::HashMap;
use std::fmt;

use svapna_store::ProjectId;

use crate::limits;
use crate::node::CodeRef;
use crate::text::{TextKind, check_text};

words! {
    /// Why a code ref couldn't be checked (GR6, ST6).
    Unchecked {
        /// The project has no folder or no git repo.
        NoCheckout = "noCheckout",
        /// The folder now belongs to another project.
        Mismatched = "mismatched",
        /// The folder has no `.git`.
        NotGit = "notGit",
        /// No git was found.
        GitMissing = "gitMissing",
        /// The git found is too old.
        GitTooOld = "gitTooOld",
        /// Its time ran out first.
        TimedOut = "timedOut",
        /// The caller gave it up.
        Cancelled = "cancelled",
        /// The file was never downloaded.
        PartialClone = "partialClone",
        /// The ref itself breaks a rule (GR11).
        Invalid = "invalid",
        /// The repo's git data leads somewhere svapna doesn't follow (GR3).
        NotLocal = "notLocal",
        /// git failed.
        GitFailed = "gitFailed",
        /// Its branch is gone and there is no default one to look at instead (ST3).
        NoDefaultBranch = "noDefaultBranch",
        /// Its commit isn't in this checkout, so there is no file to search (ST6).
        CommitMissing = "commitMissing",
    }
}

/// What a checkout holds at a code ref's recorded commit (GR6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefResult {
    /// The path, and the symbol when there is one.
    Present,
    /// Not the commit.
    CommitMissing,
    /// Not the path.
    PathMissing,
    /// A folder, which can't hold the symbol.
    SymbolOnFolder,
    /// The file without the symbol.
    SymbolMissing,
    /// Not known.
    Unchecked(Unchecked),
}

/// What the caller found out about a change's code refs before it took the lock, by project and all four fields (P-S16, GR6).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct RefResults(HashMap<ProjectId, HashMap<CodeRef, RefResult>>);

impl RefResults {
    /// Records the result of one ref, in place of any earlier one.
    pub fn insert(&mut self, project: ProjectId, code_ref: CodeRef, result: RefResult) {
        self.0.entry(project).or_default().insert(code_ref, result);
    }

    /// Adds the results of another project of the same write.
    pub fn extend(&mut self, more: Self) {
        for (project, results) in more.0 {
            self.0.entry(project).or_default().extend(results);
        }
    }

    /// The result of a ref; `None` when it wasn't checked.
    #[must_use]
    pub fn get(&self, project: &ProjectId, code_ref: &CodeRef) -> Option<RefResult> {
        self.0.get(project)?.get(code_ref).copied()
    }
}

impl fmt::Debug for RefResults {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count: usize = self.0.values().map(HashMap::len).sum();
        write!(f, "RefResults({count})")
    }
}

/// Whether a ref breaks no rule of its own, so git may be asked about it (GR11).
pub(crate) fn is_sound(code_ref: &CodeRef) -> bool {
    let CodeRef {
        path,
        symbol,
        branch,
        commit,
    } = code_ref;
    let symbol_ok =
        |symbol: &str| !symbol.trim().is_empty() && fits_line(symbol, limits::REF_SYMBOL);
    is_path(path)
        && commit_ok(commit)
        && symbol.as_deref().is_none_or(symbol_ok)
        && branch.as_deref().is_none_or(is_branch)
}

/// Whether a path may be named so in a code ref (CR2, SZ1, TX).
pub(crate) fn is_path(path: &str) -> bool {
    path_ok(path) && fits_line(path, limits::REF_PATH)
}

/// Whether a branch may be named so in a code ref (CR3, SZ1, TX).
pub(crate) fn is_branch(name: &str) -> bool {
    branch_ok(name) && fits_line(name, limits::REF_BRANCH)
}

fn fits_line(text: &str, limit: usize) -> bool {
    text.chars().count() <= limit && check_text(text, TextKind::Line).is_ok()
}

/// CR2's form, which leaves no absolute, drive, UNC, device or stream path.
pub(super) fn path_ok(path: &str) -> bool {
    !path.contains(['\\', ':'])
        && path
            .split('/')
            .all(|part| !matches!(part, "" | "." | "..") && !part.eq_ignore_ascii_case(".git"))
}

pub(crate) fn commit_ok(commit: &str) -> bool {
    matches!(commit.len(), 40 | 64)
        && commit
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A name git accepts after `refs/heads/` that can't be read as an option or a revision (CR3).
pub(super) fn branch_ok(branch: &str) -> bool {
    let refused = |c: char| {
        c.is_whitespace() || c.is_control() || matches!(c, '~' | '^' | ':' | '?' | '*' | '[' | '\\')
    };
    let part_ok = |part: &str| {
        !part.is_empty() && !part.starts_with('.') && part.strip_suffix(".lock").is_none()
    };
    branch != "@"
        && !branch.starts_with('-')
        && !branch.ends_with('.')
        && !branch.contains("..")
        && !branch.contains("@{")
        && !branch.contains(refused)
        && branch.split('/').all(part_ok)
}
