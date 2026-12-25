//! What changed in the user's folder since svapna last saw it, read without writing anything there (catch-up L).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use svapna_protocol::{BranchAt, CatchUpSkipReason, CopySkipReason, LeftOut};
use svapna_winsys::fsinfo;

use super::WorkspaceError;
use super::apply::{Stat, component, drivers, hash, names_driver};
use super::branch;
use super::catch_up::{Limits, Skip};
use super::checks::{self, CheckoutInfo, TreeFile, driver_names, folded, tree_file};
use super::commit::{InClone, io_error, is_or_is_below};
use super::fsops::{LOCK_RETRY, TempFile, is_link, is_locked, remove_entry, retry, under};
use super::git::{At, Call, beside};
use super::keep::{self, Source};
use super::place::{self, Blocked};
use super::prepare::{Entry, names_in, parse_status};
use crate::tools::paths::is_secret_path;

const LINK: &str = "120000";
const SUBMODULE: &str = "160000";
/// The mode of a file HEAD doesn't have.
const PLAIN: &str = "100644";

/// Why a look or a take ended early.
#[derive(Debug)]
pub(super) enum End {
    Skip(Skip),
    /// Something moved in the folder meanwhile (L10).
    Moved,
    Failed(WorkspaceError),
}

impl From<WorkspaceError> for End {
    fn from(e: WorkspaceError) -> Self {
        match e {
            WorkspaceError::Timeout { .. } => Self::Skip(Skip::of(CatchUpSkipReason::TooSlow)),
            other => Self::Failed(other),
        }
    }
}

fn io_end(e: &io::Error) -> End {
    End::Failed(io_error(e))
}

/// Ends the look at a Stop or once its time is over (W2).
pub(super) fn go_on(op: &InClone<'_>) -> Result<(), End> {
    if op
        .cancel
        .is_some_and(crate::cancel::CancelToken::is_cancelled)
    {
        return Err(End::Failed(WorkspaceError::Cancelled));
    }
    if Instant::now() >= op.deadline {
        return Err(End::Skip(Skip::of(CatchUpSkipReason::TooSlow)));
    }
    Ok(())
}

/// A file the copy takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Put {
    pub(super) path: String,
    pub(super) mode: String,
    /// Its blob by the folder's own rules.
    pub(super) id: String,
}

/// What changed in the folder.
#[derive(Debug)]
pub(super) struct Looked {
    pub(super) folder: BranchAt,
    /// The files with new content, in path order.
    pub(super) put: Vec<Put>,
    /// The files that are gone, in path order.
    pub(super) gone: Vec<String>,
    pub(super) left_out: Vec<LeftOut>,
    /// The folder's own exclude rules (T5).
    pub(super) exclude: String,
    /// The bytes read, one file for each of `put` in its order.
    staging: Staging,
}

impl Looked {
    pub(super) fn is_empty(&self) -> bool {
        self.put.is_empty() && self.gone.is_empty()
    }
}

/// A folder of numbered files, removed when dropped.
#[derive(Debug)]
struct Staging(PathBuf);

impl Staging {
    fn new(dir: &Path) -> io::Result<Self> {
        let path = dir.join(format!("catch-up-{}", uuid::Uuid::now_v7().simple()));
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    fn file(&self, n: usize) -> PathBuf {
        self.0.join(n.to_string())
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = remove_entry(&self.0);
    }
}

/// What a folder on the way to a path is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Way {
    Open,
    Missing,
    Link,
    Nested(String),
    Unreadable,
}

/// What lies at a path.
enum Spot {
    Missing,
    Folder,
    File {
        online_only: bool,
        linked: bool,
        size: u64,
    },
    Out(String, CopySkipReason),
    Unreadable,
}

/// The folders above the paths, each looked at once.
struct Ways<'a> {
    top: &'a Path,
    known: HashMap<String, Way>,
}

fn is_missing(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

fn parent(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(folder, _)| folder)
}

