//! A chat as its records tell it, and what a request would hold of it in a few words.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use svapna_agent::ChatHistory;
use svapna_agent::pictures::PicturesRead;
use svapna_protocol::{ChatPicture, ProviderId};
use svapna_provider::types::PictureData;
use svapna_provider::{Message, Part, Role};

pub const CLAUDE: ProviderId = ProviderId::Claude;
pub const GEMINI: ProviderId = ProviderId::Gemini;

pub fn map(record: Value) -> Map<String, Value> {
    let Value::Object(map) = record else {
        panic!("no record: {record}");
    };
    map
}

/// The picture with this number: 1920x1080, its id made of its number.
pub fn picture(number: u32) -> ChatPicture {
    let kind = if number.is_multiple_of(2) {
        "image/png"
    } else {
        "image/jpeg"
    };
    let picture = json!({
        "id": format!("{number:032x}"), "number": number, "type": kind,
        "width": 1_920, "height": 1_080, "bytes": 1_000, "sha256": "0".repeat(64),
    });
    serde_json::from_value(picture).expect("a picture")
}

#[derive(Default)]
pub struct Book {
    pub records: Vec<Map<String, Value>>,
    pub history: ChatHistory,
    numbers: u32,
    tasks: usize,
    /// The pictures whose files are gone.
    pub gone: BTreeSet<u32>,
    /// The seq of the message that opened the task.
    start: Option<u64>,
}

impl Book {
    pub fn put(&mut self, record: Value) -> u64 {
        let seq = self.records.len() as u64 + 1;
        let mut record = map(record);
        record.insert("seq".to_owned(), json!(seq));
        self.history.apply(&record);
        self.records.push(record);
        seq
    }

    /// The user's message with this many new pictures.
    pub fn message(&mut self, text: &str, pictures: u32) -> u64 {
        let first = self.numbers + 1;
        self.numbers += pictures;
        let pictures: Vec<ChatPicture> = (first..=self.numbers).map(picture).collect();
        let mut record = json!({
            "type": "userMessage", "messageId": format!("m{}", self.records.len()),
            "spans": [{ "text": text, "origin": "typed" }],
        });
        if !pictures.is_empty() {
            record["pictures"] = json!(pictures);
        }
        self.put(record)
    }

    pub fn state(&mut self, state: &str) {
        let task = format!("t{}", self.tasks);
        self.put(json!({ "type": "taskState", "taskId": task, "state": state }));
    }

    /// A message that opens the next task.
    pub fn opens(&mut self, text: &str, pictures: u32) {
        self.start = Some(self.message(text, pictures));
        self.tasks += 1;
        self.state("running");
    }

    /// A message that goes on with the task.
    pub fn goes_on(&mut self, text: &str, pictures: u32) {
        self.message(text, pictures);
        self.state("running");
    }

    /// An answer of this model that ends so.
    pub fn answered(&mut self, model: &str, text: &str, reason: &str) {
        self.put(json!({ "type": "messageStarted", "messageId": "a", "model": model }));
        self.put(json!({ "type": "partEnd", "messageId": "a", "partIndex": 0, "text": text }));
        self.put(json!({ "type": "messageEnded", "messageId": "a", "finishReason": reason }));
    }

    pub fn deletes(&mut self, number: u32) {
        let id = picture(number).id;
        self.put(json!({ "type": "pictureDeleted", "id": id, "number": number }));
    }

    /// The same chat after a restart.
    pub fn restarts(&mut self) {
        let text: Vec<String> = self
            .records
            .iter()
            .map(|r| serde_json::to_string(r).expect("JSON"))
            .collect();
        let records: Vec<Map<String, Value>> = text
            .iter()
            .map(|line| serde_json::from_str(line).expect("a record"))
            .collect();
        let history = ChatHistory::from_records(&records);
        assert_eq!(history, self.history, "a restart changes nothing");
        self.history = history;
    }

    /// What the store could read for a request.
    pub fn read(&self, is_model_able: bool) -> PicturesRead {
        let held = self.history.pictures().held();
        let there = held.filter(|picture| !self.gone.contains(&picture.number));
        PicturesRead {
            is_model_able,
            data: there
                .map(|p| (p.id.clone(), PictureData::new(format!("DATA{}", p.number))))
                .collect(),
        }
    }

    pub fn request(&self, provider: ProviderId, is_model_able: bool) -> Vec<Message> {
        let read = self.read(is_model_able);
        self.history.messages_for(provider, self.start, &read)
    }

    /// The numbers of the pictures the next request holds.
    pub fn sent(&self) -> Vec<u32> {
        let all = self.request(CLAUDE, true);
        let parts = all.iter().flat_map(|message| &message.parts);
        parts.filter_map(number_of).collect()
    }

    /// The user's messages of the next request, their parts in a few words.
    pub fn user(&self, provider: ProviderId, is_model_able: bool) -> Vec<Vec<String>> {
        let all = self.request(provider, is_model_able);
        let users = all.iter().filter(|message| message.role == Role::User);
        users
            .map(|message| message.parts.iter().map(words).collect())
            .collect()
    }
}

fn number_of(part: &Part) -> Option<u32> {
    let Part::Picture { id, .. } = part else {
        return None;
    };
    Some(u32::from_str_radix(id, 16).expect("a number"))
}

/// A text as it is, a picture as `<number>`.
pub fn words(part: &Part) -> String {
    match part {
        Part::Text { text, .. } => text.clone(),
        Part::Picture { .. } => format!("<{}>", number_of(part).expect("a picture")),
        other => format!("{other:?}"),
    }
}
