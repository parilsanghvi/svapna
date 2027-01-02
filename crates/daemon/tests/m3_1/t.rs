//! The memory tools' calls, what is stored of them, and what a request says of them.

use serde_json::{Value, json};

use crate::support::{Client, Req, Step, call, cut_off, gate, turn};
use crate::w::*;

pub const NONE: &str = "No such memory.";
pub const LARGE: &str = "That memory is too large to open.";
pub const ONLY: &str =
    "Only memories listed in the Memory section or opened in this task can be recorded.";
pub const NOTE: &str = "The note was not kept: it has characters svapna doesn't store.";
pub const OUT: &str = "svapna's memory is not available right now. Carry on without it.";
/// M2-A10's golden files, the only copies.
pub const OPEN_FULL: &str = include_str!("../../../memory/tests/golden/open_full.txt");
pub const OPEN_BARE: &str = include_str!("../../../memory/tests/golden/open_bare.txt");

/// The eight tools every task has.
pub const TOOLS: [&str; 8] = [
    "read_file",
    "list",
    "search",
    "edit_file",
    "write_file",
    "run_shell",
    "finish_task",
    "propose_plan",
];

/// `memory_open` of this id.
pub fn mo(id: &str) -> Value {
    call("memory_open", &json!({ "id": id }))
}

/// `memory_applied` of these ids.
pub fn ma(ids: &[&str]) -> Value {
    call("memory_applied", &json!({ "ids": ids }))
}

/// The same with a note.
pub fn noted(ids: &[&str], note: &str) -> Value {
    call("memory_applied", &json!({ "ids": ids, "note": note }))
}

pub fn finish() -> Value {
    call("finish_task", &json!({ "summary": "done" }))
}

/// A stored tool result.
#[derive(Debug, Clone, PartialEq)]
pub struct Got {
    pub name: String,
    pub outcome: String,
    /// The model's text.
    pub text: String,
    pub display: String,
    /// TR-M.
    pub memory: Value,
    pub at: Value,
    pub record: Value,
}

impl Got {
    pub fn of(record: &Value) -> Self {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let copy = &record["modelCopy"];
        let given = if copy["output"].is_string() {
            &copy["output"]
        } else {
            &copy["message"]
        };
        Self {
            name: text(&record["name"]),
            outcome: text(&record["outcome"]),
            text: text(given),
            display: text(&record["display"]),
            memory: record["memory"].clone(),
            at: record["at"].clone(),
            record: record.clone(),
        }
    }

    /// Its outcome and text.
    pub fn answer(&self) -> (&str, &str) {
        (&self.outcome, &self.text)
    }
}

/// The results among these records, oldest first.
pub fn results_in(records: &[Value]) -> Vec<Got> {
    let results = records.iter().filter(|r| r["type"] == "toolResult");
    results.map(Got::of).collect()
}

pub fn results(w: &W, chat: &str) -> Vec<Got> {
    results_in(&w.d().messages(chat))
}

/// One message whose run makes these turns of calls and then only talks; the new results.
pub async fn calls(w: &W, c: &mut Client, chat: &str, turns: &[&[Value]]) -> Vec<Got> {
    let before = results(w, chat).len();
    for parts in turns {
        w.tt.push(turn(parts, "STOP"));
    }
    w.tt.push(cut_off("ok"));
    ended(w, c, chat, "waiting").await;
    results(w, chat).split_off(before)
}

/// The same, its last turn `finish_task`.
pub async fn calls_and_fin(w: &W, c: &mut Client, chat: &str, turns: &[&[Value]]) -> Vec<Got> {
    let before = results(w, chat).len();
    for parts in turns {
        w.tt.push(turn(parts, "STOP"));
    }
    w.tt.push(fin("done"));
    ended(w, c, chat, "finished").await;
    results(w, chat).split_off(before)
}

/// The same as `calls`, the model answering turn `n` only once `before(n)` has returned.
pub async fn staged(
    w: &W,
    c: &mut Client,
    chat: &str,
    turns: &[&[Value]],
    before: impl FnMut(usize),
) -> Vec<Got> {
    staged_to(w, c, chat, turns, "waiting", before).await
}

/// The same for a run that ends in this state, by its last turn when that is `finished`.
pub async fn staged_to(
    w: &W,
    c: &mut Client,
    chat: &str,
    turns: &[&[Value]],
    end: &str,
    mut before: impl FnMut(usize),
) -> Vec<Got> {
    let old = results(w, chat).len();
    let asked = w.tt.model_requests().len();
    let mut gates = Vec::new();
    for parts in turns {
        let open = gate();
        let step = Step::Gate(std::sync::Arc::clone(&open));
        w.tt.push(turn(parts, "STOP").with_step(0, step));
        gates.push(open);
    }
    if end == "waiting" {
        w.tt.push(cut_off("ok"));
    }
    let sent = w.d().send(c, chat, "go").await;
    assert!(sent.get("result").is_some(), "{sent}");
    for (n, open) in gates.iter().enumerate() {
        let count = || w.tt.model_requests().len();
        until("the request", || count() > asked + n).await;
        before(n);
        open.add_permits(1);
    }
    let events = w.d().collect(c, chat).await;
    let last = events.iter().rfind(|(_, e)| e["type"] == "taskState");
    let last = &last.expect("a state").1;
    assert_eq!(last["state"], end, "{last}");
    w.quiet().await;
    results(w, chat).split_off(old)
}

/// One message whose run ends in this state; its events.
pub async fn ended(w: &W, c: &mut Client, chat: &str, state: &str) -> Vec<Value> {
    let events = w.d().run(c, chat, "go").await;
    let events: Vec<Value> = events.into_iter().map(|(_, event)| event).collect();
    let last = events.iter().rfind(|e| e["type"] == "taskState");
    let last = last.expect("a state");
    assert_eq!(last["state"], state, "{last}\n{events:#?}");
    w.quiet().await;
    assert_eq!(w.tt.remaining(), 0, "every scripted turn was asked for");
    events
}

