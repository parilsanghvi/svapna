//! Svapna's own line of commits: whether a dream run's is on it, and what came after another (V2.5 D1 MA3, D3 WR6).

use std::fmt;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::{Instant, SystemTime};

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

/// One commit of svapna's own line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineCommit {
    /// The commit.
    pub id: CommitId,
    /// The one before it on the line; for an accepted outside change, the one that change started from.
    pub before: Option<CommitId>,
    /// When it was made.
    pub time: Option<SystemTime>,
    /// What its message says.
    pub trailers: Trailers,
}

/// The commits after another one.
#[derive(Debug)]
pub struct Line {
    /// Newest first.
    pub commits: Vec<LineCommit>,
    /// Why the line can't be followed any further, when a commit on it isn't one svapna writes.
    pub odd: Option<Unclear>,
}

impl MemoryReader {
    /// svapna's commits from `head` back to `base`, without `base`; to the first one when `base` isn't on the line, as after memory was started fresh.
    /// # Errors
    /// [`MemoryError`], when a read failed that may work later.
    pub fn commits_since(
        &self,
        base: CommitId,
        head: CommitId,
        deadline: Instant,
    ) -> Result<Line, MemoryError> {
        self.line_of(head, |id| id == base, |_| false, deadline)
    }

    /// svapna's commits from `head` back to the first one (V2.5 D1 SF3).
    /// # Errors
    /// [`MemoryError`], when a read failed that may work later.
    pub fn whole_line(&self, head: CommitId, deadline: Instant) -> Result<Line, MemoryError> {
        self.line_of(head, |_| false, |_| false, deadline)
    }

    /// svapna's commits from `head` back to the newest one of a dream, which is the last of them; to the first one when no dream has changed that memory. The commit of `but` counts as nobody's (V2.5 D7 US1, D8 RE1).
    /// # Errors
    /// [`MemoryError`], when a read failed that may work later.
    pub fn commits_since_dream(
        &self,
        head: CommitId,
        but: Option<&RunId>,
        deadline: Instant,
    ) -> Result<Line, MemoryError> {
        let is_dream = |commit: &LineCommit| {
            let run = commit.trailers.dream_run.as_ref();
            run.is_some() && run != but
        };
        self.line_of(head, |_| false, is_dream, deadline)
    }

    /// The commit that `run` made, looked for from `head` back; `None` when it isn't on svapna's line (V2.5 D10a SM1).
    /// # Errors
    /// [`MemoryError`], when a read failed that may work later.
    pub fn commit_of(
        &self,
        run: &RunId,
        head: CommitId,
        deadline: Instant,
    ) -> Result<Option<LineCommit>, MemoryError> {
        let is_it = |commit: &LineCommit| commit.trailers.dream_run.as_ref() == Some(run);
        let line = self.line_of(head, |_| false, is_it, deadline)?;
        Ok(line.commits.into_iter().next_back().filter(is_it))
    }

    /// Whether `base` is `head` or came before it on svapna's line (V2.5 D10a SM2).
    /// # Errors
    /// [`MemoryError`], when a read failed that may work later.
    pub fn is_on_line(
        &self,
        base: CommitId,
        head: CommitId,
        deadline: Instant,
    ) -> Result<bool, MemoryError> {
        if base == head {
            return Ok(true);
        }
        let line = self.commits_since(base, head, deadline)?;
        let last = line.commits.last();
        Ok(last.is_some_and(|last| last.before == Some(base)))
    }

    /// The commits from `head` back to the one after `base`, or to the first that `is_last`.
    fn line_of(
        &self,
        head: CommitId,
        is_base: impl Fn(CommitId) -> bool,
        is_last: impl Fn(&LineCommit) -> bool,
        deadline: Instant,
    ) -> Result<Line, MemoryError> {
        self.ready(deadline)?;
        self.under_shared(deadline, |hold| {
            let mut line = Line {
                commits: Vec::new(),
                odd: None,
            };
            let mut next = Some(head);
            while let Some(id) = next.filter(|id| !is_base(*id)) {
                match self.on_line(id, hold, deadline) {
                    Ok(commit) => {
                        next = commit.before.filter(|_| !is_last(&commit));
                        line.commits.push(commit);
                    }
                    Err(Unclear::NotNow(MemoryError::Git(GitError::NeedsExclusive))) => {
                        return Ok(None);
                    }
                    Err(Unclear::NotNow(error)) => return Err(error),
                    Err(odd) => {
                        line.odd = Some(odd);
                        break;
                    }
                }
            }
            Ok(Some(line))
        })
    }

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
            let commit = self.on_line(id, hold, deadline)?;
            if commit.trailers.dream_run.as_ref() == Some(run) && commit.before == Some(base) {
                return Ok(Some(id));
            }
            next = commit.before;
        }
        Ok(None)
    }

    fn on_line(&self, id: CommitId, hold: &Hold, deadline: Instant) -> Result<LineCommit, Unclear> {
        let commit = self.line_commit(id, hold, deadline)?;
        if commit.parents.len() > 1 {
            return Err(Unclear::Merge(id));
        }
        let trailers = Trailers::parse(&commit.message).ok_or(Unclear::Unparsed(id))?;
        let before = if trailers.action == Action::Acknowledge {
            trailers.outside_from
        } else {
            commit.parents.first().copied()
        };
        Ok(LineCommit {
            id,
            before,
            time: commit.time,
            trailers,
        })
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