impl Ways<'_> {
    fn way(&mut self, folder: &str) -> Way {
        if folder.is_empty() {
            return Way::Open;
        }
        if let Some(way) = self.known.get(folder) {
            return way.clone();
        }
        let way = match self.way(parent(folder)) {
            Way::Open => self.look(folder),
            other => other,
        };
        self.known.insert(folder.to_owned(), way.clone());
        way
    }

    fn look(&self, folder: &str) -> Way {
        let path = under(self.top, folder);
        match fsinfo::entry_info(&path) {
            Ok(info) if info.is_reparse_point() => Way::Link,
            Ok(info) if !info.is_directory() => Way::Missing,
            Ok(_) if fs::symlink_metadata(path.join(".git")).is_ok() => {
                Way::Nested(folder.to_owned())
            }
            Ok(_) => Way::Open,
            Err(e) if is_missing(&e) => Way::Missing,
            Err(_) => Way::Unreadable,
        }
    }

    fn spot(&mut self, rel: &str) -> Spot {
        match self.way(parent(rel)) {
            Way::Open => {}
            Way::Missing => return Spot::Missing,
            Way::Link => return Spot::Out(rel.to_owned(), CopySkipReason::Link),
            Way::Nested(folder) => return Spot::Out(folder, CopySkipReason::NestedRepo),
            Way::Unreadable => return Spot::Unreadable,
        }
        let path = under(self.top, rel);
        match fsinfo::entry_info(&path) {
            Ok(info) if is_link(info) => Spot::Out(rel.to_owned(), CopySkipReason::Link),
            Ok(info) if info.is_directory() => {
                if fs::symlink_metadata(path.join(".git")).is_ok() {
                    Spot::Out(rel.to_owned(), CopySkipReason::NestedRepo)
                } else {
                    Spot::Folder
                }
            }
            Ok(info) => Spot::File {
                online_only: info.is_online_only(),
                linked: info.is_hard_linked(),
                size: info.size,
            },
            Err(e) if is_missing(&e) => Spot::Missing,
            Err(_) => Spot::Unreadable,
        }
    }

    /// Whether a folder above `rel` can't be listed, so git can't have named what is in it.
    fn unlistable(&self, rel: &str) -> bool {
        let mut folder = parent(rel);
        loop {
            if names_in(&under(self.top, folder)).is_none() {
                return true;
            }
            if folder.is_empty() {
                return false;
            }
            folder = parent(folder);
        }
    }
}

/// How the folder's index has a path.
#[derive(Debug, Clone, Copy)]
struct Indexed {
    /// git left it out of the folder on purpose (a sparse checkout).
    sparse: bool,
    link: bool,
}

/// What git says about the folder.
struct Listed {
    index: HashMap<String, Indexed>,
    untracked: HashSet<String>,
    nested: Vec<String>,
    candidates: BTreeSet<String>,
}

/// A candidate still in the folder that may be read.
struct Present {
    path: String,
    linked: bool,
}

/// A candidate that isn't in the folder.
struct Absent {
    path: String,
    /// A file is there, but ignored now or spelled otherwise.
    on_disk: bool,
}

/// One look at the folder.
pub(super) struct Folder<'a, 'e> {
    pub(super) op: &'a InClone<'e>,
    pub(super) info: &'a CheckoutInfo,
    /// The branch and commit read right before (B7).
    pub(super) at: &'a BranchAt,
    /// What svapna last saw in the folder.
    pub(super) base: &'a HashMap<String, TreeFile>,
    pub(super) limits: &'a Limits,
}

fn left_out(path: &str, reason: CopySkipReason) -> LeftOut {
    LeftOut {
        path: path.to_owned(),
        reason,
    }
}

fn unsupported(what: &str, paths: Vec<String>) -> End {
    End::Skip(Skip {
        detail: Some(what.to_owned()),
        paths,
        ..Skip::of(CatchUpSkipReason::UnsupportedChange)
    })
}

fn locked(path: &str) -> End {
    End::Skip(Skip {
        paths: vec![path.to_owned()],
        ..Skip::of(CatchUpSkipReason::Locked)
    })
}

/// How the look's `unsupportedChange` names a repo with submodules.
pub(super) const SUBMODULES: &str = "submodules";
const DIFF_DRIVER: &str = "a diff driver that runs a program";

