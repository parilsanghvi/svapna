//! The private copy takes the user's own version of the files they kept: one kept commit, held by a ref until the branch moves to it (#304 K, R).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use super::WorkspaceError;
use super::apply::{Checked, Hold, backup_file, hash, hold_not_local};
use super::checks::unless_stopped;
use super::choose::{Kept, TreeEntry, hold_unreadable, tree_with};
use super::commit::{InClone, io_error};
use super::fsops::{TempFile, exists, first_link, prune_empty_parents, remove_entry, under};
use super::git::{At, Call, WRITE_TIMEOUT};
use super::place::{self, Blocked};
use crate::tools::paths::is_secret_path;

/// Holds the kept commit until the chat's branch does (R1).
pub(super) const KEPT_REF: &str = "refs/svapna/kept";

/// Of `kept`, the paths whose user's version never enters the private copy: a secret name, or ignored by the checkout's own rules (K6).
pub(super) fn hidden(
    op: &InClone<'_>,
    top: &Path,
    kept: &[Kept],
) -> Result<HashSet<String>, WorkspaceError> {
    if kept.is_empty() {
        return Ok(HashSet::new());
    }
    let paths: Vec<&str> = kept.iter().map(|k| k.change.path.as_str()).collect();
    let list = TempFile::nul_list(&op.env.tmp(), &paths).map_err(|e| io_error(&e))?;
    let out = op.call(
        At::Checkout(top),
        Call::new(["check-ignore", "-z", "--no-index", "--stdin"]).stdin(list.path()),
    )?;
    if !out.ok && out.code != Some(1) {
        return Err(WorkspaceError::Git(format!(
            "the folder's ignore rules could not be checked: {}",
            out.first_error()
        )));
    }
    let mut hidden: HashSet<String> = out.nul_list().into_iter().collect();
    hidden.extend(
        paths
            .into_iter()
            .filter(|p| is_secret_path(Path::new(p)))
            .map(str::to_owned),
    );
    Ok(hidden)
}

/// What stopped the kept commit.
pub(super) enum Stop {
    /// These files aren't what was looked at any more.
    Moved(Vec<String>),
    Hold(Hold),
    Failed(WorkspaceError),
}

impl From<WorkspaceError> for Stop {
    fn from(e: WorkspaceError) -> Self {
        Self::Failed(e)
    }
}

/// Backs up each kept file but the hidden ones, and makes the kept commit on `checked.to` without moving the branch; `None` when the tree would be the same (K2, K3).
pub(super) fn commit(
    op: &InClone<'_>,
    checked: &Checked,
    kept: &[Kept],
    hidden: &HashSet<String>,
    backup: &Path,
) -> Result<Option<String>, Stop> {
    let mut entries: Vec<TreeEntry<'_>> = Vec::new();
    let mut moved = Vec::new();
    for k in kept {
        let c = &k.change;
        let id = if hidden.contains(&c.path) {
            c.before.as_deref()
        } else {
            if !take(op, checked, k, backup)? {
                moved.push(c.path.clone());
            }
            k.mine.as_deref()
        };
        entries.push((&c.path, id.map(|id| (c.mode.as_str(), id))));
    }
    if !moved.is_empty() {
        return Err(Stop::Moved(moved));
    }
    if entries.is_empty() {
        return Ok(None);
    }
    let base = op.tree_of(Some(&checked.to))?;
    let tree = tree_with(op, Some(&base), &entries)?;
    if tree == base {
        return Ok(None);
    }
    let message = format!(
        "svapna kept\n\nsvapna-kept: true\nsvapna-chat: {}\n",
        op.chat.as_str()
    );
    let made = op.write_commit(&tree, Some(&checked.to), &message, &op.identity())?;
    op.must(
        op.at(),
        Call::new(["update-ref", "--no-deref", KEPT_REF, &made]),
        "the kept commit could not be held",
    )?;
    Ok(Some(made))
}

/// Reads the user's file through held folders into the backup and its cleaned bytes into the private copy's objects; false when it isn't the version looked at.
fn take(op: &InClone<'_>, checked: &Checked, kept: &Kept, backup: &Path) -> Result<bool, Stop> {
    let rel = &kept.change.path;
    let copy = backup_file(backup, rel);
    let there = match place::copy_held(&checked.top, rel, &copy) {
        Ok(there) => there,
        Err(Blocked::Io(_)) => {
            return Err(Stop::Hold(hold_unreadable(vec![rel.clone()])));
        }
        Err(_) => return Ok(false),
    };
    let Some(mine) = kept.mine.as_ref().filter(|_| there) else {
        return Ok(!there && kept.mine.is_none());
    };
    match hash(&op.git, &checked.top, &checked.drivers, rel, &copy) {
        Ok(id) if id.as_ref() == Some(mine) => {}
        Ok(_) => return Ok(false),
        Err(_) => return Err(Stop::Hold(hold_not_local())),
    }
    let from = Source {
        top: &checked.top,
        objects: &checked.objects,
        drivers: &checked.drivers,
    };
    store_cleaned(op, &from, rel, &copy, mine)
}

/// The checkout whose rules clean a file.
pub(super) struct Source<'a> {
    pub(super) top: &'a Path,
    pub(super) objects: &'a Path,
    pub(super) drivers: &'a [String],
}

