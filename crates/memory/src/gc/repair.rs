//! What follows a `gc` that failed: rejected commits that can't be read whole are let go, so that housekeeping works again (M1 H3).

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use svapna_store::git::modes::{GitError, GuardedCall};
use svapna_store::git::run::{Out, READ_TIMEOUT};

use super::refuse;
use crate::error::{MemoryError, NotNow};
use crate::ids::CommitId;
use crate::layout::{KEPT_REFS, REJECTED_REFS};
use crate::lock::Hold;
use crate::operation::{Core, Held, Step, odd, stderr_of};
use crate::outside::number;
use crate::state::RepoState;

/// All the tests together.
const TESTS_TIMEOUT: Duration = Duration::from_secs(60);
/// All the drops together; with one last look at a ref, the hold stays within 60 seconds.
const DROPS_TIMEOUT: Duration = Duration::from_secs(50);
/// How git ends when it gives up by itself; a git that something else ended has another code.
pub(super) const FATAL: i32 = 128;

struct Rejected {
    number: u32,
    commit: CommitId,
}

impl Rejected {
    fn name(&self) -> String {
        format!("{REJECTED_REFS}{}", self.number)
    }
}

#[derive(Default)]
struct Refs {
    /// `live`, then the kept refs.
    trusted: Vec<CommitId>,
    /// In the order of their numbers.
    rejected: Vec<Rejected>,
}

impl Core {
    /// Tests every rejected ref, drops the damaged ones, and runs `gc` once more when one was dropped; otherwise `failed` stands.
    pub(super) fn repair_gc(&self, failed: MemoryError) -> Result<(), MemoryError> {
        let deadline = Instant::now() + self.limit(TESTS_TIMEOUT);
        let refs = match self.refs(deadline) {
            Ok(refs) => refs,
            Err(error) => {
                tracing::warn!(%error, "memory's refs can't be read, so its housekeeping isn't repaired");
                return Err(failed);
            }
        };
        if refs.rejected.is_empty() {
            return Err(failed);
        }
        let rejected = refs.rejected.len();
        tracing::info!(rejected, "the repair of memory's housekeeping started");
        self.step(Step::RepairStarted);
        let damaged = self.damaged(refs, deadline);
        let passed = damaged.passed;
        let untested = rejected - passed - damaged.refs.len();
        let dropped = if damaged.refs.is_empty() {
            0
        } else {
            self.drop_refs(&damaged.refs).unwrap_or_else(|error| {
                tracing::warn!(%error, "no damaged rejected change was dropped");
                0
            })
        };
        let ran = if dropped == 0 {
            tracing::info!(
                dropped,
                passed,
                untested,
                "the repair of memory's housekeeping ended"
            );
            Err(failed)
        } else {
            let ran = self.collect();
            match &ran {
                Ok(()) => tracing::info!(
                    dropped,
                    passed,
                    untested,
                    "the repair of memory's housekeeping ended, and housekeeping ran"
                ),
                Err(error @ MemoryError::Git(GitError::Exit { .. })) => tracing::warn!(
                    dropped,
                    passed,
                    untested,
                    %error,
                    "the repair of memory's housekeeping ended; housekeeping will work again once the damaged files are two weeks old"
                ),
                Err(error) => tracing::warn!(
                    dropped,
                    passed,
                    untested,
                    %error,
                    "the repair of memory's housekeeping ended, but housekeeping didn't run to its end"
                ),
            }
            ran
        };
        self.step(Step::RepairEnded);
        ran
    }

    /// Reads `live` and the numbered refs under one shared hold; `live` isn't read when there is nothing to test (H3 step 3).
    fn refs(&self, deadline: Instant) -> Result<Refs, MemoryError> {
        let reader = &self.reader;
        reader.under_shared(deadline, |hold| {
            let call = listing(&[KEPT_REFS, REJECTED_REFS]);
            let Some(out) = self.shared_git(hold, call, READ_TIMEOUT, deadline)? else {
                return Ok(None);
            };
            let listed = listed(&out)?;
            let numbered = |folder| {
                listed.iter().filter_map(move |(name, commit)| {
                    let number = number(name.strip_prefix(folder)?)?;
                    let commit = *commit;
                    Some(Rejected { number, commit })
                })
            };
            let mut rejected: Vec<_> = numbered(REJECTED_REFS).collect();
            if rejected.is_empty() {
                return Ok(Some(Refs::default()));
            }
            rejected.sort_unstable_by_key(|r| r.number);
            let Some(live) = reader.live_under(hold, deadline)? else {
                return Ok(None);
            };
            reader.state.saw(live);
            let live = self.ok_at()?;
            let kept = numbered(KEPT_REFS).map(|kept| kept.commit);
            Ok(Some(Refs {
                trusted: std::iter::once(live).chain(kept).collect(),
                rejected,
            }))
        })
    }

    /// Finds the rejected refs whose own objects can't all be read, once everything trusted can be (H3 step 4).
    fn damaged(&self, refs: Refs, deadline: Instant) -> Damaged {
        let mut damaged = Damaged::default();
        let control = self.pack(&lines("", &refs.trusted), deadline);
        self.step(Step::ControlTested);
        if let Err(error) = control {
            let stderr = said(&error);
            tracing::warn!(%error, stderr, "trusted memory can't be packed, so no rejected change is dropped");
            return damaged;
        }
        let without = lines("^", &refs.trusted);
        for rejected in refs.rejected {
            let ids = format!("{}\n{without}", rejected.commit);
            match self.pack(&ids, deadline) {
                Ok(()) => damaged.passed += 1,
                Err(MemoryError::Git(GitError::Exit {
                    code: Some(FATAL), ..
                })) => damaged.refs.push(rejected),
                Err(error) => {
                    let name = rejected.name();
                    let stderr = said(&error);
                    tracing::warn!(name, %error, stderr, "a rejected change wasn't tested");
                }
            }
            self.step(Step::RejectedTested);
        }
        damaged
    }

