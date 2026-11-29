//! Shared fixtures for the P1.2 store tests (docs/specs/p1.2-storage-tests.md,
//! "Conventions for every case").
//!
//! - Every store is rooted at a fresh temp folder passed explicitly; the
//!   tests never set `SVAPNA_HOME` and never touch the real
//!   `%USERPROFILE%\.svapna` (T-P1.2-01 (a) is the guard in [`TempDir::new`]).
//! - Time comes from [`TestClock`], the injectable clock of S10.
//! - Git fixtures are real temporary repos built with an isolated git
//!   environment ([`git`]); the resolver under test runs the real git found
//!   by the product's locator, or a test double through the explicit git path
//!   seam of S34.
//! - Crash helpers re-run this test binary in a "helper role" ([`helper`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value};
use svapna_store::{Clock, GitLocatorInputs, ProjectResolver, Store, locate_git};

// ---------------------------------------------------------------------------
// Temp folders and the real-home guard (T-P1.2-01 (a))

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// The real default svapna home, which no test may touch.
pub fn real_home() -> PathBuf {
    svapna_ipc::home::default_home().expect("default home")
}

/// Asserts `path` is a test folder: under the OS temp folder and not the
/// real svapna home (T-P1.2-01 (a)).
pub fn assert_test_root(path: &Path) {
    let temp = std::fs::canonicalize(std::env::temp_dir()).expect("temp dir");
    let p = std::fs::canonicalize(path).expect("canonicalize test root");
    assert!(
        p.starts_with(&temp),
        "test root {} is not under the temp folder",
        p.display()
    );
    let real = real_home();
    let real = std::fs::canonicalize(&real).unwrap_or(real);
    assert!(
        !p.starts_with(&real) && !real.starts_with(&p),
        "test root {} overlaps the real svapna home",
        p.display()
    );
}

