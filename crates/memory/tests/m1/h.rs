//! The M1 lab for reads: a svapna home with a small memory repo, the fixture git (HG), the spy git (SG), and a reader with its state, lock and clock.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};
use svapna_memory::{
    CommitId, Hash, LiveRef, MemoryError, MemoryReader, RepoLock, RepoState, StateCell,
    UnavailableReason,
};
use svapna_store::git::modes::GuardedGit;
use svapna_store::git::{FoundKind, GuardCheck, GuardFound};
use svapna_store::layout::{MEMORY_CONFIG, MEMORY_HEAD};
use svapna_store::{Clock, GitLocatorInputs, locate_git};
use svapna_winsys::fsinfo::entry_info;
use svapna_winsys::launch::process_exe_names;
use tracing::Dispatch;
use tracing::subscriber::NoSubscriber;

use crate::nodes::*;

/// The first fixture commit's time; each later one in the same import is a second younger.
pub const FIXTURE_TIME: u64 = 1_797_580_000;
const WHO: &str = "Fixture <fixture@example.test>";

/// A clock the test moves.
pub struct TestClock(Mutex<SystemTime>);

impl TestClock {
    /// Stopped at `T0`.
    pub fn new() -> Self {
        Self(Mutex::new(t0()))
    }

    /// Sets it to this long after `T0`.
    pub fn at(&self, after: Duration) {
        *self.0.lock().expect("clock") = t0() + after;
    }
}

impl Clock for TestClock {
    fn now(&self) -> SystemTime {
        *self.0.lock().expect("clock")
    }

    fn local_offset_seconds(&self, _at: SystemTime) -> i32 {
        0
    }
}

/// A deadline no case reaches; a read that hangs fails with it.
pub fn far() -> Instant {
    Instant::now() + Duration::from_secs(120)
}

pub fn within(ms: u64) -> Instant {
    Instant::now() + Duration::from_millis(ms)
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

/// The labs' folder in cargo's target, an empty repo of its own so that no git call here can find a real one above it.
fn base() -> &'static Path {
    static BASE: OnceLock<PathBuf> = OnceLock::new();
    BASE.get_or_init(|| {
        let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("svapna-lab")
            .join("m1-read");
        std::fs::create_dir_all(&base).expect("lab folder");
        // Some tests run again in a process of their own, and two `git init` in one folder fail.
        let turn = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(base.with_extension("lock"))
            .expect("the lab's lock");
        turn.lock().expect("the lab's turn");
        let made = ["HEAD", "config", "objects"]
            .iter()
            .all(|part| base.join(".git").join(part).exists());
        if !made {
            let mut init = Command::new(real_git());
            fixture_env(&mut init);
            let out = init
                .args(["init", "-q", "--template="])
                .arg(&base)
                .output()
                .expect("git init");
            assert!(out.status.success(), "{out:?}");
        }
        base
    })
}

/// No inherited `GIT_*`, no system or user config, a fixed identity.
pub fn fixture_env(cmd: &mut Command) {
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    cmd.env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .env("GIT_COMMITTER_NAME", "Fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.test")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null());
}

/// Which commit a fixture commit follows.
#[derive(Clone, Copy)]
pub enum From {
    /// None.
    Nothing,
    /// The one before it in the same import.
    Last,
    /// This one.
    At(CommitId),
}

