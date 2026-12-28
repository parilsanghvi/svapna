//! Read-only git calls for project identity: absolute path, fixed args, no shell, user config kept, killed with its tree on timeout (P1a, S24, S26 to S28, S31, S33, S34, S39).

use std::cell::Cell;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use svapna_winsys::command::{JobCommand, Stdio};
use svapna_winsys::job::{Waited, spawn_in_job, wait_for_exit};
use svapna_winsys::registry::{RegistryHive, read_string};

pub mod checkout_guard;
mod config_text;
pub mod history;
pub mod local_data;
mod memory_guard;
pub mod modes;
pub mod nested;
mod pack_names;
pub mod run;
pub mod session;

use run::Cancel;

pub use memory_guard::{FoundKind, GuardCheck, GuardFound, logged_path};

thread_local! {
    static STARTS: Cell<u64> = const { Cell::new(0) };
}

/// The git processes this thread has tried to start, failed starts included (perf Z0.3).
pub(crate) fn starts() -> u64 {
    STARTS.with(Cell::get)
}

/// The timeout of each git call (S27).
pub const GIT_TIMEOUT: Duration = Duration::from_secs(10);

/// Where Git for Windows records its install folder, in both hives (S27).
pub const GIT_FOR_WINDOWS_KEY: &str = r"SOFTWARE\GitForWindows";

/// The value holding the install folder.
pub const GIT_FOR_WINDOWS_VALUE: &str = "InstallPath";

/// The inputs of [`locate_git`] (S34).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitLocatorInputs {
    /// `InstallPath` under `HKEY_LOCAL_MACHINE\SOFTWARE\GitForWindows`.
    pub machine_install_path: Option<OsString>,
    /// `InstallPath` under `HKEY_CURRENT_USER\SOFTWARE\GitForWindows`.
    pub user_install_path: Option<OsString>,
    /// The value of PATH.
    pub path: Option<OsString>,
}

/// Where Windows keeps the machine's environment variables, and the user's.
const MACHINE_ENVIRONMENT: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
const USER_ENVIRONMENT: &str = "Environment";

impl GitLocatorInputs {
    /// Unreadable values count as absent.
    #[must_use]
    pub fn from_system() -> Self {
        let reg = |hive| {
            read_string(hive, GIT_FOR_WINDOWS_KEY, GIT_FOR_WINDOWS_VALUE)
                .ok()
                .flatten()
        };
        Self {
            machine_install_path: reg(RegistryHive::LocalMachine),
            user_install_path: reg(RegistryHive::CurrentUser),
            path: std::env::var_os("PATH"),
        }
    }

    /// As [`GitLocatorInputs::from_system`], with the PATH a newly started process would get before this one's own (M4 UP5).
    #[must_use]
    pub fn afresh() -> Self {
        let own = Self::from_system();
        let kept = |hive, key| read_string(hive, key, "Path").ok().flatten();
        let mut path = OsString::new();
        let machine = kept(RegistryHive::LocalMachine, MACHINE_ENVIRONMENT);
        let user = kept(RegistryHive::CurrentUser, USER_ENVIRONMENT);
        for part in [machine, user, own.path.clone()].into_iter().flatten() {
            if !path.is_empty() {
                path.push(";");
            }
            path.push(part);
        }
        Self {
            path: Some(path),
            ..own
        }
    }
}

/// Every place git may be, in try order: machine then user install folder, then PATH; relative folders skipped (S27).
#[must_use]
pub fn git_candidates(inputs: &GitLocatorInputs) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for install in [&inputs.machine_install_path, &inputs.user_install_path]
        .into_iter()
        .flatten()
    {
        let install = PathBuf::from(install);
        if install.is_absolute() {
            out.push(install.join("cmd").join("git.exe"));
            out.push(install.join("bin").join("git.exe"));
        }
    }
    if let Some(path) = &inputs.path {
        for dir in std::env::split_paths(path) {
            if dir.is_absolute() {
                out.push(dir.join("git.exe"));
            }
        }
    }
    out
}