/// A fresh, unique temp folder, deleted on drop (best effort).
pub struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let path = std::env::temp_dir().join(format!(
            "svapna-p12-{}-{n}-{nanos}-{label}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        assert_test_root(&path);
        Self { path }
    }

    pub fn join(&self, rel: &str) -> PathBuf {
        self.path.join(rel)
    }

    /// A sub-folder, created.
    pub fn dir(&self, rel: &str) -> PathBuf {
        let p = self.path.join(rel);
        std::fs::create_dir_all(&p).expect("create sub-folder");
        p
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.path).is_ok() || !self.path.exists() {
                return;
            }
            clear_readonly(&self.path);
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Removes a folder tree, clearing read-only flags (git objects) first.
pub fn remove_tree(p: &Path) {
    clear_readonly(p);
    std::fs::remove_dir_all(p).unwrap_or_else(|e| panic!("remove {}: {e}", p.display()));
}

fn clear_readonly(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if let Ok(t) = e.file_type() {
            if t.is_dir() {
                clear_readonly(&p);
            } else if let Ok(m) = std::fs::metadata(&p) {
                let mut perm = m.permissions();
                if perm.readonly() {
                    #[expect(
                        clippy::permissions_set_readonly_false,
                        reason = "test cleanup on Windows, where this only clears the read-only flag"
                    )]
                    perm.set_readonly(false);
                    let _ = std::fs::set_permissions(&p, perm);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The injectable clock (S10)

/// A clock the test sets by hand, with a local offset that may depend on the
/// instant (for the DST case).
pub struct TestClock {
    now: Mutex<SystemTime>,
    offset: Mutex<Box<dyn Fn(SystemTime) -> i32 + Send + Sync>>,
}

impl TestClock {
    /// A clock at `rfc3339`, with local offset `offset_seconds`.
    pub fn new(rfc3339: &str, offset_seconds: i32) -> Arc<Self> {
        Arc::new(Self {
            now: Mutex::new(at(rfc3339)),
            offset: Mutex::new(Box::new(move |_| offset_seconds)),
        })
    }

    pub fn set(&self, rfc3339: &str) {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) = at(rfc3339);
    }

    pub fn set_offset_fn(&self, f: impl Fn(SystemTime) -> i32 + Send + Sync + 'static) {
        *self.offset.lock().unwrap_or_else(PoisonError::into_inner) = Box::new(f);
    }
}

impl Clock for TestClock {
    fn now(&self) -> SystemTime {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn local_offset_seconds(&self, at: SystemTime) -> i32 {
        (self.offset.lock().unwrap_or_else(PoisonError::into_inner))(at)
    }
}

/// Parses an RFC 3339 time.
pub fn at(rfc3339: &str) -> SystemTime {
    time::OffsetDateTime::parse(rfc3339, &time::format_description::well_known::Rfc3339)
        .map_or_else(|_| panic!("bad test time {rfc3339}"), SystemTime::from)
}

/// True if `s` is RFC 3339 in UTC (`Z` or `+00:00`), S22.
pub fn is_rfc3339_utc(s: &str) -> bool {
    time::OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339)
        .is_ok_and(|t| t.offset().is_utc())
        && (s.ends_with('Z') || s.ends_with("+00:00"))
}

/// A store rooted at `root` with `clock`.
pub fn store(root: &Path, clock: &Arc<TestClock>) -> Arc<Store> {
    assert_test_root(root);
    let clock: Arc<dyn Clock> = clock.clone();
    Arc::new(Store::with_clock(root, clock))
}

/// A fresh home and a store on it, with a fixed clock.
pub struct Home {
    pub dir: TempDir,
    pub clock: Arc<TestClock>,
    pub store: Arc<Store>,
}

impl Home {
    pub fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let clock = TestClock::new("2026-11-29T10:00:00Z", 0);
        let store = store(&dir.path, &clock);
        Self { dir, clock, store }
    }

    pub fn root(&self) -> &Path {
        &self.dir.path
    }

    /// A new store on the same root and clock: a daemon restart.
    pub fn reopen(&mut self) {
        self.store = store(&self.dir.path, &self.clock);
    }
}

// ---------------------------------------------------------------------------
// Records and files

/// A JSON object from `json!`.
pub fn obj(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        other => panic!("not an object: {other}"),
    }
}

pub fn read(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

pub fn read_str(p: &Path) -> String {
    String::from_utf8(read(p)).expect("utf-8")
}

pub fn write(p: &Path, bytes: impl AsRef<[u8]>) {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).expect("mkdir");
    }
    std::fs::write(p, bytes).unwrap_or_else(|e| panic!("write {}: {e}", p.display()));
}

pub fn append_raw(p: &Path, bytes: impl AsRef<[u8]>) {
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(p)
        .expect("open for append");
    f.write_all(bytes.as_ref()).expect("append");
}

/// Every non-blank line of a JSONL file, parsed.
pub fn json_lines(p: &Path) -> Vec<Value> {
    read_str(p)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap_or_else(|_| panic!("not JSON: {l:.200}")))
        .collect()
}

pub fn json_file(p: &Path) -> Value {
    serde_json::from_slice(&read(p)).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// One entry of a tree snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub is_dir: bool,
    pub bytes: Vec<u8>,
    pub modified: Option<SystemTime>,
}

/// A recursive snapshot of `dir`: relative path to (kind, bytes, last write).
pub fn snapshot(dir: &Path) -> BTreeMap<String, Entry> {
    let mut out = BTreeMap::new();
    snap(dir, dir, &mut out);
    out
}

fn snap(root: &Path, dir: &Path, out: &mut BTreeMap<String, Entry>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let rel = p
            .strip_prefix(root)
            .expect("under root")
            .to_string_lossy()
            .into_owned();
        let meta = std::fs::symlink_metadata(&p).ok();
        let modified = meta.as_ref().and_then(|m| m.modified().ok());
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        let bytes = if is_dir {
            Vec::new()
        } else {
            std::fs::read(&p).unwrap_or_default()
        };
        out.insert(
            rel,
            Entry {
                is_dir,
                bytes,
                modified: if is_dir { None } else { modified },
            },
        );
        if is_dir {
            snap(root, &p, out);
        }
    }
}

