//! Reads inside an operation that holds the repo lock alone, which never wait for the lock or for the start steps (M1 W3, K).

use std::sync::Arc;
use std::time::{Duration, Instant};

use svapna_store::git::modes::GitError;

use super::object::{Commit, Job, Stance};
use super::session::ObjectKind;
use super::{MemoryReader, Tree, locked, walk};
use crate::error::MemoryError;
use crate::ids::{CommitId, Hash};
use crate::layout::MemoryPath;
use crate::lock::Hold;
use crate::state::LiveRef;

/// An operation ends by its calls' own limits, 10 seconds for each object, not by this.
const OPERATION: Duration = Duration::from_hours(1);

/// Reads of one commit under the operation's hold.
#[derive(Clone)]
pub(crate) struct Subject<'a> {
    reader: &'a MemoryReader,
    stance: Stance,
    hold: Hold,
}

impl<'a> Subject<'a> {
    /// Of the trusted commit: anything broken makes memory unavailable (E2).
    pub(crate) fn trusted(reader: &'a MemoryReader, hold: Hold) -> Self {
        Self {
            reader,
            stance: Stance::Trusted,
            hold,
        }
    }

    /// Of any commit whose faults the operation judges itself: anything broken is only `Unreadable`.
    pub(crate) fn untried(reader: &'a MemoryReader, hold: Hold) -> Self {
        Self {
            reader,
            stance: Stance::Untried,
            hold,
        }
    }

    fn job(&self) -> Job<'a> {
        let deadline = Instant::now() + OPERATION;
        Job::new(self.reader, self.stance, deadline).holding(self.hold.clone())
    }

    pub(crate) fn commit(&self, id: CommitId) -> Result<Commit, MemoryError> {
        let mut job = self.job();
        job.commit(id).map_err(|fault| job.commit_error(id, fault))
    }

    /// Everything at a commit, read again even when it is kept.
    pub(crate) fn tree(&self, commit: CommitId) -> Result<Tree, MemoryError> {
        walk(&mut self.job(), commit)
    }

    pub(crate) fn blob(&self, path: &MemoryPath, id: Hash) -> Result<Vec<u8>, MemoryError> {
        let mut job = self.job();
        job.object(id, ObjectKind::Blob)
            .map_err(|fault| job.path_error(path.as_str(), fault))
    }
}

impl MemoryReader {
    /// The trusted commit's tree, kept from an earlier read when there was one.
    pub(crate) fn trusted_tree(
        &self,
        commit: CommitId,
        hold: &Hold,
    ) -> Result<Arc<Tree>, MemoryError> {
        if let Some(tree) = self.kept_tree(commit) {
            return Ok(tree);
        }
        let tree = Arc::new(Subject::trusted(self, hold.clone()).tree(commit)?);
        self.keep_tree(commit, &tree);
        Ok(tree)
    }

    /// Keeps a tree the operation has just read, for the reads that follow it.
    pub(crate) fn keep(&self, commit: CommitId, tree: Tree) {
        self.keep_tree(commit, &Arc::new(tree));
    }

    /// What `live` holds, under the operation's hold (E8).
    pub(crate) fn live_alone(&self, hold: &Hold) -> Result<LiveRef, MemoryError> {
        self.live_under(hold, Instant::now() + OPERATION)?
            .ok_or_else(|| self.git_failed(GitError::NeedsExclusive))
    }

    /// Ends the git processes and forgets what was read, before the start steps.
    pub(crate) fn reset(&self) {
        self.stop();
        locked(&self.trees).clear();
        locked(&self.roots).clear();
        locked(&self.folders).clear();
        *locked(&self.live_read) = None;
        locked(&self.trusted_line).clear();
    }
}
