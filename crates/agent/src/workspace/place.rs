//! Writing into the user's checkout without ever crossing a reparse point (P2.8 G4, W1, W2, W5, Q2, N1): `git apply` runs on a copy svapna owns, then each file goes into the checkout with every folder from the checkout down held open, not followed and not deletable.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use svapna_winsys::fsinfo::{self, Opened};
use svapna_winsys::fswrite::{self, HeldFolder};

use super::apply::{Change, Kind, Plan, Stat, backup_file, hash, hash_at};
use super::checks::unless_stopped;
use super::choose::{in_order, replaces_folder};
use super::commit::InClone;
use super::fsops::{TempFile, remove_entry, same_path, under};
use super::git::{At, Call, Git, GitFail, WRITE_TIMEOUT};

/// Why a path in the checkout could not be reached or written.
#[derive(Debug)]
pub(crate) enum Blocked {
    /// A component is a link, junction or other reparse point, or resolves somewhere else.
    Link,
    /// A folder on the way is missing.
    Missing,
    /// The file no longer holds the preimage svapna backed up.
    Changed,
    /// The file system refused.
    Io(io::Error),
}

impl From<io::Error> for Blocked {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Link => f.write_str("a path in the folder became a link"),
            Self::Missing => f.write_str("a folder is missing"),
            Self::Changed => f.write_str("the file changed while svapna wrote"),
            Self::Io(e) => e.fmt(f),
        }
    }
}

/// Every folder from the checkout down to a path's parent, held open so none can be renamed or swapped for a link while the path is used.
pub(crate) struct Chain {
    _held: Vec<HeldFolder>,
    /// Where the path itself must resolve: the checkout's final path with the path's components.
    expected: PathBuf,
    /// The path as opened.
    target: PathBuf,
}