/// One change in a fixture commit.
pub enum Change {
    Put(String, Vec<u8>),
    /// An entry of any mode, naming an object that need not exist for a submodule.
    Entry(&'static str, String, String),
    Remove(String),
}

pub struct NewCommit {
    pub from: From,
    pub message: Vec<u8>,
    pub changes: Vec<Change>,
}

impl NewCommit {
    pub fn new(from: From, message: impl Into<Vec<u8>>, changes: Vec<Change>) -> Self {
        Self {
            from,
            message: message.into(),
            changes,
        }
    }
}

pub fn put_file(path: &str, bytes: impl AsRef<[u8]>) -> Change {
    Change::Put(path.to_owned(), bytes.as_ref().to_vec())
}

/// The memory repo every lab starts from (MR-3).
#[derive(Clone)]
pub struct Mem {
    pub commit: CommitId,
    /// Every file, by its path.
    pub files: BTreeMap<String, String>,
}

/// A canonical user node with this id and text.
pub fn node(id: &str, text: &str) -> String {
    let file = with_line(N_MIN, "id", &format!("id = \"{id}\"\n"));
    format!(
        "{}{text}\n",
        with_line(&file, "title", &format!("title = \"NODE-TEXT {id}\"\n"))
    )
}

/// Files by their paths.
pub type Texts = BTreeMap<String, String>;

/// A lab's repo once it is built, for the next labs to copy.
pub type Template = OnceLock<(Files, Mem)>;

fn mr_3() -> Texts {
    let mut files: BTreeMap<String, String> = [
        ("user/root.md", ROOT_USER.to_owned()),
        ("user/nodes/p8d2r7wc.md", N_MIN.to_owned()),
        (
            "user/nodes/00000000.md",
            node("00000000", "NODE-TEXT-30 zero"),
        ),
        (
            "user/nodes/11111111.md",
            node("11111111", "NODE-TEXT-31 one"),
        ),
        ("user/tombstones/t5v6w7y8.toml", TS_1.to_owned()),
    ]
    .map(|(path, text)| (path.to_owned(), text))
    .into();
    for (path, text) in [
        ("root.md", ROOT_PROJECT.to_owned()),
        ("nodes/k3m9q2xa.md", N_FULL.to_owned()),
        ("nodes/zzzzzzzz.md", N_DREAM.to_owned()),
        (
            "bench/22222222.md",
            node("22222222", "NODE-TEXT-32 benched"),
        ),
    ] {
        files.insert(format!("projects/{PA}/{path}"), text);
    }
    files
}

/// One test's folder, deleted afterwards.
pub struct Lab {
    pub dir: PathBuf,
    pub home: PathBuf,
    pub mem: Mem,
}

impl Drop for Lab {
    fn drop(&mut self) {
        // A git process that was just ended may hold a file a moment longer.
        for _ in 0..100 {
            if std::fs::remove_dir_all(&self.dir).is_ok() || !self.dir.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Lab {
    /// A home holding MR-3, with `live` a loose ref at its commit.
    pub fn new(label: &str) -> Self {
        static TEMPLATE: Template = OnceLock::new();
        Self::copy(label, &TEMPLATE, mr_3)
    }

    /// A home holding this memory, which is built once for each template.
    pub fn copy(label: &str, template: &Template, memory: fn() -> Texts) -> Self {
        let (files, mem) = template.get_or_init(|| {
            let mut lab = Self::empty("template");
            lab.mem.files = memory();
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

    pub fn empty(label: &str) -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = base().join(format!("{label}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.join("home");
        std::fs::create_dir_all(home.join("memory-tmp")).expect("home");
        put(&dir.join("victim").join("v.txt"), "victim\n");
        let commit = CommitId::parse(H1).expect("a placeholder");
        Self {
            dir,
            home,
            mem: Mem {
                commit,
                files: mr_3(),
            },
        }
    }

    fn build(&mut self) {
        let repo = self.repo();
        let made = self
            .hg_cmd()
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
        let files: Vec<(&str, &[u8])> = self
            .mem
            .files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_bytes()))
            .collect();
        self.mem.commit = self.commit(&[], "fixture", &files);
        self.set_live(self.mem.commit);
    }

    pub fn repo(&self) -> PathBuf {
        self.home.join("memory.git")
    }

    pub fn live_file(&self) -> PathBuf {
        self.repo().join("refs").join("heads").join("live")
    }

    pub fn victim(&self) -> PathBuf {
        self.dir.join("victim")
    }

    fn hg_cmd(&self) -> Command {
        let mut cmd = Command::new(real_inner());
        fixture_env(&mut cmd);
        cmd.current_dir(&self.dir);
        cmd
    }

    /// The fixture git on the memory repo.
    pub fn hg(&self, args: &[&str]) -> String {
        self.hg_in(args, b"")
    }

    pub fn hg_in(&self, args: &[&str], input: &[u8]) -> String {
        let mut cmd = self.hg_cmd();
        cmd.arg(format!("--git-dir={}", self.repo().display()))
            .args(args);
        text(args, &feed(&mut cmd, input))
    }

    /// What the fixture git printed, every byte of it.
    pub fn hg_bytes(&self, args: &[&str]) -> Vec<u8> {
        let mut cmd = self.hg_cmd();
        cmd.arg(format!("--git-dir={}", self.repo().display()))
            .args(args);
        let out = feed(&mut cmd, b"");
        assert!(out.status.success(), "git {args:?}: {out:?}");
        out.stdout
    }

    pub fn set_live(&self, commit: CommitId) {
        self.hg(&["update-ref", "refs/heads/live", &commit.to_string()]);
    }

    /// Stores an object of any content, well formed or not.
    pub fn object(&self, kind: &str, content: &[u8]) -> Hash {
        let args = ["hash-object", "-t", kind, "-w", "--stdin", "--literally"];
        hash_of(&self.hg_in(&args, content))
    }

    /// Stores a tree of these entries, in the order given.
    pub fn raw_tree(&self, entries: &[(&str, &[u8], Hash)]) -> Hash {
        self.object("tree", &tree_bytes(entries))
    }

    /// Stores a commit of `tree` with this message.
    pub fn raw_commit(&self, tree: Hash, parents: &[CommitId], message: &[u8]) -> CommitId {
        CommitId(self.object("commit", &commit_bytes(tree, parents, message)))
    }

    /// Commits exactly these files.
    pub fn commit(&self, parents: &[CommitId], message: &str, files: &[(&str, &[u8])]) -> CommitId {
        if files.is_empty() || parents.len() > 1 {
            let tree = self.object("tree", b"");
            return self.raw_commit(tree, parents, message.as_bytes());
        }
        let from = parents.first().map_or(From::Nothing, |p| From::At(*p));
        let puts = files.iter().map(|(p, b)| put_file(p, b)).collect();
        self.import(&[NewCommit::new(from, message, puts)])[0]
    }

    /// Makes these commits in one git process; each has its parent's files with its own changes.
    pub fn import(&self, commits: &[NewCommit]) -> Vec<CommitId> {
        static N: AtomicU32 = AtomicU32::new(0);
        let mut branch = 0;
        let mut stream = Vec::new();
        for (n, new) in commits.iter().enumerate() {
            let fresh = !matches!(new.from, From::Last);
            if fresh {
                branch = N.fetch_add(1, Ordering::Relaxed);
            }
            let time = FIXTURE_TIME + u64::try_from(n).expect("small");
            let _ = write!(
                stream,
                "commit refs/fixture/{branch}\nmark :{}\ncommitter {WHO} {time} +0000\n",
                n + 1
            );
            data(&mut stream, &new.message);
            if let From::At(parent) = new.from {
                let _ = writeln!(stream, "from {parent}");
            }
            for change in &new.changes {
                match change {
                    Change::Put(path, bytes) => {
                        let _ = writeln!(stream, "M 100644 inline {path}");
                        data(&mut stream, bytes);
                    }
                    Change::Entry(mode, path, id) => {
                        let _ = writeln!(stream, "M {mode} {id} {path}");
                    }
                    Change::Remove(path) => {
                        let _ = writeln!(stream, "D {path}");
                    }
                }
            }
            stream.push(b'\n');
        }
        let marks = self
            .dir
            .join(format!("marks-{}", N.fetch_add(1, Ordering::Relaxed)));
        let export = format!("--export-marks={}", marks.display());
        self.hg_in(&["fast-import", "--quiet", "--force", &export], &stream);
        let text = std::fs::read_to_string(marks).expect("marks");
        let made: BTreeMap<usize, CommitId> = text
            .lines()
            .map(|line| {
                let (n, id) = line[1..].split_once(' ').expect("a mark");
                (n.parse().expect("a number"), commit_id(id))
            })
            .collect();
        assert_eq!(made.len(), commits.len(), "every commit was made");
        made.into_values().collect()
    }

    /// The object at each of these paths of a commit.
    pub fn ids(&self, commit: CommitId, paths: &[&str]) -> Vec<Hash> {
        let input: Vec<String> = paths.iter().map(|p| format!("{commit}:{p}")).collect();
        let input = input.join("\n") + "\n";
        self.hg_in(
            &["cat-file", "--batch-check=%(objectname)"],
            input.as_bytes(),
        )
        .lines()
        .map(hash_of)
        .collect()
    }

    pub fn id_at(&self, commit: CommitId, path: &str) -> Hash {
        self.ids(commit, &[path])[0]
    }

    /// The path of a loose object.
    pub fn loose(&self, id: Hash) -> PathBuf {
        let id = id.to_string();
        self.repo().join("objects").join(&id[..2]).join(&id[2..])
    }

    /// Puts the loose file of one object in another's place.
    pub fn put_in_place_of(&self, id: Hash, other: Hash) {
        let bytes = std::fs::read(self.loose(other)).expect("a loose object");
        overwrite(&self.loose(id), &bytes);
    }

    /// Changes a loose object's file.
    pub fn damage(&self, id: Hash, change: impl FnOnce(&mut Vec<u8>)) {
        let mut bytes = std::fs::read(self.loose(id)).expect("a loose object");
        change(&mut bytes);
        overwrite(&self.loose(id), &bytes);
    }

    /// A reader of the lab's repo on the real git, trusting `live`.
    pub fn memory(&self, live: CommitId) -> Memory {
        self.memory_on(RepoState::Ok { live }, real_git())
    }

    /// The same while this commit is on `live` from outside and MR-3 is trusted.
    pub fn held(&self, outside: CommitId) -> Memory {
        self.memory_on(self.holding(outside), real_git())
    }

    pub fn holding(&self, outside: CommitId) -> RepoState {
        RepoState::Held {
            live: LiveRef::At(outside),
            last: Some(self.mem.commit),
        }
    }

    pub fn memory_on(&self, state: RepoState, located: PathBuf) -> Memory {
        let clock = Arc::new(TestClock::new());
        let state = Arc::new(StateCell::new(state));
        let lock = RepoLock::default();
        let git = GuardedGit::new(Some(located), self.home.clone(), clock.clone());
        let reader = MemoryReader::new(
            self.home.clone(),
            Arc::new(git),
            clock.clone(),
            lock.clone(),
            Arc::clone(&state),
        );
        Memory {
            reader,
            state,
            lock,
            clock,
        }
    }

    /// The spy git, not laid out as Git for Windows, so that every guarded call starts it.
    pub fn spy(&self) -> Spy {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        Self::spy_in(self.dir.join(format!("Spy{n}")))
    }

    /// Two spies laid out as Git for Windows: the launcher, and its own binary beside it.
    pub fn spies(&self, name: &str) -> (Spy, Spy) {
        let root = self.dir.join(name);
        let inner = root.join("mingw64").join("bin");
        (Self::spy_in(root.join("cmd")), Self::spy_in(inner))
    }

    fn spy_in(dir: PathBuf) -> Spy {
        std::fs::create_dir_all(&dir).expect("spy folder");
        std::fs::copy(spy_exe(), dir.join("git.exe")).expect("copy the spy");
        let log = dir.join("log.jsonl");
        let config = json!({ "git": real_inner(), "log": log });
        put(&dir.join("spy.json"), config.to_string());
        Spy { dir, log }
    }
}

/// A reader and what it shares with the rest of the daemon.
pub struct Memory {
    pub reader: MemoryReader,
    pub state: Arc<StateCell>,
    pub lock: RepoLock,
    pub clock: Arc<TestClock>,
}

impl Memory {
    /// Fails unless memory is unavailable for this reason and the reader's processes end.
    pub fn assert_unavailable(&self, what: &str, reason: &UnavailableReason) {
        match self.state.get() {
            RepoState::Unavailable { reason: got } => assert_eq!(got, *reason, "{what}"),
            other => panic!("{what}: expected unavailable, got {other:?}"),
        }
        wait_until(&format!("{what}: the reader stops"), || {
            self.reader.process_ids().is_empty()
        });
    }
}

/// Fails unless a read says memory is unavailable for this reason.
pub fn assert_unavailable_error<T: std::fmt::Debug>(
    what: &str,
    result: Result<T, MemoryError>,
    want: &UnavailableReason,
) {
    match result {
        Err(MemoryError::Unavailable { reason }) => assert_eq!(reason, *want, "{what}"),
        other => panic!("{what}: expected unavailable, got {other:?}"),
    }
}

/// Why memory can't be used once a check fails that names nothing.
pub const fn guard(check: GuardCheck) -> UnavailableReason {
    UnavailableReason::GuardFailed {
        check,
        found: None,
        is_unread: false,
    }
}

/// Why memory can't be used once Windows refuses the file that a check wants to look at.
pub const fn unread(check: GuardCheck) -> UnavailableReason {
    UnavailableReason::GuardFailed {
        check,
        found: None,
        is_unread: true,
    }
}

/// Why memory can't be used once check 3 finds this entry of `memory.git`.
pub fn found(lab: &Lab, inside: impl AsRef<Path>, what: FoundKind) -> UnavailableReason {
    let inside = inside.as_ref().to_owned();
    UnavailableReason::GuardFailed {
        check: GuardCheck::Contents,
        found: Some(GuardFound {
            path: lab.repo().join(&inside),
            inside,
            what,
        }),
        is_unread: false,
    }
}

/// `found` for an entry named by its whole path.
pub fn found_at(lab: &Lab, path: &Path, what: FoundKind) -> UnavailableReason {
    let inside = path.strip_prefix(lab.repo()).expect("inside the repo");
    found(lab, inside, what)
}

/// Fails unless the read gave up at its deadline.
pub fn assert_not_now<T: std::fmt::Debug>(what: &str, result: &Result<T, MemoryError>) {
    assert!(
        matches!(result, Err(MemoryError::NotNow { .. })),
        "{what}: expected notNow, got {result:?}"
    );
}

/// The spy git's copy, its rules and its log.
pub struct Spy {
    dir: PathBuf,
    log: PathBuf,
}

/// One git call as the spy saw it.
#[derive(Debug, Clone)]
pub struct Called {
    pub sub: String,
    pub args: Vec<String>,
    /// Git's own variables and the message language.
    pub env: BTreeMap<String, String>,
    pub cwd: PathBuf,
    /// Empty for a session.
    pub stdin: String,
    /// The files of the `look` rule that were there when it began.
    pub there: Vec<String>,
    /// The spy's own process.
    pub pid: u32,
}

/// One object asked of a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// `--batch` or `--batch-check`.
    pub form: String,
    pub id: String,
    pub pid: u64,
}

impl Spy {
    pub fn located(&self) -> PathBuf {
        self.dir.join("git.exe")
    }

    /// Sets one rule; `Value::Null` takes it away.
    pub fn rule(&self, key: &str, value: Value) {
        let path = self.dir.join("spy.json");
        let mut config: Value =
            serde_json::from_slice(&std::fs::read(&path).expect("spy.json")).expect("json");
        config[key] = value;
        let next = self.dir.join("spy.next");
        put(&next, config.to_string());
        std::fs::rename(next, path).expect("the rules");
    }

    /// Sets one rule for one subcommand.
    pub fn on(&self, key: &str, sub: &str, value: &Value) {
        self.rule(key, json!({ (sub): value }));
    }

    /// Empties the log.
    pub fn forget(&self) {
        put(&self.log, "");
    }

    /// Holds back half of this object's content until [`Hold::release`].
    pub fn hold(&self, id: Hash) -> Hold {
        static N: AtomicU32 = AtomicU32::new(0);
        let file = self
            .dir
            .join(format!("hold-{}", N.fetch_add(1, Ordering::Relaxed)));
        self.rule("hold", json!({ (id.to_string()): file }));
        Hold(file)
    }

    fn lines(&self, kind: &str) -> Vec<Value> {
        std::fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| v["kind"] == *kind)
            .collect()
    }

    /// Every object asked for so far, in order.
    pub fn asks(&self) -> Vec<Ask> {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        self.lines("ask")
            .iter()
            .map(|v| Ask {
                form: text(&v["form"]),
                id: text(&v["id"]),
                pid: v["pid"].as_u64().unwrap_or(0),
            })
            .collect()
    }

    /// Whether this object's content was asked for.
    pub fn read_content(&self, id: Hash) -> bool {
        let id = id.to_string();
        self.asks()
            .iter()
            .any(|a| a.form == "--batch" && a.id == id)
    }

    /// Every call but `--version`.
    pub fn called(&self) -> Vec<Called> {
        let mut all = self.started();
        all.retain(|call| call.sub != "--version");
        all
    }

    /// Every call, in order.
    pub fn started(&self) -> Vec<Called> {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        self.lines("call")
            .iter()
            .map(|v| Called {
                sub: text(&v["sub"]),
                args: v["args"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(text)
                    .collect(),
                env: v["env"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(name, value)| (name.clone(), text(value)))
                    .collect(),
                cwd: PathBuf::from(text(&v["cwd"])),
                stdin: text(&v["stdin"]),
                there: v["there"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(text)
                    .collect(),
                pid: v["pid"]
                    .as_u64()
                    .and_then(|pid| pid.try_into().ok())
                    .unwrap_or(0),
            })
            .collect()
    }

    /// Every call but `--version`: its subcommand and all its arguments.
    pub fn calls(&self) -> Vec<(String, Vec<String>)> {
        self.called()
            .into_iter()
            .map(|call| (call.sub, call.args))
            .collect()
    }

    /// Every call's subcommand but `--version` and the reader's.
    pub fn subs(&self) -> Vec<String> {
        let mut subs: Vec<String> = self.called().into_iter().map(|call| call.sub).collect();
        subs.retain(|sub| sub != "cat-file");
        subs
    }
}

/// An answer the spy holds back.
pub struct Hold(PathBuf);

impl Hold {
    /// Whether the spy has sent the first half.
    pub fn reached(&self) -> bool {
        PathBuf::from(format!("{}.ready", self.0.display())).exists()
    }

    pub fn wait(&self) {
        wait_until("the answer is held", || self.reached());
    }

    pub fn release(&self) {
        put(&self.0, "");
    }
}

/// The newest `m1_read_spy` test binary near this one, wherever cargo's layout puts it.
fn spy_exe() -> PathBuf {
    static SPY: OnceLock<PathBuf> = OnceLock::new();
    SPY.get_or_init(|| newest(|name| name.starts_with("m1_read_spy-")))
        .clone()
}

/// The newest `m1_cut` test binary near this one.
pub fn cut_exe() -> PathBuf {
    static CUT: OnceLock<PathBuf> = OnceLock::new();
    CUT.get_or_init(|| newest(|name| name.starts_with("m1_cut-")))
        .clone()
}

fn newest(is_it: fn(&str) -> bool) -> PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    exe.ancestors()
        .skip(1)
        .take(4)
        .find_map(|root| {
            let mut found = Vec::new();
            find(root, 3, is_it, &mut found);
            found.into_iter().max().map(|(_, path)| path)
        })
        .expect("a helper isn't built; run `cargo test -p svapna-memory --test m1_read_spy --test m1_cut` first")
}

fn find(dir: &Path, depth: u32, is_it: fn(&str) -> bool, found: &mut Vec<(SystemTime, PathBuf)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        let is_exe = path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("exe"));
        if path.is_dir() {
            if depth > 0 {
                find(&path, depth - 1, is_it, found);
            }
        } else if is_it(&name)
            && is_exe
            && let Ok(at) = e.metadata().and_then(|m| m.modified())
        {
            found.push((at, path));
        }
    }
}

fn data(stream: &mut Vec<u8>, bytes: &[u8]) {
    let _ = writeln!(stream, "data {}", bytes.len());
    stream.extend_from_slice(bytes);
    stream.push(b'\n');
}

pub fn hash_of(hex: &str) -> Hash {
    Hash::parse(hex).unwrap_or_else(|| panic!("not an id: {hex}"))
}

pub fn commit_id(hex: &str) -> CommitId {
    CommitId(hash_of(hex))
}

pub fn tree_bytes(entries: &[(&str, &[u8], Hash)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (mode, name, id) in entries {
        out.extend_from_slice(mode.as_bytes());
        out.push(b' ');
        out.extend_from_slice(name);
        out.push(0);
        out.extend(raw_id(*id));
    }
    out
}

/// An id's 32 bytes.
pub fn raw_id(id: Hash) -> Vec<u8> {
    let hex = id.to_string();
    (0..hex.len())
        .step_by(2)
        .map(|n| u8::from_str_radix(&hex[n..n + 2], 16).expect("hex"))
        .collect()
}

pub fn commit_bytes(tree: Hash, parents: &[CommitId], message: &[u8]) -> Vec<u8> {
    let mut out = format!("tree {tree}\n").into_bytes();
    for parent in parents {
        let _ = writeln!(out, "parent {parent}");
    }
    for who in ["author", "committer"] {
        let _ = writeln!(out, "{who} {WHO} {FIXTURE_TIME} +0000");
    }
    out.push(b'\n');
    out.extend_from_slice(message);
    out
}

/// A path as git takes it.
pub fn slash(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

pub fn put(path: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// Writes a file in place of one git made read-only.
pub fn overwrite(path: &Path, bytes: &[u8]) {
    std::fs::remove_file(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    put(path, bytes);
}

/// Files and their bytes, by relative path.
pub type Files = Vec<(PathBuf, Vec<u8>)>;

/// Every file below `dir`.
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

fn text(args: &[&str], out: &Output) -> String {
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Runs a command with `input` on stdin.
fn feed(cmd: &mut Command, input: &[u8]) -> Output {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    let _ = child.stdin.take().expect("stdin").write_all(input);
    child.wait_with_output().expect("output")
}

/// A folder junction, which needs no special right.
pub fn junction(link: &Path, target: &Path) {
    let made = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link.display().to_string().replace('/', "\\"))
        .arg(target)
        .output()
        .expect("mklink");
    assert!(made.status.success(), "{made:?}");
}

/// Does it again for up to ten seconds while Windows says the file or folder is in use, as it may be just after git ended.
fn once_free(act: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        match act() {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) && Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(20));
            }
            done => return done,
        }
    }
}

/// Moves a file or folder that git may have just used.
pub fn move_to(from: &Path, to: &Path) {
    once_free(|| std::fs::rename(from, to))
        .unwrap_or_else(|e| panic!("{} to {}: {e}", from.display(), to.display()));
}

/// Deletes a folder that git may have just used.
pub fn remove_folder(path: &Path) {
    once_free(|| std::fs::remove_dir_all(path))
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

pub fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < until, "waited 60 seconds until {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Ends one of the reader's own processes, with the git a launcher started, and waits until it is gone.
pub fn end_process(pid: u32) {
    let done = Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .output()
        .expect("taskkill");
    assert!(done.status.success(), "{done:?}");
    wait_until("the process is gone", || {
        !process_exe_names()
            .expect("process list")
            .iter()
            .any(|(p, name)| *p == pid && name.eq_ignore_ascii_case("git.exe"))
    });
}

// With one dispatcher alive, another thread's first use of a log line would turn that line off for all.
static SECOND: LazyLock<Dispatch> = LazyLock::new(|| Dispatch::new(NoSubscriber::default()));

/// The lines `f` logs on this thread.
pub fn log_lines<T>(f: impl FnOnce() -> T) -> (T, Vec<String>) {
    let lines = Lines::default();
    let out = lines.during(f);
    (out, lines.so_far())
}

/// Keeps every event's text.
#[derive(Clone, Default)]
pub struct Lines(Arc<Mutex<Vec<String>>>);

impl Lines {
    /// Keeps what `f` logs on this thread.
    pub fn during<T>(&self, f: impl FnOnce() -> T) -> T {
        LazyLock::force(&SECOND);
        tracing::subscriber::with_default(self.clone(), f)
    }

    /// Everything kept until now, which another thread may ask while `f` runs.
    pub fn so_far(&self) -> Vec<String> {
        self.0.lock().expect("lines").clone()
    }
}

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
