//! From records, evidence and words to the night's events (D2 W3 to W6, CO, E).

use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

use svapna_memory::Date;
use svapna_store::{ChatId, Clock, ProjectId, rfc3339_utc};

use super::facts::{ChatFacts, End, Facts, Reading, TaskFacts, UserMessage};
use super::label::{Outcome, label, without_reward};
use super::numbers::UNREAD_DAYS;
use super::window::{after, closes_on, day_of, end_of, is_over};
use crate::change::{Change, CorrectedBy, Event, Label};
use crate::scores::Final;
use crate::state::{Days, LedgerState, SeenTask};

/// What this night's look into git found (GE).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Evidence {
    /// When each task was looked at, whether or not anything could be seen (W4).
    pub looked: BTreeMap<String, SystemTime>,
    /// The tasks whose work a commit undid.
    pub undone: Vec<(String, CorrectedBy)>,
}

/// The user's words about a task, checked by Stage A (CO3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// The task they say was wrong.
    pub task: String,
    /// The chat they are in.
    pub chat: ChatId,
    /// The message's `seq`.
    pub message: u64,
}

/// A part of a chat that Stage A gave up on (W5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// The chat.
    pub chat: ChatId,
    /// Its first `seq`.
    pub from: u64,
    /// Its last `seq`.
    pub to: u64,
}

/// What this night's reading gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Heard {
    /// Up to which message each chat is read by this run.
    pub watermarks: BTreeMap<ChatId, u64>,
    /// The corrections in the user's words.
    pub words: Vec<Words>,
    /// The parts nobody could read, of this night and earlier ones.
    pub skipped: Vec<Skipped>,
    /// The chats whose files couldn't be read and that nobody will read any more, of this night and earlier ones (D4 RD6).
    pub given_up: BTreeSet<ChatId>,
}

/// A label as it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Provisional {
    /// The label.
    pub label: Label,
    /// Whether it can no longer change (W6).
    pub is_final: bool,
}

/// The `seen`, `day`, `gone`, `correction` and `label` events that `facts` allow, for a run's `build` (E1).
#[must_use]
pub fn finalize(
    state: &LedgerState,
    facts: &Facts,
    evidence: &Evidence,
    heard: &Heard,
    clock: &dyn Clock,
) -> Vec<Change> {
    with_finals(state, facts, evidence, heard, clock).0
}

/// As [`finalize`], with what the scores ask of each label (D7 I, D8 RE1).
#[must_use]
pub fn with_finals(
    state: &LedgerState,
    facts: &Facts,
    evidence: &Evidence,
    heard: &Heard,
    clock: &dyn Clock,
) -> (Vec<Change>, Vec<Final>) {
    let work = worked_out(state, facts, evidence, heard, clock);
    work.report();
    let events = work.events.into_iter().map(Change::of).collect();
    (events, work.finals)
}

/// The ledger as it will stand once this night's labels are in it, for steps before the commit.
pub(crate) fn after_tonight(
    state: &LedgerState,
    facts: &Facts,
    evidence: &Evidence,
    heard: &Heard,
    clock: &dyn Clock,
) -> LedgerState {
    let work = worked_out(state, facts, evidence, heard, clock);
    let at = rfc3339_utc(facts.read_at);
    let mut after = state.clone();
    for event in work.events {
        let key = event.own_key().unwrap_or_default();
        after.add(&key, event, &at);
    }
    after
}

/// The days on which each project was worked on, with those that this night's facts add (W3).
#[must_use]
pub fn active_days(
    state: &LedgerState,
    facts: &Facts,
    clock: &dyn Clock,
) -> BTreeMap<ProjectId, Days> {
    Standing::new(state, facts, clock).days
}

fn worked_out<'a>(
    state: &'a LedgerState,
    facts: &'a Facts,
    evidence: &'a Evidence,
    heard: &'a Heard,
    clock: &'a dyn Clock,
) -> Work<'a> {
    let mut events = Vec::new();
    let standing = Standing::with(state, facts, clock, &mut events);
    let mut work = Work {
        state,
        facts,
        evidence,
        heard,
        clock,
        standing,
        events,
        finals: Vec::new(),
    };
    work.forget();
    work.correct();
    work.settle();
    work
}