fn stat_of(path: &Path) -> Option<Stat> {
    fs::symlink_metadata(path).ok().map(|m| Stat::of(&m))
}

/// Whether no file is at a path; its folders may be links, whose files count as absent already.
fn is_absent(top: &Path, rel: &str) -> bool {
    !fsinfo::entry_info(&under(top, rel)).is_ok_and(|i| !i.is_directory())
}

/// The files of a tree in the copy.
pub(super) fn files_in(
    op: &InClone<'_>,
    tree: Option<&str>,
) -> Result<Vec<TreeFile>, WorkspaceError> {
    let Some(tree) = tree else {
        return Ok(Vec::new());
    };
    let out = op.must(
        op.at(),
        Call::new(["ls-tree", "-r", "-z", "--full-tree", tree]),
        "the copy's files could not be listed",
    )?;
    Ok(out.nul_list().iter().filter_map(|e| tree_file(e)).collect())
}

impl Folder<'_, '_> {
    fn top(&self) -> &Path {
        &self.info.top_path
    }

    /// The whole look; without `read` it only finds whether something changed (W4).
    pub(super) fn look(&self, read: bool) -> Result<Looked, End> {
        let op = self.op;
        let config = op.record.clone_config.as_ref();
        let same_endings =
            config.is_some_and(|c| c.autocrlf == self.info.autocrlf && c.eol == self.info.eol);
        if !same_endings {
            return Err(End::Skip(Skip::of(CatchUpSkipReason::LineEndings)));
        }
        if self.at.head_commit != self.info.base {
            return Err(End::Moved);
        }
        let index = self.top().join(".git").join("index");
        let index_before = stat_of(&index);
        let base = self.base;
        let head: HashMap<&str, &TreeFile> = self
            .info
            .files
            .iter()
            .map(|f| (f.path.as_str(), f))
            .collect();
        let listed = self.list(&head)?;
        if listed.candidates.len() > self.limits.files {
            return Err(End::Skip(Skip::of(CatchUpSkipReason::TooMuch)));
        }
        let mut left: Vec<LeftOut> = listed
            .nested
            .iter()
            .map(|dir| left_out(dir, CopySkipReason::NestedRepo))
            .collect();
        let (present, absent) = self.sort_out(&listed, &head, &mut left)?;
        let before: Vec<Option<Stat>> = present
            .iter()
            .map(|p| stat_of(&under(self.top(), &p.path)))
            .collect();
        let ids = self.hashes(&present)?;
        let installed = self.installed()?;
        let is_same = |path: &str, now: Option<&str>| {
            let seen = base.get(path).map(|f| f.id.as_str());
            seen == now
                || installed
                    .get(path)
                    .is_some_and(|(first, made)| made.as_deref() == seen && first.as_deref() == now)
        };
        let missing: Vec<String> = absent
            .iter()
            .filter(|a| !a.on_disk)
            .map(|a| a.path.clone())
            .collect();
        let gone: Vec<String> = absent
            .into_iter()
            .map(|a| a.path)
            .filter(|p| !is_same(p, None))
            .collect();
        let mut put = Vec::new();
        for (p, id) in present.iter().zip(ids) {
            if is_same(&p.path, Some(&id)) {
                continue;
            }
            if p.linked {
                left.push(left_out(&p.path, CopySkipReason::HardLink));
                continue;
            }
            if p.path.eq_ignore_ascii_case(".gitmodules") {
                return Err(unsupported(SUBMODULES, Vec::new()));
            }
            let mode = head
                .get(p.path.as_str())
                .map(|f| f.mode.as_str())
                .filter(|mode| *mode != LINK)
                .unwrap_or(PLAIN);
            put.push(Put {
                path: p.path.clone(),
                mode: mode.to_owned(),
                id,
            });
        }
        let staging = Staging::new(&op.env.tmp()).map_err(|e| io_end(&e))?;
        if read {
            self.read(&put, &staging)?;
        }
        let after = present.iter().map(|p| stat_of(&under(self.top(), &p.path)));
        if !before.into_iter().eq(after)
            || stat_of(&index) != index_before
            || !missing.iter().all(|p| is_absent(self.top(), p))
            || branch::read(&op.git, self.top()).ok().flatten().as_ref() != Some(self.at)
        {
            return Err(End::Moved);
        }
        go_on(op)?;
        let exclude = checks::exclude_text(op.env, &op.git, self.info)
            .map_err(|e| End::Failed(WorkspaceError::Git(e.to_string())))?;
        left.sort_by(|a, b| a.path.cmp(&b.path));
        left.dedup();
        Ok(Looked {
            folder: self.at.clone(),
            put,
            gone,
            left_out: left,
            exclude,
            staging,
        })
    }

