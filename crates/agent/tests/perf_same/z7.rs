//! Perf Z7, a faster private copy (T-PERF-116 to 134). `z7_gold_*` tests record their digests on the base commit with `SVAPNA_PERF_RECORD=1`, `z7_new_*` tests pass only with the change, `z7_any_*` tests pass with and without it.

mod checks;
mod copy;
mod which;
mod workers;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use svapna_agent::workspace::{self, PrepareRequest, Prepared, WorkspaceEnv};
use svapna_agent::{CancelToken, ProjectConfigView};
use svapna_protocol::{ProjectConfig, ProjectConfigState, WorkspaceState};
use svapna_store::{ChatId, WorkspaceRecord};

use super::h::{self, Lab, Spy};
use super::{Scrub, args, count, fixture_path, gold, recording};

/// The folder a layout's inner git goes in unless a row says otherwise.
const INNER: &str = "mingw64";

/// How long a test waits for an event before it gives up.
const PATIENCE: Duration = Duration::from_secs(30);

const FILES: [(&str, &[u8]); 2] = [("a.txt", b"one\n"), ("src/b.txt", b"two\n")];

/// The real git behind the located launcher, with the `MSYSTEM` the launcher gives it.
fn real_inner() -> (String, PathBuf) {
    let located = h::git_exe();
    let install = located.ancestors().nth(2).expect("an install folder");
    ["ucrt64", "mingw64"]
        .into_iter()
        .map(|system| {
            let exe = install.join(system).join("bin").join("git.exe");
            (system.to_uppercase(), exe)
        })
        .find(|(_, exe)| exe.is_file())
        .unwrap_or_else(|| panic!("no git behind {}", located.display()))
}

/// LAYOUT: a fake Git for Windows install in the lab; each `git.exe` is the spy, logs its own name in one shared log, and runs the real git of its kind.
struct Layout {
    root: PathBuf,
    spy: PathBuf,
    env: Value,
}

impl Layout {
    /// The launcher in `cmd` and a git in each folder of `inner`; `env` is what every real git gets on top of svapna's environment.
    fn new(lab: &Lab, inner: &[&str], env: &Value) -> Self {
        let layout = Self::empty(lab, env);
        layout.install("cmd");
        for name in inner {
            layout.install(name);
        }
        layout
    }

    fn empty(lab: &Lab, env: &Value) -> Self {
        let root = (1..1000)
            .map(|n| lab.base().join(format!("g{n}")))
            .find(|dir| !dir.exists())
            .expect("a free folder")
            .join("Git");
        std::fs::create_dir_all(&root).expect("layout folder");
        Self {
            root,
            spy: lab.spy(&json!({})).exe,
            env: env.clone(),
        }
    }

    fn is_inner(name: &str) -> bool {
        name == "ucrt64" || name == "mingw64"
    }

    fn folder(&self, name: &str) -> PathBuf {
        let folder = self.root.join(name);
        if Self::is_inner(name) {
            folder.join("bin")
        } else {
            folder
        }
    }

    fn exe_in(&self, name: &str) -> PathBuf {
        self.folder(name).join("git.exe")
    }

    /// The located git: the launcher.
    fn exe(&self) -> PathBuf {
        self.exe_in("cmd")
    }

    fn install(&self, name: &str) {
        self.configure(name);
        self.put_exe(name);
    }

    /// The `spy.json` alone, so a hook can bring the program later.
    fn configure(&self, name: &str) {
        let mut env = self.env.clone();
        let git = if Self::is_inner(name) {
            let (system, exe) = real_inner();
            let bin = exe.parent().expect("bin");
            let usr = exe.ancestors().nth(3).expect("install").join("usr");
            let path = std::env::var("PATH").unwrap_or_default();
            env["PATH"] = json!(format!(
                "{};{};{path}",
                bin.display(),
                usr.join("bin").display()
            ));
            env["MSYSTEM"] = json!(system);
            exe
        } else {
            h::git_exe()
        };
        let folder = self.folder(name);
        std::fs::create_dir_all(&folder).expect("git folder");
        let config = json!({
            "git": git.display().to_string(),
            "log": self.log().display().to_string(),
            "name": name,
            "env": env,
        });
        std::fs::write(folder.join("spy.json"), config.to_string()).expect("spy config");
    }