/// The names of the entries directly in `dir`, sorted.
pub fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map_or_else(
        |_| Vec::new(),
        |it| {
            it.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        },
    );
    v.sort();
    v
}

// ---------------------------------------------------------------------------
// Diagnostics capture

/// Captured diagnostics events, one string per event: the level and every
/// field as `name=value`.
#[derive(Clone, Default)]
struct Capture {
    events: Arc<Mutex<Vec<String>>>,
}

struct Visitor<'a>(&'a mut String);

impl tracing::field::Visit for Visitor<'_> {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        let _ = write!(self.0, "{}={:?} ", field.name(), value);
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        let _ = write!(self.0, "{}={} ", field.name(), value);
    }
}

impl tracing::Subscriber for Capture {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        let mut s = format!("{} ", event.metadata().level());
        event.record(&mut Visitor(&mut s));
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(s);
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}

/// Runs `f` with diagnostics captured on this thread.
pub fn capture<T>(f: impl FnOnce() -> T) -> (T, Vec<String>) {
    let cap = Capture::default();
    let events = Arc::clone(&cap.events);
    let out = tracing::subscriber::with_default(cap, f);
    let events = events
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    (out, events)
}

/// True if some captured event mentions every one of `needles`.
pub fn logged(events: &[String], needles: &[&str]) -> bool {
    events.iter().any(|e| needles.iter().all(|n| e.contains(n)))
}

// ---------------------------------------------------------------------------
// Locks (R6)

/// `FILE_SHARE_READ`.
pub const SHARE_READ: u32 = 1;
/// `FILE_SHARE_WRITE`.
pub const SHARE_WRITE: u32 = 2;

/// Opens `path` with the given share mode and keeps it open for `hold` on a
/// thread. The lock is in place when this returns.
pub fn hold(path: &Path, share: u32, hold: Duration) -> std::thread::JoinHandle<()> {
    use std::os::windows::fs::OpenOptionsExt as _;
    let f = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(share)
        .open(path)
        .unwrap_or_else(|e| panic!("lock {}: {e}", path.display()));
    std::thread::spawn(move || {
        std::thread::sleep(hold);
        drop(f);
    })
}

// ---------------------------------------------------------------------------
// git

/// The real git, found by the product's locator (as the daemon does).
pub fn real_git() -> PathBuf {
    static GIT: OnceLock<PathBuf> = OnceLock::new();
    GIT.get_or_init(|| {
        locate_git(&GitLocatorInputs::from_system()).expect("git is required for the P1.2 tests")
    })
    .clone()
}

/// No user git config for fixtures: `NUL` reads as an empty file, so nothing
/// is left behind in the temp folder. `git init -b main` names the branch.
fn fixture_git_config() -> PathBuf {
    PathBuf::from("NUL")
}

static COMMIT_CLOCK: AtomicU32 = AtomicU32::new(0);

