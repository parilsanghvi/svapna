//! One night's look: which tasks, in which order, and what git says of each (V2.5 D2 GE1 to GE5, GE10, GE12, OV).

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use svapna_store::git::GuardCheck;
use svapna_store::git::history::{History, MAX_COMMITS, Oid, RepoPath, RepoPaths};
use svapna_store::git::modes::{GitError, GuardedGit};
use svapna_store::git::run::{Cancel, READ_TIMEOUT};
use svapna_store::{ChatId, Clock, Store};

use super::patch::{Commit, change, commits};
use super::questions::{Open, Question, Questions, Why};
use super::undoes::{TaskHunk, is_sure, is_sure_of_all, moves, overlaps, task_hunks, undoes};
use super::work::ChatWork;
use crate::change::CorrectedBy;
use crate::labels::facts::{ChatFacts, End, Facts, TaskFacts};
use crate::labels::finalize::{Evidence, Standing, has_waited};
use crate::labels::numbers::RUN_LIMIT;
use crate::state::LedgerState;

/// How much of the tasks' own changes is kept for the next comparison.
const KEPT_BYTES: usize = 64 * 1024 * 1024;

/// Asks a repo about its history; [`GuardedGit`] is the real one.
pub trait HistoryGit {
    /// As [`GuardedGit::history`].
    /// # Errors
    /// A [`GitError`].
    fn history(
        &self,
        git_dir: &Path,
        ask: &History<'_>,
        limit: Duration,
        cancel: &dyn Cancel,
    ) -> Result<Option<Vec<u8>>, GitError>;
}

impl HistoryGit for GuardedGit {
    fn history(
        &self,
        git_dir: &Path,
        ask: &History<'_>,
        limit: Duration,
        cancel: &dyn Cancel,
    ) -> Result<Option<Vec<u8>>, GitError> {
        Self::history(self, git_dir, ask, limit, Some(cancel))
    }
}

/// What one night's look gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Looked {
    /// For [`finalize`](crate::finalize).
    pub evidence: Evidence,
    /// For Stage A.
    pub questions: Questions,
}

/// Why git can't say anything about a task (GE4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum NoSignal {
    NoRecord,
    CloneGone,
    CheckoutGone,
    BranchGone,
    NotBehind,
    TooManyCommits,
    TooManyPaths,
    Refused,
    TimedOut,
    OddAnswer,
    GitMissing,
    GitFailed,
}

/// Why a question has no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unanswered {
    /// Git can't say.
    NoSignal(NoSignal),
    /// The run gave up or ran out of time, so the task waits (GE12).
    Waits,
}

impl From<NoSignal> for Unanswered {
    fn from(why: NoSignal) -> Self {
        Self::NoSignal(why)
    }
}

type Answer<T> = Result<T, Unanswered>;

/// Looks in git for each brought-back task without a label, and for tasks that changed another's lines (GE, OV).
#[must_use]
pub fn look(
    store: &Store,
    state: &LedgerState,
    facts: &Facts,
    git: &dyn HistoryGit,
    clock: &dyn Clock,
    cancel: &dyn Cancel,
) -> Looked {
    let mut night = Night {
        store,
        facts,
        git,
        clock,
        cancel,
        started: clock.now(),
        standing: Standing::new(state, facts, clock),
        chats: BTreeMap::new(),
        changes: BTreeMap::new(),
        kept_bytes: 0,
        no_signal: BTreeMap::new(),
    };
    let mut looked = Looked::default();
    night.look_for_undone(&mut looked.evidence);
    night.ask_about_kept(&mut looked.questions);
    night.ask_about_overlaps(&mut looked.questions);
    let undone = |by| {
        let found = looked.evidence.undone.iter();
        found.filter(|(_, found)| *found == by).count()
    };
    tracing::info!(
        looked = looked.evidence.looked.len(),
        undone = undone(CorrectedBy::Undone),
        old_lines = undone(CorrectedBy::OldLines),
        questions = looked.questions.0.len(),
        no_signal = ?night.no_signal,
        "the night's look into git"
    );
    looked
}

