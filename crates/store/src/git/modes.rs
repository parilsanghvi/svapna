//! The runner's two guarded modes: svapna's own `memory.git`, and reads of a user's checkout (M1 G2 to G10).

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use svapna_winsys::command::{JobCommand, Stdio};
use svapna_winsys::fsinfo;

use super::checkout_guard;
use super::local_data;
use super::memory_guard::{self, GuardCheck, GuardFound, HeldConfig};
use super::run::{
    Cancel, Caps, Limits, MIN_GIT_VERSION, Out, READ_TIMEOUT, Stopped, WRITE_TIMEOUT,
    clean_command, parse_version, run_to_end,
};
use super::session::{Session, SessionKind};
use crate::clock::Clock;
use crate::layout::{git_empty_dir, memory_git_dir, memory_tmp_dir};

/// `gc` in `memory.git` (G4).
pub const GC_TIMEOUT: Duration = Duration::from_secs(60);
/// The most a guarded one-shot call may write to stdout (G3).
pub const STDOUT_CAP: usize = 16 * 1024 * 1024;
/// The most a guarded one-shot call may write to stderr, and what a session keeps of it (G3, G7).
pub const STDERR_CAP: usize = 64 * 1024;
/// How much of stderr an error carries (G10).
const STDERR_HEAD: usize = 2000;

/// What Memory mode sets beyond the settings it shares with the checkout guard (G4).
const MEMORY_OVERRIDES: [&str; 6] = [
    "core.attributesFile=NUL",
    "gc.auto=0",
    "maintenance.auto=false",
    "core.symlinks=false",
    "core.commitGraph=false",
    "core.fsync=committed,reference",
];

/// The checkout guard's settings that G4 doesn't list: they concern pagers, submodules and diffs.
const NOT_IN_MEMORY: [&str; 3] = ["core.pager", "submodule.", "diff."];

/// Who svapna's commits are by (G4, A18).
const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "svapna"),
    ("GIT_AUTHOR_EMAIL", "svapna@localhost.invalid"),
    ("GIT_COMMITTER_NAME", "svapna"),
    ("GIT_COMMITTER_EMAIL", "svapna@localhost.invalid"),
];

/// The only subcommands Checkout mode starts (G8).
const CHECKOUT_READS: [&str; 5] = [
    "cat-file",
    "grep",
    "rev-parse",
    "symbolic-ref",
    "for-each-ref",
];

/// Whether a checkout read sees the user's system and global config (G8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalConfig {
    /// Neither is read.
    Off,
    /// Both are read.
    On,
}

/// Whose repo a call is for, which decides its binary, guards and limits (G2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitMode {
    /// The harness's calls through [`super::run::Git`], unchanged.
    Clone,
    /// svapna's `memory.git`.
    Memory,
    /// Reads of a user's checkout.
    Checkout {
        /// Whether the user's system and global config apply.
        global_config: GlobalConfig,
    },
}

/// Why a guarded call gave no result (G10).
#[derive(Debug)]
pub enum GitError {
    /// git is missing or doesn't run.
    NotFound,
    /// git is older than [`MIN_GIT_VERSION`].
    TooOld,
    /// It hit its limit and was killed with its tree.
    TimedOut,
    /// The caller gave up; it was killed with its tree.
    Cancelled,
    /// It wrote past a cap and was killed with its tree.
    OutputTooLarge,
    /// git refused or failed.
    Exit {
        /// The exit code, when there is one.
        code: Option<i32>,
        /// The first 2,000 bytes of stderr.
        stderr_head: String,
    },
    /// A check on `memory.git` or on a checkout failed (G5, G6, G8).
    Guard {
        /// The check.
        check: GuardCheck,
        /// What check 3 found, when it could name it.
        found: Option<GuardFound>,
        /// Whether it failed only because Windows refused to open a file for now.
        is_unread: bool,
    },
    /// `memory.git`'s config is from a newer svapna and was left alone (G5 check 5).
    NewerFormat,
    /// `config` has to be rewritten, which needs the repo lock held exclusively: call [`GuardedGit::check_memory`] under it, then run again (G5 check 5).
    NeedsExclusive,
    /// Not a call this mode makes; nothing was started (Z11).
    NotAllowed,
    /// Any other I/O failure.
    Io(io::Error),
}

