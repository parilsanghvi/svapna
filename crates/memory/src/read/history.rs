//! The commits that touched a file, newest first (M1 E6).

use std::collections::HashSet;
use std::time::{Instant, SystemTime};

use svapna_store::git::modes::{Access, GitError, GuardedCall};
use svapna_store::git::run::READ_TIMEOUT;

use super::object::{Job, Stance};
use super::session::ObjectKind;
use super::{MAX_REWRITES, MemoryReader, find_file, locked};
use crate::error::MemoryError;
use crate::ids::{CommitId, Hash, NodeId};
use crate::layout::{MemoryPath, PathKind, Scope};
use crate::node::NodeFile;
use crate::tombstone::Tombstone;
use crate::trailers::{Action, Trailers};

/// The most entries one history has.
pub const MAX_HISTORY: usize = 200;

/// What a commit has at the path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryState {
    /// A file that parses.
    Present,
    /// No file.
    Removed,
    /// Something that can't be read or doesn't parse.
    Unreadable,
}

/// One commit that touched the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    /// The commit.
    pub commit: CommitId,
    /// What it has at the path.
    pub state: EntryState,
    /// It came from outside svapna, in a change the user acknowledged (X6).
    pub outside: bool,
    /// When it was made; absent when the commit can't be read.
    pub time: Option<SystemTime>,
    /// What svapna's message says; absent for an outside commit too.
    pub trailers: Option<Trailers>,
}

/// A file's history, as far as it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    /// Newest first.
    pub entries: Vec<HistoryEntry>,
    /// The deadline passed before the rest was read.
    pub cut: bool,
}

/// The commits svapna wrote, followed back from a trusted one past every acknowledged outside range; any other commit is outside (X6).
struct TrustedLine {
    seen: HashSet<CommitId>,
    /// The oldest one seen, until the line ends.
    last: Option<CommitId>,
}

impl TrustedLine {
    fn has(&mut self, job: &mut Job<'_>, id: CommitId) -> Result<bool, MemoryError> {
        while !self.seen.contains(&id) {
            let Some(last) = self.last else {
                return Ok(false);
            };
            self.last = job.before(last)?.filter(|id| self.seen.insert(*id));
        }
        Ok(true)
    }
}

impl MemoryReader {
    /// At most `max` commits that touched `path`, up to 200, going back from `commit`, the trusted one.
    /// # Errors
    /// [`MemoryError`]; the deadline is one only when no entry was read.
    pub fn history(
        &self,
        commit: CommitId,
        path: &MemoryPath,
        max: usize,
        deadline: Instant,
    ) -> Result<History, MemoryError> {
        self.history_of(commit, std::slice::from_ref(path), max, deadline)
    }

    /// As [`MemoryReader::history`] of a memory wherever its file was, in `nodes/` or on the bench (V2.5 D10a RJ6).
    /// # Errors
    /// [`MemoryError`]; the deadline is one only when no entry was read.
    pub fn memory_history(
        &self,
        commit: CommitId,
        (scope, id): (&Scope, &NodeId),
        max: usize,
        deadline: Instant,
    ) -> Result<History, MemoryError> {
        self.history_of(commit, &places(scope, id), max, deadline)
    }