/// `None` when git is missing (S28).
#[must_use]
pub fn locate_git(inputs: &GitLocatorInputs) -> Option<PathBuf> {
    git_candidates(inputs).into_iter().find(|p| p.is_file())
}

/// A failed git call.
#[derive(Debug)]
pub(crate) enum GitError {
    /// git could not be started.
    Missing,
    /// The call hit its timeout and was killed with its tree (S33).
    Timeout,
    /// The folder's git data isn't all local, or that can't be told, so git was not started (S28).
    NotLocal,
}

/// A finished git call.
pub(crate) struct GitOutput {
    pub(crate) success: bool,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

/// What ends every call of one read, besides each call's own timeout.
#[derive(Debug, Clone)]
pub(crate) struct Until {
    pub(crate) deadline: Instant,
    pub(crate) cancel: Arc<dyn Cancel + Send + Sync>,
}

/// Runs git with fixed arguments.
#[derive(Debug, Clone)]
pub(crate) struct Git {
    pub(crate) exe: PathBuf,
    pub(crate) work_dir: PathBuf,
    pub(crate) timeout: Duration,
    pub(crate) until: Option<Until>,
}

fn read_all(mut r: impl io::Read + Send + 'static) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = r.read_to_end(&mut buf);
        buf
    })
}

impl Git {
    /// `git --no-pager -c core.fsmonitor=false -C <folder> <checkout guard> <args>` (I187 H9).
    pub(crate) fn run(&self, folder: &Path, args: &[&str]) -> Result<GitOutput, GitError> {
        let given_up = || {
            let until = self.until.as_ref();
            until.is_some_and(|u| u.cancel.is_cancelled() || Instant::now() >= u.deadline)
        };
        if given_up() {
            return Err(GitError::Timeout);
        }
        if !local_data::is_found_local(folder, false) {
            local_data::log_stop();
            return Err(GitError::NotLocal);
        }
        let mut cmd = JobCommand::new(&self.exe);
        for (name, _) in std::env::vars_os() {
            if name
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("GIT_")
            {
                cmd.env_remove(name);
            }
        }
        cmd.arg("--no-pager")
            .args(["-c", "core.fsmonitor=false"])
            .arg("-C")
            .arg(folder);
        checkout_guard::apply(&mut cmd, false);
        cmd.args(args)
            .current_dir(&self.work_dir)
            .stdin(Stdio::Null)
            .stdout(Stdio::Piped)
            .stderr(Stdio::Piped);
        cmd.env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            // git's messages in English, so a refusal can be recognised.
            .env("LC_ALL", "C");
        STARTS.with(|n| n.set(n.get() + 1));
        let (mut child, job) = spawn_in_job(&cmd).map_err(|_| GitError::Missing)?;
        let out = child.stdout.take().map(read_all);
        let err = child.stderr.take().map(read_all);
        let deadline = Instant::now() + self.timeout;
        let status = match wait_for_exit(&child, deadline, given_up) {
            Ok(Waited::Exited(status)) => Some(status),
            Ok(Waited::TimedOut | Waited::Cancelled) | Err(_) => None,
        };
        let Some(status) = status else {
            let _ = job.terminate();
            let _ = child.wait();
            drop(job);
            if let Some(h) = out {
                let _ = h.join();
            }
            if let Some(h) = err {
                let _ = h.join();
            }
            return Err(GitError::Timeout);
        };
        // Whatever the child started dies with the job, so the pipes close.
        drop(job);
        let text = |h: Option<thread::JoinHandle<Vec<u8>>>| {
            h.and_then(|h| h.join().ok())
                .map_or_else(String::new, |b| String::from_utf8_lossy(&b).into_owned())
        };
        Ok(GitOutput {
            success: status.success(),
            stdout: text(out),
            stderr: text(err),
        })
    }
}