    /// The folder's index and status, and the paths worth a look (L4).
    fn list(&self, head: &HashMap<&str, &TreeFile>) -> Result<Listed, End> {
        let op = self.op;
        let base = self.base;
        let drivers = driver_names(self.info);
        let at = At::Checkout(self.top());
        let (git, cancel, limit) = (&op.git, op.cancel, op.left());
        let read_status = || {
            let status = Call::new([
                "status",
                "--porcelain=v2",
                "-z",
                "--untracked-files=all",
                "--ignore-submodules=all",
                "--no-renames",
            ])
            .filter_drivers(&drivers);
            git.run(at, status.timeout(limit).cancel(cancel))
        };
        let read_index = || {
            op.must(
                at,
                Call::new(["ls-files", "-z", "-t", "--stage"]),
                "the folder's index could not be listed",
            )
        };
        let (staged, status) = beside(read_index, read_status);
        let staged = staged?;
        let status = op.answer(status, "the folder's status could not be read")?;
        let mut index = HashMap::new();
        for entry in staged.nul_list() {
            let Some((meta, path)) = entry.split_once('\t') else {
                continue;
            };
            let mode = meta.split(' ').nth(1).unwrap_or_default();
            if mode == SUBMODULE {
                return Err(unsupported(SUBMODULES, Vec::new()));
            }
            let entry = Indexed {
                sparse: meta.starts_with('S'),
                link: mode == LINK,
            };
            index.insert(path.to_owned(), entry);
        }
        let entries = parse_status(&status.stdout, self.top()).map_err(|_| End::Moved)?;
        let mut candidates: BTreeSet<String> = self
            .info
            .files
            .iter()
            .filter(|f| {
                base.get(&f.path)
                    .is_none_or(|b| b.id != f.id || (b.mode == LINK) != (f.mode == LINK))
            })
            .map(|f| f.path.clone())
            .collect();
        candidates.extend(
            base.keys()
                .filter(|p| !head.contains_key(p.as_str()))
                .cloned(),
        );
        // A file taken out of the index and ignored is on disk too, but only git's own "?" says untracked (L7).
        let untracked: HashSet<String> = status
            .nul_list()
            .iter()
            .filter_map(|line| line.strip_prefix("? "))
            .map(str::to_owned)
            .collect();
        let mut nested = Vec::new();
        for entry in entries {
            match entry {
                Entry::Copy(path) | Entry::Delete(path) => {
                    candidates.insert(path);
                }
                Entry::Skip(path, CopySkipReason::NestedRepo) => nested.push(path),
                Entry::Skip(..) => return Err(unsupported(SUBMODULES, Vec::new())),
            }
        }
        Ok(Listed {
            index,
            untracked,
            nested,
            candidates,
        })
    }