/// Puts `copy`'s bytes, cleaned by the checkout's rules for `rel`, into the private copy's objects; false when they aren't the blob `mine`.
pub(super) fn store_cleaned(
    op: &InClone<'_>,
    from: &Source<'_>,
    rel: &str,
    copy: &Path,
    mine: &str,
) -> Result<bool, Stop> {
    let theirs = unless_stopped(op.git.run(
        At::Checkout(from.top),
        Call::new(["cat-file", "-e", mine]).timeout(WRITE_TIMEOUT),
    ));
    match theirs {
        Ok(Some(found)) if found.ok => return copy_blob(op, from.top, mine),
        Ok(_) => {}
        Err(_) => return Err(Stop::Hold(hold_not_local())),
    }
    let mut path = std::ffi::OsString::from("--path=");
    path.push(rel);
    let out = unless_stopped(
        op.git.run(
            At::Checkout(from.top),
            Call::new([
                std::ffi::OsString::from("hash-object"),
                "-w".into(),
                path,
                "--".into(),
                copy.as_os_str().to_owned(),
            ])
            .filter_drivers(from.drivers)
            .env(
                "GIT_OBJECT_DIRECTORY",
                op.root.join(".git").join("objects").into_os_string(),
            )
            .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", from.objects.as_os_str())
            .timeout(WRITE_TIMEOUT),
        ),
    );
    match out {
        Ok(out) => Ok(out.filter(|o| o.ok).is_some_and(|o| o.text() == mine)),
        Err(_) => Err(Stop::Hold(hold_not_local())),
    }
}

/// Puts a blob the checkout's own repo already has into the private copy; a `hash-object -w` that sees it there would write nothing.
fn copy_blob(op: &InClone<'_>, top: &Path, id: &str) -> Result<bool, Stop> {
    let read = unless_stopped(op.git.run(
        At::Checkout(top),
        Call::new(["cat-file", "blob", id]).timeout(WRITE_TIMEOUT),
    ));
    let bytes = match read {
        Ok(Some(out)) if out.ok => out.stdout,
        Ok(_) => return Ok(false),
        Err(_) => return Err(Stop::Hold(hold_not_local())),
    };
    let file = TempFile::new(&op.env.tmp(), &bytes).map_err(|e| Stop::Failed(io_error(&e)))?;
    let out = op.must(
        op.at(),
        Call::new(["hash-object", "-w", "--no-filters", "--stdin"]).stdin(file.path()),
        "a kept file could not be stored",
    )?;
    Ok(out.text() == id)
}

/// Moves the branch, both indexes and the work tree's `paths` to `commit`; doing it again in full is safe (R1, R3).
pub(super) fn move_to(
    op: &InClone<'_>,
    commit: Option<&str>,
    paths: &[String],
) -> Result<(), WorkspaceError> {
    move_counting(op, commit, paths, &mut 0)
}

/// [`move_to`], with how many of `paths`, from the first, it may have changed so far; a file it can't remove is as it was.
pub(super) fn move_counting(
    op: &InClone<'_>,
    commit: Option<&str>,
    paths: &[String],
    touched: &mut usize,
) -> Result<(), WorkspaceError> {
    #[cfg(feature = "test-support")]
    crate::seams::bring(crate::seams::BringStep::Branch);
    op.point_branch(commit)?;
    let tracked: HashSet<String> = op.read_own_index(commit)?.into_iter().collect();
    let mut put = Vec::new();
    for (i, path) in paths.iter().enumerate() {
        while let Some(link) = first_link(&op.root, path).map_err(|e| io_error(&e))? {
            *touched = i + 1;
            remove_entry(&under(&op.root, &link)).map_err(|e| io_error(&e))?;
        }
        let file = under(&op.root, path);
        if exists(&file) {
            if file.is_dir() {
                *touched = i + 1;
            }
            remove_entry(&file).map_err(|e| io_error(&e))?;
        }
        *touched = i + 1;
        if tracked.contains(path) {
            put.push(path);
        } else {
            prune_empty_parents(&op.root, path);
        }
    }
    if !put.is_empty() {
        let list = TempFile::nul_list(&op.env.tmp(), &put).map_err(|e| io_error(&e))?;
        op.must(
            op.at(),
            Call::new(["checkout-index", "-f", "-u", "-z", "--stdin"]).stdin(list.path()),
            "the user's files could not be written",
        )?;
    }
    op.adopt_own_index()
}

/// Whether the chat's branch is at `commit`.
pub(super) fn is_at(op: &InClone<'_>, commit: &str) -> bool {
    let branch = format!("refs/heads/{}", super::branch_name(op.chat));
    op.call(op.at(), Call::new(["rev-parse", "-q", "--verify", &branch]))
        .is_ok_and(|out| out.ok && out.text() == commit)
}

/// Drops a ref that held a commit; one that stays is dropped at the next start.
pub(super) fn drop_ref(op: &InClone<'_>, name: &str) {
    let dropped = op.must(
        op.at(),
        Call::new(["update-ref", "--no-deref", "-d", name]),
        "the commit's ref could not be dropped",
    );
    if let Err(e) = dropped {
        tracing::warn!(chat = %op.chat, error = %e, name, "a commit's ref stays until the next start");
        return;
    }
    #[cfg(feature = "test-support")]
    crate::seams::bring(crate::seams::BringStep::RefGone);
}

/// Whether the clone at `root` still has that ref, or a lock on it from a crash, read without git.
pub(super) fn has_ref(root: &Path, name: &str) -> bool {
    let dot_git = root.join(".git");
    let lock = format!("{name}.lock");
    exists(&under(&dot_git, name))
        || exists(&under(&dot_git, &lock))
        || fs::read_to_string(dot_git.join("packed-refs")).is_ok_and(|t| t.contains(name))
}
