//! What the user can do about a change made outside svapna: check it, accept it, or put memory back (M1 X).

use std::collections::BTreeSet;
use std::fs;
use std::time::Instant;

use svapna_store::git::modes::{GitError, GuardedCall};
use svapna_store::layout::memory_git_dir;
use svapna_store::memory_state::Pending;
use svapna_store::remove_whole_file;
use svapna_winsys::fsinfo::{self, EntryInfo};

use crate::check::{Problem, TreeView, View, WriteInputs, check_outside};
use crate::error::{MemoryError, Unreadable};
use crate::ids::{CommitId, Hash};
use crate::layout::{KEPT_REFS, LIVE_REF, MemoryPath, REJECTED_REFS, ZERO_ID};
use crate::lock::Hold;
use crate::operation::{Core, Held, Step, odd, printed_id};
use crate::read::{MAX_REWRITES, Named, Subject, Tree, Under, loose_live};
use crate::repo::MemoryRepo;
use crate::state::{LiveRef, RepoState};
use crate::trailers::{Action, Actor, Trailers, in_order};

/// Numbers from here on aren't svapna's (X5).
const MAX_NUMBER: u32 = 1 << 31;

impl MemoryRepo {
    /// Accepts the outside change the user was shown, as a commit on top of it, and gives that commit (X3).
    /// # Errors
    /// [`MemoryError`]; memory stays held, unless `live` couldn't be read after its move, which the next operation or start settles.
    pub fn acknowledge(
        &self,
        shown: LiveRef,
        shown_last: Option<CommitId>,
        inputs: &WriteInputs,
    ) -> Result<CommitId, MemoryError> {
        let accepted = self
            .core
            .alone()
            .and_then(|held| held.acknowledge(shown, shown_last, inputs));
        match &accepted {
            Ok(commit) => tracing::info!(live = %shown, %commit, "an outside change was accepted"),
            Err(error) => {
                tracing::warn!(live = %shown, %error, "an outside change wasn't accepted");
            }
        }
        accepted
    }

    /// What [`MemoryRepo::acknowledge`] would refuse the change for, with nothing changed (X3a).
    /// # Errors
    /// [`MemoryError`], as for the acknowledge; `StaleAcknowledge` too when the state moves meanwhile, and `NotNow` when the deadline passes first.
    pub fn check_outside(
        &self,
        shown: LiveRef,
        shown_last: Option<CommitId>,
        inputs: &WriteInputs,
        deadline: Instant,
    ) -> Result<Vec<Problem>, MemoryError> {
        self.core.check_outside(shown, shown_last, inputs, deadline)
    }

    /// Puts `live` back at the last trusted commit and keeps the outside one under a ref of its own (X4).
    /// # Errors
    /// [`MemoryError`]; memory stays held.
    pub fn revert(&self, shown: LiveRef, shown_last: Option<CommitId>) -> Result<(), MemoryError> {
        let reverted = self
            .core
            .alone()
            .and_then(|held| held.revert(shown, shown_last));
        let last = shown_last.map_or_default(|id| id.to_string());
        match &reverted {
            Ok(()) => tracing::info!(live = %shown, last, "an outside change was put back"),
            Err(error) => {
                tracing::warn!(live = %shown, last, %error, "an outside change wasn't put back");
            }
        }
        reverted
    }
}

/// Refuses unless memory is held just as the user was shown it (X3 step 2, MR13).
fn as_shown(
    (live, last): (LiveRef, Option<CommitId>),
    shown: LiveRef,
    shown_last: Option<CommitId>,
) -> Result<(), MemoryError> {
    if matches!(RepoState::of(live, last), RepoState::Ok { .. }) {
        return Err(MemoryError::NotHeld);
    }
    if shown != live || shown_last != last {
        return Err(MemoryError::StaleAcknowledge { live });
    }
    Ok(())
}

fn commit_at(live: LiveRef) -> Result<CommitId, MemoryError> {
    match live {
        LiveRef::At(commit) => Ok(commit),
        LiveRef::Absent | LiveRef::Foreign => Err(MemoryError::Unreadable {
            what: Unreadable::Live,
        }),
    }
}

/// An outside commit read and checked.
struct Judged {
    root: Hash,
    tree: Tree,
    /// The trusted tree it was compared with; empty when nothing is trusted.
    base: Tree,
    problems: Vec<Problem>,
}

impl Core {
    /// Reads and checks an outside commit against the trusted one (X3 steps 3 to 5).
    fn judge(
        &self,
        live: CommitId,
        last: Option<CommitId>,
        inputs: &WriteInputs,
        under: &Under,
    ) -> Result<Judged, MemoryError> {
        let reader = &self.reader;
        let subject = Subject::outside(reader, live, under);
        let tree = subject.tree()?;
        tree.whole()?;
        let root = subject.commit()?.tree;
        let base = match last {
            Some(last) => reader.trusted_tree(last, under)?.whole()?.clone(),
            None => Tree::default(),
        };
        let old = last.map(|last| {
            let subject = Subject::trusted(reader, last, under);
            View::new(base.files.clone(), subject)
        });
        let seen = old.as_ref().map(|view| view as &dyn TreeView);
        let problems = check_outside(&tree, subject, seen, inputs, &*self.hook)?;
        old.as_ref().map_or(Ok(()), View::finished)?;
        reader.state.trusted()?;
        Ok(Judged {
            root,
            tree,
            base,
            problems,
        })
    }

