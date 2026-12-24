//! The P1.6 harness on top of P1.4's support and P1.5's h: queue calls, the queue file, notification gathering and the QA reference run.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

pub use crate::h::*;

/// I8's provider-error note, with its prefix (C11).
pub const PE_NOTE: &str = "[svapna harness note, not from the user] The previous request stopped on a provider error. Continue the task from where it stopped.";

pub fn a() -> Value {
    json!([{ "text": "first", "origin": "typed" }])
}

pub fn b() -> Value {
    json!([{ "text": "second ", "origin": "typed" }, { "text": "PASTE", "origin": "pasted" }])
}

pub fn typed(s: &str) -> Value {
    json!([{ "text": s, "origin": "typed" }])
}

pub async fn queue(c: &mut Client, chat: &str, spans: Value) -> Value {
    c.call("chat.queue", json!({ "chatId": chat, "spans": spans }))
        .await
}

pub async fn unqueue(c: &mut Client, chat: &str, id: &str) -> Value {
    c.call("chat.unqueue", json!({ "chatId": chat, "queueId": id }))
        .await
}

/// The queue id of an accepted `chat.queue`, checking `delivered`.
#[track_caller]
pub fn qid(r: &Value, delivered: bool) -> String {
    assert_eq!(r["result"]["delivered"], json!(delivered), "{r}");
    r["result"]["queueId"]
        .as_str()
        .unwrap_or_else(|| panic!("no queueId: {r}"))
        .to_owned()
}

pub fn queue_path(home: &Path, chat: &str) -> PathBuf {
    home.join("chats").join(chat).join("queue.json")
}

/// `queue.json`, or `None` when there is none.
pub fn queue_file(d: &D, chat: &str) -> Option<Value> {
    let text = std::fs::read_to_string(queue_path(d.home(), chat)).ok()?;
    Some(serde_json::from_str(&text).expect("queue.json is JSON"))
}

/// The queue ids of one list (`pending` or `returned`) of a queue file or notification; none for a missing file.
pub fn ids(q: Option<&Value>, list: &str) -> Vec<String> {
    q.and_then(|q| q[list].as_array()).map_or_default(|l| {
        l.iter()
            .filter_map(|e| e["queueId"].as_str().map(str::to_owned))
            .collect()
    })
}

/// Every line until `chat`'s `chat.stateChanged` leaves `running` (or `wait` passes), set-aside notes first.
pub async fn pull_until_settled(c: &mut Client, chat: &str, wait: Duration) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let deadline = Instant::now() + wait;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let Some(v) = c.next_note(left).await else {
            return out;
        };
        let done = v["method"] == "chat.stateChanged"
            && v["params"]["chatId"] == chat
            && v["params"]["state"] != "running";
        out.push(v);
        if done {
            return out;
        }
    }
}

/// Every line that arrives within `wait`, set-aside notes first.
pub async fn pull(c: &mut Client, wait: Duration) -> Vec<Value> {
    let mut out: Vec<Value> = c.notes.drain(..).collect();
    let deadline = Instant::now() + wait;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return out;
        }
        match c.next_note(left).await {
            Some(v) => out.push(v),
            None => return out,
        }
    }
}

/// The params of the notifications with `method` (and, if given, `chatId`).
pub fn of(notes: &[Value], method: &str, chat: Option<&str>) -> Vec<Value> {
    notes
        .iter()
        .filter(|n| n["method"] == method && chat.is_none_or(|c| n["params"]["chatId"] == c))
        .map(|n| n["params"].clone())
        .collect()
}

/// The user message records, as (`queueId` or "", joined text).
pub fn users(recs: &[Value]) -> Vec<(String, String)> {
    recs.iter()
        .filter(|r| r["type"] == "userMessage")
        .map(|r| {
            (
                r["queueId"].as_str().unwrap_or_default().to_owned(),
                r["spans"]
                    .as_array()
                    .map_or_default(|s| s.iter().filter_map(|x| x["text"].as_str()).collect()),
            )
        })
        .collect()
}

/// A content's role and its parts' kinds and texts, briefly ("user text first", "user fr list").
pub fn content(c: &Value) -> String {
    let role = c["role"].as_str().unwrap_or_default();
    let parts: Vec<String> = c["parts"].as_array().map_or_default(|p| {
        p.iter()
            .map(|x| {
                if let Some(t) = x["text"].as_str() {
                    format!("text {t}")
                } else if let Some(n) = x["functionResponse"]["name"].as_str() {
                    format!("fr {n}")
                } else if let Some(n) = x["functionCall"]["name"].as_str() {
                    format!("fc {n}")
                } else {
                    "other".to_owned()
                }
            })
            .collect()
    });
    format!("{role} {}", parts.join(" | "))
}