    fn put_exe(&self, name: &str) {
        std::fs::copy(&self.spy, self.exe_in(name)).expect("copy the spy");
    }

    fn take_exe(&self, name: &str) {
        std::fs::remove_file(self.exe_in(name)).expect("remove the spy");
    }

    fn log(&self) -> PathBuf {
        self.root.join("spy.jsonl")
    }

    /// Sets keys of one copy's `spy.json`.
    fn set_on(&self, name: &str, extra: &Value) {
        let path = self.folder(name).join("spy.json");
        let mut config: Value = serde_json::from_slice(&h::read(&path)).expect("spy config");
        for (key, value) in extra.as_object().expect("an object") {
            config[key] = value.clone();
        }
        std::fs::write(path, config.to_string()).expect("spy config");
    }

    fn copies(&self) -> Vec<&'static str> {
        ["cmd", "bin", "other", "ucrt64", "mingw64"]
            .into_iter()
            .filter(|name| self.folder(name).join("spy.json").is_file())
            .collect()
    }

    /// Sets keys of every copy's `spy.json`.
    fn set(&self, extra: &Value) {
        for name in self.copies() {
            self.set_on(name, extra);
        }
    }

    /// Gives every real git one more variable.
    fn set_env(&self, name: &str, value: &str) {
        for copy in self.copies() {
            let path = self.folder(copy).join("spy.json");
            let mut config: Value = serde_json::from_slice(&h::read(&path)).expect("spy config");
            config["env"][name] = json!(value);
            std::fs::write(path, config.to_string()).expect("spy config");
        }
    }

    fn hooks(&self, hooks: &Value) {
        self.set(&json!({ "hooks": hooks }));
    }

    fn calls(&self) -> Vec<Value> {
        self.as_spy().calls()
    }

    /// Forgets the calls so far, so a hook's `nth` counts from here.
    fn clear(&self) {
        let _ = std::fs::remove_file(self.log());
    }

    fn as_spy(&self) -> Spy {
        Spy {
            dir: self.root.clone(),
            exe: self.exe(),
        }
    }
}

/// The names of the gits that were started.
fn names(calls: &[Value]) -> BTreeSet<&str> {
    calls.iter().filter_map(|c| c["name"].as_str()).collect()
}

/// The user's own config in a `HOME` of the lab, so svapna's neutral calls still see none of it.
fn user_env(lab: &Lab, global: &str) -> Value {
    let home = lab.base().join("user");
    std::fs::create_dir_all(&home).expect("user home");
    let text = format!("[init]\n\tdefaultBranch = main\n{global}");
    std::fs::write(home.join(".gitconfig"), text).expect("user config");
    json!({
        "GIT_CONFIG_NOSYSTEM": "1",
        "HOME": home.display().to_string(),
        "XDG_CONFIG_HOME": home.join("xdg").display().to_string(),
    })
}

/// A lab whose git is a layout.
struct Z {
    lab: Lab,
    git: Layout,
}

impl Z {
    fn new(label: &str) -> Self {
        Self::with(label, "", &[INNER])
    }

    fn with(label: &str, global: &str, inner: &[&str]) -> Self {
        let lab = Lab::new(&format!("z7-{label}"));
        let env = user_env(&lab, global);
        let git = Layout::new(&lab, inner, &env);
        Self { lab, git }
    }

    fn env(&self) -> WorkspaceEnv {
        self.lab.env_with_git(Some(self.git.exe()))
    }

    fn attempt(&self, chat: &ChatId, folder: &Path, cancel: &CancelToken) -> Prepared {
        workspace::prepare(
            &self.env(),
            &self.lab.store,
            chat,
            folder,
            0,
            cancel,
            &mut |_| {},
        )
    }

    fn prepare(&self, chat: &ChatId, folder: &Path) -> WorkspaceRecord {
        done(self.attempt(chat, folder, &CancelToken::new()))
    }