/// The task's label as it stands; none for a task nobody knows (W6).
#[must_use]
pub fn provisional(
    state: &LedgerState,
    facts: &Facts,
    clock: &dyn Clock,
    task: &str,
) -> Option<Provisional> {
    if let Some(found) = state.labels.get(task) {
        return Some(Provisional {
            label: found.label,
            is_final: true,
        });
    }
    let (chat, records) = facts.find(task)?;
    let seen = state.tasks.get(task);
    let ended = match seen {
        Some(seen) => seen.ended.clone(),
        None => day_of(clock, records.ended)?,
    };
    let corrections = seen.map(|seen| seen.corrections.clone());
    let none = Days::default();
    let days = chat.project.as_ref().and_then(|p| state.days.get(p));
    let closes = end_of(clock, &closes_on(&ended, &days.unwrap_or(&none).0))?;
    let outcome = label(records, &corrections.unwrap_or_default(), closes);
    Some(Provisional {
        label: outcome.label,
        is_final: false,
    })
}

impl Facts {
    /// An ended task and its chat.
    pub(crate) fn find(&self, task: &str) -> Option<(&ChatFacts, &TaskFacts)> {
        self.tasks().find(|(_, facts)| facts.task == task)
    }

    pub(crate) fn tasks(&self) -> impl Iterator<Item = (&ChatFacts, &TaskFacts)> {
        self.chats.iter().flat_map(|chat| {
            let tasks = chat.tasks.iter().flatten();
            tasks.map(move |task| (chat, task))
        })
    }
}

/// The tasks that wait for a label and the days worked on, once this night's facts are counted in.
pub(super) struct Standing {
    /// The seen tasks without a label.
    pub(super) waiting: BTreeMap<String, SeenTask>,
    days: BTreeMap<ProjectId, Days>,
}

impl Standing {
    pub(super) fn new(state: &LedgerState, facts: &Facts, clock: &dyn Clock) -> Self {
        Self::with(state, facts, clock, &mut Vec::new())
    }

    fn with(
        state: &LedgerState,
        facts: &Facts,
        clock: &dyn Clock,
        events: &mut Vec<Event>,
    ) -> Self {
        let mut standing = Self {
            waiting: state.tasks.clone(),
            days: state.days.clone(),
        };
        standing.see(state, facts, clock, events);
        standing.end_days(state, facts, clock, events);
        standing
    }

    /// The day at whose end the task's window closes, as far as the days are known.
    pub(super) fn closing_day(&self, seen: &SeenTask) -> Date {
        let none = Days::default();
        let days = self.days.get(&seen.project).unwrap_or(&none);
        closes_on(&seen.ended, &days.0)
    }

    /// The moment the task's window closes.
    pub(super) fn closes(&self, seen: &SeenTask, clock: &dyn Clock) -> Option<SystemTime> {
        end_of(clock, &self.closing_day(seen))
    }

    /// R4: the day each new task ended, only from a chat that could be read whole (R3).
    fn see(
        &mut self,
        state: &LedgerState,
        facts: &Facts,
        clock: &dyn Clock,
        events: &mut Vec<Event>,
    ) {
        for (chat, task) in facts.tasks() {
            let known =
                self.waiting.contains_key(&task.task) || state.labels.contains_key(&task.task);
            let (Some(project), true, false) = (&chat.project, chat.whole(), known) else {
                continue;
            };
            let Some(ended) = day_of(clock, task.ended) else {
                continue;
            };
            self.waiting.insert(
                task.task.clone(),
                SeenTask {
                    project: project.clone(),
                    started: task.started.clone(),
                    ended: ended.clone(),
                    corrections: BTreeSet::new(),
                },
            );
            events.push(Event::Seen {
                project: project.clone(),
                task: task.task.clone(),
                started: task.started.clone(),
                ended,
            });
        }
    }

    /// W1, W3: the days that are over, only from tasks whose records are here.
    fn end_days(
        &mut self,
        state: &LedgerState,
        facts: &Facts,
        clock: &dyn Clock,
        events: &mut Vec<Event>,
    ) {
        for (chat, task) in facts.tasks() {
            let counts = matches!(
                task.end,
                End::Agent | End::User | End::Abandoned | End::Discarded
            );
            let (Some(project), true) = (&chat.project, counts) else {
                continue;
            };
            let waiting = self.waiting.get(&task.task).map(|seen| &seen.ended);
            let labelled = state.labels.get(&task.task).map(|found| &found.ended);
            let Some(day) = waiting.or(labelled) else {
                continue;
            };
            let days = self.days.entry(project.clone()).or_default();
            if !days.0.contains(day) && is_over(clock, day, facts.read_at) {
                days.0.insert(day.clone());
                events.push(Event::Day {
                    project: project.clone(),
                    day: day.clone(),
                });
            }
        }
    }
}

