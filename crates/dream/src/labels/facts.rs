//! What D2 reads of the chats, through the store and without a word anybody wrote (D2 R).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use std::time::SystemTime;

use serde::Deserialize;
use serde_json::{Map, Value};
use svapna_store::{
    ChatId, Clock, ProjectId, STORED_AT_FIELD, Store, StoreError, USER_MESSAGE_TYPE, parse_rfc3339,
};

use crate::state::LedgerState;

/// How a task ended (LA1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The agent called `finish_task`.
    Agent,
    /// The user pressed Mark done.
    User,
    /// The user pressed Close task.
    Abandoned,
    /// The user discarded it.
    Discarded,
    /// Its chat was deleted while it was open.
    ChatDeleted,
    /// Some other way, such as svapna closing it after a plain answer.
    Other,
}

/// One gate run, as far as a label needs it (LA2 to LA4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateRun {
    /// Whether it passed, failed, or neither.
    pub passed: Option<bool>,
    /// Whether a layer 3 or 4 check ran and passed.
    pub checked: bool,
    /// Whether it shows that a gate was configured (LA3).
    pub configured: bool,
}

/// A closed task's gate (O3 D5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Gate {
    /// Its runs, in order.
    pub runs: Vec<GateRun>,
    /// O3's `failedRuns`.
    pub failed_runs: u32,
    /// Whether O4's flag is `weakening`; none without a flag.
    pub weakening: Option<bool>,
}

/// The user's answer on a review card that names the task (O6 D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Review {
    /// When.
    pub at: SystemTime,
    /// Keep, or Bring back.
    pub kept: bool,
}

/// One ended task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskFacts {
    /// Its id.
    pub task: String,
    /// When it started, as stored.
    pub started: String,
    /// When it ended.
    pub ended: SystemTime,
    /// How.
    pub end: End,
    /// Whether it made a commit.
    pub commit: bool,
    /// Its gate.
    pub gate: Gate,
    /// The answers that name it, in order.
    pub reviews: Vec<Review>,
    /// When its files were brought back, in order.
    pub brought: Vec<SystemTime>,
    /// When a bring-back wrote nothing, because the user kept their own version of every file (i304 K9).
    pub all_kept: Option<SystemTime>,
    /// The `seq` of the user's message that opened it.
    pub first_seq: u64,
    /// The `seq` it ended at, when the record says so.
    pub last_seq: Option<u64>,
    /// Where the agent said it was done: `finish_task` calls and gate starts, by `seq` (CO4).
    pub said_done: Vec<u64>,
    /// Its commands that ended with another exit code than 0; none when nobody can say (LA7).
    pub failed_commands: Option<u32>,
}

/// One message of the user, without its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserMessage {
    /// Its `seq`.
    pub seq: u64,
    /// When it was sent; none for one stored without a time.
    pub at: Option<SystemTime>,
}

/// What came of reading a chat's own files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    /// Nobody needed them, or the chat is deleted.
    NotRead,
    /// One of them can't be read (R3).
    Unreadable,
    /// The user's messages, in order.
    Read(Vec<UserMessage>),
}

/// One chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatFacts {
    /// Its id.
    pub chat: ChatId,
    /// Its project; none when nobody can say.
    pub project: Option<ProjectId>,
    /// Whether it is deleted, or its delete has begun.
    pub deleted: bool,
    /// Its ended tasks; none when `tasks.jsonl` can't be read.
    pub tasks: Option<Vec<TaskFacts>>,
    /// Its messages.
    pub messages: Reading,
}

impl ChatFacts {
    /// Whether what is known of it is whole (R3).
    pub(super) fn whole(&self) -> bool {
        self.tasks.is_some() && (self.deleted || matches!(self.messages, Reading::Read(_)))
    }

    /// The user's messages that could be read.
    pub(super) fn said(&self) -> &[UserMessage] {
        match &self.messages {
            Reading::Read(messages) => messages,
            Reading::NotRead | Reading::Unreadable => &[],
        }
    }
}