    fn check_outside(
        &self,
        shown: LiveRef,
        shown_last: Option<CommitId>,
        inputs: &WriteInputs,
        deadline: Instant,
    ) -> Result<Vec<Problem>, MemoryError> {
        let reader = &self.reader;
        reader.ready(deadline)?;
        for _ in 0..=MAX_REWRITES {
            reader.state.trusted()?;
            let hold = reader.lock.shared(deadline).ok_or(MemoryError::DEADLINE)?;
            let hold = Hold::Shared(hold);
            if let Some(live) = reader.live_under(&hold, deadline)? {
                match self.check_shown(live, (shown, shown_last), inputs, hold, deadline) {
                    Err(MemoryError::Git(GitError::NeedsExclusive)) => {}
                    checked => return checked,
                }
            } else {
                drop(hold);
            }
            reader.rewrite_config(deadline)?;
        }
        Err(reader.git_failed(GitError::NeedsExclusive))
    }

    /// Checks what `live` holds under one shared hold, so nothing moves it meanwhile but the world outside (X3a, W3).
    fn check_shown(
        &self,
        live: LiveRef,
        (shown, shown_last): (LiveRef, Option<CommitId>),
        inputs: &WriteInputs,
        hold: Hold,
        deadline: Instant,
    ) -> Result<Vec<Problem>, MemoryError> {
        let reader = &self.reader;
        let before = reader.state.get();
        let RepoState::Held { last, .. } = before else {
            reader.state.trusted()?;
            return Err(MemoryError::NotHeld);
        };
        as_shown((live, last), shown, shown_last)?;
        let under = Under { hold, deadline };
        let judged = commit_at(live).and_then(|live| self.judge(live, last, inputs, &under));
        if matches!(
            judged,
            Err(MemoryError::NotNow { .. }
                | MemoryError::Unavailable { .. }
                | MemoryError::Git(GitError::NeedsExclusive))
        ) {
            return judged.map(|judged| judged.problems);
        }
        let after = reader.state.get();
        if after != before && after != (RepoState::Held { live, last }) {
            reader.state.trusted()?;
            let live = reader.state.status().live;
            return Err(MemoryError::StaleAcknowledge { live });
        }
        judged.map(|judged| judged.problems)
    }
}

