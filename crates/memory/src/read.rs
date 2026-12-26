//! Reads of memory at a commit, by object id, through one long-lived git reader (M1 E).

mod alone;
mod history;
mod live;
mod object;
mod runs;
mod session;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use svapna_store::Clock;
use svapna_store::git::modes::{Access, GitError, GuardedGit};

use crate::check::{TreeView, View};
use crate::error::{Limit, MemoryError};
use crate::ids::{CommitId, Hash, NodeId};
use crate::layout::{MemoryPath, PathKind, Scope, is_folder};
use crate::lock::RepoLock;
use crate::node::NodeFile;
use crate::state::{LiveRef, RepoState, StateCell};
use crate::tombstone::Tombstone;

use object::{Entries, Fault, Garbled, Job, Stance};
use session::{ObjectKind, Worker};

pub(crate) use alone::{Subject, Under};
pub use history::{EntryState, History, HistoryEntry, MAX_HISTORY};
pub(crate) use live::{Named, loose_live};
pub use runs::{Line, LineCommit, Unclear};

/// The most entries one read of a tree lists (E5).
const MAX_ENTRIES: usize = 100_000;
/// How much of an unexpected entry's name is kept; every name L2 allows is far shorter.
const MAX_ODD_NAME: usize = 1024;
/// How many commits' trees are kept.
const KEPT_TREES: usize = 8;
/// How many commits' roots and how many folders are kept from reads of single files, and the largest folder kept.
const KEPT_ROOTS: usize = 64;
const KEPT_FOLDERS: usize = 32;
const MAX_KEPT_FOLDER: usize = 1024 * 1024;
/// How often one read has `config` written again before it gives up (G5 check 5).
pub(crate) const MAX_REWRITES: usize = 3;

/// A file at a commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileEntry {
    /// Its blob's id.
    pub id: Hash,
    /// Its size in bytes; absent when that can't be had, which only [`MemoryReader::read_tree`] of a commit that isn't trusted allows (MR36).
    pub size: Option<u64>,
}

/// What is wrong with an entry L2 doesn't allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Oddity {
    /// L2 has nothing at this path.
    Path,
    /// L2 has this path, but not as this kind of entry.
    Mode,
    /// A folder with nothing in it.
    EmptyFolder,
}

/// An entry L2 doesn't allow; nothing under it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unexpected {
    /// Its path, invalid UTF-8 replaced and a very long name cut.
    pub path: String,
    /// What is wrong.
    pub what: Oddity,
}

/// Where a read of a tree stopped at a cap (E5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outline {
    /// The folder being read, or the id of a commit over its own cap.
    pub path: String,
    /// The cap.
    pub what: Limit,
    /// How many entries were listed before it.
    pub entries: usize,
}

/// Everything in memory at one commit (E4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tree {
    /// The files on L2's paths.
    pub files: BTreeMap<MemoryPath, FileEntry>,
    /// Every other entry.
    pub unexpected: Vec<Unexpected>,
    /// Set when a cap was hit, so the rest is only part of the tree.
    pub outline: Option<Outline>,
}

impl Tree {
    /// Refuses a tree that is only part of the commit's.
    /// # Errors
    /// [`MemoryError::TooLarge`] with the cap that was hit.
    pub fn whole(&self) -> Result<&Self, MemoryError> {
        match &self.outline {
            None => Ok(self),
            Some(outline) => Err(MemoryError::TooLarge {
                path: outline.path.clone(),
                what: outline.what,
            }),
        }
    }

    fn find(&self, path: &MemoryPath) -> Result<Hash, MemoryError> {
        if let Some(file) = self.files.get(path) {
            return Ok(file.id);
        }
        let odd = self.unexpected.iter().any(|e| e.path == path.as_str());
        Err(no_file(path, odd))
    }
}

fn no_file(path: &MemoryPath, odd: bool) -> MemoryError {
    let path = path.to_string();
    if odd {
        MemoryError::InvalidPath { path }
    } else {
        MemoryError::NotFound { path }
    }
}

/// The last few things read, each already checked against its id.
struct Kept<K, V> {
    most: usize,
    items: VecDeque<(K, V)>,
}

impl<K: Copy + PartialEq, V: Clone> Kept<K, V> {
    fn new(most: usize) -> Self {
        Self {
            most,
            items: VecDeque::new(),
        }
    }

    fn get(&self, key: K) -> Option<V> {
        let found = self.items.iter().find(|(k, _)| *k == key);
        found.map(|(_, value)| value.clone())
    }

    fn keep(&mut self, key: K, value: V) {
        if self.get(key).is_some() {
            return;
        }
        if self.items.len() == self.most {
            self.items.pop_front();
        }
        self.items.push_back((key, value));
    }

    fn clear(&mut self) {
        self.items.clear();
    }
}