    /// Prepares a new chat on `folder`; neither the checkout nor the folder may change.
    fn go(&self, folder: &Path) -> (ChatId, WorkspaceRecord) {
        let chat = self.lab.chat_on(folder);
        let before = [h::snap(&self.lab.repo), h::snap(folder)];
        let rec = self.prepare(&chat, folder);
        h::same_snap(&before[0], &h::snap(&self.lab.repo), "the checkout");
        h::same_snap(&before[1], &h::snap(folder), "the picked folder");
        (chat, rec)
    }

    /// A ready copy of the checkout, with its folder.
    fn ready(&self) -> (ChatId, WorkspaceRecord, PathBuf) {
        let (chat, rec) = self.go(&self.lab.repo);
        assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
        let clone = h::clone_of(&rec);
        (chat, rec, clone)
    }

    /// Prepares with a list of ignored files to copy.
    fn prepare_listing(&self, chat: &ChatId, globs: &[&str]) -> WorkspaceRecord {
        let view = listing(globs);
        let read = || view.clone();
        let cancel = CancelToken::new();
        let request = PrepareRequest {
            folder: &self.lab.repo,
            attempts: 0,
            cancel: &cancel,
            config: Some(&read),
            install: None,
        };
        done(workspace::prepare_clone(
            &self.env(),
            &self.lab.store,
            chat,
            &request,
            &mut |_| {},
        ))
    }

    /// Where the chat's copy will be.
    fn clone_of(&self, chat: &ChatId) -> PathBuf {
        self.lab.svwt.join(chat.short())
    }

    /// OUT: the scrubbed record, and for a ready copy everything in it that isn't an object or a time.
    fn out(&self, chat: &ChatId, rec: &WorkspaceRecord) -> Value {
        out(&self.lab, chat, rec)
    }

    fn no_clone(&self, what: &str) {
        let empty = std::fs::read_dir(&self.lab.svwt).map_or(true, |mut d| d.next().is_none());
        assert!(empty, "{what}: a clone folder is there");
    }
}

fn done(prepared: Prepared) -> WorkspaceRecord {
    match prepared {
        Prepared::Done(rec) => *rec,
        Prepared::Cancelled => panic!("prepare was cancelled"),
    }
}

/// The view of a usable project config that lists `globs`.
fn listing(globs: &[&str]) -> ProjectConfigView {
    let config = ProjectConfig {
        copy_ignored: globs.iter().map(|g| (*g).to_owned()).collect(),
        ..ProjectConfig::default()
    };
    ProjectConfigView {
        state: ProjectConfigState::Ok,
        exists: true,
        hash: Some("00".repeat(32)),
        acknowledged: Some(config.clone()),
        current: Some(config),
    }
}

fn out(lab: &Lab, chat: &ChatId, rec: &WorkspaceRecord) -> Value {
    let mut scrub = Scrub::new(lab, chat);
    if let Some(baseline) = &rec.baseline_commit
        && rec.base_commit.as_ref() != Some(baseline)
    {
        scrub.id(baseline, "baseline");
    }
    let clone = rec.path.as_ref().map(PathBuf::from);
    if let Some(name) = clone.as_deref().and_then(Path::file_name) {
        scrub.id(&name.to_string_lossy(), "clone");
    }
    let mut record = serde_json::to_value(rec).expect("record");
    if rec.state == WorkspaceState::Failed
        && let Some(message) = &rec.message
    {
        record["message"] = json!(without_git_text(message));
    }
    let mut digest = json!({ "record": record });
    if rec.state == WorkspaceState::Ready
        && let Some(clone) = &clone
    {
        digest["clone"] = copy_of(lab, clone);
    }
    scrub.value(digest)
}

