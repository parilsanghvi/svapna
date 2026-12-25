//! Record builders for the shortener units: a chat's stored records with their seqs, the `contents` a task's request sends, and DIFF.

use serde_json::{Map, Value, json};
use svapna_agent::ChatHistory;
use svapna_provider::gemini::request::request_body;
use svapna_provider::{CallRequest, Message};

/// PFX: how every stub begins (CB4).
pub const PFX: &str = "[shortened by svapna:";

/// The `closed` note's text (P2.5 Q7).
pub const CLOSED_NOTE: &str = "[svapna harness note, not from the user] The user closed the previous task; its changes were kept and committed.";

/// The `discarded` note's text (P2.5 Q7).
pub const DISCARDED_NOTE: &str = "[svapna harness note, not from the user] The user discarded the previous task's changes; the files are back as they were when that task started. Read before you edit.";

/// ARGSTUB(display).
pub fn argstub(display: &str) -> String {
    format!(
        "[shortened by svapna: {display}, from an earlier task. Read the file if you need its current text.]"
    )
}

/// CMDSTUB(display).
pub fn cmdstub(display: &str) -> String {
    format!("[shortened by svapna: a long command from an earlier task, {display}.]")
}

/// RESSTUB(display).
pub fn resstub(display: &str) -> String {
    format!(
        "[shortened by svapna: {display}, from an earlier task. Run or read it again if you need it.]"
    )
}

/// HANDOFF(paths).
pub fn handoff(paths: &str) -> String {
    format!(
        "[svapna harness note, not from the user] The previous task is finished. Its summary is in your finish_task call above. Files it changed: {paths}. File contents and long results from earlier tasks are shortened in this history; read a file again before you rely on it."
    )
}

/// BIG(n): n ASCII bytes, `x` with a LF after every 80.
pub fn big(n: usize) -> String {
    (1..=n)
        .map(|i| if i % 81 == 0 { '\n' } else { 'x' })
        .collect()
}

/// WIDE(n): n times `é`, 2n bytes.
pub fn wide(n: usize) -> String {
    "é".repeat(n)
}

/// SIG(64): a fake thought signature, 88 base64 characters.
pub fn sig() -> String {
    format!("{}==", "A".repeat(86))
}

/// A chat's stored records, each with its seq; every call gets a Gemini id `G<n>` and svapna id `call_<n>`, the first call of a turn a thought signature.
#[derive(Default)]
pub struct Chat {
    pub records: Vec<Value>,
    calls: usize,
}

impl Chat {
    /// Stores a record with the next seq; answers that seq.
    pub fn push(&mut self, mut record: Value) -> u64 {
        let seq = u64::try_from(self.records.len()).expect("seq") + 1;
        record["seq"] = json!(seq);
        record["v"] = json!(1);
        self.records.push(record);
        seq
    }

    /// A typed message that opens or continues `task`, and the run's `taskState running`; answers the message's seq.
    pub fn user(&mut self, task: &str, text: &str) -> u64 {
        let id = format!("u{}", self.records.len());
        let seq = self.push(json!({ "type": "userMessage", "messageId": id, "author": "user", "spans": [{ "text": text, "origin": "typed" }] }));
        self.state(task, "running");
        seq
    }

    /// One model turn: an optional text part, then these calls in order; answers their svapna call ids.
    pub fn turn(&mut self, text: Option<&str>, calls: &[(&str, Value)]) -> Vec<String> {
        let m = format!("m{}", self.records.len());
        self.push(json!({ "type": "messageStarted", "messageId": m, "role": "model" }));
        let mut index = 0;
        if let Some(t) = text {
            self.push(json!({ "type": "partEnd", "messageId": m, "partIndex": 0, "text": t }));
            index = 1;
        }
        let mut ids = Vec::new();
        for (i, (name, args)) in calls.iter().enumerate() {
            self.calls += 1;
            let id = format!("call_{}", self.calls);
            let mut provider = json!({ "functionCall": { "id": format!("G{}", self.calls) } });
            if i == 0 {
                provider["thoughtSignature"] = json!(sig());
            }
            self.push(json!({ "type": "toolCall", "messageId": m, "partIndex": index, "callId": id, "name": name, "args": args, "provider": provider }));
            index += 1;
            ids.push(id);
        }
        self.push(json!({ "type": "messageEnded", "messageId": m, "finishReason": "STOP" }));
        ids
    }

    /// A stored result with this model copy and display (`None`: a record with no display).
    pub fn result(&mut self, id: &str, name: &str, copy: &Value, display: Option<&str>) {
        let outcome = if copy["type"] == "ok" { "ok" } else { "error" };
        let mut record = json!({ "type": "toolResult", "callId": id, "name": name, "outcome": outcome, "modelCopy": copy });
        if let Some(d) = display {
            record["display"] = json!(d);
        }
        self.push(record);
    }