struct Night<'a> {
    store: &'a Store,
    facts: &'a Facts,
    git: &'a dyn HistoryGit,
    clock: &'a dyn Clock,
    cancel: &'a dyn Cancel,
    started: SystemTime,
    standing: Standing,
    chats: BTreeMap<ChatId, Rc<ChatWork>>,
    /// The hunks of each task read so far; the bytes they hold are in `kept_bytes`.
    changes: BTreeMap<String, Result<Rc<[TaskHunk]>, NoSignal>>,
    kept_bytes: usize,
    no_signal: BTreeMap<NoSignal, u32>,
}

impl fmt::Debug for Night<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Night").finish_non_exhaustive()
    }
}

impl<'a> Night<'a> {
    /// GE1 and GE12: closed windows first, then the oldest.
    fn look_for_undone(&mut self, evidence: &mut Evidence) {
        let mut due = Vec::new();
        for (chat, task) in self.facts.tasks() {
            let Some(seen) = self.standing.waiting.get(&task.task) else {
                continue;
            };
            let (Some(brought), true) = (task.brought.last(), task.commit) else {
                continue;
            };
            let day = self.standing.closing_day(seen);
            let Some(closes) = self.standing.closes(seen, self.clock) else {
                continue;
            };
            let is_open = closes > self.facts.read_at;
            let given_up = has_waited(self.clock, &day, self.facts.read_at);
            due.push((is_open, task.ended, chat, task, *brought, closes, given_up));
        }
        due.sort_by_key(|(is_open, ended, _, task, ..)| (*is_open, *ended, task.task.clone()));
        for (_, _, chat, task, brought, closes, given_up) in due {
            let at = self.clock.now();
            let mut found = None;
            let ended = self.look_at(chat, task, brought, closes, &mut found);
            evidence
                .undone
                .extend(found.map(|by| (task.task.clone(), by)));
            match ended {
                Ok(()) => {}
                Err(Unanswered::Waits) => return,
                Err(Unanswered::NoSignal(NoSignal::GitMissing)) if !given_up => {
                    self.count(NoSignal::GitMissing);
                    continue;
                }
                Err(Unanswered::NoSignal(why)) => self.count(why),
            }
            evidence.looked.insert(task.task.clone(), at);
        }
    }

    fn count(&mut self, why: NoSignal) {
        *self.no_signal.entry(why).or_default() += 1;
    }

    /// GE3 to GE10 for one task. What is `found` stands even when a later question has no answer.
    fn look_at(
        &mut self,
        chat: &'a ChatFacts,
        task: &'a TaskFacts,
        brought: SystemTime,
        closes: SystemTime,
        found: &mut Option<CorrectedBy>,
    ) -> Answer<()> {
        let of_chat = self.chat_work(&chat.chat);
        let work = of_chat.tasks.get(&task.task).ok_or(NoSignal::NoRecord)?;
        let (Some(branch), Some(head)) = (&work.branch, &work.head) else {
            return Err(NoSignal::NoRecord.into());
        };
        let hunks = self.landed(chat, task)?;
        let mut paths: Vec<RepoPath> = hunks.iter().map(|hunk| hunk.path.clone()).collect();
        paths.sort();
        paths.dedup();
        if paths.is_empty() {
            return Ok(());
        }
        let paths = RepoPaths::new(paths).ok_or(NoSignal::TooManyPaths)?;
        let checkout = of_chat.checkout.as_deref();
        let repo = git_dir(checkout).ok_or(NoSignal::CheckoutGone)?;
        let tip = self.ask(&repo, &History::Tip(branch))?;
        let tip = one_id(&tip.ok_or(NoSignal::BranchGone)?).ok_or(NoSignal::OddAnswer)?;
        let behind = History::IsBehind {
            commit: head,
            tip: &tip,
        };
        self.ask(&repo, &behind)?.ok_or(NoSignal::NotBehind)?;
        let since = History::Since {
            head,
            tip: &tip,
            paths: &paths,
        };
        let answer = self.ask(&repo, &since)?.ok_or(NoSignal::OddAnswer)?;
        let mut count = 0;
        for commit in commits(&answer) {
            commit.map_err(|_| NoSignal::OddAnswer)?;
            count += 1;
        }
        if count > MAX_COMMITS {
            return Err(NoSignal::TooManyCommits.into());
        }
        let mut missed = None;
        for commit in commits(&answer).flatten() {
            if commit.at < seconds(brought) || commit.at >= seconds(closes) {
                continue;
            }
            match self.judge(chat, task, &hunks, &commit, &repo) {
                Ok(Some(CorrectedBy::Undone)) => {
                    *found = Some(CorrectedBy::Undone);
                    return Ok(());
                }
                Ok(by) => *found = found.or(by),
                Err((by, Unanswered::Waits)) => {
                    *found = found.or(by);
                    return Err(Unanswered::Waits);
                }
                Err((by, Unanswered::NoSignal(why))) => {
                    *found = found.or(by);
                    missed = Some(why);
                }
            }
        }
        missed.map_or(Ok(()), |why| Err(why.into()))
    }