    /// Has git read everything `ids` hold, by packing it to nowhere.
    fn pack(&self, ids: &str, deadline: Instant) -> Result<(), MemoryError> {
        self.reader.under_shared(deadline, |hold| {
            let call = GuardedCall::new(["pack-objects", "--revs", "--stdout", "-q"])
                .stdin(ids)
                .discard_stdout();
            let ran = self.shared_git(hold, call, TESTS_TIMEOUT, deadline)?;
            Ok(ran.map(drop))
        })
    }

    /// One git call that only reads, while memory is ok; `None` when `config` has to be written first.
    fn shared_git(
        &self,
        hold: &Hold,
        call: GuardedCall<'_>,
        most: Duration,
        deadline: Instant,
    ) -> Result<Option<Out>, MemoryError> {
        self.ok_at()?;
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(MemoryError::DEADLINE);
        }
        let ran = self
            .reader
            .git
            .memory(hold.access(), call.timeout(left.min(most)));
        match ran {
            Ok(out) => Ok(Some(out)),
            Err(GitError::NeedsExclusive) => Ok(None),
            Err(error) => Err(self.reader.git_failed(error)),
        }
    }

    /// The trusted commit, refused unless memory is ok.
    fn ok_at(&self) -> Result<CommitId, MemoryError> {
        let state = &self.reader.state;
        match state.get() {
            RepoState::Ok { live } => Ok(live),
            _ => refuse(NotNow::State(state.status().state)),
        }
    }

    /// Drops each damaged ref that still holds the commit that was tested, and says how many are gone (H3 step 5).
    fn drop_refs(&self, damaged: &[Rejected]) -> Result<usize, MemoryError> {
        let held = self.alone_and_ok()?;
        self.step(Step::RepairLocked);
        let deadline = Instant::now() + self.limit(DROPS_TIMEOUT);
        let mut dropped = 0;
        for rejected in damaged {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || self.ok_at().is_err() {
                let name = rejected.name();
                tracing::warn!(name, "a damaged rejected change wasn't dropped this time");
                continue;
            }
            dropped += usize::from(held.drop_ref(rejected, left));
            self.step(Step::RejectedDropped);
        }
        Ok(dropped)
    }
}

impl Held<'_> {
    /// Whether the ref is gone.
    fn drop_ref(&self, rejected: &Rejected, limit: Duration) -> bool {
        let (name, commit) = (rejected.name(), rejected.commit.to_string());
        tracing::warn!(
            name,
            commit,
            "a rejected change that can't be read whole is being dropped"
        );
        let call = GuardedCall::new(["update-ref", "--no-deref", "-d", &name, &commit]);
        let Err(error) = self.within(call.timeout(limit)) else {
            tracing::info!(name, commit, "a damaged rejected change was dropped");
            return true;
        };
        let error = self.core.reader.git_failed(error);
        let now = match self.ref_now(&name) {
            Ok(now) => now,
            Err(unread) => {
                tracing::warn!(name, commit, %error, %unread, "a drop failed, and the ref can't be read");
                return false;
            }
        };
        let gone = now.is_none();
        let now = now.map_or_else(|| "gone".to_owned(), |id| id.to_string());
        tracing::warn!(name, commit, %error, now, "a drop failed");
        gone
    }

    /// What a ref holds, when it is there.
    fn ref_now(&self, name: &str) -> Result<Option<CommitId>, MemoryError> {
        self.core.ok_at()?;
        let out = self
            .within(listing(&[name]).timeout(READ_TIMEOUT))
            .map_err(|e| self.core.reader.git_failed(e))?;
        let found = listed(&out)?.into_iter().find(|(found, _)| found == name);
        Ok(found.map(|(_, id)| id))
    }
}

#[derive(Default)]
struct Damaged {
    refs: Vec<Rejected>,
    /// How many rejected refs could be read whole.
    passed: usize,
}

fn listing(names: &[&str]) -> GuardedCall<'static> {
    let args = ["for-each-ref", "--format=%(objectname) %(refname)"];
    GuardedCall::new(args.iter().chain(names))
}

/// Each ref of a [`listing`], with its id.
fn listed(out: &Out) -> Result<Vec<(String, CommitId)>, MemoryError> {
    let refs = out.text();
    let refs = refs.lines().map(|line| {
        let (id, name) = line.split_once(' ')?;
        Some((name.to_owned(), CommitId::parse(id)?))
    });
    refs.collect::<Option<_>>()
        .ok_or_else(|| odd("git's list of refs can't be read"))
}

/// One id a line, each after `mark`.
fn lines(mark: &str, ids: &[CommitId]) -> String {
    ids.iter().fold(String::new(), |mut text, id| {
        let _ = writeln!(text, "{mark}{id}");
        text
    })
}

fn said(error: &MemoryError) -> &str {
    match error {
        MemoryError::Git(error) => stderr_of(error),
        _ => "",
    }
}