    /// An `ok` result whose output is `output`.
    pub fn ok(&mut self, id: &str, name: &str, output: &str, display: &str) {
        self.result(
            id,
            name,
            &json!({ "type": "ok", "output": output }),
            Some(display),
        );
    }

    /// A `taskState` record; answers its seq.
    pub fn state(&mut self, task: &str, state: &str) -> u64 {
        self.push(json!({ "type": "taskState", "taskId": task, "state": state }))
    }

    /// A harness note of `kind` (`None`: a resume note).
    pub fn note(&mut self, task: &str, kind: Option<&str>, text: &str) {
        let mut record = json!({ "type": "harnessNote", "taskId": task, "text": text });
        if let Some(k) = kind {
            record["kind"] = json!(k);
        }
        self.push(record);
    }

    /// A one-call `finish_task` turn closing `task` as C1 and CH1 store it: its result, `taskState finished`, then the handoff note for `paths`.
    pub fn finish(&mut self, task: &str, paths: &str) {
        let ids = self.turn(None, &[("finish_task", json!({ "summary": task }))]);
        self.closed_by_agent(task, &ids[0], paths);
    }

    /// The close of a `finish_task` call already in a turn.
    pub fn closed_by_agent(&mut self, task: &str, id: &str, paths: &str) {
        self.ok(
            id,
            "finish_task",
            "Task finished. Commit 0123456.",
            "finished the task (1 file)",
        );
        self.state(task, "finished");
        self.note(task, Some("handoff"), &handoff(paths));
    }

    /// The history of the records so far.
    pub fn history(&self) -> ChatHistory {
        let maps: Vec<Map<String, Value>> = self
            .records
            .iter()
            .map(|r| r.as_object().cloned().unwrap_or_default())
            .collect();
        ChatHistory::from_records(&maps)
    }

    /// The `contents` the task opened by the message at `start` sends now.
    pub fn contents(&self, start: u64) -> Vec<Value> {
        contents(self.history().request_messages(Some(start)))
    }

    /// FULL: the `contents` with nothing shortened.
    pub fn full(&self) -> Vec<Value> {
        contents(self.history().messages().to_vec())
    }
}

/// The `contents` a request with these messages sends.
pub fn contents(messages: Vec<Message>) -> Vec<Value> {
    let request = CallRequest {
        model: "gemini-4-hydrogen".to_owned(),
        system: String::new(),
        messages,
        tools: vec![],
        retry: svapna_provider::RetryPolicy::Standard,
        deadline: None,
        thinking_level: None,
        no_tool_calls: false,
        options: svapna_provider::CallOptions::default(),
    };
    request_body(&request)["contents"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn parts(contents: &[Value]) -> impl Iterator<Item = &Value> {
    contents
        .iter()
        .flat_map(|c| c["parts"].as_array().into_iter().flatten())
}

/// The arguments the call with Gemini id `gid` is sent with.
pub fn call_args(contents: &[Value], gid: &str) -> Value {
    parts(contents)
        .find(|p| p["functionCall"]["id"] == gid)
        .map_or_else(
            || panic!("no call {gid}"),
            |p| p["functionCall"]["args"].clone(),
        )
}

/// The `functionResponse` sent for the call with Gemini id `gid`.
pub fn response(contents: &[Value], gid: &str) -> Value {
    parts(contents)
        .find(|p| p["functionResponse"]["id"] == gid)
        .map_or_else(
            || panic!("no response {gid}"),
            |p| p["functionResponse"].clone(),
        )
}

/// Whether any string in `contents` holds PFX.
pub fn has_stub(contents: &[Value]) -> bool {
    serde_json::to_string(contents).expect("json").contains(PFX)
}

/// One DIFF entry: the JSON path, the value FULL sends and the value sent.
pub struct Change {
    pub path: String,
    pub old: Value,
    pub new: Value,
}

/// DIFF(full, sent): every leaf where two values of the same shape differ.
pub fn diff(full: &[Value], sent: &[Value]) -> Vec<Change> {
    let mut out = Vec::new();
    walk(&json!(full), &json!(sent), "", &mut out);
    out
}

fn walk(a: &Value, b: &Value, path: &str, out: &mut Vec<Change>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) if x.keys().eq(y.keys()) => {
            for (k, v) in x {
                walk(v, &y[k], &format!("{path}.{k}"), out);
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                walk(p, q, &format!("{path}[{i}]"), out);
            }
        }
        _ if a == b => {}
        _ => out.push(Change {
            path: path.to_owned(),
            old: a.clone(),
            new: b.clone(),
        }),
    }
}

/// The serialised length of a value, in bytes.
pub fn json_len(v: &Value) -> usize {
    serde_json::to_vec(v).expect("json").len()
}
