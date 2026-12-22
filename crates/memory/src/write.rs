//! One change to memory: a set of files, checked in memory, stored, read back and swapped in as one commit (M1 W).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::Path;

use svapna_store::git::modes::GuardedCall;
use svapna_store::memory_state::Pending;

use crate::check::{View, WriteInputs};
use crate::error::MemoryError;
use crate::ids::{CommitId, Hash};
use crate::layout::{MemoryPath, PathKind, Scope, ZERO_ID};
use crate::operation::{Held, Step, TempFolder, odd, printed_id};
use crate::read::Tree;
use crate::repo::MemoryRepo;
use crate::state::{LiveRef, RepoState};
use crate::trailers::{Action, Actor, Trailers, scope_word};

/// The most changes one write may have (W1).
pub const MAX_CHANGES: usize = 1000;

/// One file's change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Writes the file, new or not.
    Put {
        /// Where.
        path: MemoryPath,
        /// All of it.
        bytes: Vec<u8>,
    },
    /// Deletes the file, which must be there.
    Remove {
        /// Where.
        path: MemoryPath,
    },
}

impl Change {
    /// The file it changes.
    #[must_use]
    pub fn path(&self) -> &MemoryPath {
        match self {
            Self::Put { path, .. } | Self::Remove { path } => path,
        }
    }

    fn put(&self) -> Option<(&MemoryPath, &[u8])> {
        match self {
            Self::Put { path, bytes } => Some((path, bytes)),
            Self::Remove { .. } => None,
        }
    }
}

/// Changes made together as one commit (W1).
pub type ChangeSet = Vec<Change>;

impl MemoryRepo {
    /// Makes `changes` to the memory at `base` as one commit, and gives that commit (W2).
    /// # Errors
    /// [`MemoryError`]; nothing changed, unless `live` couldn't be read after its move, which the next write or start settles.
    pub fn write(
        &self,
        changes: &[Change],
        base: CommitId,
        inputs: &WriteInputs,
        actor: Actor,
        action: Action,
    ) -> Result<CommitId, MemoryError> {
        let written = self
            .core
            .alone()
            .and_then(|held| held.write(changes, base, inputs, Trailers::new(actor, action)));
        let action = action.as_str();
        match &written {
            Ok(commit) => tracing::info!(action, %base, %commit, "memory was written"),
            Err(error) => tracing::warn!(action, %base, %error, "a memory write was refused"),
        }
        written
    }
}

