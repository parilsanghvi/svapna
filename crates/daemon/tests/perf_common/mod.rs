//! What the perf daemon tests share: seeded homes, a raw pipe client and replay helpers.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_daemon_lib::provider::MemoryKeyStore;
use svapna_store::{ChatId, ProjectId, Store};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

use crate::fixture::Root;
use crate::h::{self, D, Opts, Tt};
use crate::support;

pub const PROJECT: &str = "019ad000-0000-7000-8000-000000000001";

pub fn obj(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        other => panic!("not an object: {other}"),
    }
}

pub struct Seed {
    pub root: Root,
    pub store: Arc<Store>,
}

pub fn seed(label: &str) -> Seed {
    let root = Root::new(&format!("{label}-home"));
    let store = Arc::new(Store::open(&root.path));
    Seed { root, store }
}

pub fn new_chat(store: &Store) -> ChatId {
    store
        .create_chat(
            &ProjectId::parse(PROJECT).expect("project"),
            "C:\\work\\repo",
        )
        .expect("create chat")
        .chat_id
}

pub fn user(text: &str, n: u64) -> Map<String, Value> {
    obj(json!({
        "type": "userMessage",
        "messageId": format!("019ad000-0000-7000-8000-{n:012}"),
        "spans": [{ "text": text, "origin": "typed" }],
        "author": "user",
    }))
}

pub fn task_state(task: &str, state: &str) -> Map<String, Value> {
    obj(json!({ "type": "taskState", "taskId": task, "state": state }))
}

pub fn start(seed: Seed, opts: &Opts) -> D {
    h::start_on(
        seed.root,
        Tt::default(),
        MemoryKeyStore::new(),
        h::canary_key(),
        opts,
    )
}

pub async fn flags(d: &D) -> std::collections::BTreeMap<String, bool> {
    let mut c = d.client().await;
    let r = c.call("chat.list", json!({})).await;
    r["result"]["chats"]
        .as_array()
        .unwrap_or_else(|| panic!("chat.list: {r}"))
        .iter()
        .map(|c| {
            (
                c["chatId"].as_str().expect("id").to_owned(),
                c["openTask"].as_bool().expect("openTask"),
            )
        })
        .collect()
}

// raw pipe client

pub struct Raw {
    pub pipe: NamedPipeClient,
    buf: Vec<u8>,
}

impl Raw {
    pub async fn open(d: &D) -> Self {
        let name = svapna_ipc::home::pipe_name_for_home(d.home()).expect("pipe");
        let mut raw = loop {
            match ClientOptions::new().open(&name) {
                Ok(pipe) => {
                    break Self {
                        pipe,
                        buf: Vec::new(),
                    };
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
            }
        };
        let token = std::fs::read_to_string(d.home().join("daemon").join("token")).expect("token");
        raw.send(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "daemon.hello",
            "params": {
                "protocolVersion": support::PROTO,
                "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
                "token": token.trim(),
            }
        }))
        .await;
        let hello = raw.reply().await;
        assert!(hello.contains("\"result\""), "hello: {hello}");
        raw
    }

    pub async fn send(&mut self, v: &Value) {
        let mut bytes = v.to_string().into_bytes();
        bytes.push(b'\n');
        self.pipe.write_all(&bytes).await.expect("write");
    }

    pub async fn line(&mut self) -> String {
        self.try_line(Duration::from_secs(30))
            .await
            .expect("a line within 30 s")
    }

    pub async fn reply(&mut self) -> String {
        loop {
            let line = self.line().await;
            let v: Value = serde_json::from_str(&line).expect("json");
            if v.get("id").is_some() {
                return line;
            }
        }
    }

    pub async fn try_reply(&mut self, wait: Duration) -> Option<String> {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            let line = self.try_line(left).await?;
            let v: Value = serde_json::from_str(&line).ok()?;
            if v.get("id").is_some() {
                return Some(line);
            }
        }
    }

    pub async fn try_event(&mut self, wait: Duration) -> Option<String> {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            let line = self.try_line(left).await?;
            if line.contains("\"method\":\"chat.event\"") {
                return Some(line);
            }
        }
    }

    pub async fn try_line(&mut self, wait: Duration) -> Option<String> {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            if let Some(i) = self.buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=i).collect();
                return Some(
                    String::from_utf8(line)
                        .expect("utf-8")
                        .trim_end()
                        .to_owned(),
                );
            }
            let mut chunk = vec![0_u8; 1 << 20];
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            match tokio::time::timeout(left, self.pipe.read(&mut chunk)).await {
                Ok(Ok(n)) if n > 0 => self.buf.extend_from_slice(&chunk[..n]),
                _ => return None,
            }
        }
    }
}

pub async fn stable_messages(d: &D, chat: &str) -> Vec<Value> {
    let mut last = d.messages(chat);
    let mut same = 0;
    while same < 4 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let now = d.messages(chat);
        if now == last {
            same += 1;
        } else {
            same = 0;
            last = now;
        }
    }
    last
}

pub async fn replay(d: &D, chat: &ChatId, upto: u64) -> Vec<String> {
    let mut raw = Raw::open(d).await;
    raw.send(&json!({ "jsonrpc": "2.0", "id": 2, "method": "chat.subscribe", "params": { "chatId": chat.as_str(), "afterSeq": 0 } })).await;
    let mut lines = Vec::new();
    let answer = raw.reply().await;
    assert!(answer.contains("lastSeq"), "{answer}");
    while let Some(line) = raw
        .try_event(Duration::from_millis(if lines.is_empty() {
            20_000
        } else {
            1500
        }))
        .await
    {
        lines.push(line);
        if lines.len() as u64 >= upto {
            break;
        }
    }
    lines
}