impl Held<'_> {
    fn acknowledge(
        &self,
        shown: LiveRef,
        shown_last: Option<CommitId>,
        inputs: &WriteInputs,
    ) -> Result<CommitId, MemoryError> {
        let (live, last) = self.look()?;
        as_shown((live, last), shown, shown_last)?;
        let live = commit_at(live)?;
        let judged = self.core.judge(live, last, inputs, &self.under())?;
        if !judged.problems.is_empty() {
            return Err(MemoryError::CheckFailed {
                problems: judged.problems,
            });
        }
        if let Some(last) = last
            && !self.descends(live, last)?
        {
            self.keep(KEPT_REFS, last)?;
            self.core.step(Step::OldTipKept);
        }
        let mut trailers = Trailers::new(Actor::User, Action::Acknowledge);
        let (old, new) = (&judged.base.files, &judged.tree.files);
        let paths = old.keys().chain(new.keys());
        let differ = paths.filter(|path| old.get(*path) != new.get(*path));
        trailers.scopes = in_order(differ.map(MemoryPath::scope));
        trailers.acknowledged = Some(live);
        trailers.outside_from = last;
        let (root, parent) = (judged.root.to_string(), live.to_string());
        let call = GuardedCall::new(["commit-tree", &root, "-p", &parent]);
        let commit = self.run(call.stdin(trailers.message()))?;
        let commit = CommitId(printed_id(&commit)?);
        self.core.step(Step::CommitBuilt);
        let made = self.untried(commit).commit()?;
        if made.tree != judged.root || made.parents != [live] {
            return Err(odd("git's commit isn't the one that was accepted"));
        }
        self.core.step(Step::ReadBack);
        let pending = Pending { commit, base: live };
        self.core.record(last, Some(pending))?;
        self.core.step(Step::PendingRecorded);
        self.move_live(pending).map_err(|failed| failed.error)?;
        self.core.reader.keep(commit, judged.tree);
        Ok(commit)
    }

    /// Whether `last` is an ancestor of `live`; any doubt says no (R13).
    fn descends(&self, live: CommitId, last: CommitId) -> Result<bool, MemoryError> {
        let (last, live) = (last.to_string(), live.to_string());
        let ran = self.within(GuardedCall::new([
            "merge-base",
            "--is-ancestor",
            &last,
            &live,
        ]));
        match ran.map_err(|e| self.core.reader.git_failed(e)) {
            Ok(_) => Ok(true),
            Err(e @ MemoryError::Unavailable { .. }) => Err(e),
            Err(_) => Ok(false),
        }
    }

    /// Makes a numbered ref to `commit` under `folder`, unless one already names it (X5).
    fn keep(&self, folder: &str, commit: CommitId) -> Result<(), MemoryError> {
        let out = self.run(GuardedCall::new([
            "for-each-ref",
            "--format=%(objectname) %(refname)",
            folder,
        ]))?;
        let commit = commit.to_string();
        let mut largest = 0;
        let mut taken = self.loose_names(folder);
        for (id, name) in out.text().lines().filter_map(|line| line.split_once(' ')) {
            let name = name.strip_prefix(folder).unwrap_or_default();
            if let Some(number) = number(name) {
                if id == commit {
                    return Ok(());
                }
                largest = largest.max(number);
            }
            let first = name.split('/').next().unwrap_or_default();
            taken.insert(first.to_owned());
        }
        let mut next = largest + 1;
        while taken.contains(&next.to_string()) {
            next += 1;
        }
        let name = format!("{folder}{next}");
        self.run(GuardedCall::new([
            "update-ref",
            "--no-deref",
            &name,
            &commit,
            ZERO_ID,
        ]))
        .map(drop)
    }

    /// The names git may leave out of its list, such as a file that is no ref.
    fn loose_names(&self, folder: &str) -> BTreeSet<String> {
        let repo = memory_git_dir(&self.core.reader.home);
        let dir = folder.split('/').fold(repo, |path, name| path.join(name));
        fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn revert(&self, shown: LiveRef, shown_last: Option<CommitId>) -> Result<(), MemoryError> {
        let (live, last) = self.look()?;
        as_shown((live, last), shown, shown_last)?;
        let last = last.ok_or(MemoryError::NoLast)?;
        let state = &self.core.reader.state;
        if let Some(old) = self.discard(live, last)? {
            let id = last.to_string();
            let call = GuardedCall::new(["update-ref", "--no-deref", LIVE_REF, &id, &old]);
            let ran = self.git(call);
            self.core.step(Step::RefMoved);
            if let Err(error) = ran {
                let live = self.live();
                if let Ok(live) = live {
                    state.saw(live);
                }
                let error = self.core.reader.git_failed(error);
                let unmoved = |live| match live {
                    LiveRef::At(id) => id.to_string() == old,
                    LiveRef::Absent => old == ZERO_ID,
                    LiveRef::Foreign => true,
                };
                return match live {
                    Ok(LiveRef::At(id)) if id == last => Ok(()),
                    Ok(live) if !unmoved(live) && state.trusted().is_ok() => {
                        Err(MemoryError::Held {
                            live,
                            last: Some(last),
                        })
                    }
                    _ => Err(error),
                };
            }
        }
        state.set(RepoState::Ok { live: last });
        Ok(())
    }

    /// Keeps an outside commit and gives the value the ref is moved from; `None` when it is back at `last` already (X4 steps 3 and 4).
    fn discard(&self, live: LiveRef, last: CommitId) -> Result<Option<String>, MemoryError> {
        let reader = &self.core.reader;
        let mut live = live;
        let mut removed = false;
        loop {
            match live {
                LiveRef::At(id) if id == last => return Ok(None),
                LiveRef::At(id) => {
                    self.keep(REJECTED_REFS, id)?;
                    self.core.step(Step::RejectedKept);
                    return Ok(Some(id.to_string()));
                }
                LiveRef::Absent => return Ok(Some(ZERO_ID.to_owned())),
                LiveRef::Foreign => match reader.live_named()? {
                    Named::Id(id) => return Ok(Some(id.to_string())),
                    Named::Absent => live = LiveRef::Absent,
                    Named::Foreign if removed => {
                        let path = memory_git_dir(&reader.home).join("packed-refs");
                        return Err(MemoryError::Io { path });
                    }
                    Named::Foreign => {
                        self.remove_loose_live()?;
                        removed = true;
                        self.core.step(Step::ForeignRemoved);
                        live = self.live()?;
                    }
                },
            }
        }
    }

    /// Deletes a loose `live` that holds no commit id, as the file it is (N3).
    fn remove_loose_live(&self) -> Result<(), MemoryError> {
        let path = loose_live(&memory_git_dir(&self.core.reader.home));
        let is_folder = fsinfo::entry_info(&path).is_ok_and(EntryInfo::is_directory);
        let removed = if is_folder {
            fs::remove_dir(&path).is_ok()
        } else {
            remove_whole_file(&path).is_ok()
        };
        if removed {
            Ok(())
        } else {
            Err(MemoryError::Io { path })
        }
    }
}

/// A kept or rejected ref's number, when its name is one svapna gives (L3, X5).
pub(crate) fn number(name: &str) -> Option<u32> {
    let number = name.parse().ok().filter(|n| (1..MAX_NUMBER).contains(n))?;
    (number.to_string() == name).then_some(number)
}
