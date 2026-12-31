//! The wire harness: a daemon with KS as its key store, two projects on plain folders, windows that keep all they were sent, and servers as sent.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{GeminiOptions, KeyStore as _, MemoryKeyStore, TokioClock};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};

pub use crate::fixture::Root;
pub use crate::h24::{World, new_chat};
pub use crate::ks::{Ks, Op};
pub use crate::support::{Client, D, code};

use crate::fixture::unique;
use crate::support::{NoJitter, Tt, canary_key};
use crate::sweep::sweep;

pub const KEY: &str = "TESTONLY-key-WsLpQnAzXkEdCjRfViTgBhYuNmOxJw";
pub const KEY2: &str = "TESTONLY-key-PoLkMjNhBgVfCdXsZaQwErTyUiGvRb";
pub const SITE: &str = "https://localhost:1/mcp";
pub const NO_ID: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ff";

pub const CHANGED: &str = "toolServers.changed";

/// A daemon, its key store and two projects.
pub struct T {
    pub w: World,
    pub d: D,
    pub ks: Ks,
    pub pa: String,
    pub pb: String,
}

fn started(w: &World, home: Root, tt: Tt, ks: &Ks, key: String) -> D {
    let entry = svapna_daemon_lib::gemini_entry(&home.path).expect("entry");
    ks.set(&entry, &svapna_protocol::Secret::new(key.clone()))
        .expect("the model's key");
    let daemon = TestDaemon::start_with_options(
        &home.path,
        TestParts {
            keys: Arc::new(ks.clone()),
            transport: Arc::new(tt.clone()),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(NoJitter),
            options: GeminiOptions::default(),
            resume_gate: None,
            tool_hook: None,
        },
        TestOptions {
            clones_root: Some(w.svwt.clone()),
            ..TestOptions::default()
        },
    )
    .expect("start the daemon");
    D {
        daemon,
        tt,
        keys: MemoryKeyStore::new(),
        home,
        key,
    }
}

impl T {
    /// The daemon and its windows A and B.
    pub async fn new(label: &str) -> (Self, Window, Window) {
        let _ = log();
        let w = World::new(&format!("mcp1-{label}"));
        let ks = Ks::default();
        let home = Root::new(&format!("mcp1-{label}-home"));
        let d = started(&w, home, Tt::default(), &ks, canary_key());
        let mut a = Window::open(&d).await;
        let b = Window::open(&d).await;
        let (_, pa) = new_chat(&mut a.c, &w.plain).await;
        let (_, pb) = new_chat(&mut a.c, &w.victim).await;
        let t = Self { w, d, ks, pa, pb };
        (t, a, b)
    }

    /// Stops the daemon and starts one on the same home.
    pub async fn restart(self) -> Self {
        let Self { w, d, ks, pa, pb } = self;
        let D {
            daemon,
            tt,
            home,
            key,
            ..
        } = d;
        let _ = daemon.stop().await.expect("stop");
        let d = started(&w, home, tt, &ks, key);
        Self { w, d, ks, pa, pb }
    }

    pub fn list_path(&self) -> PathBuf {
        self.d.home().join("tool-servers.toml")
    }

    pub fn text(&self) -> String {
        std::fs::read_to_string(self.list_path()).expect("the list")
    }

    /// Writes the list as another program would.
    pub fn put(&self, text: &str) {
        std::fs::write(self.list_path(), text).expect("write the list");
    }

    /// The list, the record and the key store, to compare.
    pub fn disk(&self) -> (Option<Vec<u8>>, Option<Vec<u8>>, Vec<(String, String)>) {
        let record = self.d.home().join("tool-servers.state.json");
        (
            std::fs::read(self.list_path()).ok(),
            std::fs::read(record).ok(),
            self.ks.entries(),
        )
    }

    /// The entries of tool servers in the key store, by name.
    pub fn kept(&self) -> Vec<String> {
        let mut names = self.ks.names();
        names.retain(|name| name.starts_with("mcp-"));
        names
    }

    /// SWEEP over the home, the chat copies, the log, all that the windows were sent and all model requests.
    pub fn swept(&self, windows: &[&Window], values: &[&str]) {
        let mut texts = vec![("the log", log_text())];
        for window in windows {
            texts.push(("a window", window.all()));
        }
        for request in self.d.tt.requests() {
            texts.push(("a model request", request.path.clone()));
            texts.push(("a model request", request.body.to_string()));
        }
        let texts: Vec<(&str, &str)> = texts.iter().map(|(n, t)| (*n, t.as_str())).collect();
        for value in values {
            sweep(value, &[self.d.still_home(), &self.w.svwt], &texts);
        }
    }
}

/// A connected window that keeps every line it was sent.
pub struct Window {
    pub c: Client,
    seen: Vec<String>,
}

impl Window {
    pub async fn open(d: &D) -> Self {
        Self {
            c: d.client().await,
            seen: Vec::new(),
        }
    }

