//! Whether a dream run's commit is on svapna's own line (V2.5 D1 MA3).

use std::fmt;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::Instant;

use svapna_store::RunId;
use svapna_store::git::modes::GitError;
use svapna_store::layout::memory_git_dir;

use super::MemoryReader;
use super::object::Commit;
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
            let commit = self.line_commit(id, hold, deadline)?;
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
    /// One commit of the line; git calls a commit in a locked file missing, so it is broken only when no such file is in the way and a second read fails too.
    fn line_commit(&self, id: CommitId, hold: &Hold, deadline: Instant) -> Result<Commit, Unclear> {
        let read = || {
            let mut job = self.job(id, deadline)?.holding(Some(hold.clone()));
            job.commit(id)
                .map_err(|fault| match job.commit_error(id, fault) {
                    MemoryError::Unreadable { .. } | MemoryError::TooLarge { .. }
                        if !job.died() =>
                    {
                        Unclear::Broken(id)
                    }
                    error => Unclear::NotNow(error),
                })
        };
        match read() {
            Err(Unclear::Broken(_)) => match self.locked_file(id) {
                Some(path) => Err(Unclear::NotNow(MemoryError::Io { path })),
                None => read(),
            },
            done => done,
        }
    }

    /// A file that may hold this commit and can't be opened now.
    fn locked_file(&self, id: CommitId) -> Option<PathBuf> {
        let objects = memory_git_dir(&self.home).join("objects");
        let name = id.to_string();
        let packs = objects.join("pack");
        let mut files = vec![objects.join(&name[..2]).join(&name[2..])];
        match fs::read_dir(&packs) {
            Ok(entries) => {
                for entry in entries {
                    let Ok(entry) = entry else {
                        return Some(packs);
                    };
                    let path = entry.path();
                    if path
                        .extension()
                        .is_some_and(|kind| kind == "pack" || kind == "idx")
                    {
                        files.push(path);
                    }
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(_) => return Some(packs),
        }
        files
            .into_iter()
            .find(|file| File::open(file).is_err_and(|error| error.kind() != ErrorKind::NotFound))
    }
}