/// Reads memory, and nothing else (I8). Every read takes a deadline and leaves the reader working when it is given up (I3).
pub struct MemoryReader {
    pub(crate) home: PathBuf,
    pub(crate) git: Arc<GuardedGit>,
    pub(crate) lock: RepoLock,
    pub(crate) state: Arc<StateCell>,
    worker: Worker,
    /// How often everything read was forgotten.
    era: AtomicU64,
    trees: Mutex<Kept<CommitId, Arc<Tree>>>,
    roots: Mutex<Kept<CommitId, Hash>>,
    folders: Mutex<Kept<Hash, Arc<[u8]>>>,
    live_read: Mutex<Option<CommitId>>,
    trusted_line: Mutex<HashMap<CommitId, Option<CommitId>>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl MemoryReader {
    /// A reader of the repo in svapna home `home`; its git processes start with the first read.
    #[must_use]
    pub fn new(
        home: PathBuf,
        git: Arc<GuardedGit>,
        clock: Arc<dyn Clock>,
        lock: RepoLock,
        state: Arc<StateCell>,
    ) -> Self {
        Self {
            worker: Worker::start(Arc::clone(&git), clock, Arc::clone(&state)),
            home,
            git,
            lock,
            state,
            era: AtomicU64::new(0),
            trees: Mutex::new(Kept::new(KEPT_TREES)),
            roots: Mutex::new(Kept::new(KEPT_ROOTS)),
            folders: Mutex::new(Kept::new(KEPT_FOLDERS)),
            live_read: Mutex::default(),
            trusted_line: Mutex::default(),
        }
    }

    /// The commit reads are served from (I3), once the start steps have ended.
    /// # Errors
    /// [`MemoryError::Unavailable`], or `NotNow` when the deadline passes first.
    pub fn trusted_commit(&self, deadline: Instant) -> Result<Option<CommitId>, MemoryError> {
        self.ready(deadline)?;
        self.state.trusted()
    }

    /// Ends the reader's git processes and waits until they are gone; the next read starts them again (E3).
    pub fn stop(&self) {
        self.worker.stop_and_wait();
    }

    /// How many git processes the reader has started.
    #[must_use]
    pub fn starts(&self) -> u64 {
        self.worker.starts()
    }

    /// The process ids of the reader's git processes (test-only).
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn process_ids(&self) -> Vec<u32> {
        self.worker.process_ids()
    }

    /// Everything at a commit, kept for the next read of it (E4).
    /// # Errors
    /// [`MemoryError`]; a cap is not one, but sets [`Tree::outline`].
    pub fn read_tree(&self, commit: CommitId, deadline: Instant) -> Result<Arc<Tree>, MemoryError> {
        self.tree_of(&mut self.job(commit, deadline)?, commit)
    }

    fn tree_of(&self, job: &mut Job<'_>, commit: CommitId) -> Result<Arc<Tree>, MemoryError> {
        if let Some(tree) = self.kept_tree(commit) {
            return Ok(tree);
        }
        let tree = Arc::new(walk(job, commit, Unsized::List)?);
        job.keep_tree(commit, &tree);
        Ok(tree)
    }

    /// A commit as the check sees one: every file on L2's paths, each read when it is asked for and by `deadline`, with no lock held in between (I3, MR33).
    /// # Errors
    /// [`MemoryError`], as for [`MemoryReader::read_tree`], and `TooLarge` for a tree over a cap.
    pub fn tree_view(
        &self,
        commit: CommitId,
        deadline: Instant,
    ) -> Result<impl TreeView + '_, MemoryError> {
        let mut job = self.job(commit, deadline)?;
        let files = self.tree_of(&mut job, commit)?.whole()?.files.clone();
        Ok(View::new(files, Subject::free(commit, job)))
    }

    /// A scope's `root.md` or a node (E4).
    /// # Errors
    /// [`MemoryError`], `NotFound` when the commit has no such node.
    pub fn read_node(
        &self,
        commit: CommitId,
        scope: Scope,
        id: NodeId,
        deadline: Instant,
    ) -> Result<NodeFile, MemoryError> {
        let path = MemoryPath::node(scope, id);
        NodeFile::parse(&path, &self.read_blob(commit, &path, deadline)?)
    }

    /// A benched node (E4).
    /// # Errors
    /// [`MemoryError`], `NotFound` when the commit has no such node and `InvalidPath` for `root`.
    pub fn read_bench(
        &self,
        commit: CommitId,
        scope: Scope,
        id: NodeId,
        deadline: Instant,
    ) -> Result<NodeFile, MemoryError> {
        let path = MemoryPath::bench(scope, id).ok_or_else(|| MemoryError::InvalidPath {
            path: "bench/root.md".to_owned(),
        })?;
        NodeFile::parse(&path, &self.read_blob(commit, &path, deadline)?)
    }