/// What a copy holds: its files, index, refs, `HEAD`, config, excludes and status.
fn copy_of(lab: &Lab, clone: &Path) -> Value {
    let dot_git = clone.join(".git");
    let text = |rel: &str| String::from_utf8_lossy(&h::read(&dot_git.join(rel))).into_owned();
    let lines = |args: &[&str]| -> Vec<String> {
        lab.hg_raw(clone, args).lines().map(str::to_owned).collect()
    };
    json!({
        "files": gold::tree(clone),
        "index": lines(&["ls-files", "-s"]),
        "refs": lines(&["for-each-ref", "--format=%(objectname) %(objecttype) %(refname)"]),
        "head": text("HEAD"),
        "config": text("config"),
        "exclude": text("info/exclude"),
        "status": lines(&["--no-optional-locks", "status", "--porcelain", "--untracked-files=all"]),
    })
}

/// svapna's part of a failure message, since git's own words may differ between versions.
fn without_git_text(message: &str) -> &str {
    let end = [": fatal:", ": error:"]
        .into_iter()
        .filter_map(|mark| message.find(mark))
        .min()
        .unwrap_or(message.len());
    &message[..end]
}

/// `git init` in `dir` with these arguments, the files and one commit.
fn init_in(lab: &Lab, dir: &Path, init: &[&str], files: &[(&str, &[u8])]) {
    let mut a = vec!["init", "-q"];
    a.extend_from_slice(init);
    lab.hg(dir, &a);
    for (path, bytes) in files {
        h::put(dir, path, bytes);
    }
    commit_all(lab, dir, "base");
}

fn commit_all(lab: &Lab, dir: &Path, message: &str) {
    lab.hg(dir, &["add", "-A"]);
    lab.hg(dir, &["commit", "-q", "-m", message]);
}

fn plain(lab: &Lab) {
    init_in(lab, &lab.repo, &[], &FILES);
}

fn head(lab: &Lab) -> String {
    lab.hg(&lab.repo, &["rev-parse", "HEAD"])
}

