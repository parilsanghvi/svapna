//! What runs once when memory is opened, and again on a recheck: making the repo, repairing a cut write, and checking what is there (M1 K).

use std::fs;
use std::io;
use std::path::Path;

use svapna_store::git::modes::{GitMode, GuardedCall};
use svapna_store::layout::{memory_git_dir, memory_init_dir, memory_state_path, memory_tmp_dir};
use svapna_store::memory_state::{MemoryState, MemoryStateFile, Pending, read_memory_state};
use svapna_store::{remove_entry, rename_entry};
use svapna_winsys::fsinfo;

use crate::check::{Verdict, check_commit};
use crate::error::MemoryError;
use crate::ids::{CommitId, Hash};
use crate::layout::{LIVE_REF, ZERO_ID};
use crate::lock::Exclusive;
use crate::operation::{Core, Held, Step, TempFolder, clear_locks, printed_id, random};
use crate::read::Subject;
use crate::state::{LiveRef, RepoState, UnavailableReason};
use crate::trailers::{Action, Actor, Trailers};

/// What every first start's folder is called, before its random part (L1).
const INIT_PREFIX: &str = "memory.git.init-";

/// Ends the start steps however they end, a panic in the hook included.
struct Ending<'a>(&'a Core);

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        let reader = &self.0.reader;
        if std::thread::panicking() {
            reader.state.fail(UnavailableReason::IoFailed);
        }
        if reader.state.trusted().is_err() {
            reader.stop();
        }
        reader.state.started();
    }
}

impl Core {
    /// Runs the start steps under `lock` and leaves the state they find.
    pub(crate) fn start(&self, lock: Exclusive) {
        let _held_to_the_end = lock.clone();
        let _ending = Ending(self);
        if let Err(error) = self.start_steps(lock) {
            tracing::warn!(%error, "memory's start steps stopped");
            self.reader.state.fail(UnavailableReason::IoFailed);
        }
    }

    fn start_steps(&self, lock: Exclusive) -> Result<(), MemoryError> {
        let reader = &self.reader;
        let home = &reader.home;
        reader.reset();
        let failed = |error| reader.git_failed(error);
        reader.git.binary(GitMode::Memory).map_err(failed)?;
        let tmp = memory_tmp_dir(home);
        if !exists(&tmp) {
            fs::create_dir_all(&tmp).map_err(|_| MemoryError::Io { path: tmp.clone() })?;
        }
        let has_repo = reader.git.check_start().map_err(failed)?;
        clean_up(home, &tmp);
        let recorded = read_memory_state(home, CommitId::parse);
        if recorded == (MemoryStateFile::Unusable { newer: true }) {
            let path = memory_state_path(home);
            let path = path.file_name().unwrap_or_default().to_string_lossy();
            return Err(reader.state.fail(UnavailableReason::NewerFormat {
                path: path.into_owned(),
            }));
        }
        if !has_repo {
            return match recorded {
                MemoryStateFile::Missing => self.first_start(),
                _ => Err(reader.state.fail(UnavailableReason::RepoMissing)),
            };
        }
        let held = self.begin(lock)?;
        reader
            .git
            .check_memory(held.hold.access())
            .map_err(failed)?;
        clear_locks(home);
        let (live, last) = match recorded {
            MemoryStateFile::Usable(recorded) => held.repair(recorded)?,
            _ => held.adopt()?,
        };
        reader.state.set(RepoState::of(live, last));
        last.map_or(Ok(()), |trusted| held.check_trusted(trusted))
    }

    /// Makes the repo with its empty first commit, in a folder that takes its place only when it is whole (K4, L5).
    fn first_start(&self) -> Result<(), MemoryError> {
        let reader = &self.reader;
        let home = &reader.home;
        let failed = |error| reader.git_failed(error);
        let repo = memory_init_dir(home, random()?);
        fs::create_dir(&repo).map_err(|_| MemoryError::Io { path: repo.clone() })?;
        let template = TempFolder::new(home, "template")?;
        reader
            .git
            .init_memory(&repo, &template.path)
            .map_err(failed)?;
        drop(template);
        self.step(Step::RepoMade);
        let run = |call: GuardedCall<'_>| {
            let call = call.timeout(self.write_timeout());
            reader.git.new_memory(&repo, call).map_err(failed)
        };
        let tree = GuardedCall::new(["hash-object", "-t", "tree", "-w", "--stdin"]);
        let tree = printed_id(&run(tree.stdin(""))?)?.to_string();
        let commit = GuardedCall::new(["commit-tree", &tree]).stdin(first_message());
        let commit = CommitId(printed_id(&run(commit)?)?);
        self.step(Step::FirstCommitMade);
        let id = commit.to_string();
        run(GuardedCall::new([
            "update-ref",
            "--no-deref",
            LIVE_REF,
            &id,
            ZERO_ID,
        ]))?;
        self.step(Step::FirstRefSet);
        rename_entry(&repo, &memory_git_dir(home)).map_err(|_| MemoryError::Io { path: repo })?;
        self.step(Step::RepoInPlace);
        self.record_last(commit);
        self.step(Step::FirstRecorded);
        tracing::info!(%commit, "the memory repo was made");
        Ok(())
    }
}