impl std::fmt::Display for GitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound => f.write_str("git could not be started"),
            Self::TooOld => f.write_str("git is too old"),
            Self::TimedOut => f.write_str("git timed out"),
            Self::Cancelled => f.write_str("cancelled"),
            Self::OutputTooLarge => f.write_str("git wrote too much"),
            Self::Exit { code, .. } => write!(f, "git failed with exit code {code:?}"),
            Self::Guard {
                check: GuardCheck::Local,
                ..
            } => f.write_str("the checkout's git data leads somewhere svapna doesn't follow"),
            Self::Guard { check, .. } => write!(f, "the memory repo failed check {check}"),
            Self::NewerFormat => f.write_str("the memory repo is from a newer svapna"),
            Self::NeedsExclusive => f.write_str("the memory repo's config needs a rewrite"),
            Self::NotAllowed => f.write_str("this git call is not allowed"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for GitError {}

impl From<Stopped> for GitError {
    fn from(stopped: Stopped) -> Self {
        match stopped {
            Stopped::NotStarted(e) if e.kind() == io::ErrorKind::NotFound => Self::NotFound,
            Stopped::NotStarted(e) => Self::Io(e),
            Stopped::TimedOut => Self::TimedOut,
            Stopped::Cancelled => Self::Cancelled,
            Stopped::TooLarge => Self::OutputTooLarge,
        }
    }
}

/// Proof that checks 1 and 3 passed at the start of an operation that holds the repo lock exclusively (G5).
#[derive(Debug)]
pub struct Operation(());

/// How the caller holds the repo lock (G5, W3).
#[derive(Debug, Clone, Copy)]
pub enum Access<'a> {
    /// Shared: every check runs, and a wrong `config` is reported, not rewritten.
    Shared,
    /// Exclusively, inside an operation begun with [`GuardedGit::begin`]: checks 1, 4 and 5 run.
    Exclusive(&'a Operation),
}

/// One guarded one-shot call.
#[derive(Debug)]
pub struct GuardedCall<'a> {
    args: Vec<OsString>,
    timeout: Duration,
    stdin: Option<Vec<u8>>,
    index: Option<&'a Path>,
    discards_stdout: bool,
    cancel: Option<&'a dyn Cancel>,
}

impl<'a> GuardedCall<'a> {
    /// A call with the 10-second read limit and stdin closed.
    pub fn new<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        Self {
            args: args.into_iter().map(|a| a.as_ref().to_owned()).collect(),
            timeout: READ_TIMEOUT,
            stdin: None,
            index: None,
            discards_stdout: false,
            cancel: None,
        }
    }

    /// Its time limit; Checkout mode never allows more than 10 seconds.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Fixed bytes for stdin, which is then closed.
    #[must_use]
    pub fn stdin(mut self, bytes: impl Into<Vec<u8>>) -> Self {
        self.stdin = Some(bytes.into());
        self
    }

    /// What it writes to stdout goes nowhere, however much that is, so the stdout cap doesn't apply (M1 H3).
    #[must_use]
    pub fn discard_stdout(mut self) -> Self {
        self.discards_stdout = true;
        self
    }

    /// The index file a Memory-mode call uses.
    #[must_use]
    pub fn index(mut self, index: &'a Path) -> Self {
        self.index = Some(index);
        self
    }

    /// Killed with its tree once `cancel` says so.
    #[must_use]
    pub fn cancel<C: Cancel>(mut self, cancel: Option<&'a C>) -> Self {
        self.cancel = cancel.map(|c| c as &dyn Cancel);
        self
    }

    fn stdout(&self) -> Stdio {
        if self.discards_stdout {
            Stdio::Null
        } else {
            Stdio::Piped
        }
    }
}

type Version = (u32, u32, u32);

/// The git in use, and each binary's version once it was read.
#[derive(Default)]
struct Located {
    path: Option<PathBuf>,
    version: Option<Version>,
    /// `None` inside when the inner binary doesn't run.
    inner_version: OnceLock<Option<Version>>,
}

/// The runner for the guarded modes; one instance holds its git's version (G9).
pub struct GuardedGit {
    located: Mutex<Located>,
    home: PathBuf,
    clock: Arc<dyn Clock>,
}

impl GuardedGit {
    /// `located` is git's path as [`crate::locate_git`] found it; `home` is svapna home's absolute path.
    #[must_use]
    pub fn new(located: Option<PathBuf>, home: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self {
            located: Mutex::new(Located {
                path: located,
                ..Located::default()
            }),
            home,
            clock,
        }
    }