    /// The candidates to read and those that aren't in the folder; `left` gains the ones that never enter the copy (L6 to L9).
    fn sort_out(
        &self,
        listed: &Listed,
        head: &HashMap<&str, &TreeFile>,
        left: &mut Vec<LeftOut>,
    ) -> Result<(Vec<Present>, Vec<Absent>), End> {
        let base = self.base;
        let mut ways = Ways {
            top: self.top(),
            known: HashMap::new(),
        };
        let known = |path: &str| listed.index.contains_key(path) || listed.untracked.contains(path);
        let mut spots: Vec<(&String, Spot)> = Vec::new();
        for path in &listed.candidates {
            spots.push((path, ways.spot(path)));
        }
        let unknown: Vec<&String> = spots
            .iter()
            .filter(|(path, spot)| !known(path) && matches!(spot, Spot::File { .. }))
            .map(|(path, _)| *path)
            .collect();
        let absent_now = self.renamed_or_ignored(&unknown, listed, &ways)?;
        let items: HashSet<String> = self
            .op
            .record
            .copied_items
            .iter()
            .flatten()
            .map(|item| item.to_lowercase())
            .collect();
        let mut present = Vec::new();
        let mut absent = Vec::new();
        let mut bytes = 0u64;
        for (path, spot) in spots {
            let path = path.as_str();
            let indexed = listed.index.get(path);
            if absent_now.contains(path) {
                absent.push(Absent {
                    path: path.to_owned(),
                    on_disk: true,
                });
                continue;
            }
            let (online_only, linked, size) = match spot {
                Spot::Missing | Spot::Folder => {
                    if !indexed.is_some_and(|i| i.sparse) {
                        absent.push(Absent {
                            path: path.to_owned(),
                            on_disk: false,
                        });
                    }
                    continue;
                }
                Spot::Unreadable => return Err(locked(path)),
                Spot::Out(at, CopySkipReason::NestedRepo) => {
                    left.push(left_out(&at, CopySkipReason::NestedRepo));
                    continue;
                }
                Spot::Out(..) if is_secret_path(Path::new(path)) => {
                    left.push(left_out(path, CopySkipReason::Secret));
                    continue;
                }
                Spot::Out(_, reason) => {
                    left.push(left_out(path, reason));
                    continue;
                }
                Spot::File {
                    online_only,
                    linked,
                    size,
                } => (online_only, linked, size),
            };
            let link = indexed.map_or_else(
                || head.get(path).is_some_and(|f| f.mode == LINK),
                |i| i.link,
            );
            let reason = if is_secret_path(Path::new(path)) {
                Some(CopySkipReason::Secret)
            } else if link {
                Some(CopySkipReason::Link)
            } else if !base.contains_key(path) && !items.is_empty() && is_or_is_below(&items, path)
            {
                Some(CopySkipReason::CopiedItem)
            } else {
                online_only.then_some(CopySkipReason::OnlineOnly)
            };
            if let Some(reason) = reason {
                left.push(left_out(path, reason));
                continue;
            }
            bytes = bytes.saturating_add(size);
            present.push(Present {
                path: path.to_owned(),
                linked,
            });
        }
        if bytes > self.limits.bytes {
            return Err(End::Skip(Skip::of(CatchUpSkipReason::TooMuch)));
        }
        Ok((present, absent))
    }

    /// Of `unknown`, paths on disk that git tracks no more and doesn't name, those that count as gone: another spelling is there (L9), or they are ignored now (L7).
    fn renamed_or_ignored(
        &self,
        unknown: &[&String],
        listed: &Listed,
        ways: &Ways<'_>,
    ) -> Result<HashSet<String>, End> {
        if unknown.is_empty() {
            return Ok(HashSet::new());
        }
        let spelled: HashSet<String> = listed
            .index
            .iter()
            .filter(|(_, i)| !i.sparse)
            .map(|(path, _)| folded(path))
            .chain(listed.untracked.iter().map(|p| folded(p)))
            .collect();
        let (mut absent, rest): (HashSet<String>, Vec<String>) = {
            let (twins, rest): (Vec<&String>, Vec<&String>) =
                unknown.iter().partition(|p| spelled.contains(&folded(p)));
            (
                twins.into_iter().cloned().collect(),
                rest.into_iter().cloned().collect(),
            )
        };
        if rest.is_empty() {
            return Ok(absent);
        }
        let op = self.op;
        let list = TempFile::nul_list(&op.env.tmp(), &rest).map_err(|e| io_end(&e))?;
        let out = op.call(
            At::Checkout(self.top()),
            Call::new(["check-ignore", "-z", "--stdin"]).stdin(list.path()),
        )?;
        if !out.ok && out.code != Some(1) {
            return Err(End::Failed(WorkspaceError::Git(format!(
                "the folder's ignore rules could not be checked: {}",
                out.first_error()
            ))));
        }
        let ignored: HashSet<String> = out.nul_list().into_iter().collect();
        for path in rest {
            if ignored.contains(&path) {
                absent.insert(path);
            } else if ways.unlistable(&path) {
                return Err(locked(&path));
            } else {
                return Err(End::Moved);
            }
        }
        Ok(absent)
    }

