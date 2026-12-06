//! The harness's git calls: absolute path, fixed arguments, no shell, a working folder outside every workspace, inherited `GIT_*` cleared, and the whole tree killed at its timeout (P2.2 G1, G2, G3, Y6, Y8, Y12).

use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use svapna_winsys::job::spawn_in_job;

use crate::cancel::CancelToken;

/// Status and other reads (G1).
pub(crate) const READ_TIMEOUT: Duration = Duration::from_secs(10);
/// Each commit, reset and delete scan (G1).
pub(crate) const WRITE_TIMEOUT: Duration = Duration::from_secs(120);
/// The clone itself (G1).
pub(crate) const CLONE_TIMEOUT: Duration = Duration::from_secs(600);

thread_local! {
    static STARTS: Cell<u64> = const { Cell::new(0) };
}

/// The git processes this thread has tried to start, failed starts included (perf Z0.2).
pub(crate) fn starts() -> u64 {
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

/// Where a call runs, which decides whose config it reads.
#[derive(Debug, Clone, Copy)]
pub(crate) enum At<'a> {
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
    /// Outside any repo, neutral (the clone call, `--version`, `patch-id`).
    Nowhere,
}

/// One call's arguments and limits.
#[derive(Debug)]
pub(crate) struct Call<'a> {
    args: Vec<OsString>,
    timeout: Duration,
    stdin: Option<&'a Path>,
    stdout: Option<&'a Path>,
    cancel: Option<&'a CancelToken>,
    env: Vec<(&'static str, OsString)>,
    config: Vec<OsString>,
}

impl<'a> Call<'a> {
    /// A read with G1's 10-second limit.
    pub(crate) fn new<I, S>(args: I) -> Self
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
        }
    }

    pub(crate) fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Feeds a file svapna wrote as stdin; every other call has stdin closed.
    pub(crate) fn stdin(mut self, file: &'a Path) -> Self {
        self.stdin = Some(file);
        self
    }

    /// Writes stdout to a file instead of memory.
    pub(crate) fn stdout(mut self, file: &'a Path) -> Self {
        self.stdout = Some(file);
        self
    }

    pub(crate) fn cancel(mut self, cancel: Option<&'a CancelToken>) -> Self {
        self.cancel = cancel;
        self
    }

    pub(crate) fn env(mut self, name: &'static str, value: impl Into<OsString>) -> Self {
        self.env.push((name, value.into()));
        self
    }

    /// One more `-c name=value`.
    pub(crate) fn config(mut self, pair: impl Into<OsString>) -> Self {
        self.config.push(pair.into());
        self
    }
}

/// A finished call.
#[derive(Debug)]
pub(crate) struct Out {
    pub(crate) ok: bool,
    pub(crate) code: Option<i32>,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: String,
}

impl Out {
    /// Stdout as text, trimmed.
    pub(crate) fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).trim().to_owned()
    }

    /// Stdout split on NUL, empty pieces dropped.
    pub(crate) fn nul_list(&self) -> Vec<String> {
        self.stdout
            .split(|b| *b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .collect()
    }

    /// The first line of stderr, for a message.
    pub(crate) fn first_error(&self) -> String {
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
pub(crate) enum GitFail {
    /// git could not be started.
    Missing,
    /// It hit its timeout and was killed with its tree.
    Timeout,
    /// The caller cancelled it; it was killed with its tree.
    Cancelled,
    /// A stdin or stdout file could not be opened.
    Io(io::Error),
}

impl std::fmt::Display for GitFail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => f.write_str("git could not be started"),
            Self::Timeout => f.write_str("git timed out"),
            Self::Cancelled => f.write_str("cancelled"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

/// The git runner.
#[derive(Debug, Clone)]
pub(crate) struct Git {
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

/// `x.y.z` from `git version x.y.z[.windows.n]` (G8).
pub(crate) fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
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
    pub(crate) fn new(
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
        for (name, _) in std::env::vars_os() {
            if name
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("GIT_")
            {
                cmd.env_remove(name);
            }
        }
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
    #[expect(
        clippy::needless_pass_by_value,
        reason = "a call is built for one run and given to it"
    )]
    pub(crate) fn run(&self, at: At<'_>, call: Call<'_>) -> Result<Out, GitFail> {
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
        let status = loop {
            if call.cancel.is_some_and(CancelToken::is_cancelled) {
                failed = Some(GitFail::Cancelled);
                break None;
            }
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
                Ok(None) | Err(_) => {
                    failed = Some(GitFail::Timeout);
                    break None;
                }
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
    pub(crate) fn read<S: AsRef<OsStr>>(&self, at: At<'_>, args: &[S]) -> Result<Out, GitFail> {
        self.run(at, Call::new(args))
    }
}