/// The chat's `finished` records.
pub fn finished(w: &W, chat: &str) -> Vec<Value> {
    let mut all = w.d().tasks(chat);
    all.retain(|r| r["type"] == "finished");
    all
}

/// The chat's newest `taskFinished`, as stored.
#[track_caller]
pub fn closed(w: &W, chat: &str) -> Value {
    let records = w.d().messages(chat);
    let close = records.iter().rfind(|r| r["type"] == "taskFinished");
    close.expect("a close").clone()
}

/// FM of the chat's newest closed task.
#[track_caller]
pub fn fm(w: &W, chat: &str) -> Value {
    finished(w, chat).last().expect("a finished task")["memory"].clone()
}

/// The declared tools, in order.
pub fn declared(req: &Req) -> Vec<Value> {
    let tools = &req.body["tools"][0]["functionDeclarations"];
    tools.as_array().expect("tools").clone()
}

pub fn tool_names(req: &Req) -> Vec<String> {
    let name = |tool: &Value| tool["name"].as_str().expect("a name").to_owned();
    declared(req).iter().map(name).collect()
}

/// The names of the tools of a task that has the memory tools, or hasn't.
pub fn names(offered: bool) -> Vec<String> {
    let mut all: Vec<String> = TOOLS.iter().map(|name| (*name).to_owned()).collect();
    if offered {
        all.extend(["memory_open".to_owned(), "memory_applied".to_owned()]);
    }
    all
}

/// Every tool result a request sends: its name, whether it says `output`, and its text.
pub fn responses(req: &Req) -> Vec<(String, bool, String)> {
    let contents = req.body["contents"].as_array().expect("contents");
    let parts = contents
        .iter()
        .flat_map(|c| c["parts"].as_array().into_iter().flatten());
    parts
        .filter_map(|part| part.get("functionResponse"))
        .map(|given| {
            let response = &given["response"];
            let ok = response["output"].is_string();
            let text = if ok {
                &response["output"]
            } else {
                &response["error"]
            };
            (
                given["name"].as_str().expect("a name").to_owned(),
                ok,
                text.as_str()
                    .unwrap_or_else(|| panic!("{given}"))
                    .to_owned(),
            )
        })
        .collect()
}

/// The texts of a request's results of one tool.
pub fn texts_of(req: &Req, name: &str) -> Vec<String> {
    let of = responses(req).into_iter().filter(|(n, ..)| n == name);
    of.map(|(.., text)| text).collect()
}

/// CB4's stub of an earlier call.
pub fn stub(display: &str) -> String {
    format!(
        "[shortened by svapna: {display}, from an earlier task. Run or read it again if you need it.]"
    )
}

fn plant(w: &W) -> std::path::PathBuf {
    w.lab().repo().join("commondir")
}

/// Makes memory unavailable under a running daemon, as a file git would follow elsewhere does.
pub fn lose(w: &W) {
    crate::h::put(&plant(w), "..\n");
    let state = w.repo().recheck(Some(crate::h::real_git())).state;
    assert_eq!(state, svapna_memory::StateName::Unavailable);
}

/// Takes that away and has memory look again.
pub fn find(w: &W) -> svapna_memory::StateName {
    std::fs::remove_file(plant(w)).expect("the plant");
    w.repo().recheck(Some(crate::h::real_git())).state
}

/// SO (RC1): what the records keep of memory is in no event, answer or request.
pub async fn nothing_stored_is_sent(w: &W, c: &mut Client, chat: &str) {
    let mut sent = Vec::new();
    for (method, params) in [
        ("chat.get", json!({ "chatId": chat })),
        ("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 })),
    ] {
        let r = c.call(method, params).await;
        assert!(r.get("result").is_some(), "{method}: {r}");
        sent.push(r);
    }
    let records = w.d().messages(chat);
    let last = records.last().expect("a record")["seq"]
        .as_u64()
        .expect("seq");
    let mut results = 0;
    let mut replaying = false;
    loop {
        let wait = std::time::Duration::from_secs(20);
        let note = c.chat_event(chat, wait).await.expect("a replayed event");
        // A live event, such as a background `taskBroughtBack`, can be queued ahead of the replay.
        replaying |= note["seq"] == records[0]["seq"];
        if !replaying {
            sent.push(note);
            continue;
        }
        let event = &note["event"];
        if event["type"] == "toolResult" {
            results += 1;
            let keys: Vec<&String> = event.as_object().expect("an event").keys().collect();
            for key in keys {
                let known = ["type", "callId", "name", "outcome", "display"];
                assert!(known.contains(&key.as_str()), "{key} in {event}");
            }
        }
        let done = note["seq"].as_u64() == Some(last);
        sent.push(note);
        if done {
            break;
        }
    }
    let stored = records.iter().filter(|r| r["type"] == "toolResult");
    assert_eq!(results, stored.count(), "every result was replayed");
    for record in &records {
        if record["type"] == "toolResult" {
            let params = json!({ "chatId": chat, "seq": record["seq"] });
            sent.push(c.call("chat.toolResult", params).await);
        }
    }
    let requests = w.tt.model_requests();
    let texts = sent
        .iter()
        .map(Value::to_string)
        .chain(requests.iter().map(|r| r.body.to_string()));
    for text in texts {
        for never in [
            "\"inRoot\"",
            "\"offered\"",
            "\"declared\"",
            "\"listed\"",
            "\"refused\"",
            "\"applied\"",
            "notOpened",
            "\"memory\":",
        ] {
            assert!(!text.contains(never), "{never} in {text}");
        }
    }
}