    /// Each file's blob by the folder's own rules (L5).
    fn hashes(&self, present: &[Present]) -> Result<Vec<String>, End> {
        let (op, top) = (self.op, self.top());
        let names = driver_names(self.info);
        let is_odd = |path: &str| path.contains('\n') || path.starts_with('"');
        let plain: Vec<&str> = present
            .iter()
            .map(|p| p.path.as_str())
            .filter(|p| !is_odd(p))
            .collect();
        let mut ids: HashMap<&str, String> = HashMap::new();
        if !plain.is_empty() {
            let mut text = plain.join("\n");
            text.push('\n');
            let list = TempFile::new(&op.env.tmp(), text.as_bytes()).map_err(|e| io_end(&e))?;
            let batch = || -> Result<Option<Vec<String>>, End> {
                let out = op.call(
                    At::Checkout(top),
                    Call::new(["hash-object", "--stdin-paths"])
                        .filter_drivers(&names)
                        .stdin(list.path()),
                )?;
                let ids: Vec<String> = out.text().lines().map(|l| l.trim().to_owned()).collect();
                Ok((out.ok && ids.len() == plain.len()).then_some(ids))
            };
            let found = if let Some(found) = batch()? {
                found
            } else {
                self.wait_open(&plain)?;
                batch()?.ok_or(End::Moved)?
            };
            ids.extend(plain.iter().copied().zip(found));
        }
        for p in present.iter().filter(|p| is_odd(&p.path)) {
            go_on(op)?;
            let id = hash(&op.git, top, &names, &p.path, &under(top, &p.path))
                .map_err(|e| End::Failed(WorkspaceError::Git(e.to_string())))?
                .ok_or(End::Moved)?;
            ids.insert(&p.path, id);
        }
        present
            .iter()
            .map(|p| ids.remove(p.path.as_str()).ok_or(End::Moved))
            .collect()
    }

    /// Finds the file that kept git from reading them all: `locked` when it can't be opened for 2 seconds.
    fn wait_open(&self, paths: &[&str]) -> Result<(), End> {
        for path in paths {
            go_on(self.op)?;
            match retry(false, || fs::File::open(under(self.top(), path))) {
                Ok(_) => {}
                Err(e) if is_missing(&e) => return Err(End::Moved),
                Err(_) => return Err(locked(path)),
            }
        }
        Ok(())
    }

    /// What the install changed, as each path's blob before and after it (L5).
    #[expect(clippy::type_complexity, reason = "a path's two blobs, used once")]
    fn installed(&self) -> Result<HashMap<String, (Option<String>, Option<String>)>, End> {
        let op = self.op;
        let Some(install) = &op.record.install_commit else {
            return Ok(HashMap::new());
        };
        let first = op.tree_of(op.record.baseline_commit.as_deref())?;
        let raw = op.raw_diff(&first, install, "the install's change could not be listed")?;
        Ok(raw
            .into_iter()
            .filter_map(|(meta, path)| {
                let ids: Vec<Option<String>> = meta
                    .split(' ')
                    .skip(2)
                    .take(2)
                    .map(|id| id.bytes().any(|b| b != b'0').then(|| id.to_owned()))
                    .collect();
                let [before, after] = <[Option<String>; 2]>::try_from(ids).ok()?;
                Some((path, (before, after)))
            })
            .collect())
    }