    fn located(&self) -> MutexGuard<'_, Located> {
        self.located.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads git's version again at the next call, from the git at `path` when one is given (MR17).
    pub fn look_again(&self, path: Option<PathBuf>) {
        let mut located = self.located();
        *located = Located {
            path: path.or_else(|| located.path.take()),
            ..Located::default()
        };
    }

    /// The binary a mode starts, once its version has passed (G4, G9); Clone mode's own check stays with its callers.
    /// # Errors
    /// [`GitError::NotFound`] or [`GitError::TooOld`].
    pub fn binary(&self, mode: GitMode) -> Result<PathBuf, GitError> {
        let mut located = self.located();
        let path = located.path.clone().ok_or(GitError::NotFound)?;
        if mode == GitMode::Clone {
            return Ok(path);
        }
        if mode == GitMode::Memory
            && let Some(inner) = inner_binary(&path)
            && let Some(version) = *located
                .inner_version
                .get_or_init(|| self.version_of(&inner))
        {
            return new_enough(version).map(|()| inner);
        }
        let version = match located.version {
            Some(version) => version,
            None => *located
                .version
                .insert(self.version_of(&path).ok_or(GitError::NotFound)?),
        };
        new_enough(version).map(|()| path)
    }

    fn version_of(&self, exe: &Path) -> Option<Version> {
        let mut cmd = clean_command(exe);
        cmd.args(["--no-pager", "--version"])
            .current_dir(&self.home);
        common_env(&mut cmd);
        no_outside_config(&mut cmd);
        let out = run_capped(&mut cmd, None, Stdio::Piped, READ_TIMEOUT, None).ok()?;
        out.ok.then(|| parse_version(&out.text())).flatten()
    }

    /// Checks 1 and 3, at the start of an operation that holds the repo lock exclusively (G5).
    /// # Errors
    /// [`GitError::Guard`] with the check that failed.
    pub fn begin(&self) -> Result<Operation, GitError> {
        memory_guard::check_folders(&self.home)?;
        memory_guard::check_contents(&self.home)?;
        Ok(Operation(()))
    }

    /// G5's checks with no process started; with exclusive access, a wrong `config` is rewritten.
    /// # Errors
    /// [`GitError::Guard`], [`GitError::NewerFormat`], [`GitError::NeedsExclusive`], or the rewrite's I/O error.
    pub fn check_memory(&self, access: Access<'_>) -> Result<(), GitError> {
        self.guard(access).map(drop)
    }

    fn guard(&self, access: Access<'_>) -> Result<HeldConfig, GitError> {
        memory_guard::check_folders(&self.home)?;
        if matches!(access, Access::Shared) {
            memory_guard::check_contents(&self.home)?;
        }
        let repo = memory_git_dir(&self.home);
        memory_guard::check_head(&repo)?;
        memory_guard::hold_config(&repo, matches!(access, Access::Exclusive(_)))
    }

    /// Check 1 at start, when there may be no repo yet; says whether there is (K2).
    /// # Errors
    /// [`GitError::Guard`].
    pub fn check_start(&self) -> Result<bool, GitError> {
        memory_guard::check_folders_or_no_repo(&self.home)
    }

    /// Makes a memory repo in the empty folder `repo`, from the empty folder `template` (L5).
    /// # Errors
    /// A [`GitError`]; a template that isn't an empty folder starts nothing.
    pub fn init_memory(&self, repo: &Path, template: &Path) -> Result<(), GitError> {
        let exe = self.binary(GitMode::Memory)?;
        self.check_start()?;
        memory_guard::check_template(template)?;
        let mut cmd = self.memory_command(&exe, repo)?;
        let mut from = OsString::from("--template=");
        from.push(template);
        cmd.args(["init", "--quiet", "--bare", "--object-format=sha256"])
            .arg(from);
        finished(run_capped(
            &mut cmd,
            None,
            Stdio::Piped,
            WRITE_TIMEOUT,
            None,
        ))?;
        memory_guard::write_own_files(repo)
    }

