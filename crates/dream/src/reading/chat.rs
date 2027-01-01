//! What was said in a chat, and what svapna knows of its tasks, from the stored records alone (D4 IN3 to IN5).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{ControlFlow, RangeInclusive};
use std::time::SystemTime;

use serde_json::{Map, Value};
use svapna_memory::NodeId;
use svapna_store::{
    ChatId, Clock, ProjectId, STORED_AT_FIELD, Store, StoreError, USER_MESSAGE_TYPE, parse_rfc3339,
};

use crate::change::{CorrectedBy, Label};
use crate::labels::{ChatFacts, End, Evidence, Facts, TaskFacts, provisional};
use crate::state::LedgerState;

/// A stretch of a user's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    /// Its text as stored.
    pub text: String,
    /// Whether the user typed it; whatever isn't known to be typed counts as pasted (IN3).
    pub typed: bool,
}

/// What was said at one point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// By the user.
    User(Vec<Span>),
    /// By the agent, as the user saw it.
    Agent(String),
}

/// One message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Its `seq`.
    pub seq: u64,
    /// When it was stored; none for one from before svapna wrote that down.
    pub at: Option<SystemTime>,
    /// What it says.
    pub said: Said,
}

/// The facts of a task that has ended (IN5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outline {
    /// Its label so far.
    pub label: Label,
    /// How often its checks ran.
    pub gate_runs: usize,
    /// How often they failed.
    pub failed_runs: u32,
    /// How often svapna stopped the agent for repeating a call that fails.
    pub loop_stops: u32,
    /// How many calls of outside tools failed; nothing else of them is ever read (V2.6 MCP3 O3).
    pub outside_failed: u32,
    /// Whether the user discarded it.
    pub discarded: bool,
    /// Whether the user kept it in the private copy.
    pub kept: bool,
    /// Whether a commit undid it.
    pub undone: bool,
    /// How many files it changed.
    pub files: usize,
    /// The commands that failed twice or more, in the order they first did.
    pub commands: Vec<String>,
}

/// One task of the chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// Its id.
    pub id: String,
    /// The `seq` of the message that opened it.
    pub first: u64,
    /// The `seq` of its last record; none while it is open.
    pub last: Option<u64>,
    /// The memories it was shown, in the order it was.
    pub shown: Vec<NodeId>,
    /// Those it opened.
    pub opened: Vec<NodeId>,
    /// Those that shaped its work, as the agent said.
    pub declared: Vec<NodeId>,
    /// Its facts, once it has ended.
    pub outline: Option<Outline>,
}

impl Task {
    /// Whether it has something in these messages.
    pub(crate) fn is_in(&self, part: &RangeInclusive<u64>) -> bool {
        self.first <= *part.end() && self.last.is_none_or(|last| last >= *part.start())
    }

    /// Whether it ends in these messages.
    pub(crate) fn ends_in(&self, part: &RangeInclusive<u64>) -> bool {
        self.outline.is_some() && self.last.is_some_and(|last| part.contains(&last))
    }

    /// Every memory that was in front of it (S10).
    pub(crate) fn memories(&self) -> impl Iterator<Item = &NodeId> {
        let known = self.shown.iter().chain(&self.opened);
        known.chain(&self.declared)
    }
}

/// One chat as it was said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    /// Its id.
    pub id: ChatId,
    /// Its project.
    pub project: ProjectId,
    /// Its messages, in order.
    pub messages: Vec<Message>,
    /// Its tasks, in the order they started.
    pub tasks: Vec<Task>,
}

