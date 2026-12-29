//! The O1 daemon harness: a world and a svapna home in the lab, registered projects, the three methods and their statuses over the pipe, and the diagnostics log.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::MemoryKeyStore;
use svapna_protocol::ProjectConfig;

pub use crate::fixture::{git, unique};
pub use crate::h24::{
    Opts, Probe, World, answer, clone_chat, hello_frame, long, one, posix, run_with, send_to_prompt,
};
pub use crate::support::{Client, D, Tt, canary_key, code, say};
pub use crate::texts::*;

const WAIT: Duration = Duration::from_secs(30);
/// How long to look for a status that must not come, after another request was answered.
const QUIET: Duration = Duration::from_millis(200);

/// H(bytes); the book's own tests check it against another implementation.
pub fn sha(bytes: &[u8]) -> String {
    svapna_agent::rules::sha256_hex(bytes)
}

/// A world in the lab whose repo R has one commit, config files of its own among it.
pub fn world(label: &str) -> World {
    let root = lab(label);
    let base = long(&root.path);
    let [repo, plain, victim, svwt] = ["repo", "plain", "victim", "svwt"].map(|d| base.join(d));
    for d in [&repo, &plain, &victim, &svwt] {
        std::fs::create_dir_all(d).expect("world folder");
    }
    git(&repo, &["init", "-q"]);
    git(&repo, &["config", "core.autocrlf", "false"]);
    for name in [
        "svapna.toml",
        ".svapna/config.toml",
        ".svapna/project.toml",
        "README.md",
    ] {
        let path = repo.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, "v = 1\ngateRetries = 9\n").expect("write");
    }
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "c1"]);
    World {
        root,
        base,
        repo,
        plain,
        victim,
        svwt,
    }
}

/// A world, a daemon on a home of the lab and the daemon's log.
pub struct L {
    pub w: World,
    pub d: D,
}

impl L {
    pub fn new(label: &str) -> Self {
        log();
        let w = world(label);
        let home = lab(&format!("{label}-home"));
        std::fs::create_dir_all(home.path.join("projects")).expect("projects");
        let d = crate::h24::start_on(
            &w,
            home,
            Tt::default(),
            MemoryKeyStore::new(),
            canary_key(),
            &Opts::default(),
        );
        Self { w, d }
    }

    /// A clean stop and a new daemon on the same home.
    pub async fn restart(self) -> Self {
        let Self { w, d } = self;
        let d = crate::h24::restart(&w, d, &Opts::default()).await;
        Self { w, d }
    }

    pub fn projects(&self) -> PathBuf {
        self.d.home().join("projects")
    }

    /// Writes a new project's identity file and returns its id.
    pub fn project(&self) -> String {
        let id = new_id();
        let file = json!({
            "v": 1, "projectId": id, "rootCommits": [], "lastKnownPath": r"C:\x", "createdAt": "2026-12-18T09:00:00Z",
        });
        let path = self.projects().join(format!("{id}.json"));
        std::fs::write(path, file.to_string()).expect("project file");
        id
    }

    pub fn cfg(&self, p: &str) -> PathBuf {
        self.projects().join(format!("{p}.config.toml"))
    }

    pub fn st(&self, p: &str) -> PathBuf {
        self.projects().join(format!("{p}.config.state.json"))
    }

    /// OUT-EDIT: the config written as an editor outside the app would.
    pub fn put(&self, p: &str, bytes: impl AsRef<[u8]>) {
        std::fs::write(self.cfg(p), bytes).expect("write the config");
    }

    /// H of the config on disk, `null` with no file.
    pub fn hash(&self, p: &str) -> Value {
        std::fs::read(self.cfg(p)).map_or(Value::Null, |b| json!(sha(&b)))
    }

    /// NW's view of P's two files.
    pub fn files(&self, p: &str) -> (Kept, Kept) {
        (kept(&self.cfg(p)), kept(&self.st(p)))
    }

    /// A config written outside and acknowledged over the pipe.
    pub async fn acked(&self, c: &mut Client, p: &str, text: &str) {
        self.put(p, text);
        ack_ok(c, p, &self.hash(p)).await;
    }
}

