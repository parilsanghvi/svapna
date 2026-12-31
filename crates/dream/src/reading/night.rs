//! One night's reading: every chat with something new, part by part, and then what went wrong in tasks read earlier (D4 RD, R3 to R6).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::slice;
use std::time::SystemTime;

use serde_json::{Map, Value, json};
use svapna_memory::{Date, RedactionValues};
use svapna_store::{ChatId, Clock, ProjectId, Store};

use super::ask::{self, Checks, Ended};
use super::chat::{Chat, Said, Task, request};
use super::check::{Checked, Observation};
use super::part::reach;
use super::prompt::{BLAME, INSTRUCTIONS, LOGIC};
use super::render::{Form, Input, Memories, Reading};
use crate::DreamError;
use crate::caller::{Caller, Stop};
use crate::change::Label;
use crate::labels::{
    ChatFacts, Evidence, Facts, Heard, Questions, Skipped, Words, active_days, after_tonight,
    day_of, provisional,
};
use crate::run::Trace;
use crate::state::{Blame, Days, LedgerState, SkippedPart};

/// In how many nights a part may fail before it is given up on (RD6).
const NIGHTS: usize = 3;

/// The most blame calls of a night (R5).
const BLAMES: usize = 10;

/// What the reading works with; all of it is of the moment the run began.
#[derive(Clone, Copy)]
pub struct Night<'a> {
    /// The chats' records.
    pub store: &'a Store,
    /// The calendar.
    pub clock: &'a (dyn Clock + 'a),
    /// The day on which the run's night began.
    pub day: &'a Date,
    /// The ledger.
    pub state: &'a LedgerState,
    /// The tasks and messages.
    pub facts: &'a Facts,
    /// What git shows.
    pub evidence: &'a Evidence,
    /// What git and the review cards ask.
    pub questions: &'a Questions,
    /// Each project's memories, with the user's.
    pub memories: &'a BTreeMap<ProjectId, Memories>,
    /// The secrets nothing may hold.
    pub values: &'a RedactionValues,
    /// Hides them in what is sent (IN8).
    pub redact: &'a Redact<'a>,
    /// Whether a path is on the project's default branch.
    pub exists: &'a (dyn Fn(&ProjectId, &str) -> bool + Send + Sync),
}

/// Finds the secrets of a text, each with what is shown in its place.
pub type Redact<'a> = dyn Fn(&str) -> Vec<(Range<usize>, String)> + Send + Sync + 'a;

/// What a night's reading gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read {
    /// Up to which message each chat is read or given up on.
    pub watermarks: BTreeMap<ChatId, u64>,
    /// The observations, in the order they were read.
    pub observations: Vec<Observation>,
    /// The user's words against a task's work; D2 decides which count.
    pub words: Vec<Words>,
    /// Why tasks went wrong, each with its chat.
    pub causes: BTreeMap<String, (ChatId, Blame)>,
    /// The parts that failed tonight.
    pub failed: BTreeMap<ChatId, SkippedPart>,
    /// The parts given up on tonight; the morning note names them.
    pub skipped: BTreeMap<ChatId, SkippedPart>,
    /// The projects with a chat that isn't read as far as it could be tonight.
    pub unread: BTreeSet<ProjectId>,
}

impl Read {
    /// Whether the rest of the chat was given up on tonight.
    fn skipped_whole(&self, chat: &ChatId) -> bool {
        self.skipped.get(chat).is_some_and(|part| part.to.is_none())
    }
}

/// A chat with something new, and how far it is read tonight.
struct Due<'a> {
    known: &'a ChatFacts,
    from: u64,
    to: u64,
    first: Option<SystemTime>,
}