/// Whether W4's further days after a window that closed on `day` are over too.
pub(super) fn has_waited(clock: &dyn Clock, day: &Date, now: SystemTime) -> bool {
    is_over(clock, &after(day, UNREAD_DAYS), now)
}

struct Work<'a> {
    state: &'a LedgerState,
    facts: &'a Facts,
    evidence: &'a Evidence,
    heard: &'a Heard,
    clock: &'a dyn Clock,
    standing: Standing,
    events: Vec<Event>,
    finals: Vec<Final>,
}

impl Work<'_> {
    /// E2: the tasks whose records are gone, once every chat's records of their project could be read.
    fn forget(&mut self) {
        let unread = self.facts.chats.iter().filter(|chat| chat.tasks.is_none());
        let unread: Vec<_> = unread.map(|chat| chat.project.as_ref()).collect();
        // Nobody knows whose the records of a chat without a project are.
        let may_be_unread = |project| unread.iter().any(|of| of.is_none_or(|of| of == project));
        let waiting = self.standing.waiting.iter();
        let gone = waiting.filter(|(task, seen)| {
            self.facts.find(task).is_none() && !may_be_unread(&seen.project)
        });
        let gone: Vec<String> = gone.map(|(task, _)| task.clone()).collect();
        for task in gone {
            self.standing.waiting.remove(&task);
            self.events.push(Event::Gone { task });
        }
    }

    /// CO1 to CO4: what git and the user's words say of the tasks that still wait.
    fn correct(&mut self) {
        for (task, by) in &self.evidence.undone {
            if let Some((chat, _)) = self.facts.find(task) {
                self.record(task, *by, &chat.chat, None);
            }
        }
        for words in &self.heard.words {
            if self.is_correction(words) == Some(true) {
                let message = Some(words.message);
                self.record(&words.task, CorrectedBy::Words, &words.chat, message);
            }
        }
    }

    fn record(&mut self, task: &str, by: CorrectedBy, chat: &ChatId, message: Option<u64>) {
        let Some(seen) = self.standing.waiting.get_mut(task) else {
            return;
        };
        if seen.corrections.insert(by) {
            self.events.push(Event::Correction {
                project: seen.project.clone(),
                chat: chat.clone(),
                task: task.to_owned(),
                by,
                message,
            });
        }
    }

    /// CO3 and CO4.
    fn is_correction(&self, words: &Words) -> Option<bool> {
        let seen = self.standing.waiting.get(&words.task)?;
        let (own, task) = self.facts.find(&words.task)?;
        let chat = self.facts.chats.iter().find(|c| c.chat == words.chat)?;
        let message = chat.said().iter().find(|m| m.seq == words.message)?;
        let at = message.at?;
        let closed = matches!(task.end, End::Agent | End::User | End::Other);
        let late = if own.chat == chat.chat {
            is_after(task, message) || task.said_done.iter().any(|said| *said < message.seq)
        } else {
            at >= task.ended
        };
        let in_time = at < self.standing.closes(seen, self.clock)?;
        Some(closed && late && in_time && chat.project.as_ref() == Some(&seen.project))
    }

    /// W4 to W6.
    fn settle(&mut self) {
        for (chat, task) in self.facts.tasks() {
            let Some(seen) = self.standing.waiting.get(&task.task) else {
                continue;
            };
            let Some((outcome, is_unread)) = self.final_outcome(chat, task, seen) else {
                continue;
            };
            let is_certain = matches!(
                outcome.label,
                Label::Corrected | Label::Abandoned | Label::Discarded
            );
            self.finals.push(Final {
                task: task.task.clone(),
                closed: self.standing.closing_day(seen),
                label: outcome.label,
                weakened: outcome.weakened,
                unread: is_unread && !is_certain,
            });
            let event = Event::Label {
                project: seen.project.clone(),
                chat: chat.chat.clone(),
                task: task.task.clone(),
                label: outcome.label,
                ended: seen.ended.clone(),
                failed_runs: outcome.failed_runs,
                weakened: outcome.weakened,
                failed_commands: task.failed_commands,
            };
            self.events.push(event);
            self.standing.waiting.remove(&task.task);
        }
    }

    /// The label for good, once every condition of W4 holds, with whether something the user said may be unread (W5).
    fn final_outcome(
        &self,
        chat: &ChatFacts,
        task: &TaskFacts,
        seen: &SeenTask,
    ) -> Option<(Outcome, bool)> {
        let now = self.facts.read_at;
        let day = self.standing.closing_day(seen);
        let closes = end_of(self.clock, &day).filter(|closes| *closes <= now)?;
        let waited = has_waited(self.clock, &day, now);
        let unheard = match &chat.messages {
            _ if chat.deleted || self.heard.given_up.contains(&chat.chat) => true,
            Reading::Read(_) if self.is_heard(chat, closes) => false,
            Reading::NotRead | Reading::Unreadable if waited => true,
            _ => return None,
        };
        let others_heard = self
            .others(chat, seen)
            .filter(|other| !self.heard.given_up.contains(&other.chat))
            .all(|other| other.whole() && self.is_heard(other, closes));
        if !others_heard && !waited {
            return None;
        }
        // GE1's tasks: a commit that reached the user's folder needs a look made after the window closed.
        if task.commit && !task.brought.is_empty() {
            self.evidence
                .looked
                .get(&task.task)
                .filter(|at| **at >= closes)?;
        }
        let mut outcome = label(task, &seen.corrections, closes);
        let is_unread = unheard || self.skipped_words(chat, task, seen, closes);
        if is_unread {
            outcome.label = without_reward(outcome.label);
        }
        Some((outcome, is_unread))
    }

    /// The other existing chats of the task's project, and those nobody can place.
    fn others(&self, own: &ChatFacts, seen: &SeenTask) -> impl Iterator<Item = &ChatFacts> {
        self.facts.chats.iter().filter(move |chat| {
            chat.chat != own.chat
                && !chat.deleted
                && chat.project.as_ref().is_none_or(|p| *p == seen.project)
        })
    }

    /// Whether every message from before `closes` is read, this run's reading included.
    fn is_heard(&self, chat: &ChatFacts, closes: SystemTime) -> bool {
        let earlier = self.state.watermarks.get(&chat.chat);
        let mark = self
            .heard
            .watermarks
            .get(&chat.chat)
            .max(earlier)
            .copied()
            .unwrap_or(0);
        chat.said()
            .iter()
            .filter(|message| is_before(message, closes))
            .all(|message| message.seq <= mark)
    }

    /// W5: whether Stage A gave up on a message from inside the task or its window.
    fn skipped_words(
        &self,
        own: &ChatFacts,
        task: &TaskFacts,
        seen: &SeenTask,
        closes: SystemTime,
    ) -> bool {
        let given_up = |chat: &ChatFacts, message: &UserMessage| {
            self.heard
                .skipped
                .iter()
                .any(|part| part.chat == chat.chat && (part.from..=part.to).contains(&message.seq))
        };
        let in_own = own
            .said()
            .iter()
            .filter(|message| message.seq >= task.first_seq && is_before(message, closes))
            .any(|message| given_up(own, message));
        in_own
            || self.others(own, seen).any(|chat| {
                chat.said()
                    .iter()
                    .filter(|message| message.at.is_none_or(|at| at >= task.ended))
                    .filter(|message| is_before(message, closes))
                    .any(|message| given_up(chat, message))
            })
    }

    /// One line for the run, with counts only (I).
    fn report(&self) {
        let mut labels = BTreeMap::<Label, u32>::new();
        let mut corrections = BTreeMap::<CorrectedBy, u32>::new();
        for event in &self.events {
            match event {
                Event::Label { label, .. } => *labels.entry(*label).or_default() += 1,
                Event::Correction { by, .. } => *corrections.entry(*by).or_default() += 1,
                _ => {}
            }
        }
        tracing::info!(
            waiting = self.standing.waiting.len(),
            ?labels,
            ?corrections,
            "the night's task labels"
        );
    }
}

/// Whether the message came after the task ended, in the task's own chat.
fn is_after(task: &TaskFacts, message: &UserMessage) -> bool {
    match task.last_seq {
        Some(last) => message.seq > last,
        None => message.at.is_some_and(|at| at >= task.ended),
    }
}

/// Whether the message counts as sent before `closes`; one without a time does.
fn is_before(message: &UserMessage, closes: SystemTime) -> bool {
    message.at.is_none_or(|at| at < closes)
}
