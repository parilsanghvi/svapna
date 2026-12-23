//! A pipe client that reads all the time, so that a request can wait for its answer while others are sent.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader, ReadHalf, WriteHalf};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use tokio::task::JoinHandle;

use crate::support::PROTO;
use crate::w::HANG;

pub struct C {
    to: WriteHalf<NamedPipeClient>,
    got: Arc<Mutex<Vec<Value>>>,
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

async fn read_on(from: ReadHalf<NamedPipeClient>, got: Arc<Mutex<Vec<Value>>>) {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    while let Ok(n) = from.read_until(b'\n', &mut line).await {
        if n == 0 {
            return;
        }
        let value = serde_json::from_slice(&line).expect("a json line");
        got.lock().expect("lines").push(value);
        line.clear();
    }
}

impl C {
    /// A connection past its handshake.
    pub async fn new(home: &Path) -> Self {
        let (from, to) = tokio::io::split(open(home).await);
        let got = Arc::new(Mutex::new(Vec::new()));
        let mut c = Self {
            to,
            reading: tokio::spawn(read_on(from, Arc::clone(&got))),
            got,
            next: 1,
        };
        let token = std::fs::read_to_string(home.join("daemon").join("token")).expect("token");
        let hello = json!({
            "protocolVersion": PROTO,
            "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
            "token": token.trim(),
        });
        let r = c.call("daemon.hello", hello).await;
        assert!(r.get("result").is_some(), "hello: {r}");
        c
    }

    /// Sends a request and gives its id without waiting for the answer.
    pub async fn ask(&mut self, method: &str, params: Value) -> i64 {
        self.next += 1;
        let line = json!({ "jsonrpc": "2.0", "id": self.next, "method": method, "params": params });
        let bytes = format!("{line}\n").into_bytes();
        self.to.write_all(&bytes).await.expect("write");
        self.to.flush().await.expect("flush");
        self.next
    }

    pub fn got(&self) -> Vec<Value> {
        self.got.lock().expect("lines").clone()
    }

    pub fn has(&self, id: i64) -> Option<Value> {
        self.got().into_iter().find(|line| line["id"] == id)
    }

    pub async fn answer(&self, id: i64) -> Value {
        let until = Instant::now() + HANG;
        loop {
            if let Some(line) = self.has(id) {
                return line;
            }
            assert!(Instant::now() < until, "no answer to {id}");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    pub async fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.ask(method, params).await;
        self.answer(id).await
    }

    /// `chat.send` of one typed text, not waited for.
    pub async fn say(&mut self, chat: &str, text: &str) -> i64 {
        let message = json!([{ "text": text, "origin": "typed" }]);
        self.ask("chat.send", json!({ "chatId": chat, "message": message }))
            .await
    }

    /// `chat.queue` of one typed text, not waited for.
    pub async fn line_up(&mut self, chat: &str, text: &str) -> i64 {
        let spans = json!([{ "text": text, "origin": "typed" }]);
        self.ask("chat.queue", json!({ "chatId": chat, "spans": spans }))
            .await
    }

    /// A method whose only parameter is the chat.
    pub async fn on(&mut self, method: &str, chat: &str) -> Value {
        self.call(method, json!({ "chatId": chat })).await
    }

    /// The chat's events received so far, in order.
    pub fn events(&self, chat: &str) -> Vec<Value> {
        let lines = self.got().into_iter();
        lines
            .filter(|line| line["method"] == "chat.event" && line["params"]["chatId"] == chat)
            .map(|line| line["params"]["event"].clone())
            .collect()
    }
}
