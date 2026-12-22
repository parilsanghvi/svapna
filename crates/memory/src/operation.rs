//! What every operation that changes `memory.git` is built from: the exclusive hold, the state file, and the move of `live` (M1 W3, W4, S6, K6).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use svapna_store::git::GuardCheck;
use svapna_store::git::modes::{GitError, GuardedCall};
use svapna_store::git::run::{Out, WRITE_TIMEOUT};
use svapna_store::layout::{memory_git_dir, memory_state_path, memory_tmp_dir};
use svapna_store::memory_state::{MemoryState, Pending, write_memory_state};
use svapna_store::{Clock, remove_entry, remove_whole_file};
use svapna_winsys::fsinfo;

use crate::check::CheckHook;
use crate::error::MemoryError;
use crate::header::Timestamp;
use crate::ids::{CommitId, Hash};
use crate::layout::LIVE_REF;
use crate::lock::{Exclusive, Hold};
use crate::read::{MemoryReader, Subject};
use crate::state::LiveRef;

/// A step of a write (W4) or a first start (K4) that has just ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// W4 step 8.
    BlobsStored,
    /// W4 step 9.
    CommitBuilt,
    /// W4 step 10.
    ReadBack,
    /// W4 step 11.
    PendingRecorded,
    /// W4 step 12, before its outcome is looked at.
    RefMoved,
    /// W4 step 13.
    LastRecorded,
    /// K4 step 1.
    RepoMade,
    /// K4 step 2.
    FirstCommitMade,
    /// K4 step 3.
    FirstRefSet,
    /// K4 step 4.
    RepoInPlace,
    /// K4 step 5.
    FirstRecorded,
}

/// What a test may change about a repo (test-only).
#[cfg(feature = "test-support")]
#[derive(Clone, Default)]
pub struct Seams {
    /// Called after each step, on the thread that did it.
    pub after_step: Option<Arc<dyn Fn(Step) + Send + Sync>>,
    /// In place of the 120 seconds a git call of a write or a first start may take.
    pub write_timeout: Option<Duration>,
}

/// Everything one repo's operations share.
pub(crate) struct Core {
    pub(crate) reader: Arc<MemoryReader>,
    pub(crate) hook: Arc<dyn CheckHook>,
    pub(crate) clock: Arc<dyn Clock>,
    #[cfg(feature = "test-support")]
    pub(crate) seams: Seams,
}

impl Core {
    #[cfg_attr(
        not(feature = "test-support"),
        expect(clippy::unused_self, reason = "only a test build listens")
    )]
    pub(crate) fn step(&self, step: Step) {
        #[cfg(feature = "test-support")]
        if let Some(after) = &self.seams.after_step {
            after(step);
        }
        #[cfg(not(feature = "test-support"))]
        let _ = step;
    }

    #[cfg_attr(
        not(feature = "test-support"),
        expect(clippy::unused_self, reason = "only a test build changes it")
    )]
    pub(crate) fn write_timeout(&self) -> Duration {
        #[cfg(feature = "test-support")]
        if let Some(timeout) = self.seams.write_timeout {
            return timeout;
        }
        WRITE_TIMEOUT
    }

    /// Holds the repo alone for one operation, once the start steps have ended and the folder checks have passed (W3, W4 step 1).
    pub(crate) fn alone(&self) -> Result<Held<'_>, MemoryError> {
        self.reader.state.wait(None);
        let lock = self.reader.lock.exclusive_wait();
        self.reader.state.trusted()?;
        self.begin(lock)
    }

    /// Checks 1 and 3 under a hold the caller has.
    pub(crate) fn begin(&self, lock: Exclusive) -> Result<Held<'_>, MemoryError> {
        let operation = self
            .reader
            .git
            .begin()
            .map_err(|e| self.reader.git_failed(e))?;
        Ok(Held {
            core: self,
            hold: Hold::Exclusive(lock, Arc::new(operation)),
        })
    }

    /// Writes the state file; what it then says is pending is kept in memory too (S1).
    pub(crate) fn record(
        &self,
        last: Option<CommitId>,
        pending: Option<Pending<CommitId>>,
    ) -> Result<(), MemoryError> {
        let home = &self.reader.home;
        let at = Timestamp::at(self.clock.now());
        write_memory_state(home, &MemoryState { last, pending }, at.as_str()).map_err(|error| {
            tracing::warn!(%error, "the memory state file can't be written");
            MemoryError::Io {
                path: memory_state_path(home),
            }
        })?;
        self.reader.state.set_pending(pending);
        Ok(())
    }

    /// Trusts `commit`; when the file can't be written, memory moves on and the next start finishes it (S6).
    pub(crate) fn record_last(&self, commit: CommitId) {
        self.reader.state.wrote(commit);
        let _ = self.record(Some(commit), None);
    }

    /// Forgets the change in flight; when the file can't be written, that stays recorded in both places (Z29).
    pub(crate) fn clear_pending(&self, last: Option<CommitId>) {
        let recorded = self.record(last, None).is_ok();
        tracing::info!(recorded, "a memory change that didn't happen was cleared");
    }
}

