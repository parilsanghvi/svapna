//! A chat's records written by hand, for what is worked out from records alone.

use serde_json::{Map, Value, json};
use svapna_agent::ChatHistory;
use svapna_agent::history::HARNESS_NOTE_PREFIX;
use svapna_agent::summary::{TASK_START_FIELD, WORDS_FIELD};
use svapna_provider::{Message, Part, ProviderId};

/// A span of a message: its text, and whether it was typed.
pub type Span<'a> = (&'a str, bool);

#[derive(Default)]
pub struct Book {
    pub records: Vec<Map<String, Value>>,
}

impl Book {
    /// Stores a record; gives its seq.
    pub fn push(&mut self, mut record: Value) -> u64 {
        let seq = u64::try_from(self.records.len()).expect("small") + 1;
        record["seq"] = json!(seq);
        let Value::Object(record) = record else {
            panic!("no record: {record}");
        };
        self.records.push(record);
        seq
    }

    pub fn user(&mut self, spans: &[Span<'_>]) -> u64 {
        let origin = |typed: bool| if typed { "typed" } else { "pasted" };
        let spans: Vec<Value> = spans
            .iter()
            .map(|(text, typed)| json!({ "text": text, "origin": origin(*typed) }))
            .collect();
        self.push(json!({ "type": "userMessage", "messageId": "u", "spans": spans }))
    }

    pub fn state(&mut self, task: &str, state: &str) {
        self.push(json!({ "type": "taskState", "taskId": task, "state": state }));
    }

    /// A model's answer of one text; gives the seq it began with.
    pub fn said(&mut self, text: &str) -> u64 {
        let seq = self.push(json!({ "type": "messageStarted", "messageId": "m", "role": "model", "model": "gemini-helium" }));
        self.push(json!({ "type": "partEnd", "messageId": "m", "partIndex": 0, "text": text }));
        self.push(json!({ "type": "messageEnded", "messageId": "m", "finishReason": "STOP" }));
        seq
    }

    pub fn note(&mut self, kind: &str, text: &str) -> u64 {
        self.push(json!({ "type": "harnessNote", "taskId": "t", "kind": kind, "text": text }))
    }

    pub fn finish(&mut self, task: &str) {
        self.push(json!({ "type": "taskFinished", "taskId": task, "by": "user" }));
        self.state(task, "finished");
    }

    /// Everything before `up_to` is replaced; the open task began at `start`, and the user's words may take this many tokens.
    pub fn summary(&mut self, up_to: u64, start: u64, words: u64, text: &str) {
        let mut record = json!({ "type": "historySummarised", "taskId": "t", "upToSeq": up_to, "text": text, "model": "gemini-helium" });
        record[WORDS_FIELD] = json!(words);
        record[TASK_START_FIELD] = json!(start);
        self.push(record);
    }

    pub fn history(&self) -> ChatHistory {
        ChatHistory::from_records(&self.records)
    }

    /// The texts a request to this provider begins its messages with.
    pub fn texts(&self, provider: ProviderId) -> Vec<String> {
        let messages = self.history().messages_for(provider, None);
        messages.iter().map(text_of).collect()
    }
}

fn text_of(message: &Message) -> String {
    match &message.parts[0] {
        Part::Text { text, .. } => text.clone(),
        other => format!("{other:?}"),
    }
}

/// The lines of a summary's message that are not svapna's own.
pub fn told(message: &str) -> Vec<&str> {
    assert!(message.starts_with(HARNESS_NOTE_PREFIX), "{message}");
    message
        .lines()
        .filter_map(|l| l.strip_prefix("| "))
        .collect()
}
