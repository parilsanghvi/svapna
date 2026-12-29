//! The O7 daemon harness: R as the tests doc builds it, a daemon whose clones go to the world's clone root, `onboarding.start`, a held clone, held model calls, and the chats' records.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::Semaphore;

pub use crate::fix::{pv, pv2, stored_form};
pub use crate::fixture::{Root, git, unique};
pub use crate::h24::{Opts, World, crash_image, long, new_chat, one};
pub use crate::support::{Client, D, Reply, Tt, call, gate, reason, say, turn};

use crate::support::Step;

const LONG: Duration = Duration::from_secs(120);

pub fn put(dir: &Path, rel: &str, text: &str) {
    crate::fix::put(dir, rel, text);
}

/// R committed with the test's own git, then the uncommitted `src/b.js` edit and new `src/new.js` (P2.2's copy-in set).
pub fn world(label: &str) -> World {
    let root = Root::new(&format!("o7d-{label}"));
    let base = long(&root.path);
    let [repo, plain, victim, svwt] = ["repo", "plain", "victim", "svwt"].map(|d| base.join(d));
    for d in [&repo, &plain, &victim, &svwt] {
        std::fs::create_dir_all(d).expect("world folder");
    }
    crate::fix::r(&repo);
    git(&repo, &["init", "-q"]);
    git(&repo, &["config", "core.autocrlf", "false"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["add", "-f", ".env"]);
    git(&repo, &["commit", "-q", "-m", "c1"]);
    put(&repo, "src/b.js", "// b, edited\n");
    put(&repo, "src/new.js", "// new\n");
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

/// A git checkout of its own beside R, one commit that no other repo shares.
pub fn repo_beside(w: &World, name: &str) -> PathBuf {
    let dir = w.base.join(name);
    put(&dir, "README.md", &format!("# {name}\n"));
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "core.autocrlf", "false"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "c1"]);
    dir
}

/// A world and a daemon whose clones go to its clone root.
pub struct L {
    pub w: World,
    pub d: D,
}

impl L {
    pub fn new(label: &str) -> Self {
        Self::with(label, &Opts::default())
    }

    pub fn with(label: &str, opts: &Opts) -> Self {
        let w = world(label);
        let d = crate::h24::start(&w, &format!("o7d-{label}"), opts);
        Self { w, d }
    }

    pub async fn restart(self, opts: &Opts) -> Self {
        let Self { w, d } = self;
        let d = crate::h24::restart(&w, d, opts).await;
        Self { w, d }
    }

    pub fn requests(&self) -> usize {
        self.d.tt.model_requests().len()
    }
}

pub fn folder(p: &Path) -> String {
    p.display().to_string()
}

/// `onboarding.start` as sent.
pub async fn start(c: &mut Client, folder: &Path) -> Value {
    c.call(
        "onboarding.start",
        json!({ "folder": self::folder(folder) }),
    )
    .await
}

/// An accepted `onboarding.start`: the chat's and project's ids.
#[track_caller]
pub fn ids(r: &Value) -> (String, String) {
    let res = &r["result"];
    let chat = res["chatId"].as_str().unwrap_or_else(|| panic!("{r}"));
    let project = res["projectId"].as_str().expect("projectId");
    (chat.to_owned(), project.to_owned())
}

pub async fn ob(c: &mut Client, folder: &Path) -> (String, String) {
    ids(&start(c, folder).await)
}

