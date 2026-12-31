//! The M1 lab: a svapna home with a small memory repo, the fixture git (HG), the spy git (SG), and helper processes.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};
use svapna_store::git::modes::{
    Access, GitError, GlobalConfig, GuardedCall, GuardedGit, Operation,
};
use svapna_store::git::run::{At, Call, Cancel, Git, Out, starts};
use svapna_store::git::{FoundKind, GuardCheck, GuardFound};
use svapna_store::layout::{MEMORY_CONFIG, MEMORY_HEAD};
use svapna_store::{Clock, GitLocatorInputs, locate_git};
use svapna_winsys::fsinfo::entry_info;
use svapna_winsys::launch::process_exe_names;

/// The paused clock's time, 2026-12-18T10:00:00Z.
pub const T0: u64 = 1_797_588_000;
/// The fixture commits' date and identity.
const FIXTURE_DATE: &str = "@1797580000 +0000";

/// The clock at `T0`, always.
pub struct Paused;

impl Clock for Paused {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(T0)
    }

    fn local_offset_seconds(&self, _at: SystemTime) -> i32 {
        0
    }
}

/// Git for Windows' launcher.
pub fn real_git() -> PathBuf {
    static GIT: OnceLock<PathBuf> = OnceLock::new();
    GIT.get_or_init(|| {
        locate_git(&GitLocatorInputs::from_system()).expect("git is required for the M1 tests")
    })
    .clone()
}

/// Git for Windows' own binary beside the launcher, or the launcher when it isn't there.
pub fn real_inner() -> PathBuf {
    let located = real_git();
    let install = located.ancestors().nth(2).expect("an install folder");
    ["ucrt64", "mingw64"]
        .map(|system| install.join(system).join("bin").join("git.exe"))
        .into_iter()
        .find(|inner| inner.is_file())
        .unwrap_or(located)
}

/// The labs' folder below the shared lab root, an empty repo of its own so that no git call here can find a real one above it.
pub fn base() -> &'static Path {
    static BASE: OnceLock<PathBuf> = OnceLock::new();
    BASE.get_or_init(|| {
        let base = crate::lab::base().join("m1");
        std::fs::create_dir_all(&base).expect("lab folder");
        let mut init = Command::new(real_git());
        fixture_env(&mut init);
        let made = init
            .args(["init", "-q", "--template="])
            .arg(&base)
            .output()
            .expect("git init");
        assert!(made.status.success(), "{made:?}");
        base
    })
}

/// No inherited `GIT_*`, no system or user config, a fixed identity and date.
fn fixture_env(cmd: &mut Command) {
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    cmd.env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .env("GIT_AUTHOR_NAME", "Fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.test")
        .env("GIT_AUTHOR_DATE", FIXTURE_DATE)
        .env("GIT_COMMITTER_NAME", "Fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.test")
        .env("GIT_COMMITTER_DATE", FIXTURE_DATE)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null());
}

/// The memory repo every lab starts from.
#[derive(Clone, Default)]
pub struct Mem {
    /// The node files' blob ids.
    pub blobs: Vec<String>,
    pub tree: String,
    pub commit: String,
}

/// A node file's text in the fixture.
pub fn node_text(n: usize) -> String {
    format!("NODE-TEXT-{n}\n")
}

pub type Files = Vec<(PathBuf, Vec<u8>)>;

/// Every file below `dir`, by relative path.
pub fn files_below(dir: &Path) -> Files {
    let mut out = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(d) = folders.pop() {
        for e in std::fs::read_dir(&d).expect("list").flatten() {
            let p = e.path();
            if p.is_dir() {
                folders.push(p);
            } else {
                let rel = p.strip_prefix(dir).expect("below").to_path_buf();
                out.push((rel, std::fs::read(&p).expect("read")));
            }
        }
    }
    out
}