impl Chat {
    /// The chat behind `known`; none when a record isn't as svapna writes it, so it isn't read tonight.
    /// # Errors
    /// One of its files can't be read.
    pub fn read(
        store: &Store,
        known: &ChatFacts,
        (state, facts, evidence): (&LedgerState, &Facts, &Evidence),
        clock: &dyn Clock,
    ) -> Result<Option<Self>, StoreError> {
        let (Some(project), Some(ended)) = (&known.project, &known.tasks) else {
            return Ok(None);
        };
        let mut heard = Heard::default();
        store.scan_messages(&known.chat, |record| heard.take(&record))?;
        let mut failed = Failed::default();
        store.scan_log(&known.chat, |record| failed.take(&record))?;
        let records = store.read_tasks(&known.chat)?;
        let Some(mut tasks) = opened(&records) else {
            return Ok(odd(&known.chat));
        };
        if heard.is_odd || failed.is_odd {
            return Ok(odd(&known.chat));
        }
        let end = heard.last;
        let starts: Vec<u64> = tasks.iter().map(|task| task.first).collect();
        for (task, next) in tasks
            .iter_mut()
            .zip(starts.iter().skip(1).map(Some).chain([None]))
        {
            let Some(facts_of) = ended.iter().find(|ended| ended.task == task.id) else {
                continue;
            };
            let before_next = next.map_or(end, |next| next.saturating_sub(1));
            task.last = Some(facts_of.last_seq.unwrap_or(before_next));
            let tonight = evidence.undone.iter().filter(|(of, _)| *of == task.id);
            let mut shown: BTreeSet<CorrectedBy> = tonight.map(|(_, by)| *by).collect();
            let by_git = !shown.is_empty();
            let seen = state.tasks.get(&task.id);
            shown.extend(seen.iter().flat_map(|seen| &seen.corrections));
            let label = provisional(state, facts, clock, &task.id);
            task.outline = Some(Outline {
                label: label_with(label.map_or(Label::NoSignal, |found| found.label), by_git),
                gate_runs: facts_of.gate.runs.len(),
                failed_runs: facts_of.gate.failed_runs,
                loop_stops: heard.stops.get(&task.id).copied().unwrap_or(0),
                outside_failed: failed.outside.get(&task.id).copied().unwrap_or(0),
                discarded: facts_of.end == End::Discarded,
                kept: is_kept(facts_of),
                undone: shown.contains(&CorrectedBy::Undone),
                files: files_of(&records, &task.id),
                commands: failed.twice(&task.id),
            });
        }
        heard.give_memories(&mut tasks);
        Ok(Some(Self {
            id: known.chat.clone(),
            project: project.clone(),
            messages: heard.messages,
            tasks,
        }))
    }

    /// What the agent last said before `seq`, in any part of the chat (OUT5).
    pub(crate) fn agent_before(&self, seq: u64) -> Option<(usize, &str)> {
        let earlier = self.messages.partition_point(|message| message.seq < seq);
        let mut earlier = self.messages[..earlier].iter().enumerate().rev();
        earlier.find_map(|(at, message)| match &message.said {
            Said::Agent(text) => Some((at, &**text)),
            Said::User(_) => None,
        })
    }

    /// Whether words at `seq` can be about the work of `task`: they stand in it, or they are the first thing said after it, before the agent said anything more.
    pub(crate) fn is_about(&self, task: &Task, seq: u64) -> bool {
        if task.first <= seq && task.last.is_none_or(|last| seq <= last) {
            return true;
        }
        let start = self.task_at(seq).map_or(seq, |own| own.first);
        let ended = self.tasks.iter().filter_map(|task| task.last);
        let last = ended.filter(|last| *last < start).max();
        let is_agents = |message: &Message| {
            (start..=seq).contains(&message.seq) && matches!(message.said, Said::Agent(_))
        };
        last.is_some() && task.last == last && !self.messages.iter().any(is_agents)
    }

    /// The task that a message belongs to.
    pub(crate) fn task_at(&self, seq: u64) -> Option<&Task> {
        let own = |task: &&Task| task.first <= seq && task.last.is_none_or(|last| seq <= last);
        self.tasks.iter().rfind(own)
    }
}

/// One line for a chat that svapna didn't write like this.
fn odd<T>(chat: &ChatId) -> Option<T> {
    tracing::warn!(%chat, "a chat's records aren't as svapna writes them, so no dream reads it tonight");
    None
}

/// Tonight's look into git comes before the ledger knows of it.
fn label_with(label: Label, corrected: bool) -> Label {
    match label {
        Label::Discarded | Label::Abandoned => label,
        _ if corrected => Label::Corrected,
        _ => label,
    }
}

fn is_kept(task: &TaskFacts) -> bool {
    task.reviews.last().is_some_and(|review| review.kept)
}

fn text<'a>(record: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    record.get(name).and_then(Value::as_str)
}

fn number(record: &Map<String, Value>, name: &str) -> Option<u64> {
    record.get(name).and_then(Value::as_u64)
}

/// The ids in `list`, or those in its entries' `id`; one that isn't an id is no memory's.
fn ids(list: Option<&Value>) -> impl Iterator<Item = NodeId> {
    let entries = list.and_then(Value::as_array).into_iter().flatten();
    entries.filter_map(|entry| {
        let id = entry.as_str().or_else(|| entry.get("id")?.as_str())?;
        NodeId::parse(id).filter(|id| !id.is_root())
    })
}

/// Adds the ones that aren't there yet.
fn add(list: &mut Vec<NodeId>, more: impl Iterator<Item = NodeId>) {
    for id in more {
        if !list.contains(&id) {
            list.push(id);
        }
    }
}