    /// What one commit says of the task; an error carries what stands without the missing answer.
    fn judge(
        &mut self,
        chat: &'a ChatFacts,
        task: &'a TaskFacts,
        hunks: &[TaskHunk],
        commit: &Commit<'_>,
        repo: &Path,
    ) -> Result<Option<CorrectedBy>, (Option<CorrectedBy>, Unanswered)> {
        let undone: Vec<&TaskHunk> = hunks
            .iter()
            .filter(|hunk| undoes(hunk, &commit.files).is_some())
            .collect();
        if undone.is_empty() {
            return Ok(None);
        }
        let own_later = self.is_own_later_undoing(chat, task, &undone, commit.at);
        if own_later.map_err(|why| (None, why))? {
            return Ok(None);
        }
        let old_lines = undone.iter().any(|hunk| is_sure(hunk));
        let old_lines = old_lines.then_some(CorrectedBy::OldLines);
        if undone.len() < hunks.len() || !is_sure_of_all(hunks) {
            return Ok(old_lines);
        }
        if hunks.iter().any(|hunk| hunk.lines.removed.is_empty()) {
            let whole = self.ask(repo, &History::One(&commit.id));
            let whole = whole.map_err(|why| (old_lines, why))?.unwrap_or_default();
            let odd = (old_lines, Unanswered::NoSignal(NoSignal::OddAnswer));
            let mut read = commits(&whole);
            let (Some(Ok(whole)), None) = (read.next(), read.next()) else {
                return Err(odd);
            };
            if whole.id != commit.id {
                return Err(odd);
            }
            if moves(hunks, &whole.files) {
                return Ok(old_lines);
            }
        }
        Ok(Some(CorrectedBy::Undone))
    }

    /// GE10: whether a later task of the project, whose files the user had by then, undid one of the hunks itself; one that can't be read counts when it wrote the same file.
    fn is_own_later_undoing(
        &mut self,
        chat: &'a ChatFacts,
        task: &'a TaskFacts,
        undone: &[&TaskHunk],
        at: u64,
    ) -> Answer<bool> {
        for (of, later) in self.later_tasks(chat, task) {
            if !later.brought.iter().any(|brought| seconds(*brought) <= at) {
                continue;
            }
            let of_chat = self.chat_work(&of.chat);
            let wrote = of_chat.tasks.get(&later.task);
            let wrote = wrote.and_then(|work| work.paths.as_ref());
            let on_same_file =
                |hunk: &&TaskHunk| wrote.is_none_or(|paths| paths.contains(hunk.path.as_str()));
            if !undone.iter().any(on_same_file) {
                continue;
            }
            match self.landed(of, later) {
                Ok(theirs) => {
                    let theirs = as_files(&theirs);
                    if undone.iter().any(|hunk| undoes(hunk, &theirs).is_some()) {
                        return Ok(true);
                    }
                }
                Err(Unanswered::NoSignal(_)) => return Ok(true),
                Err(Unanswered::Waits) => return Err(Unanswered::Waits),
            }
        }
        Ok(false)
    }

    /// The tasks of the same project that ended later, made a commit and weren't thrown away.
    fn later_tasks(
        &self,
        chat: &'a ChatFacts,
        task: &'a TaskFacts,
    ) -> Vec<(&'a ChatFacts, &'a TaskFacts)> {
        let facts = self.facts;
        facts
            .tasks()
            .filter(|(of, later)| {
                later.commit
                    && later.task != task.task
                    && later.ended >= task.ended
                    && !matches!(later.end, End::Discarded | End::ChatDeleted)
                    && of.project.is_some()
                    && of.project == chat.project
            })
            .collect()
    }

