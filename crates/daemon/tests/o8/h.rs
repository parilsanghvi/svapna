//! The O8 harness: a project's config, state and notice files, new chats and their first records, a hold inside `chat.create`, and the diagnostics log.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_protocol::{AUTO_NOTICE_VERSION, ProjectConfig};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

pub use crate::fixture::{Root, git, unique};
pub use crate::h3::{
    A, Fj, Opts, World, ack_at, allow_l, always, answered, clone_of, events_of, finish, info,
    never, new_chat, one, posix, powershell_only, rs, run, script, set_mode, stored, to_prompt,
};
pub use crate::support::{Client, Tt, reason, say};

pub const WAIT: Duration = Duration::from_secs(60);
pub const MODES: [&str; 3] = ["ask", "acceptEdits", "auto"];

/// A world with the process's log set up.
pub fn world(label: &str) -> World {
    let _ = log();
    World::new(&format!("o8-{label}"))
}

pub fn plain(w: &World) -> PathBuf {
    let dir = w.root.path.join("plain");
    std::fs::create_dir_all(&dir).expect("plain");
    std::fs::write(dir.join("a.txt"), "a\n").expect("a.txt");
    dir
}

pub fn cfg(a: &A, p: &str) -> PathBuf {
    a.home().join("projects").join(format!("{p}.config.toml"))
}

pub fn st(a: &A, p: &str) -> PathBuf {
    a.home()
        .join("projects")
        .join(format!("{p}.config.state.json"))
}

pub fn ack_file(a: &A, p: &str) -> PathBuf {
    a.home().join("auto").join(format!("{p}.json"))
}

/// ACK's bytes with `version` stored.
pub fn ack_text(version: u32) -> String {
    json!({ "v": 1, "noticeVersion": version, "acknowledgedAt": "2026-12-18T09:00:00Z" })
        .to_string()
}

/// Writes ACK, or removes it with no text.
pub fn seed_ack(a: &A, p: &str, text: Option<&str>) {
    let file = ack_file(a, p);
    std::fs::create_dir_all(file.parent().expect("auto")).expect("auto");
    if let Some(t) = text {
        std::fs::write(file, t).expect("seed ACK");
    } else {
        let _ = std::fs::remove_file(file);
    }
}

pub async fn ack_current(c: &mut Client, p: &str) {
    let r = ack_at(c, p, AUTO_NOTICE_VERSION).await;
    assert_eq!(r["result"], json!({}), "{r}");
}

/// Accepts the config on disk, or its deletion.
pub async fn accept(a: &A, c: &mut Client, p: &str) {
    let hash = std::fs::read(cfg(a, p))
        .map_or(Value::Null, |b| json!(svapna_agent::rules::sha256_hex(&b)));
    let r = c
        .call(
            "projectConfig.acknowledge",
            json!({ "projectId": p, "hash": hash }),
        )
        .await;
    assert_eq!(r["result"], json!({}), "projectConfig.acknowledge: {r}");
}

/// NOFILE: the config deleted and the deletion acknowledged.
pub async fn no_config(a: &A, c: &mut Client, p: &str) {
    let _ = std::fs::remove_file(cfg(a, p));
    accept(a, c, p).await;
}

/// CFG(m): the config written through `projectConfig.set`.
pub async fn set_default(a: &A, c: &mut Client, p: &str, mode: &str) {
    no_config(a, c, p).await;
    let mut config = serde_json::to_value(ProjectConfig::default()).expect("defaults");
    config["defaultMode"] = json!(mode);
    let r = c
        .call(
            "projectConfig.set",
            json!({ "projectId": p, "baseHash": null, "config": config }),
        )
        .await;
    assert!(r["result"]["hash"].is_string(), "projectConfig.set: {r}");
}

pub fn config_text(mode: &str) -> String {
    format!("v = 1\ndefaultMode = \"{mode}\" # an outside edit\n")
}

/// OUT-EDIT: the config rewritten with `mode` as the default.
pub fn out_edit(a: &A, p: &str, mode: &str) {
    std::fs::write(cfg(a, p), config_text(mode)).expect("the outside edit");
}

/// The forgery of F11: a config with an Auto default and a state file that matches it.
pub fn forge(a: &A, p: &str) {
    out_edit(a, p, "auto");
    let text = config_text("auto");
    let state = json!({
        "v": 1, "hash": svapna_agent::rules::sha256_hex(text.as_bytes()), "text": text, "at": "2026-12-18T09:00:00Z",
    });
    std::fs::write(st(a, p), state.to_string()).expect("the forged state file");
}

pub fn raw(a: &A, chat: &str) -> Option<String> {
    std::fs::read_to_string(a.chat_dir(chat).join("messages.jsonl")).ok()
}