/// A start once the chat that held the slot has ended: the slot is freed just after its run's last record, so a refusal is retried for a few seconds.
pub async fn accepted(c: &mut Client, folder: &Path) -> (String, String) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let r = start(c, folder).await;
        if reason(&r) != Some("onboardingRunning") || Instant::now() > end {
            return ids(&r);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Holds every new clone of `repo` in `preparing`: untracked files locked against reads, each retried for 2 s (P2.2 C3); dropping it releases them.
pub struct Hold {
    files: Vec<std::fs::File>,
}

impl Hold {
    pub fn new(repo: &Path, n: usize) -> Self {
        let tag = unique();
        let files = (0..n)
            .map(|i| {
                let rel = format!("hold/{tag}-{i:02}.txt");
                put(repo, &rel, "held\n");
                let mut o = std::fs::OpenOptions::new();
                o.read(true)
                    .share_mode(0)
                    .open(repo.join(rel))
                    .expect("lock")
            })
            .collect();
        Self { files }
    }

    pub fn release(self) {
        drop(self.files);
    }
}

/// The chat's workspace state as stored, if any.
pub fn ws(d: &D, chat: &str) -> Option<String> {
    let bytes = std::fs::read(d.chat_dir(chat).join("workspace.json")).ok()?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    v["state"].as_str().map(str::to_owned)
}

/// Waits for the chat's workspace to leave `preparing`.
pub async fn settled(d: &D, chat: &str) -> String {
    let end = Instant::now() + LONG;
    loop {
        match ws(d, chat) {
            Some(s) if s != "preparing" => return s,
            _ => {}
        }
        assert!(Instant::now() < end, "the workspace never left preparing");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The clone of a chat whose workspace is `ready`.
pub fn clone_dir(d: &D, chat: &str) -> PathBuf {
    let bytes = std::fs::read(d.chat_dir(chat).join("workspace.json")).expect("workspace");
    let v: Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(v["state"], "ready", "{v}");
    long(Path::new(v["path"].as_str().expect("path")))
}

/// Waits until `f` holds, for up to `secs`.
pub async fn until(secs: u64, what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(secs);
    while !f() {
        assert!(Instant::now() < end, "never: {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Waits for the chat's run to write its `onboardingEnded` record.
pub async fn ended(d: &D, chat: &str) {
    until(120, "onboardingEnded", || {
        !of(&d.log(chat), "onboardingEnded").is_empty()
    })
    .await;
}

/// Waits for the `n`th model request.
pub async fn requested(l: &L, n: usize) {
    until(120, &format!("request {n}"), || l.requests() >= n).await;
}

pub fn kind(r: &Value) -> &str {
    r["type"].as_str().unwrap_or("?")
}

pub fn of(records: &[Value], what: &str) -> Vec<Value> {
    records
        .iter()
        .filter(|r| kind(r) == what)
        .cloned()
        .collect()
}

pub fn kinds(records: &[Value]) -> Vec<String> {
    records.iter().map(|r| kind(r).to_owned()).collect()
}

/// The chat's `error` records: reason and copy.
pub fn errors(d: &D, chat: &str) -> Vec<(String, String)> {
    let text = |e: &Value, k: &str| e[k].as_str().unwrap_or("?").to_owned();
    of(&d.messages(chat), "error")
        .iter()
        .map(|e| (text(e, "kind"), text(e, "message")))
        .collect()
}

/// The chat's entry in `chat.list`.
pub async fn info(c: &mut Client, chat: &str) -> Value {
    let r = c.call("chat.list", json!({})).await;
    let chats = r["result"]["chats"].as_array().expect("chats").clone();
    let found = chats.into_iter().find(|i| i["chatId"] == chat);
    found.unwrap_or_else(|| panic!("{chat} not listed: {r}"))
}

pub async fn listed(c: &mut Client) -> Vec<Value> {
    let r = c.call("chat.list", json!({})).await;
    r["result"]["chats"].as_array().expect("chats").clone()
}

pub async fn onboarding_chats(c: &mut Client) -> Vec<Value> {
    let all = listed(c).await;
    all.into_iter()
        .filter(|i| i["kind"] == "onboarding")
        .collect()
}

/// The files under SH's `projects\`.
pub fn project_files(d: &D) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(d.home().join("projects")) else {
        return Vec::new();
    };
    let mut out: Vec<String> = rd
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

/// The chat folders under SH.
pub fn chat_dirs(d: &D) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(d.home().join("chats")) else {
        return Vec::new();
    };
    rd.flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

pub fn rf(path: &str) -> Reply {
    one("read_file", &json!({ "path": path }))
}

pub fn pr(proposal: &Value) -> Reply {
    one("propose_project_config", proposal)
}

/// A reply that waits on `g` before its first byte: the call is made and its stream held open.
pub fn held(reply: Reply, g: &Arc<Semaphore>) -> Reply {
    reply.with_step(0, Step::Gate(Arc::clone(g)))
}

pub fn open(g: &Arc<Semaphore>) {
    g.add_permits(1);
}

/// The answer's -32602 reason, asserting the code.
#[track_caller]
pub fn refused(r: &Value) -> &str {
    assert_eq!(r["error"]["code"], -32602, "{r}");
    reason(r).unwrap_or("?")
}

pub async fn set_mode(c: &mut Client, chat: &str, mode: &str) -> Value {
    c.call("chat.setMode", json!({ "chatId": chat, "mode": mode }))
        .await
}

pub fn spans(text: &str) -> Value {
    json!([{ "text": text, "origin": "typed" }])
}

pub async fn send(c: &mut Client, chat: &str, text: &str) -> Value {
    let p = json!({ "chatId": chat, "message": spans(text) });
    c.call("chat.send", p).await
}

pub async fn queue(c: &mut Client, chat: &str, text: &str) -> Value {
    let p = json!({ "chatId": chat, "spans": spans(text) });
    c.call("chat.queue", p).await
}

pub async fn on_chat(c: &mut Client, method: &str, chat: &str) -> Value {
    c.call(method, json!({ "chatId": chat })).await
}

/// The project's config file.
pub fn config_path(d: &D, project: &str) -> PathBuf {
    d.home()
        .join("projects")
        .join(format!("{project}.config.toml"))
}

/// Writes the project's config through `projectConfig.set` and returns its hash.
pub async fn set_config(c: &mut Client, project: &str, config: Value) -> String {
    let got = c
        .call("projectConfig.get", json!({ "projectId": project }))
        .await;
    let base = got["result"]["status"]["hash"].clone();
    let p = json!({ "projectId": project, "baseHash": base, "config": config });
    let r = c.call("projectConfig.set", p).await;
    r["result"]["hash"]
        .as_str()
        .unwrap_or_else(|| panic!("set: {r}"))
        .to_owned()
}

/// `projectConfig.get`'s config with `changes` laid over it.
pub async fn config_with(c: &mut Client, project: &str, changes: &Value) -> Value {
    let got = c
        .call("projectConfig.get", json!({ "projectId": project }))
        .await;
    let mut config = got["result"]["config"].clone();
    for (k, v) in changes.as_object().expect("changes") {
        config[k] = v.clone();
    }
    config
}

/// OUTED: the file edited outside the app (`changedOutside`).
pub fn outed(d: &D, project: &str) {
    let path = config_path(d, project);
    let mut text = std::fs::read_to_string(&path).unwrap_or_else(|_| "v = 1\n".to_owned());
    text.push_str("# edited outside\n");
    std::fs::write(path, text).expect("edit");
}

/// BAD: invalid TOML (`unreadable`).
pub fn bad(d: &D, project: &str) {
    std::fs::write(config_path(d, project), "v = = 1\n[[[\n").expect("bad");
}

/// Waits until `projectConfig.get` reports `state`.
pub async fn config_state(c: &mut Client, project: &str, state: &str) {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let r = c
            .call("projectConfig.get", json!({ "projectId": project }))
            .await;
        if r["result"]["status"]["state"] == state {
            return;
        }
        assert!(Instant::now() < end, "never {state}: {r}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Eight reads: a run that ends at its call limit.
pub fn limit_script() -> Vec<Reply> {
    (0..8).map(|i| rf(&format!("f{i}.txt"))).collect()
}

/// The task records of `tasks.jsonl`: those with no `type`.
pub fn task_records(d: &D, chat: &str) -> Vec<Value> {
    let mut all = d.tasks(chat);
    all.retain(|r| r.get("type").is_none());
    all
}