/// Holds the checkout and each folder of `rel`'s parent, none a reparse point and each where it should be; `create` makes missing folders.
pub(crate) fn reach(top: &Path, rel: &str, create: bool) -> Result<Chain, Blocked> {
    let root = fswrite::hold_folder(top)?;
    let mut expected = root.final_path.clone();
    let mut path = top.to_path_buf();
    let mut held = vec![root];
    let parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    let Some((name, folders)) = parts.split_last() else {
        return Err(Blocked::Missing);
    };
    for part in folders {
        path.push(part);
        expected.push(part);
        let folder = match fswrite::hold_folder_here(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound && create => {
                fs::create_dir(&path)?;
                fswrite::hold_folder_here(&path)?
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(Blocked::Missing),
            Err(e) => return Err(Blocked::Io(e)),
        };
        if folder.info.is_reparse_point()
            || !folder.info.is_directory()
            || !same_path(&folder.final_path, &expected)
        {
            return Err(Blocked::Link);
        }
        held.push(folder);
    }
    path.push(name);
    expected.push(name);
    Ok(Chain {
        _held: held,
        expected,
        target: path,
    })
}

/// The entry at `at`, opened itself; `None` when absent; a link, a folder, or an entry somewhere else is refused.
fn open_checked(at: &Path, expected: &Path) -> Result<Option<Opened>, Blocked> {
    match fswrite::open_here(at) {
        Ok(o) => {
            if o.info.is_reparse_point()
                || o.info.is_directory()
                || !same_path(&o.final_path, expected)
            {
                return Err(Blocked::Link);
            }
            Ok(Some(o))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Blocked::Io(e)),
    }
}

/// The file's bytes, read through the held chain; `None` when absent.
fn read_here(chain: &Chain) -> Result<Option<Vec<u8>>, Blocked> {
    let Some(mut o) = open_checked(&chain.target, &chain.expected)? else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    o.file.read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// The user's file at `rel`, read through held folders and never through a link; `None` when there is no file.
pub(super) fn read_held(top: &Path, rel: &str) -> Result<Option<Vec<u8>>, Blocked> {
    match reach(top, rel, false) {
        Ok(chain) => read_here(&chain),
        Err(Blocked::Missing) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Copies the user's file at `rel`, read through held folders and never through a link, to `copy`; false when there is no file (#304 K3).
pub(crate) fn copy_held(top: &Path, rel: &str, copy: &Path) -> Result<bool, Blocked> {
    let Some(bytes) = read_held(top, rel)? else {
        return Ok(false);
    };
    if let Some(parent) = copy.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(copy, bytes)?;
    Ok(true)
}

/// Whether a real folder is at `path`.
fn is_folder(path: &Path) -> bool {
    fsinfo::entry_info(path).is_ok_and(|i| i.is_directory() && !i.is_reparse_point())
}

/// Removes a folder that holds nothing but empty real folders.
fn remove_empty(dir: &Path) -> Result<(), Blocked> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if !is_folder(&path) {
            return Err(Blocked::Changed);
        }
        remove_empty(&path)?;
    }
    Ok(fs::remove_dir(dir)?)
}

/// Fails with [`Blocked::Changed`] unless the file holds exactly `expect`'s bytes, the preimage svapna backed up.
fn still_preimage(chain: &Chain, expect: &Path) -> Result<(), Blocked> {
    let now = read_here(chain)?;
    if now.is_some() && now == fs::read(expect).ok() {
        Ok(())
    } else {
        Err(Blocked::Changed)
    }
}

/// Deletes the file through the held chain; an absent file is fine. With `expect`, the file must still hold the preimage, read from the handle that deletes it.
fn delete_here(chain: &Chain, expect: Option<&Path>) -> Result<(), Blocked> {
    let Some(mut o) = open_checked(&chain.target, &chain.expected)? else {
        return if expect.is_some() {
            Err(Blocked::Changed)
        } else {
            Ok(())
        };
    };
    if let Some(expect) = expect {
        let mut bytes = Vec::new();
        o.file.read_to_end(&mut bytes)?;
        if fs::read(expect).ok() != Some(bytes) {
            return Err(Blocked::Changed);
        }
    }
    fswrite::delete_opened(&o.file)?;
    Ok(())
}

/// Writes `source`'s bytes to a new file beside the target, then renames it into place: a link at the target is refused, never followed; `replace` false fails if the name was taken meanwhile. With `expect`, the target must still hold the preimage right before the rename.
fn put_here(
    chain: &Chain,
    source: &Path,
    stat: Option<Stat>,
    replace: bool,
    expect: Option<&Path>,
) -> Result<(), Blocked> {
    drop(open_checked(&chain.target, &chain.expected)?);
    let tmp_name = format!(".svapna-{}.tmp", uuid::Uuid::now_v7().simple());
    let tmp = chain.target.with_file_name(&tmp_name);
    let tmp_expected = chain.expected.with_file_name(&tmp_name);
    let written = (|| -> Result<(), Blocked> {
        let mut out = fswrite::create_new_here(&tmp)?;
        if out.info.is_reparse_point() || !same_path(&out.final_path, &tmp_expected) {
            let _ = fswrite::delete_opened(&out.file);
            return Err(Blocked::Link);
        }
        let mut input = fs::File::open(source)?;
        io::copy(&mut input, &mut out.file)?;
        out.file.flush()?;
        if let Some(stat) = stat {
            out.file.set_modified(
                std::time::UNIX_EPOCH + std::time::Duration::from_nanos(stat.mtime),
            )?;
        }
        out.file.sync_all()?;
        Ok(())
    })();
    let moved = written.and_then(|()| {
        if let Some(expect) = expect {
            still_preimage(chain, expect)?;
        }
        if replace {
            fswrite::rename_replace(&tmp, &chain.target)
        } else {
            fswrite::rename_no_replace(&tmp, &chain.target)
        }
        .map_err(Blocked::Io)
    });
    if moved.is_err()
        && let Ok(Some(o)) = open_checked(&tmp, &tmp_expected)
    {
        let _ = fswrite::delete_opened(&o.file);
    }
    moved?;
    open_checked(&chain.target, &chain.expected)?.ok_or(Blocked::Missing)?;
    Ok(())
}

/// The checkout's `.gitattributes` along a path, copied into the staging tree so `git apply` and the hashes see the checkout's attributes (Q5).
fn stage_attributes(
    top: &Path,
    staging: &Path,
    rel: &str,
    skip: &HashSet<String>,
) -> Result<(), Blocked> {
    let parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    for depth in 0..parts.len() {
        let folder = parts[..depth].join("/");
        let attr = if folder.is_empty() {
            ".gitattributes".to_owned()
        } else {
            format!("{folder}/.gitattributes")
        };
        let dst = under(staging, &attr);
        let under_a_file = fs::symlink_metadata(under(top, &folder)).is_ok_and(|m| m.is_file());
        if fs::symlink_metadata(&dst).is_ok() || under_a_file || skip.contains(&attr) {
            continue;
        }
        let chain = match reach(top, &attr, false) {
            Ok(chain) => chain,
            Err(Blocked::Missing) => continue,
            Err(e) => return Err(e),
        };
        if let Some(bytes) = read_here(&chain)? {
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&dst, bytes)?;
        }
    }
    Ok(())
}

/// W1, W2: `git apply` with the checkout's repo and config on a staging copy of the preimages, the result hashed against the postimages, then each file put into the checkout through held folders. Any failure, a link met on the way included, is an apply failure.
pub(crate) fn write(op: &InClone<'_>, plan: &Plan, backup: &Path) -> Result<(), String> {
    if plan.changes.is_empty() {
        return Ok(());
    }
    let patch = plan
        .patch
        .as_ref()
        .ok_or_else(|| "the change was not made".to_owned())?
        .path();
    let staging = backup.join("staging");
    let result = stage_and_place(&op.git, plan, backup, &staging, patch);
    let _ = remove_entry(&staging);
    result
}

fn stage_and_place(
    git: &Git,
    plan: &Plan,
    backup: &Path,
    staging: &Path,
    patch: &Path,
) -> Result<(), String> {
    let top = &plan.top;
    fs::create_dir_all(staging).map_err(|e| e.to_string())?;
    let own = |c: &&Change| c.kind != Kind::Added && !plan.overruled.contains(&c.path);
    for c in plan.changes.iter().filter(own) {
        let dst = under(staging, &c.path);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(backup_file(backup, &c.path), &dst).map_err(|e| e.to_string())?;
    }
    for c in &plan.changes {
        stage_attributes(top, staging, &c.path, &plan.overruled).map_err(|e| e.to_string())?;
    }
    let git_dir = top.join(".git");
    let at = At::CheckoutRepo {
        git_dir: &git_dir,
        work_tree: staging,
    };
    let bases = plan.bases.as_ref().map(TempFile::path);
    for patch in bases.into_iter().chain([patch]) {
        let out = git
            .run(
                at,
                Call::new([
                    OsString::from("apply"),
                    "--whitespace=nowarn".into(),
                    "--".into(),
                    patch.as_os_str().to_owned(),
                ])
                .filter_drivers(&plan.drivers)
                .timeout(WRITE_TIMEOUT),
            )
            .map_err(|e| e.to_string())?;
        if !out.ok {
            return Err(out.first_error());
        }
    }
    let ids = staged_ids(git, at, backup, staging, plan).map_err(|e| e.to_string())?;
    for c in &plan.changes {
        let staged = under(staging, &c.path);
        let holds = match &c.after {
            None => fs::symlink_metadata(&staged).map_or(true, |m| m.is_dir()),
            Some(after) => {
                let is_file = fs::symlink_metadata(&staged).is_ok_and(|m| m.is_file());
                let id = match ids.get(&c.path) {
                    Some(id) => Some(id.clone()),
                    None if is_file => hash_at(git, at, &plan.drivers, &c.path, &staged)
                        .map_err(|e| e.to_string())?,
                    None => None,
                };
                is_file && id.as_ref() == Some(after)
            }
        };
        if !holds {
            return Err(format!("{} does not hold the change", c.path));
        }
    }
    #[cfg(feature = "test-support")]
    crate::seams::bring(crate::seams::BringStep::Folder);
    for c in in_order(&plan.changes) {
        let chain = reach(top, &c.path, c.kind == Kind::Added).map_err(|e| e.to_string())?;
        if c.kind == Kind::Added
            && is_folder(&chain.target)
            && replaces_folder(&plan.changes, &c.path)
        {
            remove_empty(&chain.target).map_err(|e| format!("{}: {e}", c.path))?;
        }
        // A file the user changed after its backup is never overwritten or deleted: the placement fails and every path goes back (Q2).
        let preimage = backup_file(backup, &c.path);
        let placed = match c.kind {
            Kind::Deleted => delete_here(&chain, Some(&preimage)),
            Kind::Added => put_here(&chain, &under(staging, &c.path), None, false, None),
            Kind::Modified => put_here(
                &chain,
                &under(staging, &c.path),
                None,
                true,
                Some(&preimage),
            ),
        };
        placed.map_err(|e| format!("{}: {e}", c.path))?;
    }
    Ok(())
}

/// The staged files' blob ids by repo path from one `hash-object --stdin-paths`, which resolves attributes per path as `--path` does (perf Z2.7); a path it leaves out is hashed alone.
fn staged_ids(
    git: &Git,
    at: At<'_>,
    backup: &Path,
    staging: &Path,
    plan: &Plan,
) -> Result<HashMap<String, String>, GitFail> {
    let paths: Vec<&str> = plan
        .changes
        .iter()
        .filter(|c| c.after.is_some())
        .map(|c| c.path.as_str())
        .filter(|p| !p.contains('\n') && !p.starts_with('"'))
        .filter(|p| fs::symlink_metadata(under(staging, p)).is_ok_and(|m| m.is_file()))
        .collect();
    if paths.is_empty() {
        return Ok(HashMap::new());
    }
    let mut text = paths.join("\n");
    text.push('\n');
    let Ok(list) = TempFile::new(backup, text.as_bytes()) else {
        return Ok(HashMap::new());
    };
    let out = git.run(
        at,
        Call::new(["hash-object", "--stdin-paths"])
            .filter_drivers(&plan.drivers)
            .stdin(list.path())
            .timeout(WRITE_TIMEOUT),
    );
    let Some(out) = unless_stopped(out)?.filter(|o| o.ok) else {
        return Ok(HashMap::new());
    };
    let ids: Vec<String> = out.text().lines().map(|l| l.trim().to_owned()).collect();
    if ids.len() != paths.len() {
        return Ok(HashMap::new());
    }
    Ok(paths.into_iter().map(str::to_owned).zip(ids).collect())
}

/// The blob id of the checkout file at `rel`, read through held folders into `scratch`; `Ok(None)` when absent.
fn checkout_blob(
    git: &Git,
    top: &Path,
    drivers: &[String],
    rel: &str,
    scratch: &Path,
) -> Result<Option<String>, Blocked> {
    let chain = match reach(top, rel, false) {
        Ok(chain) => chain,
        Err(Blocked::Missing) => return Ok(None),
        Err(e) => return Err(e),
    };
    let Some(bytes) = read_here(&chain)? else {
        return Ok(None);
    };
    let copy = under(scratch, rel);
    if let Some(parent) = copy.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&copy, bytes)?;
    let id = hash(git, top, drivers, rel, &copy);
    let _ = fs::remove_file(&copy);
    id.map_err(|e| Blocked::Io(io::Error::other(e.to_string())))?
        .map(Some)
        .ok_or_else(|| Blocked::Io(io::Error::other("the file could not be hashed")))
}

