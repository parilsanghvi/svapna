//! The P2.3 harness: a lab workspace (long path form, so an 8.3 `%TEMP%` doesn't matter), the real Git Bash and Windows PowerShell, the spy shell, runs, process checks and a child copy of this test binary for cases that need their own process environment.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use serde_json::Value;
use svapna_agent::shell::{
    AgentJob, HeldKeys, RunRequest, Shell, ShellLocatorInputs, ShellRun, Timeout, run,
};
use svapna_policy::ShellKind;
use svapna_protocol::Secret;

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// The environment variable that marks a child copy of this test binary.
pub const CHILD: &str = "SVAPNA_P23_CHILD";

/// A fake held key (never a real one), split so no source line holds a key-shaped literal.
pub const HK: &str = concat!("AI", "za", "FAKE-0123456789abcdefghijklmnopqrst");
/// A second fake held key.
pub const HK2: &str = concat!("AI", "za", "FAKE-zyxwvutsrqponmlkjihgfedcba9876");
/// A fake 40-character GitHub token.
pub const GH: &str = concat!("gh", "p_", "FAKEfake0123456789abcdefghijklmnopq");

/// `p` with any `\\?\` prefix removed and 8.3 names expanded.
pub fn long(p: &Path) -> PathBuf {
    let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = c.to_string_lossy();
    s.strip_prefix(r"\\?\")
        .filter(|r| !r.starts_with("UNC"))
        .map_or_else(|| c.clone(), PathBuf::from)
}

/// A folder in this process's lab folder: `ws` is the workspace, `ws\src` the default start folder, holding `a.txt`, `b.txt` and `cmds.txt`.
pub struct Lab {
    pub root: PathBuf,
    pub ws: PathBuf,
}

impl Lab {
    pub fn new(label: &str) -> Self {
        Self::in_base(crate::lab::base(), label)
    }

    /// A lab under `base` instead of this process's lab folder.
    pub fn in_base(base: &Path, label: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let raw = base.join(format!("svp23-{}-{n}-{label}", std::process::id()));
        std::fs::create_dir_all(&raw).expect("lab root");
        let root = long(&raw);
        let ws = root.join("ws");
        let src = ws.join("src");
        std::fs::create_dir_all(&src).expect("start folder");
        std::fs::write(src.join("a.txt"), "a\n").expect("a.txt");
        std::fs::write(src.join("b.txt"), "b\n").expect("b.txt");
        std::fs::write(src.join("cmds.txt"), "echo PWNED\n").expect("cmds.txt");
        Self { root, ws }
    }

    pub fn src(&self) -> PathBuf {
        self.ws.join("src")
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.root).is_ok() || !self.root.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Git Bash as the live search finds it, or `None` (with a printed skip) when this machine has none.
pub fn bash() -> Option<&'static Shell> {
    static SHELL: OnceLock<Shell> = OnceLock::new();
    let s = SHELL.get_or_init(Shell::detect);
    if s.kind == ShellKind::Bash {
        Some(s)
    } else {
        println!("SKIPPED: needs Git Bash (Git for Windows)");
        None
    }
}

/// Windows PowerShell, found as B2 does with no Git Bash.
pub fn powershell() -> Shell {
    Shell::locate(&ShellLocatorInputs {
        system_root: svapna_winsys::folders::system_windows_dir().ok(),
        environment: std::env::vars_os().collect(),
        ..ShellLocatorInputs::default()
    })
}

/// The test process's agent job.
pub fn agent_job() -> &'static AgentJob {
    static JOB: OnceLock<AgentJob> = OnceLock::new();
    JOB.get_or_init(|| AgentJob::new().expect("agent job"))
}

/// Seconds as a timeout request, with the shipped config defaults.
pub fn secs(n: u64) -> Timeout {
    Timeout {
        requested_seconds: Some(n),
        default_seconds: 120,
        max_seconds: 600,
    }
}

fn never() -> bool {
    false
}

/// Options for one run.
pub struct Opts<'a> {
    pub start: &'a str,
    pub timeout: Timeout,
    pub held: Option<&'a [Secret]>,
    pub stop: Option<&'a AtomicBool>,
    pub job: Option<&'a AgentJob>,
}

impl Default for Opts<'_> {
    fn default() -> Self {
        Self {
            start: "src",
            timeout: secs(60),
            held: Some(&[]),
            stop: None,
            job: None,
        }
    }
}

/// Runs `command` in `shell` in the lab's workspace.
pub fn run_opts(shell: &Shell, ws: &Path, command: &str, o: &Opts<'_>) -> ShellRun {
    let flag = o.stop;
    let stop_fn = move || flag.is_some_and(|f| f.load(Ordering::SeqCst));
    let plain: &(dyn Fn() -> bool + Sync) = &never;
    let stop: &(dyn Fn() -> bool + Sync) = if flag.is_some() { &stop_fn } else { plain };
    let held = o.held.map_or(HeldKeys::Unreadable, HeldKeys::Known);
    run(&RunRequest {
        command,
        shell,
        workspace: ws,
        start_folder: o.start,
        timeout: o.timeout,
        held_keys: held,
        agent_job: match o.job {
            Some(j) => j,
            None => agent_job(),
        },
        stop,
        git_login_off: false,
        also_hidden: &[],
    })
}