/// A new lowercase UUID, so each test's lines in the shared log can be told apart.
pub fn new_id() -> String {
    let h = sha(unique().as_bytes());
    format!(
        "{}-{}-7{}-8{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..15],
        &h[15..18],
        &h[18..30]
    )
}

pub fn values(config: &ProjectConfig) -> Value {
    serde_json::to_value(config).expect("config json")
}

/// `projectConfig.get`'s result.
#[track_caller]
pub fn result(r: &Value) -> &Value {
    r.get("result").unwrap_or_else(|| panic!("no result: {r}"))
}

pub async fn get(c: &mut Client, p: &str) -> Value {
    let r = c.call("projectConfig.get", json!({ "projectId": p })).await;
    result(&r).clone()
}

/// The raw answer to `projectConfig.set`.
pub async fn set(c: &mut Client, p: &str, base: &Value, config: &Value) -> Value {
    c.call(
        "projectConfig.set",
        json!({ "projectId": p, "baseHash": base, "config": config }),
    )
    .await
}

/// The raw answer to `projectConfig.acknowledge`.
pub async fn ack(c: &mut Client, p: &str, hash: &Value) -> Value {
    c.call(
        "projectConfig.acknowledge",
        json!({ "projectId": p, "hash": hash }),
    )
    .await
}

pub async fn ack_ok(c: &mut Client, p: &str, hash: &Value) {
    let r = ack(c, p, hash).await;
    assert_eq!(r["result"], json!({}), "{r}");
}

/// The exact `data` of a -32602.
#[track_caller]
pub fn refused(r: &Value, data: &Value) {
    assert_eq!(code(r), Some(-32602), "{r}");
    assert_eq!(&r["error"]["data"], data, "{r}");
}

/// The next `count` statuses of `p`, then none more by the time another request has been answered; other lines stay aside.
pub async fn statuses(c: &mut Client, p: &str, count: usize) -> Vec<Value> {
    let ours = |v: &Value| v["method"] == "projectConfig.status" && v["params"]["projectId"] == *p;
    let deadline = Instant::now() + WAIT;
    let mut out = Vec::new();
    let mut kept = Vec::new();
    while out.len() < count {
        let left = deadline.saturating_duration_since(Instant::now());
        let Some(v) = c.next_note(left).await else {
            panic!("{} of {count} statuses: {out:#?}", out.len());
        };
        if ours(&v) {
            out.push(v["params"].clone());
        } else {
            kept.push(v);
        }
    }
    let r = c.call("chat.list", json!({})).await;
    assert!(r.get("result").is_some(), "sentinel: {r}");
    while let Some(v) = c.next_note(QUIET).await {
        kept.push(v);
    }
    let more: Vec<&Value> = kept.iter().filter(|v| ours(v)).collect();
    assert!(more.is_empty(), "more than {count}: {more:#?}");
    c.notes.extend(kept);
    out
}

/// Reads `p`'s statuses up to the one that says `ok` at `hash`: an acknowledge that also found the change sends two, and latest-only may join them.
pub async fn settle(c: &mut Client, p: &str, hash: &Value) {
    let deadline = Instant::now() + WAIT;
    let mut kept = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let Some(v) = c.next_note(left).await else {
            panic!("no ok at {hash}: {kept:#?}");
        };
        let s = &v["params"];
        if v["method"] != "projectConfig.status" || s["projectId"] != *p {
            kept.push(v);
        } else if s["state"] == "ok" && s["hash"] == *hash {
            break;
        }
    }
    c.notes.extend(kept);
    assert_eq!(statuses(c, p, 0).await, Vec::<Value>::new());
}

/// The log every daemon of this process writes to.
pub fn log() -> &'static PathBuf {
    static LOG: OnceLock<PathBuf> = OnceLock::new();
    LOG.get_or_init(|| {
        let name = format!("svapna-o1-daemon-{}.log", unique());
        let path = crate::fixture::lab::base().join(name);
        svapna_daemon_lib::log::init(&path).expect("the log");
        path
    })
}

/// The log's lines that name the project.
pub fn logged(p: &str) -> Vec<Value> {
    std::fs::read_to_string(log())
        .expect("log")
        .lines()
        .filter(|l| l.contains(p))
        .map(|l| serde_json::from_str(l).expect("a JSON line"))
        .collect()
}