    /// As [`GuardedGit::memory`], on a repo from [`GuardedGit::init_memory`] that isn't in its place yet (K4).
    /// # Errors
    /// As for [`GuardedGit::memory`].
    pub fn new_memory(&self, repo: &Path, call: GuardedCall<'_>) -> Result<Out, GitError> {
        let exe = self.binary(GitMode::Memory)?;
        self.check_start()?;
        memory_guard::check_head(repo)?;
        let config = memory_guard::hold_config(repo, true)?;
        self.run_memory(&exe, repo, config, call)
    }

    /// Runs one call on `memory.git` (G4 to G6).
    /// # Errors
    /// A [`GitError`]; a non-zero exit is one too.
    pub fn memory(&self, access: Access<'_>, call: GuardedCall<'_>) -> Result<Out, GitError> {
        let exe = self.binary(GitMode::Memory)?;
        let config = self.guard(access)?;
        self.run_memory(&exe, &memory_git_dir(&self.home), config, call)
    }

    fn run_memory(
        &self,
        exe: &Path,
        repo: &Path,
        config: HeldConfig,
        call: GuardedCall<'_>,
    ) -> Result<Out, GitError> {
        let mut cmd = self.memory_command(exe, repo)?;
        cmd.args(&call.args);
        if let Some(index) = call.index {
            cmd.env("GIT_INDEX_FILE", index);
        }
        let stdout = call.stdout();
        let ran = run_capped(&mut cmd, call.stdin, stdout, call.timeout, call.cancel);
        config.release()?;
        finished(ran)
    }

    /// Starts a long-lived reader of `memory.git`'s objects (G7).
    /// # Errors
    /// A [`GitError`] when a check fails or git can't be started.
    pub fn session(&self, access: Access<'_>, kind: SessionKind) -> Result<Session, GitError> {
        let exe = self.binary(GitMode::Memory)?;
        let config = self.guard(access)?;
        let mut cmd = self.memory_command(&exe, &memory_git_dir(&self.home))?;
        cmd.args(["cat-file", kind.argument()]);
        Session::start(&mut cmd, config)
    }

    fn memory_command(&self, exe: &Path, repo: &Path) -> Result<JobCommand, GitError> {
        let work_dir = memory_tmp_dir(&self.home);
        if !work_dir.is_dir() {
            return Err(GitError::Io(io::Error::other(
                "the memory repo's temporary folder is missing",
            )));
        }
        let mut cmd = clean_command(exe);
        cmd.arg("--no-pager");
        let shared = checkout_guard::OVERRIDES
            .into_iter()
            .filter(|pair| !NOT_IN_MEMORY.iter().any(|key| pair.starts_with(key)));
        for pair in shared.chain(MEMORY_OVERRIDES) {
            cmd.arg("-c").arg(pair);
        }
        cmd.arg(git_dir_arg(repo))
            .current_dir(work_dir)
            .envs(checkout_guard::ENV)
            .envs(IDENTITY);
        common_env(&mut cmd);
        no_outside_config(&mut cmd);
        let seconds = self
            .clock
            .now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let date = format!("@{seconds} +0000");
        cmd.env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date);
        Ok(cmd)
    }

    /// Runs one read of the repo at `git_dir`, a user's checkout (G8).
    /// # Errors
    /// A [`GitError`]; a non-zero exit is one too, and any call but G8's reads is [`GitError::NotAllowed`].
    pub fn checkout(
        &self,
        git_dir: &Path,
        global_config: GlobalConfig,
        call: GuardedCall<'_>,
    ) -> Result<Out, GitError> {
        let Some((subcommand, rest)) = call
            .args
            .split_first()
            .filter(|(s, _)| CHECKOUT_READS.iter().any(|read| s.as_os_str() == *read))
        else {
            return Err(GitError::NotAllowed);
        };
        let mut cmd = self.checkout_command(git_dir, global_config, &local_data::CHECKOUT_KEYS)?;
        cmd.arg(subcommand);
        if subcommand == "grep" {
            cmd.args(["--no-recurse-submodules", "--no-textconv"]);
        }
        cmd.args(rest);
        let limit = call.timeout.min(READ_TIMEOUT);
        let stdout = call.stdout();
        run_guarded(&mut cmd, call.stdin, stdout, limit, call.cancel)
    }

    /// Git with every guard of Checkout mode and without a subcommand, once the repo's data is known to be local (G8).
    pub(super) fn checkout_command(
        &self,
        git_dir: &Path,
        global_config: GlobalConfig,
        path_keys: &[&str],
    ) -> Result<JobCommand, GitError> {
        let run_in = git_empty_dir(&self.home);
        let given = local_data::for_git(git_dir)
            .filter(|_| local_data::is_local(git_dir, &run_in, path_keys));
        let Some(given) = given else {
            local_data::log_stop();
            return Err(GitError::Guard {
                check: GuardCheck::Local,
                found: None,
                is_unread: false,
            });
        };
        let exe = self.binary(GitMode::Checkout { global_config })?;
        let mut cmd = clean_command(&exe);
        checkout_guard::apply(&mut cmd, false);
        cmd.arg(git_dir_arg(&given))
            .current_dir(self.empty_folder().map_err(GitError::Io)?);
        common_env(&mut cmd);
        if global_config == GlobalConfig::Off {
            no_outside_config(&mut cmd);
        }
        Ok(cmd)
    }

    /// The empty folder checkout reads run in, made when missing (G8).
    fn empty_folder(&self) -> io::Result<PathBuf> {
        let dir = git_empty_dir(&self.home);
        std::fs::create_dir_all(&dir)?;
        let info = fsinfo::entry_info(&dir)?;
        let empty = info.is_directory()
            && !info.is_reparse_point()
            && std::fs::read_dir(&dir)?.next().is_none();
        if empty {
            Ok(dir)
        } else {
            Err(io::Error::other(
                "svapna's empty folder for git is not empty",
            ))
        }
    }
}