/// Adds what `tasks` opened and declared by the chat's messages, for those that no `finished` record speaks of (D7 FA3, PT3).
/// # Errors
/// The messages can't be read.
pub(crate) fn add_said(
    store: &Store,
    known: &ChatFacts,
    tasks: &mut [Task],
) -> Result<(), StoreError> {
    let mut heard = Heard::default();
    store.scan_messages(&known.chat, |record| {
        // A record of another form says nothing of memory.
        let _ = heard.add(&record);
        ControlFlow::Continue(())
    })?;
    let starts: Vec<u64> = tasks.iter().skip(1).map(|task| task.first).collect();
    for (at, task) in tasks.iter_mut().enumerate() {
        let ended = known.tasks.iter().flatten().find(|one| one.task == task.id);
        let before_next = starts.get(at).map(|next| next.saturating_sub(1));
        task.last = ended.and_then(|one| one.last_seq).or(before_next);
    }
    heard.give_memories(tasks);
    Ok(())
}

/// Every task with the message that opened it and what `tasks.jsonl` says of its memories.
pub(crate) fn opened(records: &[Map<String, Value>]) -> Option<Vec<Task>> {
    let mut tasks: Vec<Task> = Vec::new();
    for record in records {
        let Some(id) = text(record, "taskId") else {
            continue;
        };
        let memory = record.get("memory");
        let known = tasks.iter_mut().find(|task| task.id == id);
        let task = match (known, text(record, "type")) {
            (Some(task), _) => task,
            (None, None) => {
                tasks.push(Task {
                    id: id.to_owned(),
                    first: number(record, "requestSeq")?,
                    last: None,
                    shown: Vec::new(),
                    opened: Vec::new(),
                    declared: Vec::new(),
                    outline: None,
                });
                tasks.last_mut()?
            }
            (None, Some(_)) => continue,
        };
        let part = |name: &str| memory.and_then(|memory| memory.get(name));
        let shown = part("shown");
        for scope in ["user", "project"] {
            add(
                &mut task.shown,
                ids(shown.and_then(|shown| shown.get(scope))),
            );
        }
        add(&mut task.opened, ids(part("opened")));
        add(&mut task.declared, ids(part("declared")));
    }
    tasks.sort_by_key(|task| task.first);
    Some(tasks)
}

/// How many files the task's last record names.
fn files_of(records: &[Map<String, Value>], task: &str) -> usize {
    let own = records.iter().filter(|r| text(r, "taskId") == Some(task));
    let mut lists = own.filter_map(|record| record.get("files")?.as_array());
    lists.next_back().map_or(0, Vec::len)
}

/// `messages.jsonl`, record by record.
#[derive(Default)]
struct Heard {
    messages: Vec<Message>,
    /// The agent's message whose text goes on until a call or another record of its own.
    open: Option<String>,
    /// How many messages there were before the agent's newest one.
    before: usize,
    stops: BTreeMap<String, u32>,
    /// What each task opened and declared, for one that has no `finished` record.
    opened: Vec<(u64, NodeId)>,
    declared: Vec<(u64, NodeId)>,
    last: u64,
    is_odd: bool,
}