/// One test's folder, deleted afterwards.
pub struct Lab {
    pub dir: PathBuf,
    pub home: PathBuf,
    pub victim: PathBuf,
    pub mem: Mem,
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Lab {
    /// A home holding the fixture memory repo.
    pub fn new(label: &str) -> Self {
        static TEMPLATE: OnceLock<(Files, Mem)> = OnceLock::new();
        let (files, mem) = TEMPLATE.get_or_init(|| {
            let mut lab = Self::empty("template");
            lab.build();
            (files_below(&lab.repo()), lab.mem.clone())
        });
        let mut lab = Self::empty(label);
        for (rel, bytes) in files {
            put(&lab.repo().join(rel), bytes);
        }
        for dir in ["refs/tags", "objects/info", "objects/pack"] {
            std::fs::create_dir_all(lab.repo().join(dir)).expect("repo folder");
        }
        lab.mem = mem.clone();
        lab
    }

    fn empty(label: &str) -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = base().join(format!("{label}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.join("home");
        let victim = dir.join("victim");
        std::fs::create_dir_all(home.join("memory-tmp")).expect("home");
        put(&victim.join("v.txt"), "victim\n");
        Self {
            dir,
            home,
            victim,
            mem: Mem::default(),
        }
    }

    fn build(&mut self) {
        let repo = self.repo();
        let made = self
            .hg_cmd(&self.dir)
            .args([
                "init",
                "-q",
                "--bare",
                "--template=",
                "--object-format=sha256",
            ])
            .arg(&repo)
            .output()
            .expect("git init");
        assert!(made.status.success(), "{made:?}");
        put(&repo.join("config"), MEMORY_CONFIG);
        put(&repo.join("HEAD"), MEMORY_HEAD);
        for n in 0..3 {
            let id = self.hg_in(&["hash-object", "-w", "--stdin"], node_text(n).as_bytes());
            self.mem.blobs.push(id);
        }
        let list: Vec<String> = (0..3)
            .map(|n| format!("100644 blob {}\tnode{n}.md\n", self.mem.blobs[n]))
            .collect();
        self.mem.tree = self.hg_in(&["mktree"], list.concat().as_bytes());
        self.mem.commit = self.hg(&["commit-tree", &self.mem.tree, "-m", "fixture"]);
        self.hg(&["update-ref", "refs/heads/live", &self.mem.commit]);
    }

    pub fn repo(&self) -> PathBuf {
        self.home.join("memory.git")
    }

    pub fn config(&self) -> PathBuf {
        self.repo().join("config")
    }

    pub fn tmp(&self) -> PathBuf {
        self.home.join("memory-tmp")
    }

    /// The fixture git, started in `dir`.
    pub fn hg_cmd(&self, dir: &Path) -> Command {
        assert!(dir.starts_with(&self.dir), "{}", dir.display());
        let mut cmd = Command::new(real_inner());
        fixture_env(&mut cmd);
        cmd.current_dir(dir);
        cmd
    }

    /// The fixture git on the memory repo.
    pub fn hg_out(&self, args: &[&str]) -> Output {
        self.hg_cmd(&self.dir)
            .arg(git_dir(&self.repo()))
            .args(args)
            .output()
            .expect("run git")
    }

    pub fn hg(&self, args: &[&str]) -> String {
        text(args, &self.hg_out(args))
    }

    pub fn hg_in(&self, args: &[&str], input: &[u8]) -> String {
        let mut cmd = self.hg_cmd(&self.dir);
        cmd.arg(git_dir(&self.repo())).args(args);
        text(args, &feed(&mut cmd, input))
    }

    /// The path of a loose object.
    pub fn object(&self, id: &str) -> PathBuf {
        self.repo().join("objects").join(&id[..2]).join(&id[2..])
    }

    /// A shell command that records `name`; it runs only when something outside svapna's guards starts it.
    pub fn mark(&self, name: &str) -> String {
        format!("echo {name} >> '{}'", slash(&self.marker_log()))
    }

    fn marker_log(&self) -> PathBuf {
        let dir = self.dir.join("markers");
        std::fs::create_dir_all(&dir).expect("markers");
        dir.join("hits.log")
    }

    /// The names recorded so far.
    pub fn marks(&self) -> Vec<String> {
        std::fs::read_to_string(self.marker_log())
            .unwrap_or_default()
            .lines()
            .map(|l| l.trim().to_owned())
            .collect()
    }

    pub fn clear_marks(&self) {
        let _ = std::fs::remove_file(self.marker_log());
    }

    /// A hook file that records `name`.
    pub fn put_hook(&self, dir: &Path, name: &str) {
        put(&dir.join(name), format!("#!/bin/sh\n{}\n", self.mark(name)));
    }

    /// The runner on the real git.
    pub fn runner(&self) -> GuardedGit {
        self.runner_at(Some(real_git()))
    }

    pub fn runner_at(&self, located: Option<PathBuf>) -> GuardedGit {
        GuardedGit::new(located, self.home.clone(), Arc::new(Paused))
    }

    /// The spy git installed as Git for Windows lays it out, `cmd\git.exe` with the inner binary beside it unless `inner` is false.
    pub fn spy(&self, inner: bool) -> Spy {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let spy = Spy {
            root: self.dir.join(format!("Git{n}")),
            log: self.dir.join(format!("gitspy{n}.jsonl")),
            inner,
        };
        spy.install("cmd", &real_git());
        if inner {
            spy.install("inner", &real_inner());
        }
        spy
    }
}

/// The spy git's two copies and their shared log.
pub struct Spy {
    root: PathBuf,
    pub log: PathBuf,
    inner: bool,
}

/// One logged git call.
#[derive(Debug, Clone)]
pub struct Logged {
    /// `cmd`, `inner` or `ucrt64`.
    pub name: String,
    pub args: Vec<String>,
    pub sub: String,
    pub cwd: String,
    pub env: BTreeMap<String, String>,
    pub pid: u32,
    pub stdin: Option<String>,
}

impl Spy {
    fn dir(&self, name: &str) -> PathBuf {
        match name {
            "cmd" => self.root.join("cmd"),
            "ucrt64" => self.root.join("ucrt64").join("bin"),
            _ => self.root.join("mingw64").join("bin"),
        }
    }

    /// Adds the inner binary where Git for Windows has it since 2.56, logged as `ucrt64`.
    pub fn add_ucrt64(&self) -> PathBuf {
        self.install("ucrt64", &real_inner());
        self.dir("ucrt64").join("git.exe")
    }

    fn install(&self, name: &str, git: &Path) {
        let dir = self.dir(name);
        std::fs::create_dir_all(&dir).expect("spy folder");
        std::fs::copy(spy_exe(), dir.join("git.exe")).expect("copy the spy");
        let config = json!({ "name": name, "git": git, "log": self.log });
        put(&dir.join("spy.json"), config.to_string());
    }

    /// `cmd\git.exe`, as `locate_git` would find it.
    pub fn located(&self) -> PathBuf {
        self.dir("cmd").join("git.exe")
    }

    pub fn inner(&self) -> PathBuf {
        self.dir("inner").join("git.exe")
    }

    /// Sets one of the config's keys for one copy.
    pub fn set(&self, name: &str, key: &str, value: Value) {
        let path = self.dir(name).join("spy.json");
        let mut config: Value =
            serde_json::from_slice(&std::fs::read(&path).expect("spy.json")).expect("json");
        config[key] = value;
        put(&path, config.to_string());
    }

    /// Sets one key for every copy.
    pub fn set_all(&self, key: &str, value: &Value) {
        self.set("cmd", key, value.clone());
        if self.inner {
            self.set("inner", key, value.clone());
        }
    }

    pub fn rules(&self, rules: &Value) {
        self.set_all("rules", rules);
    }

    fn lines(&self, kind: &str) -> Vec<Value> {
        std::fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| v["kind"] == *kind)
            .collect()
    }

    /// Every call, `--version` included.
    pub fn all(&self) -> Vec<Logged> {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        self.lines("call")
            .iter()
            .map(|v| Logged {
                name: text(&v["name"]),
                args: v["args"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(text)
                    .collect(),
                sub: text(&v["sub"]),
                cwd: text(&v["cwd"]),
                env: v["env"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, v)| (k.clone(), text(v)))
                    .collect(),
                pid: v["pid"]
                    .as_u64()
                    .and_then(|p| u32::try_from(p).ok())
                    .unwrap_or(0),
                stdin: v["stdin"].as_str().map(str::to_owned),
            })
            .collect()
    }

    /// Every call but `--version`.
    pub fn calls(&self) -> Vec<Logged> {
        self.all()
            .into_iter()
            .filter(|c| c.sub != "--version")
            .collect()
    }

    /// The file actions the spy did during a call: whether each worked, and its error code.
    pub fn acts(&self) -> Vec<(bool, Option<i64>)> {
        self.lines("act")
            .iter()
            .map(|v| (v["ok"] == Value::Bool(true), v["code"].as_i64()))
            .collect()
    }

    /// The ids of the hung git's own child processes.
    pub fn sleepers(&self) -> Vec<u32> {
        self.lines("sleeper")
            .iter()
            .filter_map(|v| v["pid"].as_u64().and_then(|p| u32::try_from(p).ok()))
            .collect()
    }

    /// Waits until a hung call has started its own child, then gives both ids.
    pub fn wait_hung(&self) -> [u32; 2] {
        wait_until("the spy hangs", || !self.sleepers().is_empty());
        let git = self.calls().last().expect("a call").pid;
        [git, *self.sleepers().last().expect("a sleeper")]
    }
}

/// The newest `m1_spy` test binary near this one, wherever cargo's layout puts it.
fn spy_exe() -> PathBuf {
    static SPY: OnceLock<PathBuf> = OnceLock::new();
    SPY.get_or_init(|| {
        let exe = std::env::current_exe().expect("current exe");
        exe.ancestors()
            .skip(1)
            .take(4)
            .find_map(|root| {
                let mut found = Vec::new();
                find_spy(root, 3, &mut found);
                found.into_iter().max().map(|(_, path)| path)
            })
            .expect("the spy git isn't built; run `cargo test -p svapna-store --test m1_spy` first")
    })
    .clone()
}

fn find_spy(dir: &Path, depth: u32, found: &mut Vec<(SystemTime, PathBuf)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        let is_exe = path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("exe"));
        if path.is_dir() {
            if depth > 0 {
                find_spy(&path, depth - 1, found);
            }
        } else if name.starts_with("m1_spy-")
            && is_exe
            && let Ok(at) = e.metadata().and_then(|m| m.modified())
        {
            found.push((at, path));
        }
    }
}

