//! Reads of one commit by an operation, which may hold the repo lock alone and never waits for the start steps (M1 W3, K, X3).

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use svapna_store::git::modes::GitError;
use svapna_store::layout::memory_git_dir;

use super::live::{Named, named};
use super::object::{Commit, Job, Stance};
use super::session::ObjectKind;
use super::{MemoryReader, Tree, Unsized, locked, walk};
use crate::error::MemoryError;
use crate::ids::{CommitId, Hash};
use crate::layout::MemoryPath;
use crate::lock::Hold;
use crate::state::LiveRef;

/// An operation that holds the lock alone ends by its calls' own limits, 10 seconds for each object, not by this.
const OPERATION: Duration = Duration::from_hours(1);

/// The hold and the deadline a read of several objects goes under.
#[derive(Clone)]
pub(crate) struct Under {
    pub(crate) hold: Hold,
    pub(crate) deadline: Instant,
}

impl Under {
    pub(crate) fn alone(hold: Hold) -> Self {
        Self {
            hold,
            deadline: Instant::now() + OPERATION,
        }
    }
}

/// Reads of one commit, which share one budget when it has one (E5).
pub(crate) struct Subject<'a> {
    commit: CommitId,
    job: RefCell<Job<'a>>,
}

impl<'a> Subject<'a> {
    /// For reads that hold no lock between them.
    pub(super) fn free(commit: CommitId, job: Job<'a>) -> Self {
        Self {
            commit,
            job: RefCell::new(job),
        }
    }

    fn new(reader: &'a MemoryReader, commit: CommitId, stance: Stance, under: &Under) -> Self {
        let job = Job::new(reader, commit, stance, under.deadline);
        Self {
            commit,
            job: RefCell::new(job.holding(Some(under.hold.clone()))),
        }
    }

    /// The trusted commit: anything broken makes memory unavailable (E2).
    pub(crate) fn trusted(reader: &'a MemoryReader, commit: CommitId, under: &Under) -> Self {
        Self::new(reader, commit, Stance::Trusted, under)
    }

    /// A commit whose faults the operation judges itself: anything broken is only `Unreadable`.
    pub(crate) fn untried(reader: &'a MemoryReader, commit: CommitId, under: &Under) -> Self {
        Self::new(reader, commit, Stance::Untried, under)
    }

    /// A commit from outside, under E5's budget.
    pub(crate) fn outside(reader: &'a MemoryReader, commit: CommitId, under: &Under) -> Self {
        Self::new(reader, commit, Stance::Outside, under)
    }

    pub(crate) fn commit(&self) -> Result<Commit, MemoryError> {
        let mut job = self.job.borrow_mut();
        job.commit(self.commit)
            .map_err(|fault| job.commit_error(self.commit, fault))
    }

    /// Everything at the commit, read again even when it is kept.
    pub(crate) fn tree(&self) -> Result<Tree, MemoryError> {
        walk(&mut self.job.borrow_mut(), self.commit, Unsized::Refuse)
    }

    pub(crate) fn blob(&self, path: &MemoryPath, id: Hash) -> Result<Vec<u8>, MemoryError> {
        let mut job = self.job.borrow_mut();
        job.object(id, ObjectKind::Blob)
            .map_err(|fault| job.path_error(path.as_str(), fault))
    }
}

impl MemoryReader {
    /// The trusted commit's tree, kept from an earlier read when there was one.
    pub(crate) fn trusted_tree(
        &self,
        commit: CommitId,
        under: &Under,
    ) -> Result<Arc<Tree>, MemoryError> {
        if let Some(tree) = self.kept_tree(commit) {
            return Ok(tree);
        }
        let subject = Subject::trusted(self, commit, under);
        let tree = Arc::new(subject.tree()?);
        subject.job.borrow().keep_tree(commit, &tree);
        Ok(tree)
    }

    /// Keeps a whole tree the operation has just read, for the reads that follow it.
    pub(crate) fn keep(&self, commit: CommitId, tree: Tree) {
        locked(&self.trees).keep(commit, Arc::new(tree));
    }

    /// What `live` holds, under the operation's hold (E8).
    pub(crate) fn live_alone(&self, hold: &Hold) -> Result<LiveRef, MemoryError> {
        self.live_under(hold, Instant::now() + OPERATION)?
            .ok_or_else(|| self.git_failed(GitError::NeedsExclusive))
    }

    /// What the ref files say `live` is, readable or not.
    pub(crate) fn live_named(&self) -> Result<Named, MemoryError> {
        named(&memory_git_dir(&self.home), Instant::now() + OPERATION)
    }

    /// Ends the git processes and forgets what was read.
    pub(crate) fn reset(&self) {
        self.stop();
        self.era.fetch_add(1, Ordering::SeqCst);
        locked(&self.trees).clear();
        locked(&self.roots).clear();
        locked(&self.folders).clear();
        *locked(&self.live_read) = None;
        locked(&self.trusted_line).clear();
    }
}