    fn chat_work(&mut self, chat: &ChatId) -> Rc<ChatWork> {
        let known = self.chats.entry(chat.clone());
        Rc::clone(known.or_insert_with(|| Rc::new(ChatWork::read(self.store, chat))))
    }

    /// The task's hunks without those in files the user kept, which never reached the folder (GE6).
    fn landed(&mut self, chat: &ChatFacts, task: &TaskFacts) -> Answer<Rc<[TaskHunk]>> {
        let hunks = self.hunks(chat, task)?;
        let of_chat = self.chat_work(&chat.chat);
        let kept = of_chat.tasks.get(&task.task).map(|work| &work.kept);
        let Some(kept) = kept.filter(|kept| !kept.is_empty()) else {
            return Ok(hunks);
        };
        let landed = hunks
            .iter()
            .filter(|hunk| !kept.contains(hunk.path.as_str()));
        Ok(landed.cloned().collect())
    }

    /// The task's own hunks, from its clone (G1, GE6).
    fn hunks(&mut self, chat: &ChatFacts, task: &TaskFacts) -> Answer<Rc<[TaskHunk]>> {
        if let Some(known) = self.changes.get(&task.task) {
            return known.clone().map_err(Unanswered::from);
        }
        let read = match self.read_hunks(chat, task) {
            Ok(hunks) => Ok(Rc::from(hunks)),
            Err(Unanswered::NoSignal(why)) => Err(why),
            Err(Unanswered::Waits) => return Err(Unanswered::Waits),
        };
        let lines = read.iter().flat_map(|hunks: &Rc<[TaskHunk]>| hunks.iter());
        let lines = lines.flat_map(|hunk| hunk.lines.removed.iter().chain(&hunk.lines.added));
        let bytes = lines
            .map(|line| line.len() + size_of::<Vec<u8>>())
            .sum::<usize>();
        if self.kept_bytes + bytes > KEPT_BYTES {
            self.changes.clear();
            self.kept_bytes = 0;
        }
        self.kept_bytes += bytes;
        self.changes.insert(task.task.clone(), read.clone());
        read.map_err(Unanswered::from)
    }

    fn read_hunks(&mut self, chat: &ChatFacts, task: &TaskFacts) -> Answer<Vec<TaskHunk>> {
        let of_chat = self.chat_work(&chat.chat);
        let work = of_chat.tasks.get(&task.task).ok_or(NoSignal::NoRecord)?;
        let commit = work.commit.as_ref().ok_or(NoSignal::NoRecord)?;
        let repo = git_dir(of_chat.clone.as_deref()).ok_or(NoSignal::CloneGone)?;
        let asked = History::Change {
            from: work.start.as_ref(),
            to: commit,
        };
        let answer = self.ask(&repo, &asked)?.ok_or(NoSignal::OddAnswer)?;
        let files = change(&answer).map_err(|_| NoSignal::OddAnswer)?;
        let paths = files.iter().map(|file| {
            let path = std::str::from_utf8(&file.path).ok()?;
            RepoPath::parse(path)
        });
        let paths: Option<Vec<RepoPath>> = paths.collect();
        let mut paths = paths.ok_or(NoSignal::OddAnswer)?;
        paths.retain(|path| !work.kept.contains(path.as_str()));
        if !paths.is_empty() && RepoPaths::new(paths).is_none() {
            return Err(NoSignal::TooManyPaths.into());
        }
        task_hunks(&files).ok_or_else(|| NoSignal::OddAnswer.into())
    }

    /// One question, within what is left of the run's time (GE2, GE12).
    fn ask(&self, repo: &Path, ask: &History<'_>) -> Answer<Option<Vec<u8>>> {
        let spent = self.clock.now().duration_since(self.started);
        let left = RUN_LIMIT.saturating_sub(spent.unwrap_or_default());
        if self.cancel.is_cancelled() || left.is_zero() {
            return Err(Unanswered::Waits);
        }
        let limit = left.min(READ_TIMEOUT);
        let answer = self.git.history(repo, ask, limit, self.cancel);
        answer.map_err(|error| match error {
            GitError::Cancelled => Unanswered::Waits,
            GitError::TimedOut if limit < READ_TIMEOUT => Unanswered::Waits,
            GitError::TimedOut => NoSignal::TimedOut.into(),
            GitError::NotFound | GitError::TooOld => NoSignal::GitMissing.into(),
            GitError::Guard {
                check: GuardCheck::Local,
                ..
            } => NoSignal::Refused.into(),
            _ => NoSignal::GitFailed.into(),
        })
    }

