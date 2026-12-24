//! Finding the shell (B1 to B3): Git Bash through Git for Windows' registry keys or `git --exec-path`, never PATH; Windows PowerShell otherwise.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use svapna_policy::{EnvVars, MountTable, ShellKind};
use svapna_store::git::{GIT_FOR_WINDOWS_KEY, GIT_FOR_WINDOWS_VALUE, GitLocatorInputs, locate_git};
use svapna_winsys::command::{JobCommand, Stdio};
use svapna_winsys::job::{Waited, spawn_in_job, wait_for_exit};
use svapna_winsys::registry::{RegistryHive, read_string};

use super::mounts::{Mounts, read_mounts};

/// How long `git --exec-path` may take (P1.2 S27's git timeout).
const EXEC_PATH_TIMEOUT: Duration = svapna_store::git::GIT_TIMEOUT;

/// Everything the shell search reads from the system (B1 to B3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellLocatorInputs {
    /// `InstallPath` under `HKEY_LOCAL_MACHINE\SOFTWARE\GitForWindows`.
    pub machine_install_path: Option<OsString>,
    /// `InstallPath` under `HKEY_CURRENT_USER\SOFTWARE\GitForWindows`.
    pub user_install_path: Option<OsString>,
    /// What `git --exec-path` printed; `None` when git is missing or the call failed.
    pub git_exec_path: Option<OsString>,
    /// The system's Windows folder, from the Windows API (B2).
    pub system_root: Option<PathBuf>,
    /// The daemon's environment, which the child inherits (E1).
    pub environment: Vec<(OsString, OsString)>,
}

impl ShellLocatorInputs {
    /// Reads the registry, the Windows folder and environment, and runs `git --exec-path` (git found as P1.2 S27 does) only when no registry install is accepted; anything unreadable counts as absent.
    #[must_use]
    pub fn from_system() -> Self {
        let reg = |hive| {
            read_string(hive, GIT_FOR_WINDOWS_KEY, GIT_FOR_WINDOWS_VALUE)
                .ok()
                .flatten()
        };
        Self::detect(
            reg(RegistryHive::LocalMachine),
            reg(RegistryHive::CurrentUser),
            || locate_git(&GitLocatorInputs::from_system()),
        )
    }

    /// [`Self::from_system`] with the registry values given and `find_git` called only when neither is an accepted install.
    #[must_use]
    pub fn detect(
        machine_install_path: Option<OsString>,
        user_install_path: Option<OsString>,
        find_git: impl FnOnce() -> Option<PathBuf>,
    ) -> Self {
        let mut inputs = Self {
            machine_install_path,
            user_install_path,
            git_exec_path: None,
            system_root: svapna_winsys::folders::system_windows_dir().ok(),
            environment: std::env::vars_os().collect(),
        };
        if git_bash_install(&inputs).is_none() {
            inputs.git_exec_path = find_git().and_then(|git| exec_path(&git));
        }
        inputs
    }
}

/// Git for Windows' builds in the order svapna looks for their folders: x64 since 2.56, x64 before it, ARM64 (B1, E1).
const MSYSTEMS: [&str; 3] = ["UCRT64", "MINGW64", "CLANGARM64"];

/// A Git for Windows install, which svapna starts bash from directly through `usr\bin\env.exe` (X2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitBash {
    /// The install folder.
    pub install: PathBuf,
    /// The `MSYSTEM` Git's own `bin\bash.exe` launcher sets, one of `MSYSTEMS` (E1).
    pub msystem: String,
}

impl GitBash {
    /// `<install>\<MSYSTEM in lower case>\bin`, first on the launcher's `PATH`.
    #[must_use]
    pub fn native_bin(&self) -> PathBuf {
        self.install
            .join(self.msystem.to_ascii_lowercase())
            .join("bin")
    }

    /// `<install>\usr\bin`, where git's Unix tools live.
    #[must_use]
    pub fn usr_bin(&self) -> PathBuf {
        self.install.join("usr").join("bin")
    }
}

/// The shell commands run in, found once at daemon start and again when a chat's workspace becomes ready (B3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell {
    /// Git Bash or the PowerShell fallback (B2).
    pub kind: ShellKind,
    /// The executable started: `<install>\usr\bin\env.exe`, which runs bash, or `powershell.exe` under the system's Windows folder.
    pub path: PathBuf,
    /// The Git for Windows install under Git Bash; `None` under PowerShell.
    pub git_bash: Option<GitBash>,
    /// Git Bash's mount table (P2.1 I3); `None` under PowerShell.
    pub mounts: Option<Mounts>,
    /// `HOME` and `USERPROFILE` as the shell will see them (P2.1 I4); `None` where they can't be known.
    pub env: EnvVars,
}

impl Shell {
    /// Searches the live system (B1, B2).
    #[must_use]
    pub fn detect() -> Self {
        Self::locate(&ShellLocatorInputs::from_system())
    }

