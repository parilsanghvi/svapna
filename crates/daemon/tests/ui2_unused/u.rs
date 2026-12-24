//! The unused chats' harness over O7's: the delete, what is left of a chat after one, snapshots, and a connection that sends without waiting for answers.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_store::{ChatId, Store, WorkspaceRecord};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

pub use crate::h::*;
pub use crate::support::{PROTO, Step, all_files, chunk, code, text};

pub const UNKNOWN: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";

pub fn full() -> bool {
    std::env::var("SVAPNA_TESTS_FULL").as_deref() == Ok("1")
}

pub fn if_unused(chat: &str) -> Value {
    json!({ "chatId": chat, "ifUnused": true })
}

/// The answer of a delete that did nothing (Q2).
pub fn stays() -> Value {
    json!({ "deleted": false, "cloneDeleted": false })
}

/// The `ifUnused` delete's result, which is never an error for a well-formed id.
pub async fn leave(c: &mut Client, chat: &str) -> Value {
    let r = c.call("chat.delete", if_unused(chat)).await;
    assert!(r.get("result").is_some(), "chat.delete ifUnused: {r}");
    r["result"].clone()
}

/// A chat on R with its copy ready.
pub async fn copied(l: &L, c: &mut Client) -> (String, PathBuf) {
    let (chat, _) = new_chat(c, &l.w.repo).await;
    assert_eq!(settled(&l.d, &chat).await, "ready");
    let clone = clone_dir(&l.d, &chat);
    (chat, clone)
}

/// A chat that reads the plain folder and has no copy.
pub async fn read_only(l: &L, c: &mut Client) -> String {
    let (chat, _) = new_chat(c, &l.w.plain).await;
    assert_eq!(settled(&l.d, &chat).await, "readOnly");
    chat
}

pub fn chat_id(chat: &str) -> ChatId {
    ChatId::parse(chat).expect("a chat id")
}

/// Changes the chat's workspace record by hand.
pub fn tamper(store: &Arc<Store>, chat: &str, change: impl FnOnce(&mut WorkspaceRecord)) {
    let id = chat_id(chat);
    let mut record = store.read_workspace(&id).expect("read").expect("a record");
    change(&mut record);
    store.write_workspace(&id, &record).expect("write");
}

pub fn pending(d: &D) -> Vec<String> {
    d.daemon.store().read_pending_deletes().expect("pending")
}

/// What stands directly in the clone root.
pub fn clones(w: &World) -> Vec<String> {
    let entries = std::fs::read_dir(&w.svwt).expect("svwt").flatten();
    entries
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

pub type Snap = BTreeMap<PathBuf, Vec<u8>>;

/// Every file under `dir` with its bytes.
pub fn snap(dir: &Path) -> Snap {
    all_files(dir).into_iter().collect()
}

/// What differs from the snapshot: each file that is gone, changed or new.
pub fn moved(was: &Snap, dir: &Path) -> Vec<String> {
    let now = snap(dir);
    let new = now.keys().filter(|path| !was.contains_key(*path));
    let mut out: Vec<String> = new.map(|p| format!("new: {}", p.display())).collect();
    for (path, bytes) in was {
        match now.get(path) {
            None => out.push(format!("gone: {}", path.display())),
            Some(b) if b != bytes => out.push(format!("changed: {}", path.display())),
            Some(_) => {}
        }
    }
    out
}

/// A copy that X2 looked at and kept: every file as it was, and nothing new but the objects git writes to compare them.
#[track_caller]
pub fn kept_whole(was: &Snap, clone: &Path, at: &str) {
    let objects = format!("new: {}", clone.join(".git").join("objects").display());
    let mut out = moved(was, clone);
    out.retain(|line| !line.starts_with(&objects));
    assert_eq!(out, [] as [String; 0], "{at}");
}

#[track_caller]
pub fn same(was: &Snap, dir: &Path, at: &str) {
    assert_eq!(moved(was, dir), [] as [String; 0], "{at}");
}

pub async fn is_listed(c: &mut Client, chat: &str) -> bool {
    listed(c).await.iter().any(|i| i["chatId"] == chat)
}

/// Nothing of the chat is left: not listed, no record of it but a task's metrics (P1.2 D3), no copy and no entry for one.
pub async fn nothing_left(l: &L, c: &mut Client, chat: &str, clone: Option<&Path>, at: &str) {
    assert!(!is_listed(c, chat).await, "{at}: still listed");
    for file in ["meta.json", "messages.jsonl", "workspace.json", "log.jsonl"] {
        assert!(!l.d.chat_dir(chat).join(file).exists(), "{at}: {file}");
    }
    if let Some(clone) = clone {
        assert!(!clone.exists(), "{at}: its copy");
    }
    assert_eq!(pending(&l.d), [] as [String; 0], "{at}: pending-delete");
}

/// The next `chat.deleted` for `chat`, which must come within ten seconds; the notifications before it are dropped.
pub async fn told_gone(c: &mut Client, chat: &str) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let n = c.next_note(left).await.expect("chat.deleted");
        if n["method"] == "chat.deleted" && n["params"]["chatId"] == chat {
            return;
        }
    }
}

