//! Tool servers that are programs on this PC (V2.6 MCP2 P1 to P9): found by full path, started inside the agent job and a job of their own, and ended with everything they started.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Read as _};
use std::path::{Component, Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use svapna_protocol::Secret;
use svapna_winsys::command::{JobChild, JobCommand, Stdio};
use svapna_winsys::job::KillOnCloseJob;
use tokio::time::Instant;

use crate::fault::Fault;
use crate::server::sha256_hex;

/// The endings a program is looked up with, in this order (P1).
const ENDINGS: [&str; 4] = ["exe", "com", "cmd", "bat"];
/// Keeps `cmd.exe` and `CreateProcessW` from looking in the start folder, which belongs to the repo (P3).
const NOT_FROM_THE_FOLDER: &str = "NoDefaultCurrentDirectoryInExePath";
/// How long a program may take to leave after its input is closed (P7).
const LEAVE: Duration = Duration::from_secs(3);
/// How long an ended job may take to be empty (P7).
const EMPTY: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);
/// How long a broken connection waits for the program's exit code.
const EXIT_CODE: Duration = Duration::from_millis(500);
/// The end of the error output that is kept, in bytes: 4,000 characters of any script, and the longest value that may have to be blanked out before them.
const TAIL_BYTES: usize = 96 * 1024;

/// A future the caller gives, as the gate does.
pub type Answer<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// A file of the chat's copy that a start command names (P5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedFile {
    /// Its full path.
    pub path: PathBuf,
    /// The SHA-256 of its content.
    pub sha256: String,
}

/// Whether the files a command names are those of the chat's starting copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartFiles {
    /// All of them are.
    Same,
    /// One differs or is new, and may be started all the same.
    Changed,
}

/// Asked before each start with the files the command names; an error stops the start (P5).
pub type StartGate = Arc<dyn Fn(Vec<NamedFile>) -> Answer<Result<StartFiles, Fault>> + Send + Sync>;

/// Where a chat's programs run (P4).
#[derive(Clone)]
pub struct ProgramPlace {
    /// The root of the chat's own copy of the project.
    pub copy: PathBuf,
    /// The chat's start folder in it.
    pub folder: PathBuf,
    /// The environment an agent command gets in this chat.
    pub env: Vec<(OsString, OsString)>,
    /// The daemon's agent job.
    pub agent_job: Arc<dyn AsRef<KillOnCloseJob> + Send + Sync>,
    /// Asked before each start.
    pub gate: StartGate,
}

impl fmt::Debug for ProgramPlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProgramPlace")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

/// What to start; `Debug` shows no value.
#[derive(Debug, Clone)]
pub(crate) struct Command {
    pub(crate) name: String,
    pub(crate) args: Vec<Secret>,
    pub(crate) env: Vec<(String, Secret)>,
}

/// A running program.
#[derive(Debug)]
pub(crate) struct Program {
    child: Mutex<JobChild>,
    job: KillOnCloseJob,
    tail: Arc<Mutex<Vec<u8>>>,
}

/// The program's input and output, for the connection.
pub(crate) type Pipes = (tokio::fs::File, tokio::fs::File);

fn same_name(a: &OsStr, b: &str) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(b)
}

/// The chat's environment with the server's own values, which win; no folder of the repo is searched (P3).
fn environment(place: &ProgramPlace, own: &[(String, Secret)]) -> Vec<(OsString, OsString)> {
    let mut vars = place.env.clone();
    let mut set = |name: &str, value: OsString| {
        vars.retain(|(given, _)| !same_name(given, name));
        vars.push((name.into(), value));
    };
    for (name, value) in own {
        set(name, value.expose().into());
    }
    set(NOT_FROM_THE_FOLDER, "1".into());
    for (name, value) in &mut vars {
        if same_name(name, "PATH") {
            let full = std::env::split_paths(value).filter(|dir| dir.is_absolute());
            if let Ok(full) = std::env::join_paths(full) {
                *value = full;
            }
        }
    }
    vars
}