    /// A memory wherever the commit has its file, in `nodes/` or on the bench (V2.5 D10a SM6).
    /// # Errors
    /// [`MemoryError`], `NotFound` when the commit has it in neither.
    pub fn read_memory(
        &self,
        commit: CommitId,
        (scope, id): (&Scope, &NodeId),
        deadline: Instant,
    ) -> Result<NodeFile, MemoryError> {
        match self.read_node(commit, scope.clone(), id.clone(), deadline) {
            Err(MemoryError::NotFound { .. }) if !id.is_root() => {
                self.read_bench(commit, scope.clone(), id.clone(), deadline)
            }
            read => read,
        }
    }

    /// Every tombstone of a scope, by id (E4).
    /// # Errors
    /// [`MemoryError`]; one file that doesn't parse fails the read.
    pub fn read_tombstones(
        &self,
        commit: CommitId,
        scope: &Scope,
        deadline: Instant,
    ) -> Result<Vec<Tombstone>, MemoryError> {
        let tree = self.read_tree(commit, deadline)?;
        tree.whole()?
            .files
            .keys()
            .filter(|path| path.kind() == PathKind::Tombstone && path.scope() == scope)
            .map(|path| Tombstone::parse(path, &self.read_blob(commit, path, deadline)?))
            .collect()
    }

    /// A file's raw bytes, at most 64 KiB, canonical or not (E4).
    /// # Errors
    /// [`MemoryError`], `NotFound` when the commit has no such file and `TooLarge` over the cap.
    pub fn read_blob(
        &self,
        commit: CommitId,
        path: &MemoryPath,
        deadline: Instant,
    ) -> Result<Vec<u8>, MemoryError> {
        let mut job = self.job(commit, deadline)?;
        let blob = if let Some(tree) = self.kept_tree(commit) {
            tree.find(path)?
        } else {
            let root = job.root(commit);
            let root = root.map_err(|fault| job.commit_error(commit, fault))?;
            find_file(&mut job, root, path)?
        };
        job.object(blob, ObjectKind::Blob)
            .map_err(|fault| job.path_error(path.as_str(), fault))
    }

    /// An id nothing in the commit's tree uses (F3).
    /// # Errors
    /// [`MemoryError`], as for [`MemoryReader::read_tree`], and `TooLarge` for a tree over a cap.
    pub fn new_id(&self, commit: CommitId, deadline: Instant) -> Result<NodeId, MemoryError> {
        let tree = self.read_tree(commit, deadline)?;
        let files = &tree.whole()?.files;
        NodeId::random(|id| files.keys().any(|path| path.id() == id))
            .map_err(|e| MemoryError::Git(GitError::Io(e)))
    }

    fn kept_tree(&self, commit: CommitId) -> Option<Arc<Tree>> {
        locked(&self.trees).get(commit)
    }

    /// Waits for the start steps to end (K).
    pub(crate) fn ready(&self, deadline: Instant) -> Result<(), MemoryError> {
        if self.state.wait(Some(deadline)) {
            Ok(())
        } else {
            Err(MemoryError::DEADLINE)
        }
    }

    /// A read of `commit`, with E2's and E5's rules for what that commit is.
    fn job(&self, commit: CommitId, deadline: Instant) -> Result<Job<'_>, MemoryError> {
        self.ready(deadline)?;
        let stance = match self.state.get() {
            RepoState::Ok { live } if live == commit => Stance::Trusted,
            RepoState::Held { last, .. } if last == Some(commit) => Stance::Trusted,
            RepoState::Held { live, .. } if live == LiveRef::At(commit) => Stance::Outside,
            RepoState::Ok { .. } | RepoState::Held { .. } => Stance::Other,
            RepoState::Unavailable { reason } => return Err(MemoryError::Unavailable { reason }),
        };
        Ok(Job::new(self, commit, stance, deadline))
    }

    /// Writes `config` again under the exclusive lock (G5 check 5, W3).
    pub(crate) fn rewrite_config(&self, deadline: Instant) -> Result<(), MemoryError> {
        let _held = self.lock.exclusive(deadline).ok_or(MemoryError::DEADLINE)?;
        self.git
            .begin()
            .and_then(|operation| self.git.check_memory(Access::Exclusive(&operation)))
            .map_err(|e| self.git_failed(e))
    }

    pub(crate) fn git_failed(&self, error: GitError) -> MemoryError {
        let error = self.state.git_failed(error);
        self.stop_if_unavailable(&error);
        error
    }

    /// Takes a broken object below `commit`; `None` when that isn't the trusted commit any more.
    fn corrupt(&self, commit: CommitId) -> Option<MemoryError> {
        let error = self.state.corrupt(commit)?;
        self.stop_if_unavailable(&error);
        Some(error)
    }

    /// The reader stops when memory becomes unavailable (E3).
    fn stop_if_unavailable(&self, error: &MemoryError) {
        if matches!(error, MemoryError::Unavailable { .. }) {
            self.worker.stop();
        }
    }
}