    /// OV3: a Keep asks about every message from then until the window closes or the task is brought back.
    fn ask_about_kept(&self, questions: &mut Questions) {
        for (chat, task) in self.facts.tasks() {
            let Some(closes) = self.asked_about(task) else {
                continue;
            };
            let Some(kept) = task.reviews.last().filter(|review| review.kept) else {
                continue;
            };
            let until = task.brought.iter().filter(|at| **at >= kept.at).min();
            let until = until.copied().unwrap_or(closes).min(closes);
            let said = chat.said().iter().filter(|message| {
                let at = message.at;
                at.is_some_and(|at| at >= kept.at && at < until)
            });
            let parts: Vec<(u64, u64)> = said.map(|message| (message.seq, message.seq)).collect();
            if !parts.is_empty() {
                questions.0.push(Open {
                    question: Question {
                        earlier: task.task.clone(),
                        later: None,
                        why: Why::Kept,
                    },
                    chat: chat.chat.clone(),
                    parts,
                    at: kept.at,
                });
            }
        }
    }

    /// OV1 and OV2, with G1 alone.
    fn ask_about_overlaps(&mut self, questions: &mut Questions) {
        for (chat, task) in self.facts.tasks() {
            let (Some(closes), true) = (self.asked_about(task), task.commit) else {
                continue;
            };
            let mut later = self.later_tasks(chat, task);
            later.retain(|(of, later)| later.ended < closes && !of.deleted);
            for (of, later) in later {
                let pair = self.landed(chat, task).and_then(|own| {
                    let theirs = self.hunks(of, later)?;
                    Ok(overlaps(&own, &theirs))
                });
                match pair {
                    Ok(true) => questions.0.push(Open {
                        question: Question {
                            earlier: task.task.clone(),
                            later: Some(later.task.clone()),
                            why: Why::Overlap,
                        },
                        chat: of.chat.clone(),
                        parts: vec![(later.first_seq, later.last_seq.unwrap_or(u64::MAX))],
                        at: task.ended,
                    }),
                    Ok(false) | Err(Unanswered::NoSignal(_)) => {}
                    Err(Unanswered::Waits) => return,
                }
            }
        }
    }

    /// The end of the task's window, when words could still correct it (CO3).
    fn asked_about(&self, task: &TaskFacts) -> Option<SystemTime> {
        let seen = self.standing.waiting.get(&task.task)?;
        let closed = matches!(task.end, End::Agent | End::User | End::Other);
        self.standing.closes(seen, self.clock).filter(|_| closed)
    }
}

/// A later task's hunks in the form a commit's have.
fn as_files(hunks: &[TaskHunk]) -> Vec<super::patch::FileChange<'_>> {
    let mut files: Vec<super::patch::FileChange<'_>> = Vec::new();
    for hunk in hunks {
        let path = hunk.path.as_str().as_bytes();
        let lines = super::patch::Hunk {
            removed: hunk.lines.removed.iter().map(Vec::as_slice).collect(),
            added: hunk.lines.added.iter().map(Vec::as_slice).collect(),
        };
        match files.iter_mut().find(|file| file.path == path) {
            Some(file) => file.hunks.push(lines),
            None => files.push(super::patch::FileChange {
                path: path.to_vec(),
                created: hunk.created,
                hunks: vec![lines],
            }),
        }
    }
    files
}

/// The folder's `.git`, when there is one.
fn git_dir(folder: Option<&Path>) -> Option<PathBuf> {
    let git_dir = folder?.join(".git");
    std::fs::symlink_metadata(&git_dir)
        .is_ok()
        .then_some(git_dir)
}

/// The one id in git's answer.
fn one_id(answer: &[u8]) -> Option<Oid> {
    Oid::parse(std::str::from_utf8(answer).ok()?.strip_suffix('\n')?)
}

/// Whole seconds since 1970, as git counts them.
fn seconds(at: SystemTime) -> u64 {
    let since = at.duration_since(SystemTime::UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs())
}
