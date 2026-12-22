//! The harness's git calls: absolute path, fixed arguments, no shell, a working folder outside every workspace, inherited `GIT_*` cleared, and the whole tree killed at its timeout (P2.2 G1, G2, G3, Y6, Y8, Y12).

use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use svapna_winsys::job::{Waited, spawn_in_job, wait_for_exit};

use super::checkout_guard;

/// What stops a call early (P1.5 S1).
pub trait Cancel: std::fmt::Debug {
    /// Whether the caller has given up.
    fn is_cancelled(&self) -> bool;
}

/// Status and other reads (G1).
pub const READ_TIMEOUT: Duration = Duration::from_secs(10);
/// Each commit, reset and delete scan (G1).
pub const WRITE_TIMEOUT: Duration = Duration::from_secs(120);
/// The clone itself (G1).
pub const CLONE_TIMEOUT: Duration = Duration::from_secs(600);

thread_local! {
    static STARTS: Cell<u64> = const { Cell::new(0) };
}

/// The git processes this thread has tried to start, failed starts included (perf Z0.2).
#[must_use]
pub fn starts() -> u64 {
    STARTS.with(Cell::get)
}

/// G1's and Y12's config overrides, on every call.
const OVERRIDES: [&str; 6] = [
    "core.fsmonitor=false",
    "gc.auto=0",
    "maintenance.auto=false",
    "core.symlinks=false",
    "core.logAllRefUpdates=false",
    "core.commitGraph=false",
];

/// Checkout subcommands that read work-tree content through attributes, so each must state its filter drivers (I187 H10).
const CONTENT_READS: [&str; 7] = [
    "status",
    "hash-object",
    "apply",
    "add",
    "diff",
    "checkout",
    "stash",
];

/// Where a call runs, which decides whose config it reads.
#[derive(Debug, Clone, Copy)]
pub enum At<'a> {
    /// In the user's checkout, with their own config (G2).
    Checkout(&'a Path),
    /// In the user's checkout, with no system or global config: the trust check (Y6).
    CheckoutNeutral(&'a Path),
    /// The user's checkout's repo and config, on another work tree svapna owns (P2.8 W1).
    CheckoutRepo {
        /// The checkout's `.git` folder.
        git_dir: &'a Path,
        /// The work tree git reads and writes.
        work_tree: &'a Path,
    },
    /// In a clone, with no system or global config and no hooks (G3, G4).
    Clone {
        /// The clone's root.
        root: &'a Path,
        /// The index file, when not the clone's own.
        index: Option<&'a Path>,
    },
    /// A clone's repo and excludes on a work tree of ignore files only, so a check sees rules not yet in the clone (O2 I6).
    CloneRules {
        /// The clone's `.git` folder.
        git_dir: &'a Path,
        /// The folder holding the ignore files.
        work_tree: &'a Path,
    },
    /// Outside any repo, neutral (the clone call, `--version`, `patch-id`).
    Nowhere,
}

/// One call's arguments and limits.
#[derive(Debug)]
pub struct Call<'a> {
    args: Vec<OsString>,
    timeout: Duration,
    stdin: Option<&'a Path>,
    stdout: Option<&'a Path>,
    cancel: Option<&'a dyn Cancel>,
    env: Vec<(&'static str, OsString)>,
    config: Vec<OsString>,
    drivers: Option<Vec<String>>,
}

impl<'a> Call<'a> {
    /// A read with G1's 10-second limit.
    pub fn new<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        Self {
            args: args.into_iter().map(|a| a.as_ref().to_owned()).collect(),
            timeout: READ_TIMEOUT,
            stdin: None,
            stdout: None,
            cancel: None,
            env: Vec::new(),
            config: Vec::new(),
            drivers: None,
        }
    }

    /// Its time limit, in place of the default.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Feeds a file svapna wrote as stdin; every other call has stdin closed.
    #[must_use]
    pub fn stdin(mut self, file: &'a Path) -> Self {
        self.stdin = Some(file);
        self
    }

    /// Writes stdout to a file instead of memory.
    #[must_use]
    pub fn stdout(mut self, file: &'a Path) -> Self {
        self.stdout = Some(file);
        self
    }

    /// Killed with its tree once `cancel` says so.
    #[must_use]
    pub fn cancel<C: Cancel>(mut self, cancel: Option<&'a C>) -> Self {
        self.cancel = cancel.map(|c| c as &dyn Cancel);
        self
    }

    /// One more environment variable.
    #[must_use]
    pub fn env(mut self, name: &'static str, value: impl Into<OsString>) -> Self {
        self.env.push((name, value.into()));
        self
    }

    /// One more `-c name=value`.
    #[must_use]
    pub fn config(mut self, pair: impl Into<OsString>) -> Self {
        self.config.push(pair.into());
        self
    }

    /// The checkout's filter drivers, from this operation's config read, each blanked for this call (I187 H6).
    #[must_use]
    pub fn filter_drivers(mut self, names: &[String]) -> Self {
        self.drivers = Some(names.to_vec());
        self
    }

    fn first_arg_is(&self, names: &[&str]) -> bool {
        self.args
            .first()
            .is_some_and(|a| names.iter().any(|n| a.as_os_str() == *n))
    }
}