    fn history_of(
        &self,
        commit: CommitId,
        paths: &[MemoryPath],
        max: usize,
        deadline: Instant,
    ) -> Result<History, MemoryError> {
        let mut job = self.job(commit, deadline)?;
        job.commit(commit)
            .map_err(|fault| job.commit_error(commit, fault))?;
        let last = (job.stance() != Stance::Outside).then_some(commit);
        // Every commit before it is one that isn't trusted any more.
        let mut job = Job::new(self, commit, Stance::Other, deadline);
        let mut line = TrustedLine {
            seen: last.into_iter().collect(),
            last,
        };
        let mut history = History {
            entries: Vec::new(),
            cut: false,
        };
        for id in self.touching(commit, paths, 0, max.min(MAX_HISTORY), deadline)? {
            let entry = line
                .has(&mut job, id)
                .and_then(|trusted| self.entry(id, paths, trusted, deadline));
            match entry {
                Ok(entry) => history.entries.push(entry),
                Err(MemoryError::NotNow { .. }) if !history.entries.is_empty() => {
                    history.cut = true;
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(history)
    }

    /// Whether more commits touched a memory than one [`MemoryReader::memory_history`] has (M4 RD5).
    /// # Errors
    /// [`MemoryError`].
    pub fn history_goes_on(
        &self,
        commit: CommitId,
        (scope, id): (&Scope, &NodeId),
        deadline: Instant,
    ) -> Result<bool, MemoryError> {
        self.job(commit, deadline)?;
        let older = self.touching(commit, &places(scope, id), MAX_HISTORY, 1, deadline)?;
        Ok(!older.is_empty())
    }

    fn entry(
        &self,
        commit: CommitId,
        paths: &[MemoryPath],
        trusted: bool,
        deadline: Instant,
    ) -> Result<HistoryEntry, MemoryError> {
        let mut job = if trusted {
            self.job(commit, deadline)?
        } else {
            Job::new(self, commit, Stance::Outside, deadline)
        };
        let mut entry = HistoryEntry {
            commit,
            state: EntryState::Unreadable,
            outside: !trusted,
            time: None,
            trailers: None,
        };
        let read = job
            .commit(commit)
            .map_err(|fault| job.commit_error(commit, fault));
        let Some(found) = readable(read)? else {
            return Ok(entry);
        };
        entry.time = found.time;
        if trusted {
            entry.trailers = Trailers::parse(&found.message);
        }
        entry.state = match readable(version(&mut job, found.tree, paths)) {
            Ok(Some(())) => EntryState::Present,
            Ok(None) => EntryState::Unreadable,
            Err(MemoryError::NotFound { .. }) => EntryState::Removed,
            Err(e) => return Err(e),
        };
        Ok(entry)
    }

    /// git's own list of the commits that touched one of `paths`, after the first `skip`.
    fn touching(
        &self,
        commit: CommitId,
        paths: &[MemoryPath],
        skip: usize,
        max: usize,
        deadline: Instant,
    ) -> Result<Vec<CommitId>, MemoryError> {
        let max = format!("--max-count={max}");
        let skip = (skip > 0).then(|| format!("--skip={skip}"));
        let commit = commit.to_string();
        let mut args = vec!["rev-list", &max];
        args.extend(skip.as_deref());
        args.extend(["--end-of-options", &commit, "--"]);
        args.extend(paths.iter().map(MemoryPath::as_str));
        for _ in 0..=MAX_REWRITES {
            let hold = self.lock.shared(deadline).ok_or(MemoryError::DEADLINE)?;
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(MemoryError::DEADLINE);
            }
            let call = GuardedCall::new(&args).timeout(left.min(READ_TIMEOUT));
            match self.git.memory(Access::Shared, call) {
                Ok(out) => {
                    return out
                        .text()
                        .lines()
                        .map(|id| CommitId::parse(id).ok_or_else(not_ids))
                        .collect();
                }
                Err(GitError::NeedsExclusive) => {
                    drop(hold);
                    self.rewrite_config(deadline)?;
                }
                Err(GitError::TimedOut) if Instant::now() >= deadline => {
                    return Err(MemoryError::DEADLINE);
                }
                Err(e) => return Err(self.git_failed(e)),
            }
        }
        Err(self.git_failed(GitError::NeedsExclusive))
    }
}

impl Job<'_> {
    /// The commit svapna wrote before this one: its only parent, or where an acknowledged outside range began.
    fn before(&mut self, id: CommitId) -> Result<Option<CommitId>, MemoryError> {
        if let Some(before) = locked(&self.reader().trusted_line).get(&id) {
            return Ok(*before);
        }
        let commit = self
            .commit(id)
            .map_err(|fault| self.commit_error(id, fault))?;
        let before = match Trailers::parse(&commit.message) {
            Some(trailers) if trailers.action == Action::Acknowledge => trailers.outside_from,
            _ => match commit.parents[..] {
                [parent] => Some(parent),
                _ => None,
            },
        };
        self.keep(&self.reader().trusted_line, |line| {
            line.insert(id, before);
        });
        Ok(before)
    }
}

/// Where a memory's file can be.
pub(super) fn places(scope: &Scope, id: &NodeId) -> Vec<MemoryPath> {
    let live = MemoryPath::node(scope.clone(), id.clone());
    let bench = MemoryPath::bench(scope.clone(), id.clone());
    std::iter::once(live).chain(bench).collect()
}

/// Reads and parses the first of the files that is there at one commit.
fn version(job: &mut Job<'_>, root: Hash, paths: &[MemoryPath]) -> Result<(), MemoryError> {
    let mut paths = paths.iter().peekable();
    while let Some(path) = paths.next() {
        match file(job, root, path) {
            Err(MemoryError::NotFound { .. }) if paths.peek().is_some() => {}
            read => return read,
        }
    }
    Ok(())
}

fn file(job: &mut Job<'_>, root: Hash, path: &MemoryPath) -> Result<(), MemoryError> {
    let blob = find_file(job, root, path)?;
    let bytes = job
        .object(blob, ObjectKind::Blob)
        .map_err(|fault| job.path_error(path.as_str(), fault))?;
    if path.kind() == PathKind::Tombstone {
        Tombstone::parse(path, &bytes).map(drop)
    } else {
        NodeFile::parse(path, &bytes).map(drop)
    }
}

/// `None` for a failure that only makes this one entry unreadable (MR18).
fn readable<T>(read: Result<T, MemoryError>) -> Result<Option<T>, MemoryError> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(
            MemoryError::InvalidPath { .. }
            | MemoryError::NotCanonical { .. }
            | MemoryError::NewerFormat { .. }
            | MemoryError::TooLarge { .. }
            | MemoryError::Unreadable { .. },
        ) => Ok(None),
        Err(e) => Err(e),
    }
}

fn not_ids() -> MemoryError {
    MemoryError::Git(GitError::Io(std::io::Error::other(
        "git's list of commits can't be read",
    )))
}
