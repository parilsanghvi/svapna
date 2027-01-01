//! Tasks with what their records say of memory, and nights that give the labels with the line about each task.

use serde_json::{Value, json};
use svapna_dream::reading::Read;
use svapna_dream::scores::Labelling;
use svapna_dream::{Change, DreamState, Event, Evidence, Facts, Heard};
use svapna_memory::CommitId;
use svapna_store::{ChatId, ModelCall, Provider};

use crate::lab::*;
use crate::nodes::PA;
use crate::rec::*;

/// A task as its records will say it.
#[derive(Clone)]
pub struct Work {
    pub id: String,
    pub started: String,
    pub ended: String,
    pub how: &'static str,
    pub runs: &'static str,
    /// The start record's own fields.
    pub start: Value,
    /// `memory` of the record that ends it.
    pub end: Option<Value>,
}

pub fn work(id: &str, how: &'static str, runs: &'static str) -> Work {
    Work {
        id: id.to_owned(),
        started: STARTED.to_owned(),
        ended: ENDED.to_owned(),
        how,
        runs,
        start: json!({ "systemPromptVersion": 6, "model": "gemini-helium", "thinkingLevel": "high" }),
        end: None,
    }
}

impl Work {
    pub fn with(mut self, field: &str, value: Value) -> Self {
        self.start[field] = value;
        self
    }

    pub fn memory(self, shown: &Value, opened: &[&str], declared: &[&str]) -> Self {
        let mut own = self.with("memory", json!({ "state": "unavailable", "shown": shown }));
        own.end = Some(json!({ "opened": opened, "declared": declared }));
        own
    }

    /// Memory was in this state when the task started, and its last trusted commit was this.
    pub fn on(self, state: &str, commit: CommitId) -> Self {
        self.with(
            "memory",
            json!({ "state": state, "commit": commit.to_string(), "shown": {} }),
        )
    }

    pub fn at(mut self, started: &str, ended: &str) -> Self {
        (self.started, self.ended) = (started.to_owned(), ended.to_owned());
        self
    }

    pub fn write(&self, pc: &Pc, chat: &ChatId) {
        let first = self.open(pc, chat);
        self.close(pc, chat, first);
    }

    pub fn open(&self, pc: &Pc, chat: &ChatId) -> u64 {
        let first = pc.say(chat, &self.started);
        let mut start = self.start.clone();
        start["taskId"] = json!(self.id);
        start["startedAt"] = json!(self.started);
        start["requestSeq"] = json!(first);
        pc.record(chat, start);
        first
    }

    pub fn close(&self, pc: &Pc, chat: &ChatId, _first: u64) {
        let last = pc.append(
            chat,
            &self.ended,
            json!({ "type": "taskFinished", "taskId": self.id }),
        );
        let mut record = end_record(&self.id, &self.ended, self.how, self.runs, last);
        if let Some(memory) = &self.end {
            record["memory"] = memory.clone();
        }
        pc.record(chat, record);
    }
}

/// CH1 with this task, and CH3 with the tasks that make the days after it active.
pub fn one(label: &str, work: &Work) -> (Pc, ChatId) {
    let pc = Pc::new(label);
    let ch1 = pc.chat(PA);
    work.write(&pc, &ch1);
    pc.fillers(PA, 0);
    (pc, ch1)
}

/// The labels of a night with a line for each, in the ledger; the same as a list.
pub fn labels_with(
    pc: &Pc,
    now: &str,
    change: impl FnOnce(&Facts, &mut Heard, &mut Evidence),
) -> Vec<Change> {
    labels_by(&pc.nights.w, pc, now, change)
}

/// The same, with the memory and the ledger of another home.
pub fn labels_by(
    dreams: &DreamState,
    pc: &Pc,
    now: &str,
    change: impl FnOnce(&Facts, &mut Heard, &mut Evidence),
) -> Vec<Change> {
    let facts = pc.facts(now);
    let (mut heard, mut evidence) = (all_read(&facts), looked(TK1, now));
    change(&facts, &mut heard, &mut evidence);
    let state = pc.nights.state();
    let labelling = Labelling {
        state: &state,
        chats: &facts,
        evidence: &evidence,
        heard: &heard,
        read: &Read::default(),
        events: &[],
        today: &day("2026-12-18"),
        model: "gemini-helium",
    };
    let (changes, _) = dreams
        .label_night(&pc.reopened(), labelling)
        .expect("the labels");
    pc.nights.apply(&changes);
    changes
}

pub fn labels(pc: &Pc, now: &str) -> Vec<Change> {
    labels_with(pc, now, |_, _, _| ())
}

/// The event of this kind about the task, as it is stored.
pub fn about(changes: &[Change], kind: &str, task: &str) -> Option<Value> {
    let mut own = changes.iter().filter_map(|change| match change {
        Change::Event { key, event } => (*key == format!("{kind}:{task}")).then_some(event),
        _ => None,
    });
    let found = own
        .next()
        .map(|event: &Event| serde_json::to_value(event).expect("json"));
    assert!(own.next().is_none(), "one {kind} for each task");
    found
}

/// TK1's label, with `gate` and `unread` of the line right after it.
pub fn label_and_line(changes: &[Change]) -> Option<(String, Value)> {
    let place = changes.iter().position(
        |change| matches!(change, Change::Event { key, .. } if *key == format!("label:{TK1}")),
    );
    let Some(place) = place else {
        assert_eq!(
            about(changes, "taskMemory", TK1),
            None,
            "no line without its label"
        );
        return None;
    };
    let label = about(changes, "label", TK1).expect("the label");
    let line = about(&changes[place + 1..=place + 1], "taskMemory", TK1);
    let label = label["label"].as_str().expect("a word").to_owned();
    Some((label, line.expect("the line right after the label")))
}

/// Calls to a model, one meter row each, at this time.
pub fn calls(pc: &Pc, at: &str, count: usize, role: &str, owner: &str) {
    pc.clock.set(at);
    for _ in 0..count {
        meter(pc, role, owner, 1);
    }
}

pub fn meter(pc: &Pc, role: &str, owner: &str, attempts: u64) {
    let is_known = attempts == 1;
    let call = ModelCall {
        provider: Provider::Gemini,
        model: "gemini-helium".to_owned(),
        calls: 1,
        attempts,
        input_tokens: is_known.then_some(10),
        output_tokens: is_known.then_some(2),
        cached_input_tokens: None,
        cache_write_tokens: None,
        tokens_complete: is_known,
        role: role.to_owned(),
        owner: owner.to_owned(),
        chat_id: None,
        tier: None,
    };
    pc.store.record_model_call(&call).expect("a meter row");
}