/// Runs the real git in `dir` for fixtures, with an isolated environment
/// (no system or user config, fixed identity). Returns stdout; panics on
/// failure.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = git_output(dir, args);
    assert!(
        out.status.success(),
        "git {args:?} in {} failed: {}",
        dir.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

pub fn git_output(dir: &Path, args: &[&str]) -> std::process::Output {
    let n = COMMIT_CLOCK.fetch_add(1, Ordering::Relaxed);
    let date = format!("2026-01-01T00:{:02}:{:02}Z", (n / 60) % 60, n % 60);
    let mut cmd = Command::new(real_git());
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    cmd.current_dir(dir)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", fixture_git_config())
        .env("GIT_AUTHOR_NAME", "svapna test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "svapna test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .expect("run git")
}

/// `git init` in `dir` (created), then one commit per entry of `commits`
/// (each writes a file named after the commit).
pub fn repo(dir: &Path, commits: &[&str]) {
    std::fs::create_dir_all(dir).expect("repo dir");
    git(dir, &["init", "-q", "-b", "main"]);
    for c in commits {
        commit(dir, c);
    }
}

pub fn commit(dir: &Path, name: &str) {
    write(&dir.join(format!("{name}.txt")), name);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", name]);
}

/// The root commits of HEAD and every local branch, computed by the test
/// (S24), with plain `git rev-list`.
pub fn roots(dir: &Path) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    let head = git_output(dir, &["rev-parse", "--verify", "--quiet", "HEAD"]);
    if head.status.success() {
        for l in git(dir, &["rev-list", "--max-parents=0", "HEAD"]).lines() {
            set.insert(l.trim().to_owned());
        }
    }
    for b in git(dir, &["for-each-ref", "--format=%(refname)", "refs/heads/"]).lines() {
        let b = b.trim();
        if b.is_empty() {
            continue;
        }
        for l in git(dir, &["rev-list", "--max-parents=0", b]).lines() {
            set.insert(l.trim().to_owned());
        }
    }
    set
}

/// git's top-level folder for `dir`, with backslashes (S31).
pub fn toplevel(dir: &Path) -> String {
    git(dir, &["rev-parse", "--show-toplevel"]).replace('/', "\\")
}

/// A resolver on `store` with the real git.
pub fn resolver(store: &Arc<Store>) -> ProjectResolver {
    ProjectResolver::new(Arc::clone(store), Some(real_git()))
}

/// Runs a PowerShell snippet and returns its trimmed stdout.
pub fn powershell_out(script: &str) -> String {
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::null())
        .output()
        .expect("powershell");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// `path` as a string.
pub fn s(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

// ---------------------------------------------------------------------------
// Helper roles: this test binary re-run as a child process

/// The environment variable that selects a helper role.
pub const ROLE_ENV: &str = "SVAPNA_P12_HELPER_ROLE";
/// The root the helper's store uses.
pub const ROOT_ENV: &str = "SVAPNA_P12_HELPER_ROOT";
/// A role argument.
pub const ARG_ENV: &str = "SVAPNA_P12_HELPER_ARG";

/// A command that re-runs this test binary as the helper `role` on `root`.
/// The helper is the test `support::helper_entry`, which does nothing
/// without the role variable.
pub fn helper(role: &str, root: &Path, arg: &str) -> Command {
    assert_test_root(root);
    let mut c = Command::new(std::env::current_exe().expect("current exe"));
    c.args([
        "--exact",
        "support::helper_entry",
        "--nocapture",
        "--test-threads=1",
    ])
    .env(ROLE_ENV, role)
    .env(ROOT_ENV, root)
    .env(ARG_ENV, arg)
    .stdin(Stdio::null())
    .stderr(Stdio::null());
    c
}

/// A small deterministic pseudo-random sequence for kill timings.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n.max(1)
    }
}

/// How many kill-sweep iterations to run: 20 in CI, more on demand through
/// `SVAPNA_P12_SWEEP` (scripts/tests/p1.2-on-demand.ps1).
pub fn sweep_iterations() -> u64 {
    std::env::var("SVAPNA_P12_SWEEP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20)
}

/// The helper entry point. Without [`ROLE_ENV`] it does nothing, so it
/// passes as an ordinary test.
#[test]
fn helper_entry() {
    let Ok(role) = std::env::var(ROLE_ENV) else {
        return;
    };
    let root = PathBuf::from(std::env::var_os(ROOT_ENV).expect("helper root"));
    let arg = std::env::var(ARG_ENV).unwrap_or_default();
    crate::crash::run_role(&role, &root, &arg);
}