pub fn put(path: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

pub fn slash(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

pub fn git_dir(path: &Path) -> String {
    format!("--git-dir={}", path.display())
}

pub fn text(args: &[&str], out: &Output) -> String {
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Runs a command with `input` on stdin.
pub fn feed(cmd: &mut Command, input: &[u8]) -> Output {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    let _ = child.stdin.take().expect("stdin").write_all(input);
    child.wait_with_output().expect("output")
}

/// A path with `\` throughout, as a Windows caller gives it.
pub fn windows(path: &Path) -> PathBuf {
    PathBuf::from(path.display().to_string().replace('/', "\\"))
}

/// A folder junction, which needs no special right.
pub fn junction(link: &Path, target: &Path) {
    let made = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(windows(link))
        .arg(windows(target))
        .output()
        .expect("mklink");
    assert!(made.status.success(), "{made:?}");
}

pub fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < until, "waited 60 seconds until {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether a git (the spy or the real one) with this id is running.
pub fn git_runs(pid: u32) -> bool {
    process_exe_names()
        .expect("process list")
        .iter()
        .any(|(p, name)| *p == pid && name.eq_ignore_ascii_case("git.exe"))
}

pub fn wait_gone(pids: &[u32]) {
    for pid in pids {
        wait_until(&format!("process {pid} is gone"), || !git_runs(*pid));
    }
}

/// Every entry below `dir`, links not followed: its kind, link count and bytes.
pub fn snap(dir: &Path) -> BTreeMap<String, (String, Vec<u8>)> {
    let mut out = BTreeMap::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(d) = folders.pop() {
        for e in std::fs::read_dir(&d).expect("list").flatten() {
            let p = e.path();
            let info = entry_info(&p).expect("entry");
            let rel = p.strip_prefix(dir).expect("below").display().to_string();
            let kind = format!(
                "dir {} link {} hard {}",
                info.is_directory(),
                info.is_reparse_point(),
                info.is_hard_linked()
            );
            let bytes = if info.is_directory() || info.is_reparse_point() {
                Vec::new()
            } else {
                std::fs::read(&p).expect("read")
            };
            if info.is_directory() && !info.is_reparse_point() {
                folders.push(p);
            }
            out.insert(rel, (kind, bytes));
        }
    }
    out
}

/// A cancel the test sets.
#[derive(Debug, Default)]
pub struct Flag(pub std::sync::atomic::AtomicBool);

impl Cancel for Flag {
    fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// The harness runner in Clone mode's shape, on the lab's home.
pub fn harness_git(lab: &Lab, exe: PathBuf) -> Git {
    let no_hooks = lab.home.join("no-hooks");
    std::fs::create_dir_all(&no_hooks).expect("no-hooks");
    Git::new(exe, lab.home.clone(), no_hooks, None)
}

pub fn begin(git: &GuardedGit) -> Operation {
    git.begin().expect("checks 1 and 3 pass")
}

/// Fails unless `result` is the guard failure `check`, which names nothing it found and is a real look.
pub fn assert_guard<T: std::fmt::Debug>(
    what: &str,
    result: Result<T, GitError>,
    check: GuardCheck,
) {
    assert_check(what, result, (check, false));
}

/// The same for one that Windows refused to let look.
pub fn assert_unread<T: std::fmt::Debug>(
    what: &str,
    result: Result<T, GitError>,
    check: GuardCheck,
) {
    assert_check(what, result, (check, true));
}

fn assert_check<T: std::fmt::Debug>(
    what: &str,
    result: Result<T, GitError>,
    (check, unread): (GuardCheck, bool),
) {
    match result {
        Err(GitError::Guard {
            check: got,
            found,
            is_unread,
        }) => {
            assert_eq!((got, found), (check, None), "{what}");
            assert_eq!(is_unread, unread, "{what}: whether it was unread");
        }
        other => panic!("{what}: expected check {check} to fail, got {other:?}"),
    }
}

/// Fails unless `result` is check 3's failure over one of these entries of `memory.git`.
pub fn assert_found<T: std::fmt::Debug>(
    what: &str,
    result: Result<T, GitError>,
    lab: &Lab,
    any: &[Entry],
) {
    let Err(GitError::Guard {
        check,
        found,
        is_unread,
    }) = result
    else {
        panic!("{what}: expected check 3 to fail, got {result:?}");
    };
    assert!(!is_unread, "{what}: it was looked at");
    assert_eq!(check, GuardCheck::Contents, "{what}");
    let found = found.unwrap_or_else(|| panic!("{what}: nothing is named"));
    let want = any.iter().map(|(inside, kind)| GuardFound {
        path: lab.repo().join(inside),
        inside: inside.into(),
        what: *kind,
    });
    assert!(want.into_iter().any(|w| w == found), "{what}: {found:?}");
}

/// An entry of `memory.git` and what check 3 calls it.
pub type Entry = (String, FoundKind);

/// Links to a file, or says on stdout that this machine can't.
pub fn symlink(link: &Path, target: &Path) -> bool {
    let made = std::os::windows::fs::symlink_file(target, link);
    if let Err(e) = &made {
        println!("skipped: this machine can't make a file symbolic link ({e})");
    }
    made.is_ok()
}

/// Runs `f` and fails if it started a git process.
pub fn no_start<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let before = starts();
    let out = f();
    assert_eq!(starts(), before, "{what}: a git process started");
    out
}

/// The `-c` pairs before the subcommand, in order.
pub fn overrides(call: &Logged) -> Vec<String> {
    let end = call.args.iter().position(|a| *a == call.sub).expect("sub");
    call.args[..end]
        .windows(2)
        .filter(|w| w[0] == "-c")
        .map(|w| w[1].clone())
        .collect()
}

pub const PROTOCOLS: [&str; 7] = [
    "protocol.allow=never",
    "protocol.ext.allow=never",
    "protocol.file.allow=never",
    "protocol.ssh.allow=never",
    "protocol.git.allow=never",
    "protocol.http.allow=never",
    "protocol.https.allow=never",
];

/// GM: what every Memory-mode call carries (G3, G4), from the spec and not from the code.
pub fn assert_gm(lab: &Lab, call: &Logged, index: Option<&Path>) {
    let mut pairs = overrides(call);
    pairs.sort();
    let mut want: Vec<String> = [
        "core.hooksPath=NUL",
        "core.attributesFile=NUL",
        "core.fsmonitor=false",
        "gc.auto=0",
        "maintenance.auto=false",
        "core.symlinks=false",
        "core.commitGraph=false",
        "core.alternateRefsCommand=",
        "core.fsync=committed,reference",
    ]
    .iter()
    .chain(&PROTOCOLS)
    .map(|s| (*s).to_owned())
    .collect();
    want.sort();
    assert_eq!(pairs, want, "{call:?}");
    let globals = global_args(call);
    assert_eq!(
        globals,
        vec!["--no-pager".to_owned(), git_dir(&lab.repo())],
        "{call:?}"
    );
    assert!(
        !call.args.iter().any(|a| a.contains("recentObjectsHook")),
        "{call:?}"
    );
    let date = format!("@{T0} +0000");
    let mut env: Vec<(&str, String)> = common_env();
    env.extend(no_outside_config());
    env.extend(
        [
            ("GIT_AUTHOR_NAME", "svapna"),
            ("GIT_AUTHOR_EMAIL", "svapna@localhost.invalid"),
            ("GIT_COMMITTER_NAME", "svapna"),
            ("GIT_COMMITTER_EMAIL", "svapna@localhost.invalid"),
            ("GIT_AUTHOR_DATE", date.as_str()),
            ("GIT_COMMITTER_DATE", date.as_str()),
        ]
        .map(|(k, v)| (k, v.to_owned())),
    );
    if let Some(index) = index {
        env.push(("GIT_INDEX_FILE", index.display().to_string()));
    }
    assert_env(call, &env);
    assert_eq!(PathBuf::from(&call.cwd), lab.tmp(), "{call:?}");
}

/// GK: what every Checkout-mode call carries (G3, G8).
pub fn assert_gk(lab: &Lab, call: &Logged, repo: &Path, global: GlobalConfig) {
    assert_guarded(lab, call, repo, global, &[], &[]);
    let allowed = [
        "cat-file",
        "grep",
        "rev-parse",
        "symbolic-ref",
        "for-each-ref",
    ];
    assert!(allowed.contains(&call.sub.as_str()), "{call:?}");
}

/// Checkout mode's guards on a call, with these settings and variables more.
pub fn assert_guarded(
    lab: &Lab,
    call: &Logged,
    repo: &Path,
    global: GlobalConfig,
    settings: &[&str],
    more: &[(&'static str, &str)],
) {
    let mut pairs = overrides(call);
    pairs.sort();
    let mut want: Vec<String> = [
        "core.fsmonitor=false",
        "core.pager=cat",
        "core.hooksPath=NUL",
        "submodule.recurse=false",
        "diff.submodule=short",
        "core.alternateRefsCommand=",
    ]
    .iter()
    .chain(&PROTOCOLS)
    .chain(settings)
    .map(|s| (*s).to_owned())
    .collect();
    want.sort();
    assert_eq!(pairs, want, "{call:?}");
    assert_eq!(
        global_args(call),
        vec![
            "--no-pager".to_owned(),
            format!("--git-dir={}", slash(repo))
        ],
        "{call:?}"
    );
    let mut env = common_env();
    if global == GlobalConfig::Off {
        env.extend(no_outside_config());
    }
    env.extend(more.iter().map(|(k, v)| (*k, (*v).to_owned())));
    assert_env(call, &env);
    let cwd = PathBuf::from(&call.cwd);
    assert!(cwd.starts_with(&lab.home), "{call:?}");
    assert_eq!(
        std::fs::read_dir(&cwd).expect("list").count(),
        0,
        "{call:?}"
    );
}

/// The arguments before the subcommand that are no `-c` pair.
fn global_args(call: &Logged) -> Vec<String> {
    let end = call.args.iter().position(|a| *a == call.sub).expect("sub");
    let mut out = Vec::new();
    let mut args = call.args[..end].iter();
    while let Some(a) = args.next() {
        if a == "-c" {
            args.next();
        } else {
            out.push(a.clone());
        }
    }
    out
}

fn common_env() -> Vec<(&'static str, String)> {
    [
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_NO_REPLACE_OBJECTS", "1"),
        ("GIT_NO_LAZY_FETCH", "1"),
        ("GIT_LITERAL_PATHSPECS", "1"),
        ("GIT_ALLOW_PROTOCOL", "none"),
        ("LC_ALL", "C"),
    ]
    .map(|(k, v)| (k, v.to_owned()))
    .to_vec()
}

fn no_outside_config() -> [(&'static str, String); 3] {
    [
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("GIT_CONFIG_GLOBAL", "NUL"),
        ("GIT_ATTR_NOSYSTEM", "1"),
    ]
    .map(|(k, v)| (k, v.to_owned()))
}

/// The call's `GIT_*`, `LC_ALL` and `LANGUAGE` are exactly these.
fn assert_env(call: &Logged, want: &[(&str, String)]) {
    let want: BTreeMap<String, String> = want
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect();
    assert_eq!(call.env, want, "{:?}", call.args);
}

/// While there is only one subscriber, a line first reached on a thread without one is switched off for all; this one hears nothing (#359).
static SECOND: LazyLock<tracing::Dispatch> =
    LazyLock::new(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));

/// The warnings `f` logs on this thread.
pub fn warnings<T>(f: impl FnOnce() -> T) -> (T, Vec<String>) {
    LazyLock::force(&SECOND);
    let lines = Lines::default();
    let out = tracing::subscriber::with_default(lines.clone(), f);
    let got = lines.0.lock().expect("lines").clone();
    (out, got)
}

/// Keeps every event's text.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);

impl tracing::Subscriber for Lines {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        use std::fmt::Write as _;
        struct Text(String);
        impl tracing::field::Visit for Text {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                let _ = write!(self.0, "{}={value:?} ", field.name());
            }
        }
        let mut text = Text(String::new());
        event.record(&mut text);
        self.0.lock().expect("lines").push(text.0);
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}

const ROLE_ENV: &str = "SVAPNA_M1_HELPER";

/// One call a helper process makes, as `{ "mode", "args", "stdin"?, "root"?, "cwd"? }`.
pub fn helper(lab: &Lab, located: &Path, ops: &Value, env: &[(&str, String)]) -> Child {
    let plan = json!({ "home": lab.home, "located": located, "ops": ops, "out": lab.dir.join("helper.json") });
    let _ = std::fs::remove_file(lab.dir.join("helper.json"));
    let mut cmd = Command::new(std::env::current_exe().expect("current exe"));
    cmd.args([
        "--exact",
        "h::helper_entry",
        "--nocapture",
        "--test-threads=1",
    ])
    .env(ROLE_ENV, plan.to_string())
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.spawn().expect("start the helper")
}

/// Runs the calls in a helper process whose environment holds `env`, and gives each call's stdout, or its error as `Err`.
pub fn in_helper(
    lab: &Lab,
    located: &Path,
    ops: &Value,
    env: &[(&str, String)],
) -> Vec<Result<String, String>> {
    let status = helper(lab, located, ops, env).wait().expect("helper");
    assert!(status.success(), "the helper failed: {status}");
    let results: Value =
        serde_json::from_slice(&std::fs::read(lab.dir.join("helper.json")).expect("results"))
            .expect("json");
    results
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
            if r["ok"].is_string() {
                Ok(text(&r["ok"]))
            } else {
                Err(text(&r["err"]))
            }
        })
        .collect()
}

/// The helper process's body; as an ordinary test it does nothing.
#[test]
fn helper_entry() {
    let Ok(plan) = std::env::var(ROLE_ENV) else {
        return;
    };
    let plan: Value = serde_json::from_str(&plan).expect("plan");
    let path = |v: &Value| PathBuf::from(v.as_str().expect("path"));
    let home = path(&plan["home"]);
    let located = path(&plan["located"]);
    let guarded = GuardedGit::new(Some(located.clone()), home.clone(), Arc::new(Paused));
    let results: Vec<Value> = plan["ops"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|op| {
            if let Some(cwd) = op["cwd"].as_str() {
                std::env::set_current_dir(cwd).expect("cwd");
            }
            let args: Vec<&str> = op["args"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let mut call = GuardedCall::new(&args).timeout(Duration::from_secs(120));
            if let Some(input) = op["stdin"].as_str() {
                call = call.stdin(input);
            }
            let done: Result<Out, String> = match op["mode"].as_str() {
                Some("memory") => guarded
                    .memory(Access::Shared, call)
                    .map_err(|e| e.to_string()),
                Some("checkoutOn") => guarded
                    .checkout(&path(&op["root"]), GlobalConfig::On, call)
                    .map_err(|e| e.to_string()),
                Some("checkoutOff") => guarded
                    .checkout(&path(&op["root"]), GlobalConfig::Off, call)
                    .map_err(|e| e.to_string()),
                _ => Git::new(located.clone(), home.clone(), home.join("no-hooks"), None)
                    .run(
                        At::Clone {
                            root: &path(&op["root"]),
                            index: None,
                        },
                        Call::new(&args),
                    )
                    .map_err(|e| e.to_string()),
            };
            match done {
                Ok(out) => json!({ "ok": String::from_utf8_lossy(&out.stdout) }),
                Err(e) => json!({ "err": e }),
            }
        })
        .collect();
    put(&path(&plan["out"]), Value::from(results).to_string());
}