/// Everything D2 knows of the chats at one moment. Onboarding chats are left out (R2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// Just before the first file was read; every label counts from it.
    pub read_at: SystemTime,
    /// The chats, in id order.
    pub chats: Vec<ChatFacts>,
}

impl Facts {
    /// Reads every chat's task records, and the messages of the projects where a task waits for its label (R1).
    /// # Errors
    /// The list of chats can't be read.
    pub fn read(store: &Store, state: &LedgerState, clock: &dyn Clock) -> Result<Self, StoreError> {
        let read_at = clock.now();
        let mut ids: BTreeSet<ChatId> = store.list_chats()?.into_iter().collect();
        ids.extend(store.list_task_chats()?);
        let mut chats: Vec<ChatFacts> = ids
            .into_iter()
            .filter_map(|chat| read_chat(store, chat))
            .collect();
        let waits = |task: &TaskFacts| !state.labels.contains_key(&task.task);
        let wanted: BTreeSet<ProjectId> = chats
            .iter()
            .filter(|chat| chat.tasks.iter().flatten().any(waits))
            .filter_map(|chat| chat.project.clone())
            .collect();
        for chat in &mut chats {
            if !chat.deleted && chat.project.as_ref().is_none_or(|p| wanted.contains(p)) {
                read_messages(store, chat, waits);
            }
        }
        Ok(Self { read_at, chats })
    }

    /// Looks again which chats still exist, right before a commit; one that can't be looked at is left as it was (E1).
    pub fn look_again(&mut self, store: &Store) {
        for chat in self.chats.iter_mut().filter(|chat| !chat.deleted) {
            match store.chat_origin(&chat.chat) {
                Ok(Some(origin)) if !origin.deleted => {}
                Ok(_) => {
                    chat.deleted = true;
                    chat.messages = Reading::NotRead;
                    for task in chat.tasks.iter_mut().flatten() {
                        task.failed_commands = None;
                    }
                }
                Err(error) => unreadable(&chat.chat, &error),
            }
        }
    }
}

/// R3's line.
fn unreadable(chat: &ChatId, error: &StoreError) {
    tracing::warn!(%chat, %error, "a chat can't be read for its tasks' labels tonight");
}

/// R3's line for records of another form.
fn odd(chat: &ChatId) {
    tracing::warn!(%chat, "a chat's records aren't as svapna writes them, so its tasks get no label tonight");
}

/// The chat with its ended tasks; none for an onboarding chat and one that is gone.
fn read_chat(store: &Store, chat: ChatId) -> Option<ChatFacts> {
    let origin = match store.chat_origin(&chat) {
        Ok(origin) => origin?,
        Err(error) => {
            unreadable(&chat, &error);
            return Some(ChatFacts {
                chat,
                project: None,
                deleted: false,
                tasks: None,
                messages: Reading::Unreadable,
            });
        }
    };
    if origin.onboarding {
        return None;
    }
    if origin.project.is_none() {
        tracing::warn!(%chat, "a deleted chat names no project, so its tasks get no label");
    }
    let tasks = match store.read_tasks(&chat) {
        Ok(records) => {
            let tasks = ended_tasks(&records);
            if tasks.is_none() {
                odd(&chat);
            }
            tasks
        }
        Err(error) => {
            unreadable(&chat, &error);
            None
        }
    };
    Some(ChatFacts {
        chat,
        project: origin.project,
        deleted: origin.deleted,
        tasks,
        messages: Reading::NotRead,
    })
}

fn text<'a>(record: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    record.get(name).and_then(Value::as_str)
}

fn number(record: &Map<String, Value>, name: &str) -> Option<u64> {
    record.get(name).and_then(Value::as_u64)
}