fn with_endings(base: &Path) -> Option<PathBuf> {
    let ending = base.extension().map(|e| e.to_string_lossy().to_lowercase());
    if ending.is_some_and(|ending| ENDINGS.contains(&ending.as_str())) {
        return base.is_file().then(|| base.to_owned());
    }
    ENDINGS.iter().find_map(|ending| {
        let mut name = base.as_os_str().to_owned();
        name.push(".");
        name.push(ending);
        Some(PathBuf::from(name)).filter(|path| path.is_file())
    })
}

/// The program a command names, by full path (P1).
fn find(command: &str, folder: &Path, vars: &[(OsString, OsString)]) -> Option<PathBuf> {
    if command.contains(['/', '\\']) {
        return with_endings(&folder.join(command.replace('/', "\\")));
    }
    let path = vars.iter().find(|(name, _)| same_name(name, "PATH"))?;
    std::env::split_paths(&path.1).find_map(|dir| with_endings(&dir.join(command)))
}

/// `path` without `.` and `..`, without asking the disk.
fn plain(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

/// The files of the copy that a command names: whole arguments, and what follows their first `=` (P5).
fn named_files(command: &Command, program: &Path, place: &ProgramPlace) -> Vec<NamedFile> {
    let mut paths = vec![program.to_owned()];
    for arg in &command.args {
        let arg = arg.expose();
        let after = arg.split_once('=').map(|(_, after)| after);
        for text in [Some(arg), after].into_iter().flatten() {
            if !text.is_empty() && !text.contains(['\n', '\0']) {
                paths.push(place.folder.join(text.replace('/', "\\")));
            }
        }
    }
    let copy = plain(&place.copy);
    let mut files: Vec<NamedFile> = Vec::new();
    for path in paths {
        let path = plain(&path);
        if !is_below(&path, &copy) || files.iter().any(|f| f.path == path) {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&path) {
            let sha256 = sha256_hex(&bytes);
            files.push(NamedFile { path, sha256 });
        }
    }
    files
}

/// Whether `path` lies below `folder`, by Windows' rule that case doesn't matter.
fn is_below(path: &Path, folder: &Path) -> bool {
    let mut parts = path.components();
    folder.components().all(|part| {
        parts.next().is_some_and(|own| {
            own.as_os_str().to_string_lossy().to_lowercase()
                == part.as_os_str().to_string_lossy().to_lowercase()
        })
    })
}

/// A program that was found and may start.
#[derive(Clone)]
pub(crate) struct Admitted {
    command: Command,
    program: PathBuf,
    named: Vec<NamedFile>,
    place: ProgramPlace,
    vars: Vec<(OsString, OsString)>,
}

impl Admitted {
    /// Finds the program and asks the gate, which may wait for the user.
    pub(crate) async fn new(command: Command, place: &ProgramPlace) -> Result<Self, Fault> {
        let vars = environment(place, &command.env);
        let program =
            find(&command.name, &place.folder, &vars).ok_or_else(|| Fault::NotInstalled {
                command: command.name.clone(),
            })?;
        let named = named_files(&command, &program, place);
        if !named.is_empty() {
            (place.gate)(named.clone()).await?;
        }
        Ok(Self {
            command,
            program,
            named,
            place: place.clone(),
            vars,
        })
    }
}

impl Program {
    pub(crate) async fn start(admitted: Admitted) -> Result<(Self, Pipes), Fault> {
        let Admitted {
            command,
            program,
            named,
            place,
            vars,
        } = admitted;
        tokio::task::spawn_blocking(move || {
            // The gate may have waited for minutes; what starts is what was shown.
            if named_files(&command, &program, &place) != named {
                return Err(Fault::ChangedWhileWaiting);
            }
            Self::launch(&command, &program, &place, vars)
        })
        .await
        .map_err(|_| no_start())?
    }

    fn launch(
        command: &Command,
        program: &Path,
        place: &ProgramPlace,
        vars: Vec<(OsString, OsString)>,
    ) -> Result<(Self, Pipes), Fault> {
        let job = KillOnCloseJob::new().map_err(|_| no_start())?;
        let mut start = JobCommand::new(program);
        start
            .allow_batch()
            .args(command.args.iter().map(Secret::expose))
            .exact_env(vars)
            .current_dir(&place.folder)
            .stdin(Stdio::Piped)
            .stdout(Stdio::Piped)
            .stderr(Stdio::Piped);
        let agent_job: &KillOnCloseJob = (*place.agent_job).as_ref();
        let mut child = start.start_in(&[agent_job, &job]).map_err(|e| {
            tracing::info!(error = %e, "a tool program could not be started");
            if e.kind() == io::ErrorKind::InvalidInput {
                Fault::UnsafeArgument
            } else if e
                .raw_os_error()
                .is_some_and(|code| NO_PROGRAM.contains(&code))
            {
                Fault::NotInstalled {
                    command: command.name.clone(),
                }
            } else {
                no_start()
            }
        })?;
        let (Some(input), Some(output), Some(mut errors)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(no_start());
        };
        let tail = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&tail);
        std::thread::spawn(move || {
            let mut chunk = vec![0; 64 * 1024];
            while let Ok(read @ 1..) = errors.read(&mut chunk) {
                let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                kept.extend_from_slice(&chunk[..read]);
                let over = kept.len().saturating_sub(TAIL_BYTES);
                kept.drain(..over);
            }
        });
        let pipes = (
            tokio::fs::File::from_std(input),
            tokio::fs::File::from_std(output),
        );
        let program = Self {
            child: Mutex::new(child),
            job,
            tail,
        };
        Ok((program, pipes))
    }

    fn exit_code(&self) -> Option<i32> {
        let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
        child.try_wait().ok()?.and_then(|status| status.code())
    }

    /// How the program ended with the raw end of its error output, if it has or does so in the next moment.
    pub(crate) async fn ended(&self) -> Option<(i32, String)> {
        let until = Instant::now() + EXIT_CODE;
        loop {
            if let Some(code) = self.exit_code() {
                // The last lines may still be on their way from the pipe.
                tokio::time::sleep(POLL).await;
                return Some((code, self.last_words()));
            }
            if Instant::now() >= until {
                return None;
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// The end of its error output as it came.
    fn last_words(&self) -> String {
        let tail = self.tail.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&tail).into_owned()
    }

    /// Whether nothing of the program is left: a job counts a process out a moment before it is gone, so those of `seen` are looked at too.
    fn is_empty(&self, seen: &mut HashSet<u32>) -> bool {
        seen.extend(self.job.process_ids().unwrap_or_default());
        self.job.active_processes().is_ok_and(|n| n == 0)
            && !seen
                .iter()
                .any(|pid| matches!(self.job.contains_live_process(*pid), Ok(true)))
    }

    async fn empty_within(&self, time: Duration, seen: &mut HashSet<u32>) -> bool {
        let until = Instant::now() + time;
        while !self.is_empty(seen) {
            if Instant::now() >= until {
                return false;
            }
            tokio::time::sleep(POLL).await;
        }
        true
    }

    /// Ends the program with everything it started; its input has to be closed before (P7).
    pub(crate) async fn end(&self, may_leave: bool) {
        let mut seen = HashSet::new();
        let leave = if may_leave { LEAVE } else { Duration::ZERO };
        if self.empty_within(leave, &mut seen).await {
            return;
        }
        let _ = self.job.terminate();
        if !self.empty_within(EMPTY, &mut seen).await {
            tracing::warn!("a tool program's job was not empty after it was ended");
        }
    }
}

/// `ERROR_BAD_EXE_FORMAT` and `ERROR_EXE_MACHINE_TYPE_MISMATCH`: the file isn't a program for this PC.
const NO_PROGRAM: [i32; 2] = [193, 216];

const fn no_start() -> Fault {
    Fault::StartFailed {
        code: None,
        text: String::new(),
    }
}