/// What git says about a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Probe {
    /// Not inside a repo.
    NotRepo,
    /// A bare repo or a `.git` folder: path-keyed (S26).
    Bare,
    /// git refused the folder or failed (S28, S33).
    Refused {
        /// It hit its timeout.
        timeout: bool,
    },
    /// git could not be started (S28).
    Missing,
    /// The folder's git data isn't all local, so git was not asked (S28).
    NotLocal,
    /// A work tree.
    Repo {
        /// Git's top-level folder, or a linked worktree's main one, with backslashes (S26, S31).
        key_path: String,
        /// A linked worktree, which never updates `lastKnownPath` (S26).
        linked_worktree: bool,
        /// `None` when unreliable or absent: shallow, or no commits (R3-4, S24).
        roots: Option<BTreeSet<String>>,
    },
}

fn backslashes(s: &str) -> String {
    s.trim().replace('/', "\\")
}

fn refused(e: &GitError) -> Probe {
    match e {
        GitError::Missing => Probe::Missing,
        GitError::Timeout => Probe::Refused { timeout: true },
        GitError::NotLocal => Probe::NotLocal,
    }
}

impl Git {
    /// Probes `folder` (an existing folder).
    pub(crate) fn probe(&self, folder: &Path) -> Probe {
        match self.probe_inner(folder) {
            Ok(p) => p,
            Err(e) => refused(&e),
        }
    }

    fn probe_inner(&self, folder: &Path) -> Result<Probe, GitError> {
        let info = self.run(
            folder,
            &[
                "rev-parse",
                "--is-bare-repository",
                "--is-inside-work-tree",
                "--is-shallow-repository",
                "--path-format=absolute",
                "--git-dir",
                "--git-common-dir",
            ],
        )?;
        if !info.success {
            return Ok(if info.stderr.contains("not a git repository") {
                Probe::NotRepo
            } else {
                Probe::Refused { timeout: false }
            });
        }
        let lines: Vec<&str> = info.stdout.lines().map(str::trim).collect();
        let [bare, inside, shallow, git_dir, common_dir] = lines[..] else {
            return Ok(Probe::Refused { timeout: false });
        };
        if bare == "true" || inside != "true" {
            return Ok(Probe::Bare);
        }
        let top = self.run(folder, &["rev-parse", "--show-toplevel"])?;
        if !top.success || top.stdout.trim().is_empty() {
            return Ok(Probe::Refused { timeout: false });
        }
        let mut key_path = backslashes(&top.stdout);
        let linked_worktree = same_dir(git_dir, common_dir) == Some(false);
        if linked_worktree {
            // The list looks at every worktree's place, so without it this one's own top stays the key.
            if local_data::is_found_local(folder, true) {
                let list = self.run(folder, &["worktree", "list", "--porcelain"])?;
                if let Some(main) = list
                    .stdout
                    .lines()
                    .find_map(|l| l.strip_prefix("worktree "))
                    .filter(|_| list.success)
                {
                    key_path = backslashes(main);
                }
            } else if local_data::is_found_local(folder, false) {
                local_data::log_stop();
            } else {
                return Ok(Probe::NotLocal);
            }
        }
        let roots = if shallow == "true" {
            None
        } else {
            self.roots(folder)?
        };
        Ok(Probe::Repo {
            key_path,
            linked_worktree,
            roots,
        })
    }

    /// The root commits of HEAD and every local branch, or `None` with no commits (S24); one call, HEAD skipped when unborn or missing (perf Z3.4).
    fn roots(&self, folder: &Path) -> Result<Option<BTreeSet<String>>, GitError> {
        let list = self.run(
            folder,
            &[
                "rev-list",
                "--ignore-missing",
                "--max-parents=0",
                "HEAD",
                "--branches",
            ],
        )?;
        if !list.success {
            return Ok(None);
        }
        let roots: BTreeSet<String> = list
            .stdout
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect();
        Ok((!roots.is_empty()).then_some(roots))
    }
}

/// Whether two git folders are the same folder, if both resolve.
fn same_dir(a: &str, b: &str) -> Option<bool> {
    let a = std::fs::canonicalize(backslashes(a)).ok()?;
    let b = std::fs::canonicalize(backslashes(b)).ok()?;
    Some(a == b)
}
