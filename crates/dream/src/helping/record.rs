//! The line about each labelled task (V2.5 D8 RE1).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::SystemTime;

use serde_json::{Map, Value};
use svapna_memory::{CommitId, Hash, NodeId};
use svapna_store::{Store, parse_rfc3339, utc_months};

use crate::change::{Change, Event, UNKNOWN};
use crate::error::DreamError;
use crate::labels::Facts;
use crate::reading::Task;
use crate::scores::Final;

/// The role of the calls that count (WO5).
const WAKE: &str = "wake";

/// What a task's records say of how it started, and what it had of memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// When, RFC 3339 in UTC.
    pub at: String,
    /// On which memory.
    pub on: StartedOn,
    /// What it was shown, the user's root first.
    pub shown: Vec<NodeId>,
    /// What it opened.
    pub opened: Vec<NodeId>,
    /// What it said it used.
    pub declared: Vec<NodeId>,
    /// Whether a check of layer 3 or 4 ran in a gate run that passed or failed.
    pub gate: bool,
    /// The model's id.
    pub model: String,
    /// The version of the system prompt.
    pub prompt: u64,
    /// The thinking level, if there was one.
    pub thinking: Option<String>,
}

/// The memory a task started on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartedOn {
    /// There was no memory yet.
    Nothing,
    /// Nobody wrote down which.
    Unknown,
    /// This commit.
    Commit(CommitId),
}

impl Start {
    /// The start of `task` by its chat's records; none when it isn't as svapna writes it.
    pub(crate) fn of(records: &[Map<String, Value>], task: &Task) -> Option<Self> {
        let is_its = |record: &&Map<String, Value>| text(record, "taskId") == Some(&*task.id);
        let mut own = records.iter().filter(is_its);
        let start = own.clone().find(|record| !record.contains_key("type"))?;
        let memory = start.get("memory").filter(|memory| !memory.is_null());
        let commit = memory.and_then(|memory| memory.get("commit")?.as_str());
        let on = match (memory, commit.and_then(CommitId::parse)) {
            (None, _) => StartedOn::Nothing,
            (Some(_), None) => StartedOn::Unknown,
            (Some(_), Some(commit)) => StartedOn::Commit(commit),
        };
        Some(Self {
            at: text(start, "startedAt")?.to_owned(),
            on,
            shown: task.shown.clone(),
            opened: task.opened.clone(),
            declared: task.declared.clone(),
            gate: own.any(|record| was_checked(record.get("gate"))),
            model: text(start, "model")?.to_owned(),
            prompt: start.get("systemPromptVersion").and_then(Value::as_u64)?,
            thinking: text(start, "thinkingLevel").map(str::to_owned),
        })
    }
}

fn text<'a>(record: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    record.get(name).and_then(Value::as_str)
}

/// Whether a check of the tests or the constraints ran in a run that has a verdict; the completion judge alone is none.
fn was_checked(gate: Option<&Value>) -> bool {
    let list = |of: &Value, name: &str| -> Vec<Value> {
        let list = of.get(name).and_then(Value::as_array);
        list.cloned().unwrap_or_default()
    };
    let is = |of: &Value, name: &str, words: &[&str]| {
        let word = of.get(name).and_then(Value::as_str);
        word.is_some_and(|word| words.contains(&word))
    };
    let runs = gate.map_or_else(Vec::new, |gate| list(gate, "runs"));
    let runs = runs
        .iter()
        .filter(|run| is(run, "result", &["passed", "failed"]));
    let layers = runs.flat_map(|run| list(run, "layers"));
    let mut layers = layers.filter(|layer| is(layer, "layer", &["tests", "constraints"]));
    layers.any(|layer| {
        let mut checks = list(&layer, "checks").into_iter();
        checks.any(|check| is(&check, "result", &["passed", "failed", "timedOut"]))
    })
}

/// The first 8 hex characters of the hash of a model's id, which stands for it in the ledger.
#[must_use]
pub fn short_hash(model: &str) -> String {
    let mut hash = Hash::of(&[model.as_bytes()]).to_string();
    hash.truncate(8);
    hash
}

/// Gives the last dream in the line of a memory commit; none when there was none yet, an error only when it may be told later.
pub(crate) type DreamOf<'a> = &'a dyn Fn(CommitId) -> Result<Option<String>, DreamError>;

/// What the lines are made from.
pub(crate) struct Recorder<'a> {
    pub(crate) store: &'a Store,
    pub(crate) facts: &'a Facts,
    pub(crate) finals: &'a [Final],
    pub(crate) starts: &'a BTreeMap<String, Start>,
    pub(crate) dream: DreamOf<'a>,
    /// The calls of each month that was read; none for one that can't be.
    pub(crate) months: RefCell<BTreeMap<String, Option<BTreeMap<String, u64>>>>,
}

/// The labels, each with the line about its task right after it.
pub(crate) fn with_records(
    labels: Vec<Change>,
    recorder: &Recorder<'_>,
) -> Result<Vec<Change>, DreamError> {
    let mut all = Vec::with_capacity(labels.len());
    for change in labels {
        let task = match &change {
            Change::Event {
                event: Event::Label { task, .. },
                ..
            } => Some(task.clone()),
            _ => None,
        };
        all.push(change);
        if let Some(task) = task {
            all.extend(recorder.line(&task)?.map(Change::of));
        }
    }
    Ok(all)
}

impl Recorder<'_> {
    fn line(&self, task: &str) -> Result<Option<Event>, DreamError> {
        let found = self.facts.find(task);
        let project = found.and_then(|(chat, own)| Some((chat.project.clone()?, own.ended)));
        let (Some((project, ended)), Some(start)) = (project, self.starts.get(task)) else {
            tracing::warn!(
                task,
                "a labelled task has no start record, so nothing is kept of it"
            );
            return Ok(None);
        };
        let dream = match start.on {
            StartedOn::Nothing => None,
            StartedOn::Unknown => Some(UNKNOWN.to_owned()),
            StartedOn::Commit(commit) => (self.dream)(commit)?,
        };
        let own = self.finals.iter().find(|label| label.task == task);
        Ok(Some(Event::TaskMemory {
            project,
            task: task.to_owned(),
            started: start.at.clone(),
            gate: start.gate,
            unread: own.is_some_and(|label| label.unread),
            dream,
            shown: start.shown.clone(),
            opened: start.opened.clone(),
            declared: start.declared.clone(),
            model_calls: self.calls(task, &start.at, ended),
            model: short_hash(&start.model),
            prompt: start.prompt,
            thinking: start.thinking.clone(),
        }))
    }

    /// The task's own calls to its model; none when a month of its time can't be read.
    fn calls(&self, task: &str, started: &str, ended: SystemTime) -> Option<u64> {
        let started = parse_rfc3339(started)?;
        let mut known = self.months.borrow_mut();
        let mut calls = 0;
        for month in utc_months(started.min(ended), started.max(ended)) {
            let read = known.entry(month).or_insert_with_key(|month| {
                let read = self.store.calls_in(month, WAKE);
                let read = read.inspect_err(|error| {
                    tracing::warn!(month, %error, "a month of the usage meter can't be read");
                });
                read.ok()
            });
            calls += read.as_ref()?.get(task).copied().unwrap_or_default();
        }
        Some(calls)
    }
}