/// An operation that holds the repo alone.
pub(crate) struct Held<'a> {
    pub(crate) core: &'a Core,
    pub(crate) hold: Hold,
}

impl<'a> Held<'a> {
    /// Runs one git call; whatever a call that failed left locked is freed (K6).
    pub(crate) fn git(&self, call: GuardedCall<'_>) -> Result<Out, GitError> {
        let reader = &self.core.reader;
        let call = call.timeout(self.core.write_timeout());
        let ran = reader.git.memory(self.hold.access(), call);
        if let Err(error) = &ran {
            let stderr = match error {
                GitError::Exit { stderr_head, .. } => stderr_head.trim(),
                _ => "",
            };
            tracing::warn!(%error, stderr, "a memory git call failed");
            if may_have_run(error) {
                clear_locks(&reader.home);
            }
        }
        ran
    }

    /// Reads of the trusted commit.
    pub(crate) fn trusted(&self) -> Subject<'a> {
        Subject::trusted(&self.core.reader, self.hold.clone())
    }

    /// Reads of a commit this operation judges itself.
    pub(crate) fn untried(&self) -> Subject<'a> {
        Subject::untried(&self.core.reader, self.hold.clone())
    }

    /// What `live` holds now (E8).
    pub(crate) fn live(&self) -> Result<LiveRef, MemoryError> {
        self.core.reader.live_alone(&self.hold)
    }

    /// Ends a move of `live` whose outcome wasn't known when it was made, and gives the commit trusted now.
    pub(crate) fn settle(&self, live: LiveRef, last: Option<CommitId>) -> Option<CommitId> {
        let Some(pending) = self.core.reader.state.pending() else {
            return last;
        };
        if live == LiveRef::At(pending.commit) {
            tracing::info!(commit = %pending.commit, "a memory change that had moved live is finished");
            self.core.record_last(pending.commit);
            return Some(pending.commit);
        }
        self.core.clear_pending(last);
        last
    }

    /// Moves `live` as `pending` says and records it, or finds out why it didn't move (W4 steps 12 and 13).
    pub(crate) fn move_live(&self, pending: Pending<CommitId>) -> Result<(), MemoryError> {
        let (commit, base) = (pending.commit.to_string(), pending.base.to_string());
        let ran = self.git(GuardedCall::new([
            "update-ref",
            "--no-deref",
            LIVE_REF,
            &commit,
            &base,
        ]));
        self.core.step(Step::RefMoved);
        let reader = &self.core.reader;
        if let Err(error) = ran {
            let live = self.live();
            let last = reader.state.trusted()?;
            match live {
                Ok(LiveRef::At(id)) if id == pending.commit => {
                    self.core.record_last(pending.commit);
                    self.core.step(Step::LastRecorded);
                    // The move counts; a failed guard still makes memory unavailable.
                    let _ = reader.git_failed(error);
                    return Ok(());
                }
                Ok(live) => {
                    self.core.clear_pending(last);
                    let error = reader.git_failed(error);
                    if live == LiveRef::At(pending.base) || reader.state.trusted().is_err() {
                        return Err(error);
                    }
                    reader.state.saw(live);
                    return Err(MemoryError::Held { live, last });
                }
                Err(unread) => {
                    let error = reader.git_failed(error);
                    let unavailable = matches!(error, MemoryError::Unavailable { .. });
                    return Err(if unavailable { error } else { unread });
                }
            }
        }
        self.core.record_last(pending.commit);
        self.core.step(Step::LastRecorded);
        Ok(())
    }
}