    /// Reads each changed file through held folders (T2), and refuses an attributes file that names a program (L2).
    fn read(&self, put: &[Put], staging: &Staging) -> Result<(), End> {
        let top = self.top();
        let (filters, diffs) = drivers(self.info);
        for (n, p) in put.iter().enumerate() {
            #[cfg(feature = "test-support")]
            crate::seams::catch_up(&crate::seams::CatchUpStep::Reading(p.path.clone()));
            go_on(self.op)?;
            let copy = staging.file(n);
            let start = Instant::now();
            loop {
                match place::copy_held(top, &p.path, &copy) {
                    Ok(true) => break,
                    Err(Blocked::Io(e)) if is_locked(&e, false) && start.elapsed() < LOCK_RETRY => {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    Err(Blocked::Io(e)) if !is_missing(&e) => return Err(locked(&p.path)),
                    Ok(false) | Err(_) => return Err(End::Moved),
                }
            }
            if !fsinfo::entry_info(&under(top, &p.path)).is_ok_and(|i| !i.is_hard_linked()) {
                return Err(End::Moved);
            }
            let name = p.path.rsplit('/').next().unwrap_or(&p.path);
            if component(name) == ".gitattributes" {
                let bytes = fs::read(&copy).map_err(|e| io_end(&e))?;
                if names_driver(&String::from_utf8_lossy(&bytes), &filters, &diffs) {
                    return Err(unsupported(DIFF_DRIVER, vec![p.path.clone()]));
                }
            }
        }
        Ok(())
    }

    /// Puts the files read into the copy's objects; `Moved` when one isn't the blob the look found (T3).
    pub(super) fn store(&self, looked: &Looked) -> Result<(), End> {
        let op = self.op;
        let mut raw = Vec::new();
        let mut cleaned = Vec::new();
        let cleans = matches!(self.info.autocrlf.as_deref(), Some("true" | "input"))
            || self
                .info
                .files
                .iter()
                .any(|f| checks::is_attributes_file(&f.path));
        for n in 0..looked.put.len() {
            go_on(op)?;
            let file = looked.staging.file(n);
            let bytes = fs::read(&file).map_err(|e| io_end(&e))?;
            if let Some(lf) = without_cr(&bytes) {
                let other = file.with_extension("lf");
                fs::write(&other, lf).map_err(|e| io_end(&e))?;
                cleaned.push((n, other));
            } else {
                raw.push((n, file));
            }
        }
        let crlf: Vec<usize> = cleaned.iter().map(|(n, _)| *n).collect();
        let as_is = |of: &[usize]| -> Vec<(usize, PathBuf)> {
            of.iter().map(|n| (*n, looked.staging.file(*n))).collect()
        };
        let mut wrong = write_blobs(op, looked, &raw)?;
        let (first, second) = if cleans {
            (cleaned, as_is(&crlf))
        } else {
            (as_is(&crlf), cleaned)
        };
        let missed: HashSet<usize> = write_blobs(op, looked, &first)?.into_iter().collect();
        let second: Vec<(usize, PathBuf)> = second
            .into_iter()
            .filter(|(n, _)| missed.contains(n))
            .collect();
        wrong.extend(write_blobs(op, looked, &second)?);
        let names = driver_names(self.info);
        let objects = self.info.common_dir.join("objects");
        let from = Source {
            top: self.top(),
            objects: &objects,
            drivers: &names,
        };
        for n in wrong {
            go_on(op)?;
            let p = &looked.put[n];
            match keep::store_cleaned(op, &from, &p.path, &looked.staging.file(n), &p.id) {
                Ok(true) => {}
                Err(keep::Stop::Failed(e)) => return Err(e.into()),
                Ok(false) | Err(_) => return Err(End::Moved),
            }
        }
        Ok(())
    }
}

/// `bytes` with each CRLF as LF, when it has one.
fn without_cr(bytes: &[u8]) -> Option<Vec<u8>> {
    if !bytes.windows(2).any(|pair| pair == b"\r\n") {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len());
    for (i, byte) in bytes.iter().enumerate() {
        if *byte != b'\r' || bytes.get(i + 1) != Some(&b'\n') {
            out.push(*byte);
        }
    }
    Some(out)
}

/// Writes the files' bytes as they are into the copy's objects; those whose blob isn't the wanted one.
fn write_blobs(
    op: &InClone<'_>,
    looked: &Looked,
    files: &[(usize, PathBuf)],
) -> Result<Vec<usize>, End> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let mut text = String::new();
    for (_, file) in files {
        text.push_str(&file.to_string_lossy());
        text.push('\n');
    }
    let list = TempFile::new(&op.env.tmp(), text.as_bytes()).map_err(|e| io_end(&e))?;
    let out = op.must(
        op.at(),
        Call::new(["hash-object", "-w", "--no-filters", "--stdin-paths"]).stdin(list.path()),
        "the folder's files could not be stored in the copy",
    )?;
    let text = out.text();
    let ids: Vec<&str> = text.lines().map(str::trim).collect();
    if ids.len() != files.len() {
        return Err(End::Failed(WorkspaceError::Git(
            "the folder's files could not be stored in the copy".to_owned(),
        )));
    }
    Ok(files
        .iter()
        .zip(ids)
        .filter(|((n, _), id)| looked.put[*n].id != *id)
        .map(|((n, _), _)| *n)
        .collect())
}

