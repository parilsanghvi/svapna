//! A chat's records changed by hand, as a cut or an earlier version would have left them (i426-repairs-tests.md, 431).

use std::path::Path;

use serde_json::{Value, json};

/// The stored field that says whether a failed call was ended by the user's Stop.
pub const MARK: &str = "stoppedByUser";

/// Lets `change` at the chat's records, numbers them again and leaves the chat as running, as a cut does.
pub fn rewrite(home: &Path, chat: &str, change: impl FnOnce(&mut Vec<Value>)) {
    let dir = home.join("chats").join(chat);
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).expect("a file");
    let text = read("messages.jsonl");
    let each = text.lines().map(serde_json::from_str);
    let mut records: Vec<Value> = each.collect::<Result<_, _>>().expect("records");
    change(&mut records);
    let mut lines = String::new();
    for (at, record) in records.iter_mut().enumerate() {
        record["seq"] = json!(at + 1);
        lines.push_str(&record.to_string());
        lines.push('\n');
    }
    std::fs::write(dir.join("messages.jsonl"), lines).expect("messages");
    let mut meta: Value = serde_json::from_str(&read("meta.json")).expect("meta");
    meta["state"] = json!("running");
    meta["lastSeq"] = json!(records.len());
    std::fs::write(dir.join("meta.json"), meta.to_string()).expect("meta");
}

/// Takes the mark away, as an earlier version stored them; gives how many had one.
pub fn without_marks(records: &mut [Value]) -> usize {
    let fields = records.iter_mut().filter_map(Value::as_object_mut);
    fields.filter_map(|fields| fields.remove(MARK)).count()
}

pub fn without_the_stop(records: &mut Vec<Value>) {
    records.retain(|one| one["type"] != "cancelRequested");
}