/// Every notification up to a quiet moment that names `chat`, as its method.
pub async fn heard(c: &mut Client, chat: &str) -> Vec<String> {
    let mut out = Vec::new();
    while let Some(n) = c.next_note(Duration::from_millis(200)).await {
        if n["params"]["chatId"] == chat {
            out.push(n["method"].as_str().expect("method").to_owned());
        }
    }
    out
}

pub async fn subscribe(c: &mut Client, chat: &str) -> Value {
    c.call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await
}

#[track_caller]
pub fn went_well(r: &Value) {
    assert!(r.get("result").is_some(), "{r}");
}

/// Waits until the chat's run has let it go.
pub async fn idle(c: &mut Client, chat: &str) {
    let end = Instant::now() + Duration::from_secs(60);
    while info(c, chat).await["state"] == "running" {
        assert!(Instant::now() < end, "the run never ended");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// `chat.delete`, sent again while the last run still lets go of the chat.
pub async fn delete(c: &mut Client, params: &Value) -> Value {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let r = c.call("chat.delete", params.clone()).await;
        if reason(&r) != Some("chatBusy") || Instant::now() > end {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// A connection that can send several requests at once.
pub struct Raw {
    pipe: NamedPipeClient,
    buf: Vec<u8>,
    next: i64,
}

impl Raw {
    pub async fn new(d: &D) -> Self {
        let name = svapna_ipc::home::pipe_name_for_home(d.home()).expect("pipe");
        let end = Instant::now() + Duration::from_secs(5);
        let pipe = loop {
            match ClientOptions::new().open(&name) {
                Ok(pipe) => break pipe,
                Err(e) => assert!(Instant::now() < end, "open {name}: {e}"),
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        let mut raw = Self {
            pipe,
            buf: Vec::new(),
            next: 1,
        };
        let token = d.home().join("daemon").join("token");
        let token = std::fs::read_to_string(token).expect("token");
        let hello = json!({
            "protocolVersion": PROTO,
            "clientVersion": {
                "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID"),
            },
            "token": token.trim(),
        });
        let r = raw.all(&[("daemon.hello", hello)]).await;
        went_well(&r[0]);
        raw
    }

    /// Sends every request in one write, then answers them in order.
    pub async fn all(&mut self, calls: &[(&str, Value)]) -> Vec<Value> {
        let first = self.next;
        let mut bytes = Vec::new();
        for (method, params) in calls {
            let line = json!({
                "jsonrpc": "2.0", "id": self.next, "method": method, "params": params,
            });
            bytes.extend_from_slice(format!("{line}\n").as_bytes());
            self.next += 1;
        }
        self.pipe.write_all(&bytes).await.expect("write");
        let mut out = vec![Value::Null; calls.len()];
        while out.iter().any(Value::is_null) {
            let line = self.line().await;
            if let Some(id) = line["id"].as_i64() {
                let at = usize::try_from(id - first).expect("an answer to this call");
                out[at] = line;
            }
        }
        out
    }

    async fn line(&mut self) -> Value {
        loop {
            if let Some(i) = self.buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=i).collect();
                return serde_json::from_slice(&line).expect("a json line");
            }
            let mut chunk = vec![0_u8; 65_536];
            let read = self.pipe.read(&mut chunk);
            let n = tokio::time::timeout(Duration::from_secs(90), read).await;
            let n = n.expect("an answer in time").expect("read");
            assert!(n > 0, "the daemon closed the pipe");
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }
}
