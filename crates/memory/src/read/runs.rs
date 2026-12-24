//! Whether a dream run's commit is on svapna's own line (V2.5 D1 MA3).

use std::fmt;
use std::time::Instant;

use svapna_store::RunId;
use svapna_store::git::modes::GitError;

use super::MemoryReader;
use crate::error::MemoryError;
use crate::ids::CommitId;
use crate::lock::Hold;
use crate::trailers::{Action, Trailers};

/// Why nobody can say whether a run's commit is there.
#[derive(Debug)]
pub enum Unclear {
    /// No commit is trusted, so there is no line to follow.
    NoTrusted,
    /// This commit's message isn't one svapna writes.
    Unparsed(CommitId),
    /// This commit has more than one parent.
    Merge(CommitId),
    /// This commit is damaged or over its cap, for good.
    Broken(CommitId),
    /// Memory is unavailable, or a read failed that may work later: the deadline, the reader's death, a locked file.
    NotNow(MemoryError),
}

impl From<MemoryError> for Unclear {
    fn from(error: MemoryError) -> Self {
        Self::NotNow(error)
    }
}

impl fmt::Display for Unclear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTrusted => f.write_str("no memory commit is trusted"),
            Self::Unparsed(id) => write!(f, "the message of commit {id} isn't svapna's"),
            Self::Merge(id) => write!(f, "commit {id} has more than one parent"),
            Self::Broken(id) => write!(f, "commit {id} can't be read"),
            Self::NotNow(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Unclear {}

impl MemoryReader {
    /// The commit that `run` made on `base`, looked for from the trusted commit back to `base`, past every acknowledged outside range (X6); `None` when it isn't there.
    /// # Errors
    /// [`Unclear`].
    pub fn find_run(
        &self,
        run: &RunId,
        base: CommitId,
        deadline: Instant,
    ) -> Result<Option<CommitId>, Unclear> {
        self.ready(deadline)?;
        let walked = self.under_shared(deadline, |hold| {
            match self.walk_line(run, base, hold, deadline) {
                Err(Unclear::NotNow(MemoryError::Git(GitError::NeedsExclusive))) => Ok(None),
                walked => Ok(Some(walked)),
            }
        });
        walked?
    }

    fn walk_line(
        &self,
        run: &RunId,
        base: CommitId,
        hold: &Hold,
        deadline: Instant,
    ) -> Result<Option<CommitId>, Unclear> {
        let mut next = Some(self.state.trusted()?.ok_or(Unclear::NoTrusted)?);
        while let Some(id) = next.filter(|id| *id != base) {
            let mut job = self.job(id, deadline)?.holding(Some(hold.clone()));
            let commit = job
                .commit(id)
                .map_err(|fault| match job.commit_error(id, fault) {
                    MemoryError::Unreadable { .. } | MemoryError::TooLarge { .. }
                        if !job.died() =>
                    {
                        Unclear::Broken(id)
                    }
                    error => Unclear::NotNow(error),
                })?;
            if commit.parents.len() > 1 {
                return Err(Unclear::Merge(id));
            }
            let trailers = Trailers::parse(&commit.message).ok_or(Unclear::Unparsed(id))?;
            let parent = commit.parents.first().copied();
            if trailers.dream_run.as_ref() == Some(run) && parent == Some(base) {
                return Ok(Some(id));
            }
            next = if trailers.action == Action::Acknowledge {
                trailers.outside_from
            } else {
                parent
            };
        }
        Ok(None)
    }
}