/// Asserts a chat that hasn't been written to started in `mode`: its info, and one `modeChanged` at seq 1 unless it is Ask.
pub async fn started_in(a: &A, c: &mut Client, chat: &str, mode: &str, what: &str) {
    assert_eq!(info(c, chat).await.0["mode"], mode, "{what}");
    if mode == "ask" {
        assert_eq!(raw(a, chat), None, "{what}");
        return;
    }
    let records = a.messages(chat);
    assert_eq!(records.len(), 1, "{what}: {records:?}");
    assert_eq!(records[0]["seq"], 1, "{what}");
    assert_eq!(records[0]["type"], "modeChanged", "{what}");
    assert_eq!(records[0]["mode"], mode, "{what}");
}

/// A new chat on `folder` that must start in `mode`, with R2's line for `why` (the default and the reason) or none.
pub async fn starts(
    a: &A,
    c: &mut Client,
    folder: &Path,
    mode: &str,
    why: Option<(&str, &str)>,
    what: &str,
) -> String {
    let (chat, project) = new_chat(c, folder).await;
    let lines = logged(&chat);
    match why {
        None => assert!(lines.is_empty(), "{what}: {lines:?}"),
        Some((default, reason)) => {
            assert_eq!(lines.len(), 1, "{what}: {lines:?}");
            let l = &lines[0];
            let got = ["chat", "project", "default", "mode", "reason"].map(|k| l[k].clone());
            let want = [&chat, &project, default, "ask", reason].map(|v: &str| json!(v));
            assert_eq!(got, want, "{what}");
        }
    }
    started_in(a, c, &chat, mode, what).await;
    chat
}

fn log() -> &'static PathBuf {
    static LOG: OnceLock<PathBuf> = OnceLock::new();
    LOG.get_or_init(|| {
        let path = crate::fixture::lab::base().join(format!("svapna-o8-{}.log", unique()));
        svapna_daemon_lib::log::init(&path).expect("the log");
        path
    })
}

pub fn log_text() -> String {
    std::fs::read_to_string(log()).expect("log")
}

/// D2LINES: the log's R2 lines for the chat.
pub fn logged(chat: &str) -> Vec<Value> {
    log_text()
        .lines()
        .filter(|l| l.contains(chat) && l.contains("default mode"))
        .map(|l| serde_json::from_str(l).expect("a JSON line"))
        .collect()
}

/// SEAM-HOLD-C: keeps every new chat between its folder and its first mode until let go.
pub struct Hold {
    open: Arc<(Mutex<HashSet<String>>, Condvar)>,
    reached: mpsc::UnboundedReceiver<String>,
}

impl Hold {
    pub fn on(a: &A) -> Self {
        let open: Arc<(Mutex<HashSet<String>>, Condvar)> = Arc::default();
        let (tx, reached) = mpsc::unbounded_channel();
        let gate = Arc::clone(&open);
        a.daemon.on_chat_creating(Arc::new(move |chat| {
            let chat = chat.as_str().to_owned();
            let _ = tx.send(chat.clone());
            let (set, turn) = &*gate;
            let set = set.lock().unwrap_or_else(PoisonError::into_inner);
            let (set, late) = turn
                .wait_timeout_while(set, WAIT, |s| !s.contains(&chat))
                .unwrap_or_else(PoisonError::into_inner);
            drop(set);
            assert!(!late.timed_out(), "SEAM-HOLD-C was never let go");
        }));
        Self { open, reached }
    }

    /// The next chat held.
    pub async fn held(&mut self) -> String {
        tokio::time::timeout(WAIT, self.reached.recv())
            .await
            .expect("a chat at SEAM-HOLD-C")
            .expect("the hook")
    }

    pub fn let_go(&self, chat: &str) {
        let (set, turn) = &*self.open;
        set.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(chat.to_owned());
        turn.notify_all();
    }
}

/// `chat.create` in the background; the client comes back with the chat.
pub fn creating(mut c: Client, folder: &Path) -> JoinHandle<(Client, String)> {
    let folder = folder.to_path_buf();
    tokio::spawn(async move {
        let (chat, _) = new_chat(&mut c, &folder).await;
        (c, chat)
    })
}

/// SEAM-REC-FAULT: a folder in the place of a new chat's record file, so its first append fails.
pub fn break_records(a: &A) {
    let chats = a.home().join("chats");
    a.daemon.on_chat_creating(Arc::new(move |chat| {
        std::fs::create_dir(chats.join(chat.as_str()).join("messages.jsonl")).expect("the fault");
    }));
}

/// The chat's notes in order, up to the first that `done` accepts.
pub async fn notes_until(c: &mut Client, chat: &str, done: impl Fn(&Value) -> bool) -> Vec<Value> {
    let deadline = Instant::now() + WAIT;
    let mut out = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let Some(n) = c.next_note(left).await else {
            panic!("the note never came: {out:#?}");
        };
        if n["params"]["chatId"] != chat {
            continue;
        }
        let last = done(&n);
        out.push(n);
        if last {
            return out;
        }
    }
}

/// Every note that came by the time another request was answered.
pub async fn notes_now(c: &mut Client) -> Vec<Value> {
    let r = c.call("chat.list", json!({})).await;
    assert!(r.get("result").is_some(), "{r}");
    c.notes.drain(..).collect()
}