impl Night<'_> {
    /// Reads what is due; with why it ended early, if it did.
    /// # Errors
    /// Dream state can't be read or written.
    pub async fn read(&self, caller: &mut Caller<'_>) -> Result<(Read, Option<Stop>), DreamError> {
        let mut work = Work {
            night: self,
            read: Read::default(),
            got_answer: false,
        };
        let due = work.due();
        let mut stop = None;
        for due in &due {
            stop = work.chat(caller, due).await?;
            if stop.is_some() {
                break;
            }
        }
        if stop.is_none() {
            stop = work.blames(caller).await?;
        }
        for due in &due {
            let to = work.read.watermarks.get(&due.known.chat);
            let is_read = to.is_some_and(|to| *to >= due.to);
            if !is_read && !self.is_gone(&due.known.chat) {
                work.read.unread.extend(due.known.project.clone());
            }
        }
        Ok((work.read, stop))
    }

    /// Where the user's words still wait to be read after `read`, by project and from which day on; none for a project or a day nobody can tell (D5 BE3).
    #[must_use]
    pub fn unheard(&self, read: &Read) -> Vec<(Option<ProjectId>, Option<Date>)> {
        let chats = self.facts.chats.iter();
        let chats = chats.filter(|chat| !chat.deleted && !read.skipped_whole(&chat.chat));
        let chats = chats.filter(|chat| !self.state.is_given_up(&chat.chat));
        let left = chats.filter_map(|known| {
            let earlier = self.state.watermarks.get(&known.chat);
            let mark = read.watermarks.get(&known.chat).max(earlier).copied();
            let mark = mark.unwrap_or_default();
            if self
                .store
                .last_seq(&known.chat)
                .is_ok_and(|last| last <= mark)
            {
                return None;
            }
            let Some(chat) = self.open(known) else {
                return (!self.is_gone(&known.chat)).then(|| (known.project.clone(), None));
            };
            let mut unread = chat.messages.iter().filter(|message| message.seq > mark);
            let first = unread.find(|message| matches!(message.said, Said::User(_)))?;
            let day = first.at.and_then(|at| day_of(self.clock, at));
            Some((Some(chat.project), day))
        });
        left.collect()
    }

    /// What the labels need of `read`, with what was given up on in earlier nights (D2 W5).
    #[must_use]
    pub fn heard(&self, read: &Read) -> Heard {
        let earlier = self.state.skipped.iter();
        let earlier = earlier.flat_map(|(chat, parts)| parts.iter().map(move |part| (chat, part)));
        let mut heard = Heard {
            watermarks: read.watermarks.clone(),
            words: read.words.clone(),
            ..Heard::default()
        };
        for (chat, part) in earlier.chain(&read.skipped) {
            let chat = chat.clone();
            match part.to {
                Some(to) => heard.skipped.push(Skipped {
                    chat,
                    from: part.from,
                    to,
                }),
                None => {
                    heard.given_up.insert(chat);
                }
            }
        }
        heard
    }

    /// The label of each task with a bad one, tonight's corrections counted in.
    pub(super) fn went_wrong(&self, read: &Read) -> BTreeMap<&str, Label> {
        let heard = self.heard(read);
        let after = after_tonight(self.state, self.facts, self.evidence, &heard, self.clock);
        let labels = self.facts.tasks().filter_map(|(_, task)| {
            let found = provisional(&after, self.facts, self.clock, &task.task)?;
            Some((&*task.task, found.label))
        });
        let is_bad = |label: &Label| {
            matches!(
                label,
                Label::PassedAfterRetry | Label::Corrected | Label::Failed
            )
        };
        labels.filter(|(_, label)| is_bad(label)).collect()
    }

    /// Whether the chat is deleted by now (R6); one that can't be looked at is taken as it was.
    fn is_gone(&self, chat: &ChatId) -> bool {
        match self.store.chat_origin(chat) {
            Ok(origin) => origin.is_none_or(|origin| origin.deleted),
            Err(_) => false,
        }
    }

    /// The chat; none when its files can't be read.
    fn open(&self, known: &ChatFacts) -> Option<Chat> {
        let records = (self.state, self.facts, self.evidence);
        match Chat::read(self.store, known, records, self.clock) {
            Ok(chat) => chat,
            Err(error) => {
                tracing::warn!(chat = %known.chat, %error, "a chat can't be read, so no dream reads it tonight");
                None
            }
        }
    }

    /// What `make` makes of the chat's texts; none without the project's memories (IN7).
    fn with_texts<T>(
        &self,
        chat: &Chat,
        (from, to): (u64, u64),
        make: impl FnOnce(&Reading<'_>) -> Option<T>,
    ) -> Option<T> {
        let questions = |from, to| self.questions.of(&chat.id, from, to);
        let asked = questions(from, to).into_iter();
        let earlier: BTreeSet<String> = asked.map(|question| question.earlier).collect();
        let requests = earlier.into_iter().filter_map(|task| {
            let (known, _) = self.facts.find(&task)?;
            let text = if known.chat == chat.id {
                request(chat, &task)
            } else {
                request(&self.open(known)?, &task)
            };
            Some((task, text?))
        });
        let requests: BTreeMap<String, String> = requests.collect();
        let memories = self.memories.get(&chat.project)?;
        let redact = |text: &str| (self.redact)(text);
        make(&Reading::new(chat, memories, &questions, &requests, &redact).ok()?)
    }

    /// The two texts of the first part from `from` on, of at most what is left up to `to`.
    fn texts(&self, chat: &Chat, from: u64, to: u64) -> Option<[Input; 2]> {
        self.with_texts(chat, (from, to), |reading| {
            let parts = reading.parts(from, to, INSTRUCTIONS.len());
            let part = parts.first()?;
            Some([Form::Whole, Form::Typed].map(|form| reading.render(part, form)))
        })
    }

    /// R3: the task that a "that's wrong" is about: its own once the agent has said it was done (D2 CO4), else the one before it, if the agent hasn't spoken in between.
    fn spoken_of(&self, chat: &Chat, message: u64) -> Option<String> {
        let own = chat.task_at(message).filter(|task| {
            let known = self.facts.find(&task.id);
            known.is_some_and(|(_, facts)| facts.said_done.iter().any(|said| *said < message))
        });
        let before = || {
            let ended = |task: &&Task| task.last.is_some_and(|last| last < message);
            let last = chat.tasks.iter().rfind(ended);
            last.filter(|task| chat.is_about(task, message))
        };
        own.or_else(before).map(|task| task.id.clone())
    }
}

