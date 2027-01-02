//! The O2 daemon harness: RO with its ignored files, configs written and acknowledged, the chats' `chat.workspace` notes, records and clones, and the diagnostics log.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::rules::sha256_hex;

pub use crate::fixture::{git, unique};
pub use crate::h24::{Opts, World, long, new_chat, one, run_with, start};
pub use crate::support::{Client, D, Root, all_files, call, of_type, reason, say, turn};

pub const LONG: Duration = Duration::from_secs(120);

/// What every secret value of RO starts with.
pub const SECRET: &str = "SECRET-";
const IGNORE: &str = "node_modules/\n.env\n*.pem\nt-*/\n";

pub fn put(dir: &Path, rel: &str, bytes: impl AsRef<[u8]>) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, bytes).expect("write");
}

/// RO's ignored files, with the ignore rules that hide them.
pub fn fill_ignored(repo: &Path) {
    put(repo, ".env", "API=SECRET-ENV-5b1e\n");
    put(repo, "config/.env", "DB=SECRET-ENV-77aa\n");
    put(repo, "key.pem", "SECRET-PEM-91aa\n");
    for i in 0..5 {
        put(repo, &format!("node_modules/p/f{i}.js"), "SECRET-MODULE\n");
    }
}

/// A world whose checkout is RO and whose plain folder holds one file.
pub fn world(label: &str) -> World {
    let root = Root::new(&format!("o2-{label}"));
    let base = long(&root.path);
    let [repo, plain, victim, svwt] = ["repo", "plain", "victim", "svwt"].map(|d| base.join(d));
    for dir in [&repo, &plain, &victim, &svwt] {
        std::fs::create_dir_all(dir).expect("world folder");
    }
    git(&repo, &["init", "-q"]);
    git(&repo, &["config", "core.autocrlf", "false"]);
    put(&repo, ".gitignore", IGNORE);
    put(&repo, "src/app.js", "line 1\nline 2\n");
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "c1"]);
    fill_ignored(&repo);
    put(&plain, "a.txt", "plain\n");
    World {
        root,
        base,
        repo,
        plain,
        victim,
        svwt,
    }
}

/// A daemon with the process's log on.
pub fn daemon(w: &World, label: &str, opts: &Opts) -> D {
    log();
    start(w, &format!("o2-{label}"), opts)
}

pub fn config_path(d: &D, project: &str) -> PathBuf {
    let dir = d.home().join("projects");
    dir.join(format!("{project}.config.toml"))
}

/// A config as an editor outside the app would leave it.
pub fn edit(d: &D, project: &str, text: &str) {
    std::fs::write(config_path(d, project), text).expect("write the config");
}

pub async fn acknowledge(d: &D, c: &mut Client, project: &str) {
    let bytes = std::fs::read(config_path(d, project)).expect("the config");
    let params = json!({ "projectId": project, "hash": sha256_hex(&bytes) });
    let r = c.call("projectConfig.acknowledge", params).await;
    assert_eq!(r["result"], json!({}), "{r}");
}

pub async fn accept(d: &D, c: &mut Client, project: &str, text: &str) {
    edit(d, project, text);
    acknowledge(d, c, project).await;
}

/// A config that lists `globs`.
pub fn copying(globs: &[&str]) -> String {
    format!("v = 1\ncopyIgnored = {}\n", json!(globs))
}

/// The chat's `chat.workspace` notes up to the one that isn't `preparing`; others stay aside.
pub async fn notes(c: &mut Client, chat: &str) -> Vec<Value> {
    let deadline = Instant::now() + LONG;
    let (mut out, mut kept) = (Vec::new(), Vec::new());
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let Some(v) = c.next_note(left).await else {
            panic!("the workspace never left preparing: {out:#?}");
        };
        if v["method"] != "chat.workspace" || v["params"]["chatId"] != *chat {
            kept.push(v);
            continue;
        }
        out.push(v["params"].clone());
        if v["params"]["state"] != "preparing" {
            break;
        }
    }
    c.notes.extend(kept);
    out
}

/// A chat whose clone is made, or not.
pub struct Chat {
    pub id: String,
    pub project: String,
    /// Its last `chat.workspace`.
    pub note: Value,
}

impl Chat {
    pub async fn new(c: &mut Client, folder: &Path) -> Self {
        let (id, project) = new_chat(c, folder).await;
        let note = notes(c, &id).await.pop().expect("a note");
        Self { id, project, note }
    }

    pub fn clone(&self) -> PathBuf {
        assert_eq!(self.note["state"], "ready", "{}", self.note);
        PathBuf::from(self.note["path"].as_str().expect("path"))
    }

    pub fn ignored(&self) -> &Value {
        &self.note["report"]["ignored"]
    }

    /// The stored record.
    pub fn record(&self, d: &D) -> Value {
        let bytes = std::fs::read(d.chat_dir(&self.id).join("workspace.json")).expect("record");
        serde_json::from_slice(&bytes).expect("json")
    }
}

/// The clone's files, `.git` left out.
pub fn names(clone: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut stack = vec![clone.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).expect("a folder") {
            let path = e.expect("entry").path();
            if path.is_dir() {
                if path.file_name().is_none_or(|n| n != ".git") {
                    stack.push(path);
                }
            } else {
                let rel = path.strip_prefix(clone).expect("below");
                out.insert(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out
}

/// The names in the clone root.
pub fn clones(w: &World) -> BTreeSet<String> {
    let entries = std::fs::read_dir(&w.svwt).expect("svwt");
    let names = entries.map(|e| e.expect("entry").file_name());
    names.map(|n| n.to_string_lossy().into_owned()).collect()
}

/// The last eight characters of a chat id, its clone folder's name.
pub fn short(chat: &str) -> &str {
    &chat[chat.len() - 8..]
}

/// The log every daemon of this process writes to.
pub fn log() -> &'static PathBuf {
    static LOG: OnceLock<PathBuf> = OnceLock::new();
    LOG.get_or_init(|| {
        let name = format!("svapna-o2-daemon-{}.log", unique());
        let path = crate::fixture::lab::base().join(name);
        svapna_daemon_lib::log::init(&path).expect("the log");
        path
    })
}

/// The log's lines that hold `word`.
pub fn logged(word: &str) -> Vec<String> {
    let text = std::fs::read_to_string(log()).expect("log");
    let lines = text.lines().filter(|l| l.contains(word));
    lines.map(str::to_owned).collect()
}

/// The chat's lines about its use of the project config (D5).
pub fn copy_lines(chat: &str) -> Vec<Value> {
    let lines = logged(chat).into_iter();
    let lines = lines.filter(|l| l.contains("the project config was used for a clone"));
    lines
        .map(|l| serde_json::from_str(&l).expect("a JSON line"))
        .collect()
}