    pub async fn call(&mut self, method: &str, params: Value) -> Value {
        let answer = self.c.call(method, params).await;
        self.seen.push(answer.to_string());
        answer
    }

    /// A call that must succeed; its result.
    pub async fn done(&mut self, method: &str, params: Value) -> Value {
        let answer = self.call(method, params).await;
        assert!(answer["result"].is_object(), "{method}: {answer}");
        answer["result"].clone()
    }

    pub async fn list(&mut self, project: &str) -> Value {
        self.done("toolServers.list", json!({ "projectId": project }))
            .await
    }

    /// Adds a server and gives its id.
    pub async fn add(&mut self, project: &str, server: &Value) -> String {
        let params = json!({ "projectId": project, "server": server });
        let result = self.done("toolServers.add", params).await;
        assert_eq!(result.as_object().map(serde_json::Map::len), Some(1));
        result["serverId"].as_str().expect("an id").to_owned()
    }

    /// Waits until the daemon's own first reading of a new service is over; it looks at the list too, and would tell of a change first.
    pub async fn read_by_itself(&mut self, project: &str, id: &str) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while self.view(project, id).await["connection"].is_null() {
            assert!(std::time::Instant::now() < until, "never read");
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    }

    /// A server as the project's list has it.
    pub async fn view(&mut self, project: &str, id: &str) -> Value {
        let list = self.list(project).await;
        let servers = list["servers"].as_array().expect("servers");
        servers
            .iter()
            .find(|s| s["serverId"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("no {id}: {list}"))
    }

    /// The next `toolServers.changed` within `wait`; other notes are kept.
    pub async fn changed(&mut self, wait: Duration) -> Option<Value> {
        let deadline = Instant::now() + wait;
        let mut kept = Vec::new();
        let found = loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.c.next_note(left).await {
                Some(note) if note["method"] == CHANGED => break Some(note),
                Some(note) => kept.push(note),
                None => break None,
            }
        };
        for note in kept.into_iter().rev() {
            self.c.notes.push_front(note);
        }
        let found = found?;
        self.seen.push(found.to_string());
        Some(found["params"].clone())
    }

    /// Every `toolServers.changed` until none comes for half a second.
    pub async fn told(&mut self) -> Vec<Value> {
        let mut out = Vec::new();
        while let Some(status) = self.changed(Duration::from_millis(500)).await {
            out.push(status);
        }
        out
    }

    fn all(&self) -> String {
        let notes = self.c.notes.iter().map(Value::to_string);
        let all: Vec<String> = self.seen.iter().cloned().chain(notes).collect();
        all.join("\n")
    }
}

/// A server as sent.
pub fn server(name: &str, setup: &Value) -> Value {
    json!({ "name": name, "allProjects": false, "setup": setup })
}

pub fn service(name: &str, address: &str, key: Option<&str>) -> Value {
    let mut setup = json!({
        "kind": "service", "address": address, "addressSecret": false, "header": "Authorization",
    });
    if let Some(key) = key {
        setup["key"] = json!({ "value": key });
    }
    server(name, &setup)
}

/// A program with one environment value; the one place that knows how that is sent.
pub fn program(name: &str, command: &str, args: &Value, env: (&str, &str)) -> Value {
    let env = json!([{ "name": env.0, "value": { "secret": { "value": env.1 } } }]);
    server(
        name,
        &json!({ "kind": "program", "command": command, "args": args, "env": env }),
    )
}

/// The one environment value of a program as shown; the one place that knows how that is sent.
pub fn env_shown(server: &Value) -> (Value, Value) {
    let env = &server["setup"]["env"];
    assert_eq!(env.as_array().map(Vec::len), Some(1), "{server}");
    (env[0]["name"].clone(), env[0]["value"]["kept"].clone())
}

/// A refusal with its reason, field and problem.
#[track_caller]
pub fn refused(answer: &Value, want: &str, what: &str) {
    assert_eq!(code(answer), Some(-32602), "{what}: {answer}");
    let data = &answer["error"]["data"];
    let said: Vec<&str> = ["reason", "field", "problem"]
        .iter()
        .filter_map(|part| data[part].as_str())
        .collect();
    assert_eq!(said.join(" "), want, "{what}: {answer}");
}

fn log() -> &'static PathBuf {
    static LOG: OnceLock<PathBuf> = OnceLock::new();
    LOG.get_or_init(|| {
        let path = crate::fixture::lab::base().join(format!("svapna-mcp1-{}.log", unique()));
        svapna_daemon_lib::log::init(&path).expect("the log");
        path
    })
}

pub fn log_text() -> String {
    std::fs::read_to_string(log()).expect("the log")
}

/// The diagnostics lines that name `id`.
pub fn logged(id: &str) -> Vec<Value> {
    log_text()
        .lines()
        .filter(|line| line.contains(id))
        .map(|line| serde_json::from_str(line).expect("a JSON line"))
        .collect()
}

pub fn read(rel: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(rel);
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{rel}: {e}"))
}