/// The last `n` contents of a request, briefly.
pub fn tail(body: &Value, n: usize) -> Vec<String> {
    let all = body["contents"].as_array().cloned().unwrap_or_default();
    all[all.len().saturating_sub(n)..]
        .iter()
        .map(content)
        .collect()
}

/// A record briefly, with user messages' queue id marker and text.
pub fn brief6(r: &Value) -> String {
    if r["type"] == "userMessage" {
        let text: String = r["spans"]
            .as_array()
            .map_or_default(|s| s.iter().filter_map(|x| x["text"].as_str()).collect());
        let q = if r.get("queueId").is_some() { " q" } else { "" };
        return format!("userMessage{q} {text}");
    }
    brief(r)
}

pub fn briefs6(recs: &[Value]) -> Vec<String> {
    recs.iter().map(brief6).collect()
}

/// Waits until `cond` holds on the chat's records, for up to `wait`.
pub async fn wait_until(d: &D, chat: &str, wait: Duration, cond: impl Fn(&[Value]) -> bool) {
    let deadline = Instant::now() + wait;
    loop {
        let recs = d.messages(chat);
        if cond(&recs) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "condition never held: {:#?}",
            briefs6(&recs)
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Waits until the chat's queue file satisfies `cond` (a missing file passes `None`).
pub async fn wait_queue(d: &D, chat: &str, cond: impl Fn(Option<&Value>) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let q = queue_file(d, chat);
        if cond(q.as_ref()) {
            return;
        }
        assert!(Instant::now() < deadline, "queue never matched: {q:?}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// QA's first turn: "Looking.", held on `g`, then `list`; its second turn says "Done.".
pub fn push_qa(d: &D, g: &std::sync::Arc<tokio::sync::Semaphore>) {
    push_qa_to(d, g, say("Done."));
}

/// QA, its second turn being `last`.
pub fn push_qa_to(d: &D, g: &std::sync::Arc<tokio::sync::Semaphore>, last: Reply) {
    d.tt.push(
        Reply::sse(&[
            chunk(&[text("Looking.")], None),
            chunk(&[call("list", &json!({}))], None),
            chunk(&[], Some("STOP")),
        ])
        .with_step(1, Step::Gate(g.clone())),
    );
    d.tt.push(last);
}

/// A running answer held at its first byte until `g` opens: `say(text)`.
pub fn held_say(g: &std::sync::Arc<tokio::sync::Semaphore>, s: &str) -> Reply {
    say(s).with_step(0, Step::Gate(g.clone()))
}

/// Strips the stored-only fields P1.6 adds (`queueId`) on top of P1.4's (G1).
pub fn as_event6(record: &Value) -> Value {
    let mut e = as_event(record);
    if let Some(o) = e.as_object_mut() {
        o.remove("queueId");
    }
    e
}

/// Copies a home's chats, usage and projects as a kill would leave them.
pub fn copy_home(from: &Path) -> Root {
    let home = Root::new("p16-seed");
    for sub in ["chats", "usage", "projects"] {
        let src = from.join(sub);
        if src.exists() {
            copy_dir(&src, &home.path.join(sub));
        }
    }
    home
}

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("dir");
    for e in std::fs::read_dir(from)
        .expect("read")
        .filter_map(Result::ok)
    {
        let p = e.path();
        let t = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &t);
        } else {
            std::fs::copy(&p, &t).expect("copy");
        }
    }
}

/// Keeps the first `k` lines of a chat's `messages.jsonl` and marks `meta.json` running, as a kill leaves it.
pub fn cut_at(home: &Path, chat: &str, k: usize) {
    let dir = home.join("chats").join(chat);
    let text = std::fs::read_to_string(dir.join("messages.jsonl")).expect("messages");
    let kept: String = text.lines().take(k).map(|l| format!("{l}\n")).collect();
    std::fs::write(dir.join("messages.jsonl"), kept).expect("cut");
    let mut meta: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("meta.json")).expect("meta"))
            .expect("meta json");
    meta["state"] = json!("running");
    meta["lastSeq"] = json!(k.min(2));
    std::fs::write(dir.join("meta.json"), meta.to_string()).expect("meta");
}

/// Writes `queue.json` with these pending entries (queue id, spans).
pub fn write_queue(home: &Path, chat: &str, pending: &[(&str, Value)]) {
    let entries: Vec<Value> = pending
        .iter()
        .map(|(id, spans)| json!({ "queueId": id, "spans": spans }))
        .collect();
    std::fs::write(
        queue_path(home, chat),
        json!({ "v": 1, "pending": entries, "returned": [] }).to_string(),
    )
    .expect("queue.json");
}