/// The messages of an existing chat, and what its waiting tasks need of its log.
fn read_messages(store: &Store, chat: &mut ChatFacts, waits: impl Fn(&TaskFacts) -> bool) {
    let mut said = Vec::new();
    let mut calls = Vec::new();
    let mut starts = Vec::new();
    let mut is_odd = false;
    let read = store.scan_messages(&chat.chat, |record| {
        let (Some(kind), Some(seq)) = (text(&record, "type"), number(&record, "seq")) else {
            is_odd = true;
            return ControlFlow::Break(());
        };
        match kind {
            USER_MESSAGE_TYPE => said.push(UserMessage {
                seq,
                at: text(&record, STORED_AT_FIELD).and_then(parse_rfc3339),
            }),
            "toolCall" if text(&record, "name") == Some("finish_task") => calls.push(seq),
            "gateStarted" => {
                let Some(task) = text(&record, "taskId") else {
                    is_odd = true;
                    return ControlFlow::Break(());
                };
                starts.push((task.to_owned(), seq));
            }
            _ => {}
        }
        ControlFlow::Continue(())
    });
    let mut failed = BTreeMap::<String, u32>::new();
    let any_waits = chat.tasks.iter().flatten().any(waits);
    let read = read.and_then(|()| {
        if !any_waits || is_odd {
            return Ok(());
        }
        store.scan_log(&chat.chat, |record| {
            let shell = text(&record, "type") == Some("toolCall")
                && text(&record, "name") == Some("run_shell");
            if !shell {
                return ControlFlow::Continue(());
            }
            let Some(task) = text(&record, "taskId") else {
                is_odd = true;
                return ControlFlow::Break(());
            };
            let code = record.get("exitCode").and_then(Value::as_i64);
            if code.is_some_and(|code| code != 0) {
                *failed.entry(task.to_owned()).or_default() += 1;
            }
            ControlFlow::Continue(())
        })
    });
    if let Err(error) = read {
        unreadable(&chat.chat, &error);
        chat.messages = Reading::Unreadable;
        return;
    }
    if is_odd {
        odd(&chat.chat);
        chat.messages = Reading::Unreadable;
        return;
    }
    for task in chat.tasks.iter_mut().flatten() {
        let inside = task.first_seq..=task.last_seq.unwrap_or(u64::MAX);
        let own = starts.iter().filter(|(of, _)| *of == task.task);
        task.said_done = calls
            .iter()
            .filter(|seq| inside.contains(seq))
            .chain(own.map(|(_, seq)| seq))
            .copied()
            .collect();
        task.said_done.sort_unstable();
        task.failed_commands = Some(failed.get(&task.task).copied().unwrap_or(0));
    }
    chat.messages = Reading::Read(said);
}

/// The `finished` record's gate, as stored (O3 D5).
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StoredGate {
    runs: Vec<StoredRun>,
    failed_runs: u32,
    surface: Option<StoredSurface>,
}

#[derive(Deserialize)]
struct StoredSurface {
    flag: String,
}

#[derive(Deserialize)]
struct StoredRun {
    result: String,
    #[serde(default)]
    layers: Vec<StoredLayer>,
}

#[derive(Deserialize)]
struct StoredLayer {
    layer: String,
    #[serde(default)]
    checks: Vec<StoredCheck>,
}

#[derive(Deserialize)]
struct StoredCheck {
    result: String,
}

impl From<StoredGate> for Gate {
    fn from(stored: StoredGate) -> Self {
        Self {
            runs: stored.runs.iter().map(GateRun::from).collect(),
            failed_runs: stored.failed_runs,
            weakening: stored.surface.map(|surface| surface.flag == "weakening"),
        }
    }
}

impl From<&StoredRun> for GateRun {
    fn from(run: &StoredRun) -> Self {
        let own = |layer: &&StoredLayer| matches!(&*layer.layer, "tests" | "constraints");
        let mut checks = run
            .layers
            .iter()
            .filter(own)
            .flat_map(|layer| &layer.checks);
        Self {
            passed: match &*run.result {
                "passed" => Some(true),
                "failed" => Some(false),
                _ => None,
            },
            checked: checks.any(|check| check.result == "passed"),
            configured: run.layers.is_empty() || run.layers.iter().any(|layer| own(&layer)),
        }
    }
}

/// A task while its records are read.
#[derive(Default)]
struct Draft {
    started: Option<String>,
    first_seq: Option<u64>,
    ended: Option<Ended>,
    legacy: bool,
    reviews: Vec<Review>,
    brought: Vec<SystemTime>,
    all_kept: Option<SystemTime>,
}