/// A night's reading under way.
struct Work<'n, 'a> {
    night: &'n Night<'a>,
    read: Read,
    /// Whether the provider has answered anything in this run, so that a refusal is about one part (RD6).
    got_answer: bool,
}

impl<'n> Work<'n, '_> {
    /// RD1: the chats with something to read tonight, the one with the oldest unread message first.
    fn due(&mut self) -> Vec<Due<'n>> {
        let night = self.night;
        let active = active_days(night.state, night.facts, night.clock);
        let none = Days::default();
        let mut due = Vec::new();
        let chats = night.facts.chats.iter();
        for known in chats.filter(|chat| !chat.deleted && !night.state.is_given_up(&chat.chat)) {
            let read = night.state.watermarks.get(&known.chat).copied();
            let read = read.unwrap_or_default();
            if night
                .store
                .last_seq(&known.chat)
                .is_ok_and(|last| last <= read)
            {
                continue;
            }
            let Some(chat) = night.open(known) else {
                if !night.is_gone(&known.chat) {
                    self.note_failure(&known.chat, (read + 1, None));
                    self.read.unread.extend(known.project.clone());
                }
                continue;
            };
            let days = active.get(&chat.project).unwrap_or(&none);
            let Some(to) = reach(&chat, read, &days.0, night.clock) else {
                continue;
            };
            let mut unread = chat.messages.iter().filter(|message| message.seq > read);
            due.push(Due {
                known,
                from: read + 1,
                to,
                first: unread.next().and_then(|message| message.at),
            });
        }
        due.sort_by(|a, b| (a.first, &a.known.chat).cmp(&(b.first, &b.known.chat)));
        due
    }

    /// Reads one chat up to the first part that fails (RD5).
    async fn chat(
        &mut self,
        caller: &mut Caller<'_>,
        due: &Due<'_>,
    ) -> Result<Option<Stop>, DreamError> {
        let night = self.night;
        let Some(chat) = night.open(due.known) else {
            return Ok(None);
        };
        let exists = |path: &str| (night.exists)(&chat.project, path);
        let is_gone = || night.is_gone(&chat.id);
        let checks = Checks {
            chat: &chat,
            values: night.values,
            exists: &exists,
            is_gone: &is_gone,
        };
        let mut from = due.from;
        while from <= due.to {
            let known = night.state.failed.get(&chat.id);
            let known = known.filter(|part| part.is_same(from, Some(due.to)));
            if known.is_some_and(|part| part.nights.0.contains(night.day)) {
                return Ok(None);
            }
            let key = format!("f:{}:{from}:{LOGIC}", chat.id);
            if let Some(line) = caller.run().stored(Trace::Observations, &key)? {
                let to = line.get("to").and_then(Value::as_u64);
                self.note_failure(&chat.id, (from, Some(to.unwrap_or(due.to))));
                return Ok(None);
            }
            // A part that failed before keeps its end, however much was said since.
            let to = known.and_then(|part| part.to);
            let to = to.map_or(due.to, |to| to.min(due.to));
            let Some([whole, typed]) = night.texts(&chat, from, to) else {
                return Ok(None);
            };
            let to = *whole.part().end();
            let end = if whole.is_empty() {
                to
            } else {
                match ask::part(caller, [&whole, &typed], &checks).await? {
                    Ended::Good(kept) => {
                        self.got_answer = true;
                        let Some(end) = self.take(&chat, kept) else {
                            // An answer another svapna stored in another form says nothing, so another night reads the part.
                            self.fail(caller, &chat.id, (from, to), &key)?;
                            return Ok(None);
                        };
                        end
                    }
                    ended @ (Ended::Failed | Ended::Refused) => {
                        if let Some(stop) = self.is_part(caller, &ended).await? {
                            return Ok(Some(stop));
                        }
                        self.fail(caller, &chat.id, (from, to), &key)?;
                        return Ok(None);
                    }
                    Ended::Gone => {
                        self.read.forget(&chat.id);
                        return Ok(None);
                    }
                    Ended::Stop(stop) => return Ok(Some(stop)),
                }
            };
            self.read.watermarks.insert(chat.id.clone(), end);
            from = end + 1;
        }
        Ok(None)
    }

    /// Why a question that gave nothing isn't the part's fault, if it isn't: a refusal counts only once the provider has answered something, a probe if need be (RD6).
    async fn is_part<T>(
        &mut self,
        caller: &mut Caller<'_>,
        ended: &Ended<T>,
    ) -> Result<Option<Stop>, DreamError> {
        if matches!(ended, Ended::Refused) && !self.got_answer {
            match ask::probe(caller).await? {
                Ended::Good(()) => {}
                Ended::Stop(stop) => return Ok(Some(stop)),
                Ended::Failed | Ended::Refused | Ended::Gone => return Ok(Some(Stop::Retry)),
            }
        }
        self.got_answer = true;
        Ok(None)
    }

    /// RD6: the part failed tonight, also for a run that goes on after a restart.
    fn fail(
        &mut self,
        caller: &Caller<'_>,
        chat: &ChatId,
        (from, to): (u64, u64),
        key: &str,
    ) -> Result<(), DreamError> {
        let mut fields = Map::new();
        fields.insert("day".to_owned(), json!(self.night.day.as_str()));
        fields.insert("to".to_owned(), json!(to));
        let chats = slice::from_ref(chat);
        caller
            .run()
            .append(Trace::Observations, key, chats, fields)?;
        self.note_failure(chat, (from, Some(to)));
        Ok(())
    }

    /// Counts the night, unless the ledger has it, and gives the part up with the third.
    fn note_failure(&mut self, chat: &ChatId, (from, to): (u64, Option<u64>)) {
        let known = self.night.state.failed.get(chat);
        let known = known.filter(|part| part.is_same(from, to));
        let nights = known.map_or(0, |part| part.nights.0.len());
        if known.is_some_and(|part| part.nights.0.contains(self.night.day)) {
            return;
        }
        let part = SkippedPart { from, to };
        tracing::info!(%chat, from, nights = nights + 1, "a part of a chat couldn't be read tonight");
        self.read.failed.insert(chat.clone(), part);
        if nights + 1 >= NIGHTS {
            self.read.skipped.insert(chat.clone(), part);
            if let Some(to) = to {
                self.read.watermarks.insert(chat.clone(), to);
            }
        }
    }

    /// Takes a part's stored answer apart; with the message it went up to, which counts for one from before a restart.
    fn take(&mut self, chat: &Chat, mut kept: Map<String, Value>) -> Option<u64> {
        let to = kept.remove("to")?.as_u64()?;
        let checked: Checked = serde_json::from_value(Value::Object(kept)).ok()?;
        let read = &mut self.read;
        let mut say = |task: String, message: u64| {
            let words = Words {
                task,
                chat: chat.id.clone(),
                message,
            };
            if !read.words.contains(&words) {
                read.words.push(words);
            }
        };
        for answered in checked.answers {
            let typed = answered.heard.filter(|heard| heard.is_typed());
            if let Some(heard) = typed.filter(|_| answered.corrects) {
                say(answered.earlier, heard.message);
            }
        }
        for suspect in &checked.suspects {
            let heard = suspect.heard;
            if suspect.said_wrong
                && heard.is_users()
                && heard.says_something
                && let Some(task) = self.night.spoken_of(chat, heard.message)
            {
                say(task, heard.message);
            }
        }
        for suspect in checked.suspects {
            if let Some(cause) = suspect.cause {
                let node = suspect.memory;
                let blame = Blame { cause, node };
                let known = read.causes.entry(suspect.task);
                known.or_insert_with(|| (chat.id.clone(), blame));
            }
        }
        read.observations.extend(checked.observations);
        Some(to)
    }

    /// R5: one more question about each task that turned out wrong after it was read, the oldest first.
    async fn blames(&mut self, caller: &mut Caller<'_>) -> Result<Option<Stop>, DreamError> {
        let night = self.night;
        let labels = night.went_wrong(&self.read);
        let is_open = |task: &str| {
            labels.get(task) == Some(&Label::Corrected)
                && !night.state.labels.contains_key(task)
                && !night.state.causes.contains_key(task)
                && !self.read.causes.contains_key(task)
        };
        let tasks = night.facts.tasks().filter(|(chat, task)| {
            let read = night.state.watermarks.contains_key(&chat.chat);
            read && !chat.deleted && is_open(&task.task)
        });
        let mut wrong: Vec<_> = tasks.collect();
        wrong.sort_by_key(|(_, task)| (task.ended, &task.task));
        let mut asked = 0;
        for (known, task) in wrong {
            if asked == BLAMES {
                break;
            }
            let Some(chat) = night.open(known) else {
                continue;
            };
            let read = night.state.watermarks.get(&chat.id).copied();
            let read = read.unwrap_or_default();
            let mut own = chat.tasks.iter();
            let own = own.find(|own| own.id == task.task);
            // One that isn't read yet gets its cause with its part.
            let own = own.filter(|own| own.last.is_some_and(|last| last <= read));
            let Some(own) = own.filter(|own| own.memories().next().is_some()) else {
                continue;
            };
            asked += 1;
            if let Some(stop) = self.blame(caller, &chat, own).await? {
                return Ok(Some(stop));
            }
        }
        Ok(None)
    }

    async fn blame(
        &mut self,
        caller: &mut Caller<'_>,
        chat: &Chat,
        task: &Task,
    ) -> Result<Option<Stop>, DreamError> {
        let night = self.night;
        let mut words = self.read.words.iter();
        let later = words.find(|words| words.task == task.id && words.chat == chat.id);
        let later = later.map(|words| words.message);
        let own = (task.first, task.last.unwrap_or(task.first));
        let input = night.with_texts(chat, own, |reading| {
            // The last piece of a long task holds its facts line.
            let part = reading.parts(own.0, own.1, BLAME.len()).pop()?;
            Some(reading.render_with(&part, later))
        });
        let Some(input) = input else {
            return Ok(None);
        };
        let is_gone = || night.is_gone(&chat.id);
        let checks = Checks {
            chat,
            values: night.values,
            exists: &|_| false,
            is_gone: &is_gone,
        };
        let blame = match ask::blame(caller, &input, (task, later), &checks).await? {
            Ended::Good(blame) => {
                self.got_answer = true;
                blame
            }
            ended @ (Ended::Failed | Ended::Refused) => {
                if let Some(stop) = self.is_part(caller, &ended).await? {
                    return Ok(Some(stop));
                }
                ask::no_blame(caller, &chat.id, &task.id)?
            }
            Ended::Gone => {
                self.read.forget(&chat.id);
                return Ok(None);
            }
            Ended::Stop(stop) => return Ok(Some(stop)),
        };
        let cause = (chat.id.clone(), blame);
        self.read.causes.insert(task.id.clone(), cause);
        Ok(None)
    }
}

impl Read {
    /// Drops everything of a chat that is gone (R6).
    pub(super) fn forget(&mut self, chat: &ChatId) {
        self.watermarks.remove(chat);
        self.failed.remove(chat);
        self.skipped.remove(chat);
        self.words.retain(|words| words.chat != *chat);
        self.causes.retain(|_, (of, _)| of != chat);
        let rests_on = |one: &Observation| one.citations.iter().any(|cited| cited.chat == *chat);
        self.observations.retain(|one| !rests_on(one));
    }
}