impl Heard {
    fn take(&mut self, record: &Map<String, Value>) -> ControlFlow<()> {
        if self.add(record).is_none() {
            self.is_odd = true;
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    /// None for a record of another form.
    fn add(&mut self, record: &Map<String, Value>) -> Option<()> {
        let (kind, seq) = (text(record, "type")?, number(record, "seq")?);
        self.last = self.last.max(seq);
        let at = text(record, STORED_AT_FIELD).and_then(parse_rfc3339);
        match kind {
            USER_MESSAGE_TYPE => {
                self.open = None;
                self.messages.push(Message {
                    seq,
                    at,
                    said: Said::User(spans(record)?),
                });
            }
            "partEnd" => self.agent(record, seq, at),
            "messageStarted" => {
                self.open = None;
                self.before = self.messages.len();
            }
            "toolCall" => self.open = None,
            // Nothing of an answer that the provider declined is used again (Claude C3 D2).
            "messageEnded" if text(record, "finishReason") == Some("declined") => {
                self.open = None;
                self.messages.truncate(self.before);
            }
            "taskState" if text(record, "reason") == Some("repeatedToolFailure") => {
                *self
                    .stops
                    .entry(text(record, "taskId")?.to_owned())
                    .or_default() += 1;
            }
            "toolResult" => {
                let memory = record.get("memory");
                let part = |name: &str| memory.and_then(|memory| memory.get(name));
                let one = part("opened").and_then(Value::as_str);
                let one = one.and_then(NodeId::parse).filter(|id| !id.is_root());
                self.opened.extend(one.map(|id| (seq, id)));
                self.declared
                    .extend(ids(part("applied")).map(|id| (seq, id)));
            }
            _ => {}
        }
        Some(())
    }

    /// A text that the provider sent in several parts without a call between them is one text.
    fn agent(&mut self, record: &Map<String, Value>, seq: u64, at: Option<SystemTime>) {
        let said = text(record, "text").unwrap_or_default();
        if said.trim().is_empty() {
            return;
        }
        let message = text(record, "messageId").map(str::to_owned);
        if message.is_some()
            && self.open == message
            && let Some(Message {
                seq: known,
                said: Said::Agent(before),
                ..
            }) = self.messages.last_mut()
        {
            before.push_str(said);
            *known = seq;
            return;
        }
        self.open = message;
        self.messages.push(Message {
            seq,
            at,
            said: Said::Agent(said.to_owned()),
        });
    }

    /// A `finished` record already names them; the other endings have only the calls.
    fn give_memories(&mut self, tasks: &mut [Task]) {
        for task in tasks {
            let own = task.first..=task.last.unwrap_or(u64::MAX);
            let of = |list: &[(u64, NodeId)]| -> Vec<NodeId> {
                let inside = list.iter().filter(|(seq, _)| own.contains(seq));
                inside.map(|(_, id)| id.clone()).collect()
            };
            add(&mut task.opened, of(&self.opened).into_iter());
            add(&mut task.declared, of(&self.declared).into_iter());
        }
    }
}

/// A user message's spans; only what svapna itself stored as typed by the user is typed (IN3, OUT4).
fn spans(record: &Map<String, Value>) -> Option<Vec<Span>> {
    let by_user = record.get("author").is_none_or(|author| author == "user");
    let Some(list) = record.get("spans") else {
        return Some(vec![Span {
            text: text(record, "text")?.to_owned(),
            typed: false,
        }]);
    };
    list.as_array()?
        .iter()
        .map(|span| {
            Some(Span {
                text: span.get("text")?.as_str()?.to_owned(),
                typed: by_user && span.get("origin").and_then(Value::as_str) == Some("typed"),
            })
        })
        .collect()
}

/// The commands of `log.jsonl` that ended with another exit code than 0, and how many calls of outside tools failed.
#[derive(Default)]
struct Failed {
    /// By task, in the order they first failed.
    commands: BTreeMap<String, Vec<(String, u32)>>,
    /// By task, the calls of outside tools.
    outside: BTreeMap<String, u32>,
    is_odd: bool,
}

impl Failed {
    fn take(&mut self, record: &Map<String, Value>) -> ControlFlow<()> {
        let is_call = text(record, "type") == Some("toolCall");
        if is_call
            && text(record, "name") == Some("call_tool")
            && text(record, "outcome") == Some("error")
            && record.get("outside").and_then(|o| o.get("sent")) == Some(&Value::Bool(true))
            && let Some(task) = text(record, "taskId")
        {
            *self.outside.entry(task.to_owned()).or_default() += 1;
        }
        let is_shell = is_call && text(record, "name") == Some("run_shell");
        let code = record.get("exitCode").and_then(Value::as_i64);
        if !is_shell || code.is_none_or(|code| code == 0) {
            return ControlFlow::Continue(());
        }
        let command = record.get("args").and_then(|args| args.get("command"));
        let (Some(task), Some(command)) = (text(record, "taskId"), command.and_then(Value::as_str))
        else {
            self.is_odd = true;
            return ControlFlow::Break(());
        };
        let own = self.commands.entry(task.to_owned()).or_default();
        match own.iter_mut().find(|(known, _)| known == command) {
            Some((_, times)) => *times += 1,
            None => own.push((command.to_owned(), 1)),
        }
        ControlFlow::Continue(())
    }

    fn twice(&self, task: &str) -> Vec<String> {
        let own = self.commands.get(task).into_iter().flatten();
        let own = own.filter(|(_, times)| *times >= 2);
        own.map(|(command, _)| command.clone()).collect()
    }
}

/// What the user typed to start `task`, the spans joined by a line feed; none when nothing was typed (IN5).
#[must_use]
pub fn request(chat: &Chat, task: &str) -> Option<String> {
    let first = chat.tasks.iter().find(|known| known.id == task)?.first;
    let opening = chat.messages.iter().find(|message| message.seq == first)?;
    let Said::User(spans) = &opening.said else {
        return None;
    };
    let typed: Vec<&str> = spans
        .iter()
        .filter(|span| span.typed)
        .map(|span| &*span.text)
        .collect();
    (!typed.is_empty()).then(|| typed.join("\n"))
}

/// The ids of every task whose words stand in the part.
pub(crate) fn tasks_in<'a>(
    chat: &'a Chat,
    part: &'a RangeInclusive<u64>,
) -> impl Iterator<Item = &'a Task> {
    chat.tasks.iter().filter(|task| task.is_in(part))
}

/// The memories in front of the tasks of the part, in byte order (IN6).
pub(crate) fn memories_in(chat: &Chat, part: &RangeInclusive<u64>) -> BTreeSet<NodeId> {
    tasks_in(chat, part)
        .flat_map(Task::memories)
        .cloned()
        .collect()
}