/// Whether git started, so the folder checks had passed just before.
fn may_have_run(error: &GitError) -> bool {
    match error {
        GitError::TimedOut
        | GitError::Cancelled
        | GitError::OutputTooLarge
        | GitError::Exit { .. } => true,
        GitError::Guard { check } => *check == GuardCheck::ConfigChangedDuringCall,
        _ => false,
    }
}

/// Deletes the locks a killed git left; no other git can hold one while the repo is held alone (K6).
pub(crate) fn clear_locks(home: &Path) {
    let repo = memory_git_dir(home);
    let mut locks = vec![repo.join("packed-refs.lock"), repo.join("gc.pid")];
    if let Err(error) = ref_locks(&repo.join("refs"), &mut locks) {
        tracing::warn!(%error, "the memory repo's refs can't be listed");
    }
    let mut removed = 0;
    for lock in locks {
        let is_file = fsinfo::entry_info(&lock).is_ok_and(|info| !info.is_directory());
        if !is_file {
            continue;
        }
        match remove_whole_file(&lock) {
            Ok(()) => removed += 1,
            Err(error) => tracing::warn!(%error, "a stale git lock can't be deleted"),
        }
    }
    if removed > 0 {
        tracing::info!(removed, "stale git locks were deleted from the memory repo");
    }
}

fn ref_locks(refs: &Path, locks: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut folders = vec![refs.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder)? {
            let path = entry?.path();
            let info = fsinfo::entry_info(&path)?;
            if info.is_directory() && !info.is_reparse_point() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "lock") {
                locks.push(path);
            }
        }
    }
    Ok(())
}

/// A new folder in `memory-tmp\`, deleted with all it holds when dropped (W4 step 8).
pub(crate) struct TempFolder {
    pub(crate) path: PathBuf,
    /// Its name, which is also its path for a git call, whose working folder is `memory-tmp\`.
    pub(crate) name: String,
}

impl TempFolder {
    pub(crate) fn new(home: &Path, purpose: &str) -> Result<Self, MemoryError> {
        let name = format!("{purpose}-{:016x}", random()?);
        let path = memory_tmp_dir(home).join(&name);
        match fs::create_dir(&path) {
            Ok(()) => Ok(Self { path, name }),
            Err(_) => Err(MemoryError::Io { path }),
        }
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        if let Err(error) = remove_entry(&self.path) {
            tracing::warn!(%error, "a temporary memory folder can't be deleted yet");
        }
    }
}

pub(crate) fn random() -> Result<u64, MemoryError> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(|_| odd("the system random source failed"))?;
    Ok(u64::from_le_bytes(bytes))
}

/// A failure around a git call that git itself didn't report.
pub(crate) fn odd(what: &'static str) -> MemoryError {
    MemoryError::Git(GitError::Io(io::Error::other(what)))
}

/// The one object id a git call printed.
pub(crate) fn printed_id(out: &Out) -> Result<Hash, MemoryError> {
    out.stdout
        .strip_suffix(b"\n")
        .and_then(Hash::from_hex)
        .ok_or_else(|| odd("git's answer can't be read"))
}