/// The first path in the copy where ignored files, or the chat's start folder, are in the way (T6).
pub(super) fn in_the_way(op: &InClone<'_>, looked: &Looked) -> Result<Option<String>, End> {
    let start = folded(op.record.start_folder.as_deref().unwrap_or_default());
    let on_start = looked.put.iter().find(|p| {
        let path = folded(&p.path);
        !start.is_empty() && (path == start || start.starts_with(&format!("{path}/")))
    });
    if let Some(p) = on_start {
        return Ok(Some(p.path.clone()));
    }
    let gone: HashSet<String> = looked.gone.iter().map(|p| folded(p)).collect();
    let mut suspects: Vec<(String, String)> = Vec::new();
    let mut seen = HashSet::new();
    for p in &looked.put {
        for (end, _) in p.path.match_indices('/') {
            let folder = &p.path[..end];
            if !seen.insert(folder) {
                continue;
            }
            let is_file = fsinfo::entry_info(&under(&op.root, folder))
                .is_ok_and(|i| !i.is_directory() && !is_link(i));
            if is_file && !gone.contains(&folded(folder)) {
                suspects.push((folder.to_owned(), folder.to_owned()));
            }
        }
    }
    let paths = looked.put.iter().map(|p| &p.path).chain(&looked.gone);
    for path in paths {
        let is_folder = fsinfo::entry_info(&under(&op.root, path))
            .is_ok_and(|i| i.is_directory() && !i.is_reparse_point());
        if is_folder {
            let mut inside = Vec::new();
            leaves(&op.root, path, &mut inside).map_err(|e| io_end(&e))?;
            suspects.extend(inside.into_iter().map(|leaf| (leaf, path.clone())));
        }
    }
    if suspects.is_empty() {
        return Ok(None);
    }
    let leaves: Vec<&str> = suspects.iter().map(|(leaf, _)| leaf.as_str()).collect();
    let list = TempFile::nul_list(&op.env.tmp(), &leaves).map_err(|e| io_end(&e))?;
    let out = op.call(
        op.at(),
        Call::new(["check-ignore", "-z", "--stdin"]).stdin(list.path()),
    )?;
    if !out.ok && out.code != Some(1) {
        return Err(End::Failed(WorkspaceError::Git(format!(
            "the copy's ignore rules could not be checked: {}",
            out.first_error()
        ))));
    }
    let ignored: HashSet<String> = out.nul_list().into_iter().collect();
    Ok(suspects
        .into_iter()
        .find(|(leaf, _)| ignored.contains(leaf))
        .map(|(_, at)| at))
}

/// The files, links, empty folders and nested repositories in a folder of the copy, none of them entered.
fn leaves(root: &Path, folder: &str, out: &mut Vec<String>) -> io::Result<()> {
    let mut empty = true;
    for entry in fs::read_dir(under(root, folder))? {
        let entry = entry?;
        empty = false;
        let rel = format!("{folder}/{}", entry.file_name().to_string_lossy());
        let info = fsinfo::entry_info(&entry.path())?;
        let nested = info.is_directory() && fs::symlink_metadata(entry.path().join(".git")).is_ok();
        if info.is_directory() && !info.is_reparse_point() && !nested {
            leaves(root, &rel, out)?;
        } else {
            out.push(rel);
        }
    }
    if empty {
        out.push(folder.to_owned());
    }
    Ok(())
}
