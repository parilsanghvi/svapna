//! A pipe client that reads all the time, so that requests can overlap and everything received keeps its order.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader, ReadHalf, WriteHalf};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use tokio::task::JoinHandle;

use crate::support::PROTO;

/// Longer than any answer takes; a hang fails with it.
const HANG: Duration = Duration::from_secs(60);

/// One line received, and when.
#[derive(Clone, Debug)]
pub struct Got {
    pub at: Instant,
    pub line: Value,
    pub bytes: usize,
}

pub struct C {
    to: WriteHalf<NamedPipeClient>,
    got: Arc<Mutex<Vec<Got>>>,
    reading: JoinHandle<()>,
    next: i64,
}

impl Drop for C {
    fn drop(&mut self) {
        self.reading.abort();
    }
}

async fn open(home: &Path) -> NamedPipeClient {
    let name = svapna_ipc::home::pipe_name_for_home(home).expect("pipe");
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        match ClientOptions::new().open(&name) {
            Ok(pipe) => return pipe,
            Err(e) => assert!(Instant::now() < until, "open {name}: {e}"),
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn hello(home: &Path) -> Value {
    let token = std::fs::read_to_string(home.join("daemon").join("token")).expect("token");
    json!({
        "protocolVersion": PROTO,
        "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
        "token": token.trim(),
    })
}

async fn read_on(from: ReadHalf<NamedPipeClient>, got: Arc<Mutex<Vec<Got>>>) {
    let mut from = BufReader::with_capacity(1 << 20, from);
    let mut line = Vec::new();
    while let Ok(n) = from.read_until(b'\n', &mut line).await {
        if n == 0 {
            return;
        }
        got.lock().expect("lines").push(Got {
            at: Instant::now(),
            line: serde_json::from_slice(&line).expect("a json line"),
            bytes: line.len(),
        });
        line.clear();
    }
}

impl C {
    /// A connection that has said nothing.
    pub async fn raw(home: &Path) -> Self {
        let (from, to) = tokio::io::split(open(home).await);
        let got = Arc::new(Mutex::new(Vec::new()));
        Self {
            to,
            reading: tokio::spawn(read_on(from, Arc::clone(&got))),
            got,
            next: 1,
        }
    }

    /// A connection past its handshake from which nothing more is read yet, and what was read too far.
    pub async fn unread(home: &Path) -> (NamedPipeClient, Vec<u8>) {
        use tokio::io::AsyncReadExt as _;
        let mut pipe = open(home).await;
        let ask =
            json!({ "jsonrpc": "2.0", "id": 1, "method": "daemon.hello", "params": hello(home) });
        let ask = format!("{ask}\n");
        pipe.write_all(ask.as_bytes()).await.expect("write");
        let mut line = Vec::new();
        while !line.ends_with(b"\n") {
            line.push(pipe.read_u8().await.expect("the hello's answer"));
        }
        (pipe, line)
    }

    /// Goes on with such a connection, reading all of it from now on.
    pub fn reading(pipe: NamedPipeClient, hello: Vec<u8>) -> Self {
        let hello: Value = serde_json::from_slice(&hello).expect("json");
        assert!(hello.get("result").is_some(), "{hello}");
        let (from, to) = tokio::io::split(pipe);
        let got = Arc::new(Mutex::new(Vec::new()));
        Self {
            to,
            reading: tokio::spawn(read_on(from, Arc::clone(&got))),
            got,
            next: 1_000,
        }
    }

    /// A connection past its handshake.
    pub async fn new(home: &Path) -> Self {
        let mut c = Self::raw(home).await;
        let r = c.call("daemon.hello", hello(home)).await;
        assert!(r.get("result").is_some(), "hello: {r}");
        c
    }

    pub async fn send(&mut self, method: &str, params: Value) -> i64 {
        self.next += 1;
        let line = json!({ "jsonrpc": "2.0", "id": self.next, "method": method, "params": params });
        self.line(&line.to_string()).await;
        self.next
    }

    /// Whether the daemon closed the pipe.
    pub fn is_closed(&self) -> bool {
        self.reading.is_finished()
    }

    pub async fn line(&mut self, line: &str) {
        let bytes = format!("{line}\n").into_bytes();
        self.to.write_all(&bytes).await.expect("write");
        self.to.flush().await.expect("flush");
    }

    pub fn got(&self) -> Vec<Got> {
        self.got.lock().expect("lines").clone()
    }

    pub fn has(&self, id: i64) -> Option<Got> {
        self.got().into_iter().find(|got| got.line["id"] == id)
    }

    /// The whole answer to a request sent before.
    pub async fn answer(&self, id: i64) -> Got {
        let until = Instant::now() + HANG;
        loop {
            if let Some(got) = self.has(id) {
                return got;
            }
            assert!(Instant::now() < until, "no answer to {id}");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    pub async fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.send(method, params).await;
        self.answer(id).await.line
    }

    /// The result of a memory method, which must have one.
    pub async fn ok(&mut self, method: &str, params: Value) -> Value {
        let r = self.call(&format!("memory.{method}"), params).await;
        assert!(r.get("result").is_some(), "{method}: {r}");
        r["result"].clone()
    }

    /// The data of a memory method's refusal, checked against the fields its reason has (AE).
    pub async fn no(&mut self, method: &str, params: Value) -> Value {
        let r = self.call(&format!("memory.{method}"), params).await;
        refusal(&r)
    }

    /// The `memory.status` notifications so far, oldest first.
    pub fn statuses(&self) -> Vec<Value> {
        let got = self.got().into_iter().map(|got| got.line);
        got.filter(|line| line["method"] == "memory.status")
            .map(|line| line["params"].clone())
            .collect()
    }

    /// Waits until this many statuses came, and gives the last.
    pub async fn status_no(&self, n: usize) -> Value {
        let until = Instant::now() + HANG;
        loop {
            let all = self.statuses();
            if all.len() >= n {
                return all[n - 1].clone();
            }
            assert!(
                Instant::now() < until,
                "only {} statuses: {all:?}",
                all.len()
            );
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    /// Waits for a status whose state is this, and gives it.
    pub async fn state(&self, state: &str) -> Value {
        let until = Instant::now() + HANG;
        loop {
            let all = self.statuses();
            if let Some(last) = all.last()
                && last["state"] == state
            {
                return last.clone();
            }
            assert!(Instant::now() < until, "never {state}: {all:?}");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    /// Sends a chat message that must be accepted.
    pub async fn say(&mut self, chat: &str, text: &str) {
        let message = json!([{ "text": text, "origin": "typed" }]);
        let r = self
            .call("chat.send", json!({ "chatId": chat, "message": message }))
            .await;
        assert!(r.get("result").is_some(), "chat.send: {r}");
    }

    pub async fn chat(&mut self, folder: &Path) -> String {
        let folder = folder.display().to_string();
        let r = self.call("chat.create", json!({ "folder": folder })).await;
        let id = r["result"]["chatId"].as_str();
        id.unwrap_or_else(|| panic!("chat.create: {r}")).to_owned()
    }
}

/// ER2's fields for a reason, `reason` left out.
fn fields(reason: &str) -> &'static [&'static str] {
    match reason {
        "held" | "unavailable" | "staleChange" | "notHeld" | "noLast" | "notAllowed" => &["status"],
        "staleBase" | "staleView" => &["commit"],
        "wouldOrphan" => &["count"],
        "checkFailed" => &["problems", "more"],
        "outsideUnreadable" => &["path", "what"],
        "outsideNewer" => &["path"],
        "noHead" => &["cause"],
        "notReady" | "busy" | "shuttingDown" | "unknownMemory" | "deletedMemory"
        | "unknownVersion" | "unknownPath" | "badParent" | "badEntries" | "badBody"
        | "tooManyChanges" | "tooLarge" | "secretsUnavailable" | "noCommits" | "cancelled" => &[],
        other => panic!("not a reason of ER2: {other}"),
    }
}

/// AE: a memory refusal's data, with the code, the fixed message and only its reason's fields.
#[track_caller]
pub fn refusal(r: &Value) -> Value {
    let error = &r["error"];
    assert_eq!(error["code"], -32011, "{r}");
    assert_eq!(error["message"], "Memory refused", "{r}");
    let data = error["data"].as_object().expect("data");
    let reason = data["reason"].as_str().expect("a reason");
    let allowed = fields(reason);
    for key in data.keys().filter(|key| *key != "reason") {
        assert!(allowed.contains(&key.as_str()), "{reason} has {key}: {r}");
    }
    if allowed == ["status"] {
        assert!(data["status"]["state"].is_string(), "{r}");
    }
    error["data"].clone()
}

/// A plain -32602 with nothing said about it (BAD).
#[track_caller]
pub fn assert_bad(what: &str, r: &Value) {
    assert_eq!(r["error"]["code"], -32602, "{what}: {r}");
    assert!(r["error"].get("data").is_none(), "{what}: {r}");
}

/// -32602 `unknownProject` (UNKP).
#[track_caller]
pub fn assert_unknown_project(what: &str, r: &Value) {
    assert_eq!(r["error"]["code"], -32602, "{what}: {r}");
    let data = json!({ "reason": "unknownProject" });
    assert_eq!(r["error"]["data"], data, "{what}: {r}");
}