fn forward(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// One tree entry for `fast-import`: mode, path, bytes.
type Entry = (&'static str, String, Vec<u8>);

fn entry(path: impl Into<String>, bytes: impl Into<Vec<u8>>) -> Entry {
    ("100644", path.into(), bytes.into())
}

/// A repo with one commit of these entries, written by one `git fast-import` and checked out.
fn import(lab: &Lab, init: &[&str], config: &[(&str, &str)], entries: &[Entry]) {
    let mut a = vec!["init", "-q"];
    a.extend_from_slice(init);
    lab.hg(&lab.repo, &a);
    for (key, value) in config {
        lab.hg(&lab.repo, &["config", key, value]);
    }
    let mut stream =
        b"commit refs/heads/main\ncommitter Fixture <fixture@example.test> 1767225600 +0000\ndata 4\nbase\n"
            .to_vec();
    for (mode, path, bytes) in entries {
        stream.extend(format!("M {mode} inline {path}\ndata {}\n", bytes.len()).into_bytes());
        stream.extend(bytes);
        stream.push(b'\n');
    }
    // On a case-insensitive volume fast-import would fold two spellings into one path.
    let fast = ["-c", "core.ignorecase=false", "fast-import", "--quiet"];
    lab.hg_stdin(&lab.repo, &fast, &stream);
    lab.hg(&lab.repo, &["reset", "-q", "--hard"]);
}

/// 150 files in five folders, enough for git to start checkout workers.
fn many() -> Vec<Entry> {
    (0..150)
        .map(|i| entry(format!("d{}/f{i:03}.txt", i % 5), format!("one {i:03}\n")))
        .collect()
}

/// Calls of `sub` with an argument equal to `arg`.
fn exact(calls: &[Value], sub: &str, arg: &str) -> usize {
    calls
        .iter()
        .filter(|c| c["sub"] == sub && args(c).iter().any(|a| a == arg))
        .count()
}

/// The calls that rewrite the copy's index after the checkout: `read-tree --reset` without `-u`, and `update-index --refresh`.
fn index_calls(calls: &[Value]) -> (usize, usize) {
    let resets = exact(calls, "read-tree", "--reset") - exact(calls, "read-tree", "-u");
    (resets, exact(calls, "update-index", "--refresh"))
}

fn is_version(call: &Value) -> bool {
    args(call).last().is_some_and(|a| a == "--version")
}

/// The operation asked for the version once, before anything else.
fn one_version(calls: &[Value], what: &str) {
    assert!(calls.first().is_some_and(is_version), "{what}: {calls:#?}");
    let asked = calls.iter().filter(|c| is_version(c)).count();
    assert_eq!(asked, 1, "{what}: {calls:#?}");
}

/// The fixture recorded on the base commit.
fn recorded(name: &str) -> Value {
    let path = fixture_path(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{name}: nothing recorded at {}: {e}", path.display()));
    serde_json::from_str(&text).expect("a recorded fixture")
}

/// Waits until `ready` says yes, or gives up.
fn wait_until(mut ready: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        if ready() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    ready()
}

/// Whether this git ignores the switch that makes every repo another user's.
fn owner_switch_ignored(lab: &Lab, dir: &Path) -> bool {
    let out = lab
        .hg_cmd(dir, &["rev-parse", "--git-dir"])
        .env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1")
        .output()
        .expect("run git");
    out.status.success()
}

/// What a child is told to do.
const JOB: &str = "SVAPNA_Z7_CHILD";

/// Starts an ignored test of this binary with the environment changed (`None` unsets), and returns what it reported.
fn child(entry: &str, job: &Value, changes: &[(&str, Option<String>)]) -> Value {
    let exe = std::env::current_exe().expect("exe");
    let mut cmd = Command::new(exe);
    cmd.args(["--exact", entry, "--ignored", "--nocapture"]);
    cmd.env_clear();
    for (name, value) in std::env::vars_os() {
        let text = name.to_string_lossy();
        let replaced = changes.iter().any(|(n, _)| text.eq_ignore_ascii_case(n));
        if !replaced && !text.starts_with('=') {
            cmd.env(&name, value);
        }
    }
    for (name, value) in changes {
        if let Some(value) = value {
            cmd.env(name, value);
        }
    }
    let out = cmd
        .env(JOB, job.to_string())
        .output()
        .expect("start the child");
    let text = String::from_utf8_lossy(&out.stdout);
    let problems = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{entry} {job}:\n{text}\n{problems}");
    for line in text.lines().filter(|l| l.starts_with("z7 ")) {
        println!("{line}");
    }
    let report = text
        .lines()
        .find_map(|l| l.split_once("Z7-CHILD ").map(|(_, report)| report))
        .unwrap_or_else(|| panic!("{entry} {job} reported nothing:\n{text}\n{problems}"));
    serde_json::from_str(report).expect("the child's report")
}

/// The job of a child, or `None` when the ignored test was started by hand.
fn job() -> Option<Value> {
    let text = std::env::var(JOB).ok()?;
    Some(serde_json::from_str(&text).expect("a job"))
}

fn report(value: &Value) {
    println!("Z7-CHILD {value}");
}

/// A home, a temp folder and no other config folder, all inside the lab.
fn own_folders(lab: &Lab) -> Vec<(&'static str, Option<String>)> {
    let home = lab.base().join("H");
    let temp = lab.base().join("t");
    for dir in [&home, &temp] {
        std::fs::create_dir_all(dir).expect("child folder");
    }
    let home = home.display().to_string();
    let temp = temp.display().to_string();
    let (drive, rest) = home.split_at(2);
    vec![
        ("USERPROFILE", Some(home.clone())),
        ("HOMEDRIVE", Some(drive.to_owned())),
        ("HOMEPATH", Some(rest.to_owned())),
        ("HOME", Some(home.clone())),
        ("TEMP", Some(temp.clone())),
        ("TMP", Some(temp)),
        ("XDG_CONFIG_HOME", None),
    ]
}

/// Changes one of the child's variables.
fn give(
    changes: &mut Vec<(&'static str, Option<String>)>,
    name: &'static str,
    value: Option<String>,
) {
    changes.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
    changes.push((name, value));
}

/// Adds a row's digest to a fixture's rows.
fn keep(rows: &mut Map<String, Value>, name: &str, digest: Value) {
    let old = rows.insert(name.to_owned(), digest);
    assert!(old.is_none(), "two rows named {name}");
}