impl Held<'_> {
    /// Finds out what became of the change the state file says was in flight (K7).
    fn repair(
        &self,
        recorded: MemoryState<CommitId>,
    ) -> Result<(LiveRef, Option<CommitId>), MemoryError> {
        let state = &self.core.reader.state;
        let MemoryState { last, pending } = recorded;
        state.set(RepoState::of(LiveRef::Absent, last));
        state.set_pending(pending);
        let live = self.live()?;
        let Some(pending) = pending else {
            return Ok((live, last));
        };
        let was_a_write = live == LiveRef::At(pending.base) && last == Some(pending.base);
        if was_a_write && self.probe(pending)? {
            tracing::info!(commit = %pending.commit, "a cut memory write is being finished");
            if self.move_live(pending).is_ok() {
                return Ok((LiveRef::At(pending.commit), Some(pending.commit)));
            }
            state.trusted()?;
            let live = self.live()?;
            return Ok((live, self.settle(live, last)));
        }
        Ok((live, self.settle(live, last)))
    }

    /// Whether the commit of a cut write is whole, sits on its base and passes the check; only a failure that isn't the commit's is an error (K7).
    fn probe(&self, pending: Pending<CommitId>) -> Result<bool, MemoryError> {
        let sound = self.untried(pending.commit).commit().and_then(|commit| {
            if commit.parents != [pending.base] {
                return Ok(false);
            }
            let hook = &*self.core.hook;
            let verdict = check_commit(self.untried(pending.commit), hook)?;
            Ok(matches!(verdict, Verdict::Passed))
        });
        self.core.reader.state.trusted()?;
        Ok(sound.unwrap_or(false))
    }

    /// With nothing recorded, trusts `live` only when it is the empty commit a first start makes (K3).
    fn adopt(&self) -> Result<(LiveRef, Option<CommitId>), MemoryError> {
        let live = self.live()?;
        if let LiveRef::At(id) = live
            && let Ok(commit) = Subject::outside(&self.core.reader, id, &self.under()).commit()
            && commit.parents.is_empty()
            && commit.tree == Hash::of_object("tree", b"")
            && commit.message == first_message().as_bytes()
        {
            self.core.record_last(id);
            return Ok((live, Some(id)));
        }
        self.core.reader.state.trusted()?;
        Ok((live, None))
    }

    /// Parses and checks everything in the trusted commit (K8).
    fn check_trusted(&self, commit: CommitId) -> Result<(), MemoryError> {
        let reader = &self.core.reader;
        let verdict = check_commit(self.untried(commit), &*self.core.hook)?;
        reader.state.trusted()?;
        let reason = match verdict {
            Verdict::Passed => return Ok(()),
            Verdict::Unreadable => UnavailableReason::CorruptObject,
            Verdict::Newer(path) => UnavailableReason::NewerFormat { path },
            Verdict::Problems(problems) => UnavailableReason::StartCheckFailed { problems },
        };
        Err(reader.state.fail(reason))
    }
}

/// The exact message of a first start's commit (K4, C1).
fn first_message() -> String {
    Trailers::new(Actor::Svapna, Action::Init).message()
}

pub(crate) fn exists(path: &Path) -> bool {
    !matches!(fsinfo::entry_info(path), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

/// Deletes what a cut start or write left; what can't be deleted now is harmless and is tried again at the next start (K2).
fn clean_up(home: &Path, tmp: &Path) {
    let leftovers =
        entries(tmp, |_| true).chain(entries(home, |name| name.starts_with(INIT_PREFIX)));
    for path in leftovers {
        if let Err(error) = remove_entry(&path) {
            tracing::warn!(%error, "a leftover memory folder can't be deleted yet");
        }
    }
}

fn entries(
    folder: &Path,
    wanted: impl Fn(&str) -> bool,
) -> impl Iterator<Item = std::path::PathBuf> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(move |entry| wanted(&entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
}