/// W5: each added or modified path holds its postimage and each deleted path is gone, read through held folders; a link anywhere fails it.
pub(crate) fn verify_with(git: &Git, plan: &Plan, backup: &Path) -> bool {
    let scratch = backup.join("verify");
    let ok = plan.changes.iter().all(|c| {
        if c.after.is_none() && is_folder(&under(&plan.top, &c.path)) {
            return true;
        }
        checkout_blob(git, &plan.top, &plan.drivers, &c.path, &scratch)
            .is_ok_and(|id| id == c.after)
    });
    let _ = remove_entry(&scratch);
    ok
}

/// W2, W5, Q2: every touched path put back from its backup through held folders; a file holding neither the preimage nor the postimage is saved next to the backups first. A path that now goes through a link is left alone. With `elsewhere`, the folder is on another branch by now, and only what svapna wrote is put back. Answers the folder to name in the held line: the backups when a path was left alone, else the saved copies, if any.
pub(crate) fn restore_with(
    git: &Git,
    plan: &Plan,
    backup: &Path,
    elsewhere: bool,
) -> Option<String> {
    let saved_dir = backup.join("current");
    let mut saved = false;
    let mut left = false;
    let mut put_back = |c: &Change| match restore_one(git, plan, backup, &saved_dir, c, elsewhere) {
        Ok(kept) => saved |= kept,
        Err(e) => {
            tracing::warn!(path = %c.path, error = %e, "a file was not put back from its backup");
            left = true;
        }
    };
    let (placed, had): (Vec<&Change>, Vec<&Change>) =
        plan.changes.iter().partition(|c| c.kind == Kind::Added);
    placed.into_iter().for_each(&mut put_back);
    for folder in plan.created.iter().rev() {
        let dir = under(&plan.top, folder);
        let Ok(chain) = reach(&plan.top, folder, false) else {
            continue;
        };
        if fsinfo::entry_info(&dir).is_ok_and(|i| i.is_directory() && !i.is_reparse_point()) {
            let _ = fs::remove_dir(&chain.target);
        }
    }
    had.into_iter().for_each(&mut put_back);
    if left {
        Some(backup.to_string_lossy().into_owned())
    } else {
        saved.then(|| saved_dir.to_string_lossy().into_owned())
    }
}