/// What a walk does about a file whose size can't be had; in the trusted commit it always refuses (E2).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unsized {
    List,
    Refuse,
}

/// Lists a commit's tree from its root down, by object id (E2, E4).
fn walk(job: &mut Job<'_>, commit: CommitId, unsized_files: Unsized) -> Result<Tree, MemoryError> {
    let lists_unsized = unsized_files == Unsized::List && job.stance() != Stance::Trusted;
    let mut tree = Tree::default();
    let mut entries = 0;
    let capped = |tree: Tree, path: String, what, entries| Tree {
        outline: Some(Outline {
            path,
            what,
            entries,
        }),
        ..tree
    };
    let root = match job.commit(commit) {
        Ok(found) => found.tree,
        Err(Fault::Capped(what)) => return Ok(capped(tree, commit.to_string(), what, 0)),
        Err(fault) => return Err(job.commit_error(commit, fault)),
    };
    let mut folders = vec![(String::new(), root)];
    while let Some((folder, id)) = folders.pop() {
        let bytes = match job.object(id, ObjectKind::Tree) {
            Ok(bytes) => bytes,
            Err(Fault::Capped(what)) => return Ok(capped(tree, folder, what, entries)),
            Err(fault) => return Err(job.path_error(&folder, fault)),
        };
        if bytes.is_empty() && !folder.is_empty() {
            tree.unexpected.push(Unexpected {
                path: folder,
                what: Oddity::EmptyFolder,
            });
            continue;
        }
        for entry in Entries::new(&bytes) {
            let entry = entry.map_err(|Garbled| job.path_error(&folder, Fault::Broken(id)))?;
            if entries == MAX_ENTRIES {
                return Ok(capped(tree, folder, Limit::Entries, entries));
            }
            entries += 1;
            let path = entry_path(&folder, entry.name);
            // A name with a slash would pass for a path in a folder it isn't in.
            let split = entry.name.contains(&b'/');
            let file = MemoryPath::find(&path).filter(|_| !split);
            let a_folder = is_folder(&path) && !split;
            match file {
                _ if a_folder && entry.is_folder() => folders.push((path, entry.id)),
                Some(file) if entry.is_file() => {
                    let id = entry.id;
                    let size = match job.size(id, ObjectKind::Blob) {
                        Ok(size) => Some(size),
                        Err(Fault::Broken(_)) if lists_unsized => None,
                        Err(fault) => return Err(job.path_error(&path, fault)),
                    };
                    tree.files.insert(file, FileEntry { id, size });
                }
                file => {
                    let known = a_folder || file.is_some();
                    let what = if known { Oddity::Mode } else { Oddity::Path };
                    tree.unexpected.push(Unexpected { path, what });
                }
            }
        }
    }
    let unsized_files = tree.files.values().filter(|f| f.size.is_none()).count();
    if unsized_files > 0 {
        tracing::warn!(%commit, unsized_files, "files of a memory commit can't be read");
    }
    Ok(tree)
}

fn entry_path(folder: &str, name: &[u8]) -> String {
    let kept = &name[..name.len().min(MAX_ODD_NAME)];
    let mut path = String::from(folder);
    if !folder.is_empty() {
        path.push('/');
    }
    path.push_str(&String::from_utf8_lossy(kept));
    if kept.len() < name.len() {
        path.push('\u{2026}');
    }
    path
}

/// Walks only the folders on the way to `path`.
fn find_file(job: &mut Job<'_>, root: Hash, path: &MemoryPath) -> Result<Hash, MemoryError> {
    let mut id = root;
    let mut folder = "";
    let mut names = path.as_str().split('/').peekable();
    while let Some(name) = names.next() {
        let last = names.peek().is_none();
        let bytes = job
            .folder(id)
            .map_err(|fault| job.path_error(folder, fault))?;
        let mut found = None;
        let mut odd = false;
        for entry in Entries::new(&bytes) {
            let entry = entry.map_err(|Garbled| job.path_error(folder, Fault::Broken(id)))?;
            if entry.name == name.as_bytes() {
                let fits = if last {
                    entry.is_file()
                } else {
                    entry.is_folder()
                };
                if fits {
                    found = Some(entry.id);
                } else {
                    odd = true;
                }
            }
        }
        id = found.ok_or_else(|| no_file(path, odd))?;
        let end = if folder.is_empty() {
            name.len()
        } else {
            folder.len() + 1 + name.len()
        };
        folder = &path.as_str()[..end];
    }
    Ok(id)
}