impl Held<'_> {
    fn write(
        &self,
        changes: &[Change],
        base: CommitId,
        inputs: &WriteInputs,
        trailers: Trailers,
    ) -> Result<CommitId, MemoryError> {
        let reader = &self.core.reader;
        self.at_live(base)?;
        let before = reader.trusted_tree(base, &self.hold)?;
        let before = &before.whole()?.files;
        let trailers = described(changes, trailers)?;
        let mut after = View::new(before.clone(), self.trusted());
        for change in changes {
            match change {
                Change::Put { path, bytes } => after.put(path, bytes),
                Change::Remove { path } => {
                    after
                        .files
                        .remove(path)
                        .ok_or_else(|| MemoryError::NotFound {
                            path: path.to_string(),
                        })?;
                }
            }
        }
        if after.files == *before {
            return Err(MemoryError::NoChange);
        }
        for (path, _) in changes.iter().filter_map(Change::put) {
            after.parse(path)?;
        }
        let old = View::new(before.clone(), self.trusted());
        let problems =
            self.core
                .hook
                .check(&after, Some(&old), &inputs.values, inputs.refs.as_ref());
        reader.state.trusted()?;
        if !problems.is_empty() {
            return Err(MemoryError::CheckFailed { problems });
        }
        let folder = TempFolder::new(&reader.home, "write")?;
        self.store_blobs(changes, &after, &folder)?;
        self.core.step(Step::BlobsStored);
        let commit = self.build(changes, &after, base, &trailers, &folder.path)?;
        self.core.step(Step::CommitBuilt);
        self.read_back(commit, base, &after)?;
        self.core.step(Step::ReadBack);
        let pending = Pending { commit, base };
        self.core.record(Some(base), Some(pending))?;
        self.core.step(Step::PendingRecorded);
        self.move_live(pending)?;
        Ok(commit)
    }

    /// Refuses unless memory is ok, `live` is where svapna left it, and `base` is that commit (W4 steps 2 to 4).
    fn at_live(&self, base: CommitId) -> Result<(), MemoryError> {
        let state = &self.core.reader.state;
        let last = match state.get() {
            RepoState::Ok { live } => live,
            RepoState::Held { live, last } => return Err(MemoryError::Held { live, last }),
            RepoState::Unavailable { reason } => return Err(MemoryError::Unavailable { reason }),
        };
        let live = self.live()?;
        let last = self.settle(live, Some(last));
        state.set(RepoState::of(live, last));
        match live {
            LiveRef::At(live) if last == Some(live) => {
                if base == live {
                    Ok(())
                } else {
                    Err(MemoryError::StaleBase { live })
                }
            }
            _ => Err(MemoryError::Held { live, last }),
        }
    }

    /// Stores every put file and checks that git gave each the id svapna did (W4 step 8).
    fn store_blobs(
        &self,
        changes: &[Change],
        after: &View<'_>,
        folder: &TempFolder,
    ) -> Result<(), MemoryError> {
        let mut paths = String::new();
        let mut ids = Vec::new();
        for (n, (path, bytes)) in changes.iter().filter_map(Change::put).enumerate() {
            let file = folder.path.join(n.to_string());
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&file)
                .and_then(|mut f| f.write_all(bytes))
                .map_err(|_| MemoryError::Io { path: file })?;
            let _ = writeln!(paths, "{}/{n}", folder.name);
            ids.push(after.files.get(path).map(|entry| entry.id));
        }
        if ids.is_empty() {
            return Ok(());
        }
        let call = GuardedCall::new(["hash-object", "-w", "--no-filters", "--stdin-paths"]);
        let out = self.run(call.stdin(paths))?;
        let stored = out.stdout.strip_suffix(b"\n").unwrap_or_default();
        let same = stored.split(|b| *b == b'\n').map(Hash::from_hex).eq(ids);
        if same {
            Ok(())
        } else {
            Err(odd("git stored a file under another id"))
        }
    }

    /// Builds the tree in an index of its own, and the commit on `base` (W4 step 9).
    fn build(
        &self,
        changes: &[Change],
        after: &View<'_>,
        base: CommitId,
        trailers: &Trailers,
        folder: &Path,
    ) -> Result<CommitId, MemoryError> {
        let index = folder.join("index");
        let base = base.to_string();
        self.run(GuardedCall::new(["read-tree", &base]).index(&index))?;
        let info: String = changes
            .iter()
            .map(|change| match after.files.get(change.path()) {
                Some(entry) => format!("100644 {}\t{}\n", entry.id, change.path()),
                None => format!("0 {ZERO_ID}\t{}\n", change.path()),
            })
            .collect();
        let call = GuardedCall::new(["update-index", "--index-info"]);
        self.run(call.index(&index).stdin(info))?;
        let tree = self.run(GuardedCall::new(["write-tree"]).index(&index))?;
        let tree = printed_id(&tree)?.to_string();
        let call = GuardedCall::new(["commit-tree", &tree, "-p", &base]);
        let commit = self.run(call.stdin(trailers.message()))?;
        printed_id(&commit).map(CommitId)
    }

    /// Reads the commit from the repo and compares it with what was checked (W4 step 10).
    fn read_back(&self, id: CommitId, base: CommitId, after: &View<'_>) -> Result<(), MemoryError> {
        let subject = self.untried();
        let commit = subject.commit(id)?;
        let tree = subject.tree(id)?;
        let whole = Tree {
            files: after.files.clone(),
            ..Tree::default()
        };
        if commit.parents != [base] || tree != whole {
            return Err(odd("git's commit isn't the one that was checked"));
        }
        self.core.reader.keep(id, tree);
        Ok(())
    }

    fn run(&self, call: GuardedCall<'_>) -> Result<svapna_store::git::run::Out, MemoryError> {
        self.git(call).map_err(|e| self.core.reader.git_failed(e))
    }
}

/// W1's and W2's rules on the set itself, and the trailers it gets (C2).
fn described(changes: &[Change], mut trailers: Trailers) -> Result<Trailers, MemoryError> {
    let invalid = |detail| Err(MemoryError::InvalidChange { detail });
    if matches!(trailers.action, Action::Init | Action::Acknowledge) {
        return invalid("a write can't have this action");
    }
    if changes.is_empty() {
        return Err(MemoryError::EmptyChange);
    }
    if changes.len() > MAX_CHANGES {
        return invalid("more than 1,000 changes");
    }
    let paths: BTreeSet<_> = changes.iter().map(Change::path).collect();
    if paths.len() < changes.len() {
        return invalid("a path is changed twice");
    }
    let scopes: BTreeSet<_> = paths.iter().map(|path| path.scope()).collect();
    let mut scopes: Vec<Scope> = scopes.into_iter().cloned().collect();
    scopes.sort_by(|a, b| scope_word(a).cmp(scope_word(b)));
    trailers.scopes = scopes;
    let nodes: BTreeSet<_> = paths
        .iter()
        .filter(|path| matches!(path.kind(), PathKind::Node | PathKind::Bench))
        .map(|path| path.id())
        .collect();
    trailers.nodes = nodes.into_iter().cloned().collect();
    if trailers.action == Action::Restore {
        let of_kind = |kind, put| {
            changes
                .iter()
                .filter(move |c| c.path().kind() == kind && c.put().is_some() == put)
                .map(|c| c.path().id())
        };
        let put: BTreeSet<_> = of_kind(PathKind::Node, true).collect();
        let lifted: BTreeSet<_> = of_kind(PathKind::Tombstone, false).collect();
        let single = of_kind(PathKind::Node, true).count() == 1;
        if lifted.is_empty() && !single {
            return invalid("a restore must remove a tombstone or put exactly one node");
        }
        let mut restored: Vec<_> = put.intersection(&lifted).copied().cloned().collect();
        if restored.is_empty() && single {
            restored.extend(put.into_iter().cloned());
        }
        trailers.restored = restored;
    }
    Ok(trailers)
}