/// One path put back; whether its current bytes were saved first (Q2).
fn restore_one(
    git: &Git,
    plan: &Plan,
    backup: &Path,
    saved_dir: &Path,
    c: &Change,
    elsewhere: bool,
) -> Result<bool, Blocked> {
    let create = c.kind == Kind::Deleted || c.kind == Kind::Modified && !elsewhere;
    let chain = match reach(&plan.top, &c.path, create) {
        Ok(chain) => chain,
        Err(Blocked::Missing) if c.kind == Kind::Added => return Ok(false),
        Err(e) => return Err(e),
    };
    if c.kind == Kind::Added && is_folder(&chain.target) && replaces_folder(&plan.changes, &c.path)
    {
        return Ok(false);
    }
    let copy = backup_file(backup, &c.path);
    let mut saved = false;
    if let Some(bytes) = read_here(&chain)? {
        if c.kind != Kind::Added && fs::read(&copy).is_ok_and(|b| b == bytes) {
            return Ok(false);
        }
        let keep = under(saved_dir, &c.path);
        if let Some(parent) = keep.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&keep, &bytes)?;
        if c.after.is_some()
            && hash(git, &plan.top, &plan.drivers, &c.path, &keep).is_ok_and(|id| id == c.after)
        {
            let _ = fs::remove_file(&keep);
        } else if elsewhere {
            let _ = fs::remove_file(&keep);
            return Err(Blocked::Changed);
        } else {
            saved = true;
        }
    } else if c.kind == Kind::Added {
        return Ok(false);
    } else if elsewhere && c.kind == Kind::Modified {
        return Err(Blocked::Changed);
    }
    match c.kind {
        Kind::Added => delete_here(&chain, None)?,
        Kind::Modified | Kind::Deleted => put_here(&chain, &copy, c.stat, true, None)?,
    }
    Ok(saved)
}
