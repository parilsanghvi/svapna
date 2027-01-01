//! Records from before the kind existed, and runs that were cut off (T-C1-15, 22, 25).

use serde_json::{Map, Value, json};
use svapna_agent::{ChatHistory, RepairSettings, repair_history};
use svapna_store::ChatId;
use svapna_store::layout::messages_path;

use crate::rig::{CLAUDE, GEMINI, Rig};

fn put(rig: &Rig, chat: &ChatId, record: &Value) {
    let body = record.as_object().expect("a record");
    rig.store.append_message(chat, body).expect("stored");
}

/// A chat killed in its first task: the message has its text, and its end only as `ended`.
fn cut(rig: &Rig, model: &str, ended: Option<&Value>) -> (ChatId, String) {
    let chat = rig.chat();
    let task = rig.open_task(&chat, model, "hello");
    let running = json!({ "type": "taskState", "taskId": task, "state": "running" });
    put(rig, &chat, &running);
    let id = json!({ "type": "messageStarted", "messageId": "m1", "role": "model" });
    put(rig, &chat, &id);
    if let Some(ended) = ended {
        let text = json!({ "type": "partEnd", "messageId": "m1", "partIndex": 0, "text": "Hi." });
        put(rig, &chat, &text);
        put(rig, &chat, ended);
    }
    (chat, task)
}

/// Repairs the chat as a start does, and answers the new records; what was there stays, byte for byte.
fn repair(rig: &Rig, chat: &ChatId, model: &str) -> Vec<Value> {
    let file = messages_path(rig.store.root(), chat);
    let before = std::fs::read(&file).expect("the records");
    let settings = RepairSettings {
        model: Some(model.to_owned()),
        prompt_version: 1,
    };
    let history = || {
        let stored = rig.store.load_chat(chat).expect("the chat").messages;
        ChatHistory::from_records(&stored)
    };
    let new = repair_history(&rig.store, chat, &mut history(), &settings).expect("a repair");
    let again = repair_history(&rig.store, chat, &mut history(), &settings).expect("a second");
    assert!(again.is_empty(), "{again:?}");
    let after = std::fs::read(&file).expect("the records");
    assert!(after.starts_with(&before), "a stored record was rewritten");
    let new = new.iter().map(|(_, event)| serde_json::to_value(event));
    new.map(|event| event.expect("an event")).collect()
}

fn ended(reason: &str, kind: Option<&str>) -> Value {
    let mut record = Map::new();
    record.insert("type".to_owned(), json!("messageEnded"));
    record.insert("messageId".to_owned(), json!("m1"));
    record.insert("finishReason".to_owned(), json!(reason));
    if let Some(kind) = kind {
        record.insert("finishKind".to_owned(), json!(kind));
    }
    Value::Object(record)
}

/// The version before left such a task waiting, for both words.
#[test]
fn t15_a_record_without_a_kind_repairs_as_before() {
    let rig = Rig::new("c1t15");
    for (reason, kind) in [
        ("STOP", None),
        ("STOP", Some("answered")),
        ("MAX_TOKENS", None),
        ("MAX_TOKENS", Some("cutOff")),
        ("end_turn", Some("answered")),
    ] {
        let (chat, task) = cut(&rig, GEMINI, Some(&ended(reason, kind)));
        let new = repair(&rig, &chat, GEMINI);
        assert_eq!(
            new,
            [json!({ "type": "taskState", "taskId": task, "state": "waiting" })],
            "{reason} {kind:?}"
        );
    }
}

#[test]
fn t22_the_row_of_a_cut_off_call_names_its_provider() {
    let rig = Rig::new("c1t22d");
    for (model, provider) in [(CLAUDE, "claude"), (GEMINI, "gemini")] {
        let (chat, task) = cut(&rig, model, None);
        let new = repair(&rig, &chat, model);
        let end = new.iter().find(|event| event["type"] == "messageEnded");
        let end = end.expect("the open message is closed");
        assert_eq!(end["finishReason"], "interruptedByRestart");
        let stored = rig.stored(&chat, "messageEnded");
        assert!(stored[0].get("finishKind").is_none(), "nothing is known");
        let rows = rig.rows(&chat);
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (&rows[0]["provider"], &rows[0]["model"]),
            (&json!(provider), &json!(model))
        );
        assert_eq!(rows[0]["owner"], json!(task));
        assert_eq!(rows[0]["inputTokens"], Value::Null);
        assert!(rows[0].get("cacheWriteTokens").is_none());
    }
}