/// Git for Windows' own binary beside the `cmd\git.exe` launcher, which starts in half the time (G4, perf Z7.5).
pub(super) fn inner_binary(located: &Path) -> Option<PathBuf> {
    let cmd = located.parent()?;
    let launcher = located.file_name()?.eq_ignore_ascii_case("git.exe")
        && cmd.file_name()?.eq_ignore_ascii_case("cmd");
    let install = cmd.parent().filter(|_| launcher)?;
    ["ucrt64", "mingw64"]
        .map(|system| install.join(system).join("bin").join("git.exe"))
        .into_iter()
        .find(|inner| inner.is_file())
}

fn new_enough(version: Version) -> Result<(), GitError> {
    if version >= MIN_GIT_VERSION {
        Ok(())
    } else {
        Err(GitError::TooOld)
    }
}

fn git_dir_arg(git_dir: &Path) -> OsString {
    let mut arg = OsString::from("--git-dir=");
    arg.push(git_dir);
    arg
}

/// G3's variables for both guarded modes, with git's messages in English.
fn common_env(cmd: &mut JobCommand) {
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .env("LC_ALL", "C")
        .env_remove("LANGUAGE");
}

/// No system or global config or attributes (G4).
fn no_outside_config(cmd: &mut JobCommand) {
    cmd.env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .env("GIT_ATTR_NOSYSTEM", "1");
}

/// Runs a guarded command within G3's caps, with stdin closed unless there are bytes for it.
fn run_capped(
    cmd: &mut JobCommand,
    stdin: Option<Vec<u8>>,
    stdout: Stdio,
    timeout: Duration,
    cancel: Option<&dyn Cancel>,
) -> Result<Out, Stopped> {
    cmd.stdin(Stdio::Null).stdout(stdout);
    let caps = Some(Caps {
        stdout: STDOUT_CAP,
        stderr: STDERR_CAP,
    });
    run_to_end(
        cmd,
        stdin,
        &Limits {
            timeout,
            cancel,
            caps,
        },
    )
}

/// As [`run_capped`]; a non-zero exit is an error too.
pub(super) fn run_guarded(
    cmd: &mut JobCommand,
    stdin: Option<Vec<u8>>,
    stdout: Stdio,
    timeout: Duration,
    cancel: Option<&dyn Cancel>,
) -> Result<Out, GitError> {
    finished(run_capped(cmd, stdin, stdout, timeout, cancel))
}

fn finished(ran: Result<Out, Stopped>) -> Result<Out, GitError> {
    let mut out = ran?;
    if out.ok {
        return Ok(out);
    }
    let mut end = out.stderr.len().min(STDERR_HEAD);
    while !out.stderr.is_char_boundary(end) {
        end -= 1;
    }
    out.stderr.truncate(end);
    Err(GitError::Exit {
        code: out.code,
        stderr_head: out.stderr,
    })
}