/// Runs `command` with the defaults: start folder `src`, 60 s, no held keys.
pub fn run_in(shell: &Shell, lab: &Lab, command: &str) -> ShellRun {
    run_opts(shell, &lab.ws, command, &Opts::default())
}

/// Whether a process with this id and executable name is running now (the name guards against a reused id).
pub fn alive_named(pid: u32, exe: &str) -> bool {
    svapna_winsys::launch::process_exe_names()
        .expect("process snapshot")
        .iter()
        .any(|(p, n)| *p == pid && n.to_string_lossy().eq_ignore_ascii_case(exe))
}

/// The processes in the agent job now, by id.
pub fn agent_pids(job: &AgentJob) -> Vec<u32> {
    svapna_winsys::launch::process_exe_names()
        .expect("process snapshot")
        .into_iter()
        .filter(|(p, _)| job.contains(*p).unwrap_or(false))
        .map(|(p, _)| p)
        .collect()
}

/// Waits up to `limit` for `f` to hold.
pub fn wait_for(limit: Duration, mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

/// The numbers a command printed on lines of their own.
pub fn numbers(text: &str) -> Vec<u32> {
    text.lines().filter_map(|l| l.trim().parse().ok()).collect()
}

/// The spy shell copied into `dir` as `name` (with a `spy.on` marker), as a shell of `kind`.
pub fn spy(dir: &Path, name: &str, kind: ShellKind) -> Shell {
    std::fs::create_dir_all(dir).expect("spy dir");
    let to = dir.join(name);
    std::fs::copy(spy_exe(), &to).expect("copy spy");
    std::fs::write(dir.join("spy.on"), "").expect("spy marker");
    Shell {
        kind,
        path: to,
        git_bash: None,
        mounts: None,
        env: svapna_policy::EnvVars::default(),
    }
}

/// Every report the spy in `dir` wrote.
pub fn spy_reports(dir: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir)
        .expect("spy dir")
        .filter_map(Result::ok)
    {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("report-")
            && let Ok(b) = std::fs::read(e.path())
            && let Ok(v) = serde_json::from_slice(&b)
        {
            out.push(v);
        }
    }
    out
}

/// A spy report's environment as (name, value) pairs.
pub fn spy_env(report: &Value) -> Vec<(String, String)> {
    let Some(a) = report["env"].as_array() else {
        return Vec::new();
    };
    a.iter()
        .map(|p| {
            (
                p[0].as_str().unwrap_or_default().to_owned(),
                p[1].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// The value of `name` (case-insensitive) in a spy report's environment.
pub fn spy_var(report: &Value, name: &str) -> Option<String> {
    spy_env(report)
        .into_iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v)
}

fn spy_exe() -> PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for root in exe.ancestors().skip(1).take(4) {
        find_spy(root, 3, &mut best);
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, p)| p)
        .expect("shell_spy- test binary not built; build the crate's tests first")
}

fn find_spy(dir: &Path, depth: u32, best: &mut Option<(std::time::SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if depth > 0 {
                find_spy(&p, depth - 1, best);
            }
        } else if name.starts_with("shell_spy-")
            && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            && let Ok(m) = e.metadata().and_then(|m| m.modified())
            && best.as_ref().is_none_or(|(t, _)| m > *t)
        {
            *best = Some((m, p));
        }
    }
}

/// Whether this process is a child copy started by [`in_child`].
pub fn is_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

/// Whether `SVAPNA_TESTS_FULL` is exactly `1`: full strength, which checks the upper time limits (C24.23).
pub fn full() -> bool {
    std::env::var("SVAPNA_TESTS_FULL").as_deref() == Ok("1")
}

/// Runs the test `name` (its full path) again in a child copy of this binary, with `set` added to and `remove` taken from its environment; panics unless it passed.
pub fn in_child(name: &str, set: &[(OsString, OsString)], remove: &[&str]) {
    let exe = std::env::current_exe().expect("current exe");
    let mut cmd = Command::new(exe);
    cmd.args([
        name,
        "--exact",
        "--nocapture",
        "--test-threads=1",
        "--include-ignored",
    ])
    .env(CHILD, "1");
    for r in remove {
        cmd.env_remove(r);
    }
    for (k, v) in set {
        cmd.env(k, v);
    }
    let out = output(&mut cmd).expect("child test");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && stdout.contains("1 passed"),
        "child run of {name} failed:\n{stdout}\n{stderr}"
    );
}

/// `(name, value)` pairs as `OsString`s.
pub fn vars(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    pairs
        .iter()
        .map(|(k, v)| (OsString::from(k), OsString::from(v)))
        .collect()
}

/// The held keys `[HK]`.
pub fn held_hk() -> Vec<Secret> {
    vec![Secret::new(HK.to_owned())]
}

/// A child process this test started, ended when the guard drops (so a failing test leaves nothing running).
pub struct KillOnDrop(pub std::process::Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Runs `cmd` to the end with its output captured, started under winsys's process-start lock (X10), so it never inherits a running command's pipe.
pub fn output(cmd: &mut Command) -> std::io::Result<std::process::Output> {
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    svapna_winsys::spawn::spawn(cmd)?.wait_with_output()
}
