//! What the tasks that still matter had of memory, read from their own records (V2.5 D7 PT, DY, FA3).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};
use svapna_memory::{Date, NodeId};
use svapna_store::{ChatId, Clock, Store};

use super::facts::{TaskUse, Used};
use super::numbers::LAST_DAYS;
use crate::change::BenchState;
use crate::helping::Start;
use crate::labels::{ChatFacts, Facts, day_number, day_of};
use crate::reading::{Task, add_said, opened};
use crate::state::LedgerState;

/// Whose tasks are read besides those that wait for their label.
#[derive(Debug, Clone, Copy)]
pub struct Wanted<'a> {
    /// The tasks whose cause was found tonight, long after their label.
    pub late: &'a BTreeSet<String>,
    /// The chats that something was read of tonight.
    pub chats: &'a BTreeSet<ChatId>,
    /// The day of the night.
    pub today: &'a Date,
}

/// What the tasks had.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Had {
    /// The ended tasks, by id.
    pub tasks: BTreeMap<String, TaskUse>,
    /// When each task started, open ones too, RFC 3339 in UTC.
    pub started: BTreeMap<String, String>,
    /// What tasks that are still open have declared; read only when a memory's last days are over.
    pub open: BTreeSet<NodeId>,
    /// What the records of the tasks without a label say of how they started (D8 RE1).
    pub starts: BTreeMap<String, Start>,
}

/// Reads the tasks' records. Blocking.
#[must_use]
pub fn read(
    store: &Store,
    clock: &dyn Clock,
    (state, facts): (&LedgerState, &Facts),
    wanted: Wanted<'_>,
) -> Had {
    let mut reads = Reads {
        store,
        clock,
        state,
        wanted,
        due: due(state, wanted.today),
        had: Had::default(),
    };
    for chat in &facts.chats {
        reads.chat(chat);
    }
    reads.had
}

/// The memories whose 30 days on the bench may be over, since as many days have passed (FA3).
fn due(state: &LedgerState, today: &Date) -> BTreeSet<NodeId> {
    let is_due = |from: &Date| day_number(today).saturating_sub(day_number(from)) >= LAST_DAYS;
    let nodes = state.nodes.iter().filter(|(_, node)| {
        let bench = node.bench.as_ref();
        bench.is_some_and(|bench| bench.state == BenchState::Deletion && is_due(&bench.from))
    });
    nodes.map(|(id, _)| id.clone()).collect()
}

struct Reads<'a> {
    store: &'a Store,
    clock: &'a dyn Clock,
    state: &'a LedgerState,
    wanted: Wanted<'a>,
    due: BTreeSet<NodeId>,
    had: Had,
}

impl Reads<'_> {
    fn is_wanted(&self, task: &str) -> bool {
        !self.state.labels.contains_key(task) || self.wanted.late.contains(task)
    }

    fn chat(&mut self, chat: &ChatFacts) {
        let ended = chat.tasks.iter().flatten();
        let is_wanted = ended.map(|one| &one.task).any(|task| self.is_wanted(task));
        let is_read = self.wanted.chats.contains(&chat.chat);
        if !is_wanted && !is_read && self.due.is_empty() {
            return;
        }
        let records = self.store.read_tasks(&chat.chat);
        let records = records.inspect_err(|error| {
            tracing::warn!(chat = %chat.chat, %error, "a chat's tasks can't be read for the scores");
        });
        let records = records.ok().filter(|_| chat.tasks.is_some());
        let tasks = records.as_deref().and_then(opened);
        let (Some(records), Some(mut tasks)) = (records, tasks) else {
            self.nobody_knows(chat);
            return;
        };
        let waits = chat.tasks.iter().flatten();
        for own in waits.filter(|own| !self.state.labels.contains_key(&own.task)) {
            let task = tasks.iter().find(|task| task.id == own.task);
            if let Some(start) = task.and_then(|task| Start::of(&records, task)) {
                self.had.starts.insert(own.task.clone(), start);
            }
        }
        let has_end = |task: &Task| records.iter().any(|record| is_end(record, &task.id));
        let is_silent = |task: &Task| {
            let mut own = records.iter().filter(|record| is_of(record, &task.id));
            !own.any(|record| kind(record) == Some("finished"))
                && if has_end(task) {
                    self.is_wanted(&task.id)
                } else {
                    !self.due.is_empty()
                }
        };
        if !chat.deleted && tasks.iter().any(is_silent) {
            let said = add_said(self.store, chat, &mut tasks);
            if let Err(error) = said {
                tracing::warn!(chat = %chat.chat, %error, "a chat can't be read for the scores");
                self.nobody_knows(chat);
            }
        }
        for task in &tasks {
            let mut own = records.iter().filter(|record| is_of(record, &task.id));
            let start = own.find(|record| kind(record).is_none());
            let started = start.and_then(|start| start.get("startedAt")?.as_str());
            if let Some(started) = started {
                let started = started.to_owned();
                self.had.started.insert(task.id.clone(), started);
            }
            if !has_end(task) {
                self.had.open.extend(task.declared.iter().cloned());
            }
        }
        self.ended(chat, &tasks);
    }

    /// A chat that can't be read may hold an open task that uses one of them, so tonight none is deleted; one that nobody will read any more holds nothing up.
    fn nobody_knows(&mut self, chat: &ChatFacts) {
        if !chat.deleted && !self.state.is_given_up(&chat.chat) {
            self.had.open.extend(self.due.iter().cloned());
        }
    }

    fn ended(&mut self, chat: &ChatFacts, tasks: &[Task]) {
        let Some(project) = &chat.project else {
            return;
        };
        for own in chat.tasks.iter().flatten() {
            let task = tasks.iter().find(|task| task.id == own.task);
            let Some(task) = task.filter(|_| self.is_wanted(&own.task)) else {
                continue;
            };
            let seen = self.state.tasks.get(&own.task).map(|seen| &seen.ended);
            let labelled = self.state.labels.get(&own.task).map(|found| &found.ended);
            let known = seen.or(labelled).cloned();
            let Some(ended) = known.or_else(|| day_of(self.clock, own.ended)) else {
                continue;
            };
            let ids = |list: &[NodeId]| list.iter().cloned().collect();
            let used = Used {
                shown: ids(&task.shown),
                opened: ids(&task.opened),
                declared: ids(&task.declared),
            };
            let one = TaskUse {
                project: project.clone(),
                at: Some(own.ended),
                ended,
                used: Some(used),
            };
            self.had.tasks.insert(own.task.clone(), one);
        }
    }
}

fn kind(record: &Map<String, Value>) -> Option<&str> {
    record.get("type").and_then(Value::as_str)
}

fn is_of(record: &Map<String, Value>, task: &str) -> bool {
    record.get("taskId").and_then(Value::as_str) == Some(task)
}

fn is_end(record: &Map<String, Value>, task: &str) -> bool {
    is_of(record, task) && matches!(kind(record), Some("finished" | "discarded" | "ended"))
}
