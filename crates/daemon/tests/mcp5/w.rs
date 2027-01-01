//! What the window gets of a call: its line in the chat, the stages before it, and what was sent and came back.

use std::time::Duration;

use serde_json::{Value, json};

use crate::h::Window;
use crate::s::*;
use crate::support::{D, Reply, say};

/// The lines of the results among these events or records, in order; null for a result without one.
pub fn lines(events: &[Value]) -> Vec<Value> {
    let results = events.iter().filter(|e| e["type"] == "toolResult");
    results.map(|e| e["outside"].clone()).collect()
}

/// How a line says that the call ended, and whether it was sent.
pub fn went(line: &Value) -> (&str, bool) {
    let how = line["how"].as_str().unwrap_or("no line");
    (how, line["sent"] == true)
}

/// Runs one use, answered so at every card, and gives its line.
pub async fn line_of(s: &mut S, used: Reply, answer: &'static str) -> Value {
    let events = s.run([used, say("ok")], answer).await;
    let mut lines = lines(&events);
    assert_eq!(lines.len(), 1, "{lines:?}");
    lines.remove(0)
}

/// The server and the stage of every start and every call that went out, in order.
pub fn stages(events: &[Value]) -> Vec<(String, String)> {
    let told = events.iter().filter(|e| e["type"] == "toolProgress");
    let text = |value: &Value| value.as_str().expect("a text").to_owned();
    told.map(|e| (text(&e["server"]), text(&e["stage"])))
        .collect()
}

/// The chat's stored results, oldest first.
pub fn stored(s: &S) -> Vec<Value> {
    let mut records = s.t.d.messages(&s.chat);
    records.retain(|r| r["type"] == "toolResult");
    records
}

/// What a stored result's call sent and got.
pub async fn detail_of(s: &mut S, result: &Value, with_kept: bool) -> Value {
    let mut params = json!({ "chatId": s.chat, "seq": result["seq"] });
    if with_kept {
        params["withKept"] = json!(true);
    }
    let answer = s.a.done("chat.toolResult", params).await;
    assert_eq!(answer["modelCopy"], result["modelCopy"], "as it was");
    answer["outside"].clone()
}

/// What the last call sent and got.
pub async fn detail(s: &mut S) -> Value {
    let last = stored(s).pop().expect("a result");
    detail_of(s, &last, false).await
}

/// Everything a window that opens the chat now is sent of it.
pub async fn replayed(d: &D, chat: &str, window: &mut Window) -> Vec<Value> {
    let records = d.messages(chat);
    let last = &records.last().expect("a record")["seq"];
    let params = json!({ "chatId": chat, "afterSeq": 0 });
    let _ = window.done("chat.subscribe", params).await;
    let mut events = Vec::new();
    loop {
        let next = window.c.chat_event(chat, Duration::from_secs(60));
        let next = next.await.expect("the rest of the chat");
        events.push(next["event"].clone());
        if next["seq"] == *last {
            return events;
        }
    }
}
