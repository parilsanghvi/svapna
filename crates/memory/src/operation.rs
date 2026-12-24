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
use crate::error::{MemoryError, Moved, RunWriteError};
use crate::header::Timestamp;
use crate::ids::{CommitId, Hash};
use crate::layout::LIVE_REF;
use crate::lock::{Exclusive, Hold};
use crate::read::{MemoryReader, Subject, Under};
use crate::state::{LiveRef, RepoState};

/// A step of an operation that has just ended.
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
    /// X3 step 6, when there was an old tip to keep.
    OldTipKept,
    /// X4 step 3.
    RejectedKept,
    /// X4 step 4, when `live` was no commit id.
    ForeignRemoved,
    /// B3 step 3.
    FolderMade,
    /// B3 step 4, `memory.git\`.
    RepoSetAside,
    /// B3 step 4, `memory.state.json`.
    StateFileSetAside,
    /// B3 step 4, `memory-tmp\`.
    TempSetAside,
    /// H1 step 4, before `gc` starts.
    ReaderStopped,
    /// H1 step 4, once `gc` has ended.
    Collected,
    /// H3 step 3, with a rejected ref to test; from here to step 5 no hold is kept between steps.
    RepairStarted,
    /// H3 step 4, the control.
    ControlTested,
    /// H3 step 4, each rejected ref, tested or not.
    RejectedTested,
    /// H3 step 5, holding the repo alone, before the first drop.
    RepairLocked,
    /// H3 step 5, each damaged ref, dropped or not.
    RejectedDropped,
    /// H3 step 6, after the second `gc` when there was one.
    RepairEnded,
}

/// What a test may change about a repo (test-only).
#[cfg(feature = "test-support")]
#[derive(Clone, Default)]
pub struct Seams {
    /// Called after each step, on the thread that did it.
    pub after_step: Option<Arc<dyn Fn(Step) + Send + Sync>>,
    /// In place of the 120 seconds a git call that changes the repo may take, and of the 60 seconds of `gc`.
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
    pub(crate) fn limit(&self, usual: Duration) -> Duration {
        #[cfg(feature = "test-support")]
        if let Some(timeout) = self.seams.write_timeout {
            return timeout;
        }
        usual
    }

    pub(crate) fn write_timeout(&self) -> Duration {
        self.limit(WRITE_TIMEOUT)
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
    /// Runs one git call that may change the repo.
    pub(crate) fn git(&self, call: GuardedCall<'_>) -> Result<Out, GitError> {
        self.within(call.timeout(self.core.write_timeout()))
    }

    /// Runs one git call within its own limit; whatever a call that failed left locked is freed (K6).
    pub(crate) fn within(&self, call: GuardedCall<'_>) -> Result<Out, GitError> {
        let reader = &self.core.reader;
        let ran = reader.git.memory(self.hold.access(), call);
        if let Err(error) = &ran {
            let stderr = stderr_of(error);
            tracing::warn!(%error, stderr, "a memory git call failed");
            if may_have_run(error) {
                clear_locks(&reader.home);
            }
        }
        ran
    }

    /// As [`Held::git`], with a failure as memory's own error.
    pub(crate) fn run(&self, call: GuardedCall<'_>) -> Result<Out, MemoryError> {
        self.git(call).map_err(|e| self.core.reader.git_failed(e))
    }

    /// What this operation reads under.
    pub(crate) fn under(&self) -> Under {
        Under::alone(self.hold.clone())
    }

    /// Reads of the trusted commit.
    pub(crate) fn trusted(&self, commit: CommitId) -> Subject<'a> {
        Subject::trusted(&self.core.reader, commit, &self.under())
    }

    /// Reads of a commit this operation judges itself.
    pub(crate) fn untried(&self, commit: CommitId) -> Subject<'a> {
        Subject::untried(&self.core.reader, commit, &self.under())
    }

    /// What `live` holds now (E8).
    pub(crate) fn live(&self) -> Result<LiveRef, MemoryError> {
        self.core.reader.live_alone(&self.hold)
    }

    /// Looks at `live` and at the commit trusted now, and leaves the state they make (X1).
    pub(crate) fn look(&self) -> Result<(LiveRef, Option<CommitId>), MemoryError> {
        let state = &self.core.reader.state;
        let last = state.trusted()?;
        let live = self.live()?;
        let last = self.settle(live, last);
        state.set(RepoState::of(live, last));
        Ok((live, last))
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
    pub(crate) fn move_live(&self, pending: Pending<CommitId>) -> Result<(), RunWriteError> {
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
            let moved = match live {
                Ok(LiveRef::At(id)) if id == pending.base => Moved::No,
                _ => Moved::Unknown,
            };
            let failed = |error| Err(RunWriteError { error, moved });
            let last = match reader.state.trusted() {
                Ok(last) => last,
                Err(error) => return failed(error),
            };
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
                        return failed(error);
                    }
                    reader.state.saw(live);
                    return failed(MemoryError::Held { live, last });
                }
                Err(unread) => {
                    let error = reader.git_failed(error);
                    let unavailable = matches!(error, MemoryError::Unavailable { .. });
                    return failed(if unavailable { error } else { unread });
                }
            }
        }
        self.core.record_last(pending.commit);
        self.core.step(Step::LastRecorded);
        Ok(())
    }
}

/// What git said when it failed (G10).
pub(crate) fn stderr_of(error: &GitError) -> &str {
    match error {
        GitError::Exit { stderr_head, .. } => stderr_head.trim(),
        _ => "",
    }
}

/// Whether git started, so the folder checks had passed just before.
fn may_have_run(error: &GitError) -> bool {
    match error {
        GitError::TimedOut
        | GitError::Cancelled
        | GitError::OutputTooLarge
        | GitError::Exit { .. } => true,
        GitError::Guard { check, .. } => *check == GuardCheck::ConfigChangedDuringCall,
        _ => false,
    }
}

/// Deletes the locks a killed git left; no other git can hold one while the repo is held alone (K6).
pub(crate) fn clear_locks(home: &Path) {
    let repo = memory_git_dir(home);
    let mut locks: Vec<_> = [
        "packed-refs.lock",
        "packed-refs.new",
        "gc.pid",
        "gc.pid.lock",
    ]
    .map(|name| repo.join(name))
    .into();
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