/// A finished call.
#[derive(Debug)]
pub struct Out {
    /// It exited with 0.
    pub ok: bool,
    /// The exit code, when there is one.
    pub code: Option<i32>,
    /// What it wrote to stdout, empty when that went to a file.
    pub stdout: Vec<u8>,
    /// What it wrote to stderr.
    pub stderr: String,
}

impl Out {
    /// Stdout as text, trimmed.
    #[must_use]
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).trim().to_owned()
    }

    /// Stdout split on NUL, empty pieces dropped.
    #[must_use]
    pub fn nul_list(&self) -> Vec<String> {
        self.stdout
            .split(|b| *b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .collect()
    }

    /// The first line of stderr, for a message.
    #[must_use]
    pub fn first_error(&self) -> String {
        self.stderr
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with("hint:"))
            .unwrap_or("git failed")
            .to_owned()
    }
}

/// A call that did not finish.
#[derive(Debug)]
pub enum GitFail {
    /// git could not be started.
    Missing,
    /// It hit its timeout and was killed with its tree.
    Timeout,
    /// The caller cancelled it; it was killed with its tree.
    Cancelled,
    /// A stdin or stdout file could not be opened.
    Io(io::Error),
    /// A checkout content read stated no filter drivers, so it was not started (I187 H10).
    DriversUnstated,
    /// A checkout content read named more filter drivers than the guard blanks, so it was not started (I187 H6).
    TooManyDrivers,
}

impl std::fmt::Display for GitFail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => f.write_str("git could not be started"),
            Self::Timeout => f.write_str("git timed out"),
            Self::Cancelled => f.write_str("cancelled"),
            Self::Io(e) => write!(f, "{e}"),
            Self::DriversUnstated => f.write_str("a checkout read stated no filter drivers"),
            Self::TooManyDrivers => f.write_str("the checkout defines too many filter drivers"),
        }
    }
}

/// The git runner.
#[derive(Debug, Clone)]
pub struct Git {
    exe: PathBuf,
    work_dir: PathBuf,
    no_hooks: PathBuf,
    global_excludes: Option<PathBuf>,
}

fn read_all(mut r: impl io::Read + Send + 'static) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = r.read_to_end(&mut buf);
        buf
    })
}

/// Whether a call's repository is a user's checkout, so it carries the checkout guard set (I187 H1).
fn in_checkout(at: At<'_>) -> bool {
    matches!(
        at,
        At::Checkout(_) | At::CheckoutNeutral(_) | At::CheckoutRepo { .. }
    )
}

