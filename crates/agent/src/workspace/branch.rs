//! Which branch a chat belongs to, and which one its folder is on (catch-up B, M).

use std::path::Path;

use serde_json::{Map, Value};
use svapna_protocol::{BranchAt, BringBackHeldReason};
use svapna_store::WorkspaceRecord;
use svapna_store::git::history::Oid;

use super::bring::{BROUGHT_TYPE, HELD_TYPE, type_of};
use super::catch_up::{CAUGHT_UP_TYPE, FOLDER_BRANCH_TYPE, MOVED_TYPE};
use super::checks::{CheckoutInfo, unless_stopped};
use super::git::{At, Git, GitFail};

const BRANCHES: &str = "refs/heads/";

/// The branch a chat belongs to (B1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChatBranch {
    pub(crate) at: BranchAt,
    /// Whether the name is git's short one, which has `heads/` before it when a tag has the same name.
    short: bool,
}

impl ChatBranch {
    /// The last move's branch, else the one the copy was made on.
    pub(crate) fn of(tasks: &[Map<String, Value>], record: &WorkspaceRecord) -> Self {
        let moved = tasks.iter().rfind(|r| type_of(r) == Some(MOVED_TYPE));
        match moved {
            Some(moved) => Self {
                at: branch_at(moved),
                short: false,
            },
            None => Self {
                at: BranchAt {
                    branch: record.source_branch.clone(),
                    head_commit: record.base_commit.clone(),
                },
                short: true,
            },
        }
    }

    /// Whether the folder is on this branch (B2).
    pub(crate) fn is(&self, folder: &BranchAt) -> bool {
        same(&self.at, folder)
            || self.short
                && folder.branch.is_some()
                && self.unprefixed().as_deref() == folder.branch.as_deref()
    }

    fn unprefixed(&self) -> Option<String> {
        let name = self.at.branch.as_deref()?.strip_prefix("heads/")?;
        Some(name.to_owned())
    }

    /// Whether the folder's repo has no such branch any more.
    pub(crate) fn is_gone(&self, git: &Git, top: &Path) -> Result<bool, GitFail> {
        let Some(name) = self.at.branch.clone() else {
            return Ok(false);
        };
        let other = self.unprefixed().filter(|_| self.short);
        for name in [Some(name), other].into_iter().flatten() {
            let full = format!("{BRANCHES}{name}");
            let args = ["show-ref", "--verify", "-q", full.as_str()];
            if unless_stopped(git.read(At::Checkout(top), &args))?.is_none_or(|out| out.ok) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// Whether two places are one branch, or on no branch the same commit (B2).
pub(crate) fn same(a: &BranchAt, b: &BranchAt) -> bool {
    match (&a.branch, &b.branch) {
        (Some(a), Some(b)) => a == b,
        (None, None) => a.head_commit == b.head_commit,
        _ => false,
    }
}

/// A record's `branch` and `headCommit`.
pub(crate) fn branch_at(record: &Map<String, Value>) -> BranchAt {
    let text = |field: &str| record.get(field).and_then(Value::as_str).map(str::to_owned);
    BranchAt {
        branch: text("branch"),
        head_commit: text("headCommit"),
    }
}

/// The folder's branch and commit from one call (B7); a second one only before the first commit, or when a tag or branch is called `HEAD`. `None` when git can't say.
/// # Errors
/// Only a checkout that isn't all local any more.
pub(crate) fn read(git: &Git, top: &Path) -> Result<Option<BranchAt>, GitFail> {
    let args = ["rev-parse", "HEAD^{commit}", "--symbolic-full-name", "HEAD"];
    let read = unless_stopped(git.read(At::Checkout(top), &args))?;
    let mut head_commit = None;
    if let Some(out) = read.filter(|out| out.ok) {
        let text = out.text();
        let mut lines = text.lines().map(str::trim);
        let Some(commit) = lines.next().filter(|id| Oid::parse(id).is_some()) else {
            return Ok(None);
        };
        head_commit = Some(commit.to_owned());
        if let Some(name) = lines.next() {
            return Ok(Some(BranchAt {
                branch: (name != "HEAD").then(|| unqualified(name)),
                head_commit,
            }));
        }
    }
    let args = ["symbolic-ref", "-q", "HEAD"];
    let Some(named) = unless_stopped(git.read(At::Checkout(top), &args))? else {
        return Ok(None);
    };
    let name = Some(named.text()).filter(|name| named.ok && !name.is_empty());
    if name.is_none() && head_commit.is_none() {
        return Ok(None);
    }
    Ok(Some(BranchAt {
        branch: name.map(|name| unqualified(&name)),
        head_commit,
    }))
}

/// The place the checks already read, else [`read`]'s.
/// # Errors
/// As for [`read`].
pub(crate) fn read_or(git: &Git, info: &CheckoutInfo) -> Result<Option<BranchAt>, GitFail> {
    match &info.place {
        Some(place) => Ok(Some(place.clone())),
        None => read(git, &info.top_path),
    }
}

fn unqualified(full: &str) -> String {
    full.strip_prefix(BRANCHES).unwrap_or(full).to_owned()
}

fn held_for_branch(record: &Map<String, Value>) -> bool {
    type_of(record) == Some(HELD_TYPE)
        && reason_of(record) == Some(BringBackHeldReason::OtherBranch)
}

fn reason_of(record: &Map<String, Value>) -> Option<BringBackHeldReason> {
    serde_json::from_value(record.get("reason")?.clone()).ok()
}

/// Whether the chat's last hold, those behind an earlier task aside, was for the branch and nothing was brought back since (B6).
pub(crate) fn work_held(tasks: &[Map<String, Value>]) -> bool {
    tasks
        .iter()
        .rfind(|r| {
            type_of(r) == Some(BROUGHT_TYPE)
                || type_of(r) == Some(HELD_TYPE)
                    && reason_of(r) != Some(BringBackHeldReason::EarlierNotBroughtBack)
        })
        .is_some_and(held_for_branch)
}

/// Whether the records already say that the folder is on this branch (B3).
pub(crate) fn already_told(tasks: &[Map<String, Value>], folder: &BranchAt) -> bool {
    let last = tasks.iter().rfind(|r| {
        held_for_branch(r)
            || matches!(
                type_of(r),
                Some(FOLDER_BRANCH_TYPE | CAUGHT_UP_TYPE | BROUGHT_TYPE | MOVED_TYPE)
            )
    });
    last.is_some_and(|r| match type_of(r) {
        Some(FOLDER_BRANCH_TYPE) => same(&branch_at(r), folder),
        Some(HELD_TYPE) => held_branch(r, "folderBranch").is_some_and(|at| same(&at, folder)),
        _ => false,
    })
}

/// A held record's `folderBranch` or `chatBranch`.
pub(crate) fn held_branch(record: &Map<String, Value>, field: &str) -> Option<BranchAt> {
    let at = record.get(field).filter(|v| !v.is_null())?;
    serde_json::from_value(at.clone()).ok()
}