struct Ended {
    at: SystemTime,
    end: End,
    commit: bool,
    gate: Gate,
    last_seq: Option<u64>,
}

/// The ended tasks in the order they started; none when a record they need isn't as svapna writes it.
fn ended_tasks(records: &[Map<String, Value>]) -> Option<Vec<TaskFacts>> {
    let mut order = Vec::new();
    let mut drafts = BTreeMap::<String, Draft>::new();
    for record in records {
        let at = || text(record, "at").and_then(parse_rfc3339);
        let kind = text(record, "type");
        if let Some(kind @ ("reviewAnswered" | "broughtBack")) = kind {
            let at = at()?;
            let kept = match text(record, "answer") {
                _ if kind == "broughtBack" => false,
                Some("kept") => true,
                Some("broughtBack") => false,
                _ => return None,
            };
            for task in record.get("taskIds")?.as_array()? {
                let draft = drafts.entry(task.as_str()?.to_owned()).or_default();
                if kind == "broughtBack" {
                    draft.brought.push(at);
                    let nothing = record.get("nothingWritten").and_then(Value::as_bool);
                    draft.all_kept = nothing.unwrap_or(false).then_some(at);
                } else {
                    draft.reviews.push(Review { at, kept });
                }
            }
            continue;
        }
        let is_end = matches!(kind, Some("finished" | "discarded" | "ended"));
        let Some(task) = text(record, "taskId") else {
            if is_end || kind.is_none() {
                return None;
            }
            continue;
        };
        let draft = drafts.entry(task.to_owned()).or_default();
        match kind {
            None => {
                if draft.started.is_none() {
                    order.push(task.to_owned());
                    draft.started = Some(text(record, "startedAt")?.to_owned());
                    draft.first_seq = Some(number(record, "requestSeq")?);
                }
            }
            Some(_) if is_end && draft.ended.is_none() => {
                draft.legacy = kind == Some("ended") && text(record, "reason") == Some("legacy");
                draft.ended = Some(Ended {
                    at: at()?,
                    end: end_of_record(record),
                    commit: text(record, "commit").is_some(),
                    gate: gate_of(record)?,
                    last_seq: number(record, "lastSeq"),
                });
            }
            Some(_) => {}
        }
    }
    let mut tasks = Vec::new();
    for task in order {
        let draft = drafts.remove(&task)?;
        let (Some(ended), false) = (draft.ended, draft.legacy) else {
            continue;
        };
        tasks.push(TaskFacts {
            task,
            started: draft.started?,
            ended: ended.at,
            end: ended.end,
            commit: ended.commit,
            gate: ended.gate,
            reviews: draft.reviews,
            brought: draft.brought,
            all_kept: draft.all_kept,
            first_seq: draft.first_seq?,
            last_seq: ended.last_seq,
            said_done: Vec::new(),
            failed_commands: None,
        });
    }
    let has_no_opening = |draft: &Draft| draft.ended.is_some() && !draft.legacy;
    if drafts.values().any(has_no_opening) {
        return None;
    }
    Some(tasks)
}

fn gate_of(record: &Map<String, Value>) -> Option<Gate> {
    match record.get("gate") {
        Some(gate) => StoredGate::deserialize(gate).ok().map(Gate::from),
        None => Some(Gate::default()),
    }
}

/// An unknown way to end is [`End::Other`], which earns nothing.
fn end_of_record(record: &Map<String, Value>) -> End {
    match text(record, "type") {
        Some("discarded") => End::Discarded,
        Some("ended") if text(record, "reason") == Some("chatDeleted") => End::ChatDeleted,
        Some("finished") => match (text(record, "closedAs"), text(record, "by")) {
            (Some("abandoned"), _) => End::Abandoned,
            (Some("done"), Some("agent")) => End::Agent,
            (Some("done"), Some("user")) => End::User,
            _ => End::Other,
        },
        _ => End::Other,
    }
}