/// `x.y.z` from `git version x.y.z[.windows.n]` (G8).
#[must_use]
pub fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let rest = text.trim().strip_prefix("git version ")?;
    let mut parts = rest.split(['.', ' ', '-']);
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts
        .next()
        .and_then(|p| {
            let digits: String = p.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .unwrap_or(0);
    Some((major, minor, patch))
}

impl Git {
    /// `work_dir` is svapna home; `no_hooks` the empty folder `core.hooksPath` names in a clone (G3).
    #[must_use]
    pub fn new(
        exe: PathBuf,
        work_dir: PathBuf,
        no_hooks: PathBuf,
        global_excludes: Option<PathBuf>,
    ) -> Self {
        Self {
            exe,
            work_dir,
            no_hooks,
            global_excludes,
        }
    }

    fn command(&self, at: At<'_>, call: &Call<'_>) -> Command {
        let mut cmd = Command::new(&self.exe);
        for (name, _) in std::env::vars_os() {
            if name
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("GIT_")
            {
                cmd.env_remove(name);
            }
        }
        cmd.arg("--no-pager");
        for pair in OVERRIDES {
            cmd.arg("-c").arg(pair);
        }
        let neutral = !matches!(at, At::Checkout(_) | At::CheckoutRepo { .. });
        if neutral {
            let mut hooks = OsString::from("core.hooksPath=");
            hooks.push(&self.no_hooks);
            cmd.arg("-c").arg(hooks);
            cmd.args([
                "-c",
                "core.excludesFile=NUL",
                "-c",
                "core.attributesFile=NUL",
            ]);
        } else if let Some(excludes) = &self.global_excludes {
            // P1.4 H22: the global excludes the daemon was given, the same file git would read.
            let mut pair = OsString::from("core.excludesFile=");
            pair.push(excludes);
            cmd.arg("-c").arg(pair);
        }
        for pair in &call.config {
            cmd.arg("-c").arg(pair);
        }
        if in_checkout(at) {
            checkout_guard::apply(&mut cmd, call.first_arg_is(&["config"]));
            if let Some(drivers) = &call.drivers {
                for (name, value) in checkout_guard::filter_blanks(drivers) {
                    cmd.env(name, value);
                }
            }
        }
        match at {
            At::Checkout(dir) | At::CheckoutNeutral(dir) => {
                cmd.arg("-C").arg(dir);
            }
            At::CheckoutRepo { git_dir, work_tree } => {
                let mut dir = OsString::from("--git-dir=");
                dir.push(git_dir);
                let mut tree = OsString::from("--work-tree=");
                tree.push(work_tree);
                cmd.arg("-C").arg(work_tree).arg(dir).arg(tree);
            }
            At::CloneRules { git_dir, work_tree } => {
                let mut dir = OsString::from("--git-dir=");
                dir.push(git_dir);
                let mut tree = OsString::from("--work-tree=");
                tree.push(work_tree);
                cmd.arg(dir).arg(tree);
            }
            At::Clone { root, .. } => {
                let mut git_dir = OsString::from("--git-dir=");
                git_dir.push(root.join(".git"));
                let mut work_tree = OsString::from("--work-tree=");
                work_tree.push(root);
                cmd.arg(git_dir).arg(work_tree);
            }
            At::Nowhere => {}
        }
        cmd.args(&call.args).current_dir(&self.work_dir);
        cmd.env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("GIT_NO_LAZY_FETCH", "1")
            // git's messages in English, so a refusal can be recognised.
            .env("LC_ALL", "C");
        if neutral {
            cmd.env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "NUL")
                .env("GIT_ATTR_NOSYSTEM", "1");
        }
        if let At::Clone {
            index: Some(index), ..
        } = at
        {
            cmd.env("GIT_INDEX_FILE", index);
        }
        for (name, value) in &call.env {
            cmd.env(name, value);
        }
        cmd
    }

    /// Runs one call to its end, its timeout or its cancel.
    /// # Errors
    /// A [`GitFail`] when the call was refused, could not start, or did not finish.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "a call is built for one run and given to it"
    )]
    pub fn run(&self, at: At<'_>, call: Call<'_>) -> Result<Out, GitFail> {
        if in_checkout(at) && call.first_arg_is(&CONTENT_READS) {
            match &call.drivers {
                None => return Err(GitFail::DriversUnstated),
                Some(d) if d.len() > checkout_guard::MAX_FILTER_DRIVERS => {
                    tracing::warn!(
                        drivers = d.len(),
                        limit = checkout_guard::MAX_FILTER_DRIVERS,
                        "a checkout content read was refused: the checkout defines more than 256 filter drivers"
                    );
                    return Err(GitFail::TooManyDrivers);
                }
                Some(_) => {}
            }
        }
        let mut cmd = self.command(at, &call);
        match call.stdin {
            Some(file) => cmd.stdin(Stdio::from(File::open(file).map_err(GitFail::Io)?)),
            None => cmd.stdin(Stdio::null()),
        };
        match call.stdout {
            Some(file) => cmd.stdout(Stdio::from(File::create(file).map_err(GitFail::Io)?)),
            None => cmd.stdout(Stdio::piped()),
        };
        cmd.stderr(Stdio::piped());
        STARTS.with(|n| n.set(n.get() + 1));
        let (mut child, job) = spawn_in_job(&mut cmd).map_err(|_| GitFail::Missing)?;
        let out = child.stdout.take().map(read_all);
        let err = child.stderr.take().map(read_all);
        let deadline = Instant::now() + call.timeout;
        let mut failed = None;
        let status = match wait_for_exit(&mut child, deadline, || {
            call.cancel.is_some_and(Cancel::is_cancelled)
        }) {
            Ok(Waited::Exited(status)) => Some(status),
            Ok(Waited::Cancelled) => {
                failed = Some(GitFail::Cancelled);
                None
            }
            Ok(Waited::TimedOut) | Err(_) => {
                failed = Some(GitFail::Timeout);
                None
            }
        };
        let Some(status) = status else {
            let _ = job.terminate();
            let _ = child.wait();
            drop(job);
            for h in [out, err].into_iter().flatten() {
                let _ = h.join();
            }
            return Err(failed.unwrap_or(GitFail::Timeout));
        };
        drop(job);
        let bytes = |h: Option<thread::JoinHandle<Vec<u8>>>| {
            h.and_then(|h| h.join().ok()).unwrap_or_default()
        };
        Ok(Out {
            ok: status.success(),
            code: status.code(),
            stdout: bytes(out),
            stderr: String::from_utf8_lossy(&bytes(err)).into_owned(),
        })
    }

    /// A read with the default limit.
    /// # Errors
    /// As for [`Git::run`].
    pub fn read<S: AsRef<OsStr>>(&self, at: At<'_>, args: &[S]) -> Result<Out, GitFail> {
        self.run(at, Call::new(args))
    }
}