    /// Searches with the given inputs (B1, B2); only the candidate `bash.exe` files and Git for Windows' `etc\fstab` are read from disk.
    #[must_use]
    pub fn locate(inputs: &ShellLocatorInputs) -> Self {
        let vars = inputs.environment.as_slice();
        if let Some(install) = git_bash_install(inputs) {
            let path = env_exe(&install);
            let mounts = read_mounts(&install);
            let msystem = MSYSTEMS
                .into_iter()
                .find(|name| install.join(name.to_ascii_lowercase()).is_dir())
                .unwrap_or("MINGW64");
            return Self {
                kind: ShellKind::Bash,
                path,
                git_bash: Some(GitBash {
                    install,
                    msystem: msystem.to_owned(),
                }),
                mounts: Some(mounts),
                env: EnvVars {
                    home: launcher_home(vars).map(lossy),
                    user_profile: lookup(vars, "USERPROFILE").map(lossy),
                },
            };
        }
        let path = inputs
            .system_root
            .as_ref()
            .map_or_else(PathBuf::new, |root| {
                root.join("System32")
                    .join("WindowsPowerShell")
                    .join("v1.0")
                    .join("powershell.exe")
            });
        Self {
            kind: ShellKind::Powershell,
            path,
            git_bash: None,
            mounts: None,
            env: EnvVars {
                home: lookup(vars, "HOME").map(lossy),
                user_profile: lookup(vars, "USERPROFILE").map(lossy),
            },
        }
    }

    /// The mount table in P2.1's form (I3); `None` under PowerShell.
    #[must_use]
    pub fn policy_mounts(&self) -> Option<MountTable> {
        self.mounts.as_ref().map(Mounts::policy)
    }
}

/// The Git for Windows install folder whose `usr\bin\env.exe` and `usr\bin\bash.exe` are regular files, in B1's order.
#[must_use]
pub fn git_bash_install(inputs: &ShellLocatorInputs) -> Option<PathBuf> {
    let from_registry = [&inputs.machine_install_path, &inputs.user_install_path]
        .into_iter()
        .flatten()
        .map(PathBuf::from);
    let from_git = inputs
        .git_exec_path
        .as_deref()
        .and_then(install_from_exec_path);
    from_registry.chain(from_git).find(|install| {
        install.is_absolute()
            && is_regular_file(&env_exe(install))
            && is_regular_file(&install.join("usr").join("bin").join("bash.exe"))
    })
}

/// `<install>\usr\bin\env.exe`, the MSYS2 program svapna starts bash through (X2).
fn env_exe(install: &Path) -> PathBuf {
    install.join("usr").join("bin").join("env.exe")
}

fn is_regular_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
}

/// The folder three levels above `<install>/<one of MSYSTEMS>/libexec/git-core`.
fn install_from_exec_path(printed: &OsStr) -> Option<PathBuf> {
    let text = printed.to_string_lossy();
    let path = PathBuf::from(text.trim().replace('/', "\\"));
    let names: Vec<String> = path
        .components()
        .rev()
        .take(3)
        .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
        .collect();
    let [core, libexec, arch] = names.as_slice() else {
        return None;
    };
    let known = MSYSTEMS.iter().any(|name| name.eq_ignore_ascii_case(arch));
    let shaped = core == "git-core" && libexec == "libexec" && known;
    if !shaped {
        return None;
    }
    let install = path.parent()?.parent()?.parent()?;
    install.is_absolute().then(|| install.to_path_buf())
}

/// Runs `git --exec-path` in a kill-on-close job of its own, never the agent job (J5).
fn exec_path(git: &Path) -> Option<OsString> {
    let mut cmd = JobCommand::new(git);
    cmd.arg("--exec-path")
        .stdin(Stdio::Null)
        .stdout(Stdio::Piped)
        .stderr(Stdio::Null);
    let (mut child, job) = spawn_in_job(&cmd).ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = std::io::Read::read_to_end(&mut stdout, &mut buf);
        buf
    });
    let deadline = Instant::now() + EXEC_PATH_TIMEOUT;
    let status = match wait_for_exit(&child, deadline, || false) {
        Ok(Waited::Exited(status)) => Some(status),
        Ok(Waited::TimedOut | Waited::Cancelled) | Err(_) => None,
    };
    if status.is_none() {
        let _ = job.terminate();
        let _ = child.wait();
    }
    drop(job);
    let out = reader.join().ok()?;
    if !status?.success() {
        return None;
    }
    let text = String::from_utf8(out).ok()?;
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| OsString::from(line))
}

/// A variable's value, its name compared case-insensitively as Windows does.
pub(crate) fn lookup<'a>(vars: &'a [(OsString, OsString)], name: &str) -> Option<&'a OsStr> {
    vars.iter()
        .find(|(k, _)| k.to_string_lossy().eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_os_str())
}

fn lossy(s: impl AsRef<OsStr>) -> String {
    s.as_ref().to_string_lossy().into_owned()
}

/// `HOME` as Git Bash's launcher leaves it: as set, else `HOMEDRIVE` plus `HOMEPATH` when that is a folder, else `USERPROFILE`.
pub(crate) fn launcher_home(vars: &[(OsString, OsString)]) -> Option<OsString> {
    if let Some(home) = lookup(vars, "HOME").filter(|h| !h.is_empty()) {
        return Some(home.to_owned());
    }
    if let (Some(drive), Some(path)) = (lookup(vars, "HOMEDRIVE"), lookup(vars, "HOMEPATH")) {
        let mut joined = drive.to_owned();
        joined.push(path);
        if !path.is_empty() && Path::new(&joined).is_dir() {
            return Some(joined);
        }
    }
    lookup(vars, "USERPROFILE")
        .filter(|p| !p.is_empty())
        .map(OsStr::to_owned)
}
