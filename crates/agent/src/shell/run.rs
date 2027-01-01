//! Running one command (X1, X5 to X11, J1 to J4, T1, T2, K1, R1, R2).

use std::ffi::OsString;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use svapna_policy::ShellKind;
use svapna_protocol::{GateOutput, Secret};
use svapna_winsys::job::KillOnCloseJob;
use svapna_winsys::launch::{Launch, launch, process_exe_names};

use super::cmdline::{CommandRefusal, check_command, command_line};
use super::env::{ChildEnv, HeldKeys, add_git_bash, child_env};
use super::find::Shell;
use super::output::{Copies, NO_OUTPUT, OutputSink, redact_all};
use crate::tools::Stop;
use crate::tools::text::thousands;

/// How often the run checks for exit, Stop and its deadline (K1: Stop acts within one second).
const POLL: Duration = Duration::from_millis(50);
/// How long a process still in the job when the shell exits may take to leave by itself before it counts as left running (X11).
const LEFTOVER_GRACE: Duration = Duration::from_millis(250);
/// How long a terminated job must stay empty, so a process its dying parent was still starting is caught and terminated too (X11).
const SETTLE: Duration = Duration::from_millis(100);
/// How long the run waits for a terminated job to empty, and then for the pipe to close (X11).
const CLEANUP: Duration = Duration::from_secs(5);
/// Each read from the output pipe (O5).
const READ_CHUNK: usize = 64 * 1024;
/// Chunks queued between the reader thread and the run (O5).
const QUEUED_CHUNKS: usize = 8;
/// The longest command shown in a display line (R1).
const DISPLAY_CHARS: usize = 60;

/// The result text of a stopped command (K1, P1.5 S2).
pub const INTERRUPTED: &str = crate::tools::INTERRUPTED;

/// Why a command is not run when the keychain can't be read (E2).
pub const KEYS_UNREADABLE: &str = "not run: svapna couldn't read the keys it holds, so it can't make sure they stay out of the command's environment";

/// The note for output that was not valid UTF-8 (O1).
pub const LOSSY_NOTE: &str = "(some output was not valid UTF-8; those bytes are shown as \u{FFFD})";

/// The note for a command that left processes running (X11).
pub const LEFTOVERS_NOTE: &str = "(processes the command left running were stopped)";

/// The daemon-wide agent job (J2): every command's shell and everything it starts is inside it.
#[derive(Debug)]
pub struct AgentJob(KillOnCloseJob);

/// For the programs of outside tools, which start inside it too (V2.6 MCP2 P2).
impl AsRef<KillOnCloseJob> for AgentJob {
    fn as_ref(&self) -> &KillOnCloseJob {
        &self.0
    }
}

impl AgentJob {
    /// Creates the job; the daemon holds it for its whole life, so its processes die with the daemon (J3).
    /// # Errors
    /// Fails if Windows can't create the job.
    pub fn new() -> io::Result<Self> {
        KillOnCloseJob::new().map(Self)
    }

    /// Whether process `pid` is an agent process: inside the agent job, nested command jobs included (J2).
    /// # Errors
    /// Fails if the process can't be opened, for example because it has exited.
    pub fn contains(&self, pid: u32) -> io::Result<bool> {
        self.0.contains_process(pid)
    }

    /// Whether the live process `pid` is an agent process; one that has exited is an error (P2.4 C1).
    /// # Errors
    /// Fails if the process can't be opened, has exited, or the job can't be queried.
    pub fn contains_live(&self, pid: u32) -> io::Result<bool> {
        self.0.contains_live_process(pid)
    }
}

/// The command's time limit inputs (T1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeout {
    /// The model's request, in seconds; `None` for the default.
    pub requested_seconds: Option<u64>,
    /// `shell.timeout_seconds`.
    pub default_seconds: u32,
    /// `shell.max_timeout_seconds`.
    pub max_seconds: u32,
}

impl Timeout {
    /// The limit in seconds, at least 1 and at most the maximum, and whether a request above the maximum was cut (T1).
    #[must_use]
    pub fn effective(&self) -> (u64, bool) {
        let max = u64::from(self.max_seconds.max(1));
        match self.requested_seconds {
            Some(r) if r > max => (max, true),
            Some(r) => (r.max(1), false),
            None => (u64::from(self.default_seconds).clamp(1, max), false),
        }
    }
}

/// A3 G1's variables, added after E2's removals: an empty `credential.helper` resets git's helper list.
pub const GIT_LOGIN_OFF: [(&str, &str); 3] = [
    ("GIT_CONFIG_COUNT", "1"),
    ("GIT_CONFIG_KEY_0", "credential.helper"),
    ("GIT_CONFIG_VALUE_0", ""),
];

/// One command to run (X1).
#[derive(Clone, Copy)]
pub struct RunRequest<'a> {
    /// The exact text the permission engine judged (N7).
    pub command: &'a str,
    /// The shell found at daemon start or when the workspace became ready (B3).
    pub shell: &'a Shell,
    /// The chat's clone root.
    pub workspace: &'a Path,
    /// The chat's start folder (P2.2 T3): relative to the workspace, `/`-separated, empty for its root.
    pub start_folder: &'a str,
    /// The time limit inputs.
    pub timeout: Timeout,
    /// The keys svapna holds (E2).
    pub held_keys: HeldKeys<'a>,
    /// The daemon's agent job (J2).
    pub agent_job: &'a AgentJob,
    /// The chat's Stop signal (P1.5 S2).
    pub stop: Stop<'a>,
    /// A3 G1: the command runs with git's credential helper list reset.
    pub git_login_off: bool,
    /// Values to redact besides those: the keys of outside tools, which the command may have in its environment (V2.6 MCP3 S3).
    pub also_hidden: &'a [Secret],
}

impl std::fmt::Debug for RunRequest<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunRequest")
            .field("command", &self.command)
            .field("shell", &self.shell)
            .field("workspace", &self.workspace)
            .field("start_folder", &self.start_folder)
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

/// What a command produced (R1).
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "R1 and O3 name each flag the result and its log record carry"
)]
pub struct ShellRun {
    /// `ok` for exit code 0; anything else, a timeout, a stop or a refusal is an `error` (R1).
    pub ok: bool,
    /// The model's copy (O2), its status line and notes.
    pub model_text: String,
    /// The log's copy (O3).
    pub log_text: String,
    /// The one-line display.
    pub display: String,
    /// The shell's exit code, when it exited by itself.
    pub exit_code: Option<i32>,
    /// The shell the command ran in.
    pub shell: ShellKind,
    /// It ran past its limit (T2).
    pub timed_out: bool,
    /// The user stopped it (K1).
    pub stopped: bool,
    /// Processes it left running were stopped (X11).
    pub leftovers_stopped: bool,
    /// From the shell's start to its end.
    pub duration: Duration,
}

impl ShellRun {
    /// The fields this package adds to the call's `toolCall` log record (O3).
    #[must_use]
    pub fn log_fields(&self) -> Map<String, Value> {
        let shell = match self.shell {
            ShellKind::Bash => "bash",
            ShellKind::Powershell => "powershell",
        };
        let Value::Object(map) = json!({
            "shell": shell,
            "exitCode": self.exit_code,
            "timedOut": self.timed_out,
            "stopped": self.stopped,
            "leftoversStopped": self.leftovers_stopped,
        }) else {
            return Map::new();
        };
        map
    }
}

/// The error text of a command that ran past its limit (T2).
#[must_use]
pub fn timeout_message(seconds: u64) -> String {
    format!(
        "The command ran past its {seconds} s limit; svapna stopped it and everything it started. If it was waiting for input, it can't get any here."
    )
}

/// The note for a requested limit above the maximum (T1).
#[must_use]
pub fn cut_timeout_note(requested: u64, max: u64) -> String {
    format!(
        "(the requested limit of {} s is above the maximum, so the command ran with {} s)",
        thousands(requested),
        thousands(max)
    )
}

/// How the shell's wait ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Exited(u32),
    TimedOut,
    Stopped,
}

fn add_login_off(mut env: ChildEnv, on: bool) -> ChildEnv {
    if on {
        env.vars.extend(
            GIT_LOGIN_OFF
                .iter()
                .map(|(k, v)| (OsString::from(k), OsString::from(v))),
        );
    }
    env
}

/// Why a command never started (X4, E2, R2).
#[derive(Debug)]
pub enum StartRefusal {
    /// The command can never run.
    Command(CommandRefusal),
    /// The keychain can't be read.
    KeysUnreadable,
    /// The shell's program is gone.
    ShellGone(PathBuf),
    /// The start folder is not inside the workspace.
    Folder,
    /// Windows could not start the shell.
    Launch(io::Error),
}

impl std::fmt::Display for StartRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Command(refusal) => refusal.fmt(f),
            Self::KeysUnreadable => f.write_str(KEYS_UNREADABLE),
            Self::ShellGone(path) => write!(
                f,
                "could not start the shell: {} is no longer there",
                path.display()
            ),
            Self::Folder => f.write_str(
                "could not start the shell: the start folder is not inside the workspace",
            ),
            Self::Launch(e) => write!(f, "could not start the shell: {e}"),
        }
    }
}

/// A command that started, or was stopped just before.
struct Execution {
    end: End,
    copies: Copies,
    leftovers: bool,
    ran_for: Duration,
    job_empty: bool,
}

/// What a project check produced (O3 gate C2, F2).
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the gate's log record carries each flag (O3 gate C10)"
)]
pub struct CheckRun {
    /// Its exit code, when it exited by itself.
    pub exit_code: Option<i32>,
    /// It ran past its limit.
    pub timed_out: bool,
    /// The user stopped it.
    pub stopped: bool,
    /// Processes it left running were stopped.
    pub leftovers_stopped: bool,
    /// Nothing of it runs any more.
    pub job_empty: bool,
    /// The agent's copy of the output.
    pub output: String,
    /// Its last lines for the gate card (UI-2 GC4).
    pub end: Option<GateOutput>,
    /// The log's copy.
    pub log_text: String,
    /// From the shell's start to its end.
    pub duration: Duration,
}

impl CheckRun {
    /// A check stopped before its shell started.
    pub(crate) const fn never_started() -> Self {
        Self {
            exit_code: None,
            timed_out: false,
            stopped: true,
            leftovers_stopped: false,
            job_empty: true,
            output: String::new(),
            end: None,
            log_text: String::new(),
            duration: Duration::ZERO,
        }
    }
}

/// A command as a prompt shows it, with what O4 redacts from its output gone.
pub(crate) fn redact_command(held: &[Secret], command: &str) -> String {
    redact_all(&child_env(std::env::vars_os(), held).redactions, command)
}

/// A text with every key svapna holds gone, by O4's rule and no other value's (O5 I8a).
pub(crate) fn redact_held(held: &[Secret], text: &str) -> String {
    redact_all(&child_env([], held).redactions, text)
}

/// Runs one project check through the same runner (O3 gate C2).
/// # Errors
/// Why it never started.
pub fn run_check(req: &RunRequest<'_>) -> Result<CheckRun, StartRefusal> {
    let (limit, _) = req.timeout.effective();
    let ran = execute(req, limit, OutputSink::finish_check)?;
    Ok(CheckRun {
        exit_code: match ran.end {
            End::Exited(code) => Some(i32::from_ne_bytes(code.to_ne_bytes())),
            End::TimedOut | End::Stopped => None,
        },
        timed_out: ran.end == End::TimedOut,
        stopped: ran.end == End::Stopped,
        leftovers_stopped: ran.leftovers,
        job_empty: ran.job_empty,
        output: ran.copies.model,
        end: ran.copies.end,
        log_text: ran.copies.log,
        duration: ran.ran_for,
    })
}

/// Runs one command and returns once it and everything it started have ended (X1, X11).
#[must_use]
pub fn run(req: &RunRequest<'_>) -> ShellRun {
    let (limit, cut) = req.timeout.effective();
    match execute(req, limit, OutputSink::finish) {
        Ok(ran) => finished(
            req,
            limit,
            cut,
            ran.end,
            ran.copies,
            ran.leftovers,
            ran.ran_for,
        ),
        Err(refusal) => not_run(req, &refusal.to_string()),
    }
}

fn execute(
    req: &RunRequest<'_>,
    limit: u64,
    finish: fn(OutputSink) -> Copies,
) -> Result<Execution, StartRefusal> {
    check_command(req.shell, req.command).map_err(StartRefusal::Command)?;
    let HeldKeys::Known(keys) = req.held_keys else {
        return Err(StartRefusal::KeysUnreadable);
    };
    if (req.stop)() {
        return Ok(Execution {
            end: End::Stopped,
            copies: empty_copies(),
            leftovers: false,
            ran_for: Duration::ZERO,
            job_empty: true,
        });
    }
    if !req.shell.path.is_file() {
        return Err(StartRefusal::ShellGone(req.shell.path.clone()));
    }
    let cwd = working_folder(req.workspace, req.start_folder).ok_or(StartRefusal::Folder)?;
    let mut env = add_login_off(child_env(std::env::vars_os(), keys), req.git_login_off);
    env.also_hide(req.also_hidden);
    let user_msys = req
        .shell
        .git_bash
        .as_ref()
        .and_then(|git_bash| add_git_bash(&mut env.vars, git_bash));
    let line = command_line(
        req.shell.kind,
        &req.shell.path,
        req.command,
        user_msys.as_deref(),
    )
    .map_err(StartRefusal::Command)?;
    let job = KillOnCloseJob::new().map_err(StartRefusal::Launch)?;
    let jobs = [&req.agent_job.0, &job];
    let started = Instant::now();
    let (process, output) = launch(&Launch {
        application: &req.shell.path,
        command_line: &line,
        current_dir: &cwd,
        environment: &env.vars,
        jobs: &jobs,
    })
    .map_err(StartRefusal::Launch)?;
    let (tx, rx) = mpsc::sync_channel(QUEUED_CHUNKS);
    let reader = thread::spawn(move || read_pipe(output, &tx));
    let mut sink = OutputSink::new(&env.redactions);
    let deadline = started + Duration::from_secs(limit);
    let mut pipe_open = true;
    let end = loop {
        if let Ok(Some(code)) = process.wait(Duration::ZERO) {
            break End::Exited(code);
        }
        if (req.stop)() {
            break End::Stopped;
        }
        let now = Instant::now();
        if now >= deadline {
            break End::TimedOut;
        }
        let slice = POLL.min(deadline - now);
        if pipe_open {
            match rx.recv_timeout(slice) {
                Ok(chunk) => sink.push(&chunk),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => pipe_open = false,
            }
        } else {
            let _ = process.wait(slice);
        }
    };
    let ran_for = started.elapsed();
    let leftovers = matches!(end, End::Exited(_)) && has_leftovers(&job, process.pid());
    let job_empty = wind_down(&job, &rx, &mut sink, pipe_open);
    drop(job);
    if reader.is_finished() {
        let _ = reader.join();
    }
    Ok(Execution {
        end,
        copies: finish(sink),
        leftovers,
        ran_for,
        job_empty,
    })
}

/// Terminates the command's job, terminating again whatever joins it late, waits up to 5 s for it to stay empty and its processes to leave the process list, then reads the pipe to its end, waiting up to 5 s more (X11); true when the job is empty.
fn wind_down(
    job: &KillOnCloseJob,
    rx: &Receiver<Vec<u8>>,
    sink: &mut OutputSink,
    mut pipe_open: bool,
) -> bool {
    let mut empty = false;
    let mut seen: Vec<u32> = job.process_ids().unwrap_or_default();
    let _ = job.terminate();
    let empty_by = Instant::now() + CLEANUP;
    let mut empty_since: Option<Instant> = None;
    while Instant::now() < empty_by {
        match job.active_processes() {
            Ok(0) => {
                let since = *empty_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= SETTLE && all_gone(&seen) {
                    empty = true;
                    break;
                }
            }
            Ok(_) => {
                empty_since = None;
                seen.extend(job.process_ids().unwrap_or_default());
                let _ = job.terminate();
            }
            Err(_) => break,
        }
        if pipe_open {
            pipe_open = drain_once(rx, sink, Duration::from_millis(10));
        } else {
            thread::sleep(Duration::from_millis(10));
        }
    }
    let drain_by = Instant::now() + CLEANUP;
    while pipe_open {
        let left = drain_by.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        pipe_open = drain_once(rx, sink, left);
    }
    empty
}

/// Whether none of `pids` is still in the system's process list, so a terminated process has fully exited.
fn all_gone(pids: &[u32]) -> bool {
    if pids.is_empty() {
        return true;
    }
    process_exe_names().is_ok_and(|names| !names.iter().any(|(p, _)| pids.contains(p)))
}

/// Receives one chunk; false once the reader has finished.
fn drain_once(rx: &Receiver<Vec<u8>>, sink: &mut OutputSink, wait: Duration) -> bool {
    match rx.recv_timeout(wait) {
        Ok(chunk) => {
            sink.push(&chunk);
            true
        }
        Err(RecvTimeoutError::Timeout) => true,
        Err(RecvTimeoutError::Disconnected) => false,
    }
}

fn read_pipe(mut output: std::fs::File, tx: &SyncSender<Vec<u8>>) {
    let mut buf = vec![0u8; READ_CHUNK];
    loop {
        match output.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => {
                if tx.send(buf[..n].to_vec()).is_err() {
                    return;
                }
            }
        }
    }
}

/// The processes other than the shell and `conhost.exe` in the command's job now, by id and name.
fn others_in_job(job: &KillOnCloseJob, shell_pid: u32) -> Vec<(u32, String)> {
    let (Ok(ids), Ok(names)) = (job.process_ids(), process_exe_names()) else {
        return Vec::new();
    };
    ids.into_iter()
        .filter(|&pid| pid != shell_pid)
        .filter_map(|pid| {
            let (_, name) = names.iter().find(|(p, _)| *p == pid)?;
            let name = name.to_string_lossy().into_owned();
            (!name.eq_ignore_ascii_case("conhost.exe")).then_some((pid, name))
        })
        .collect()
}

/// Whether the command left processes running when its shell exited (X11): a process still in the job after a short grace counts; one that was already on its way out, such as a child the shell had just waited for, does not.
fn has_leftovers(job: &KillOnCloseJob, shell_pid: u32) -> bool {
    let first = others_in_job(job, shell_pid);
    if first.is_empty() {
        return false;
    }
    let grace_until = Instant::now() + LEFTOVER_GRACE;
    let mut left = first.clone();
    while !left.is_empty() && Instant::now() < grace_until {
        thread::sleep(Duration::from_millis(10));
        left = others_in_job(job, shell_pid);
    }
    tracing::debug!(
        at_exit = ?first,
        after_grace = ?left,
        "processes in the command's job when its shell exited"
    );
    !left.is_empty()
}

/// The workspace joined with the start folder's components; `None` if one would leave it (X5).
fn working_folder(workspace: &Path, start_folder: &str) -> Option<PathBuf> {
    let mut folder = plain_drive_path(workspace);
    for part in start_folder.split(['/', '\\']).filter(|p| !p.is_empty()) {
        let mut parts = Path::new(part).components();
        match (parts.next(), parts.next()) {
            (Some(Component::Normal(name)), None) => folder.push(name),
            (Some(Component::CurDir), None) => {}
            _ => return None,
        }
    }
    Some(folder)
}

/// A verbatim `\\?\C:\…` path as the plain `C:\…` path, which programs such as `cmd` accept as a working folder (X5); any other path unchanged.
fn plain_drive_path(path: &Path) -> PathBuf {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return path.to_path_buf();
    };
    let Prefix::VerbatimDisk(letter) = prefix.kind() else {
        return path.to_path_buf();
    };
    let mut plain = PathBuf::from(format!("{}:\\", char::from(letter)));
    plain.extend(parts.filter(|c| !matches!(c, Component::RootDir)));
    plain
}

fn empty_copies() -> Copies {
    Copies {
        model: NO_OUTPUT.to_owned(),
        log: String::new(),
        lossy: false,
        end: None,
    }
}

/// The command shown on one line: control and bidirectional characters as spaces, cut to 60 characters (R1).
pub(crate) fn display_command(command: &str) -> String {
    let flat = flat_line(command);
    let (head, cut) = crate::tools::text::cut_chars(&flat, DISPLAY_CHARS);
    if cut {
        format!("{head}…")
    } else {
        head.to_owned()
    }
}

/// `text` with control and bidirectional characters as spaces.
pub(crate) fn flat_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() || is_bidi(c) { ' ' } else { c })
        .collect()
}

fn is_bidi(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

/// A command that never started: a refusal (X4, E2) or a launch failure (R2).
fn not_run(req: &RunRequest<'_>, message: &str) -> ShellRun {
    ShellRun {
        ok: false,
        model_text: message.to_owned(),
        log_text: message.to_owned(),
        display: format!("could not run: {}", display_command(req.command)),
        exit_code: None,
        shell: req.shell.kind,
        timed_out: false,
        stopped: false,
        leftovers_stopped: false,
        duration: Duration::ZERO,
    }
}

fn seconds(d: Duration) -> String {
    format!("{:.1} s", d.as_secs_f64())
}

/// A command that started, as the model, the log and the display see it (R1).
fn finished(
    req: &RunRequest<'_>,
    limit: u64,
    cut: bool,
    end: End,
    copies: Copies,
    leftovers: bool,
    ran_for: Duration,
) -> ShellRun {
    let command = display_command(req.command);
    let mut text = copies.model;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    let (status, display, message, exit_code) = match end {
        End::Exited(code) => {
            let code = i32::from_ne_bytes(code.to_ne_bytes());
            (
                format!("[exit code {code}, {}]", seconds(ran_for)),
                format!("ran {command} (exit {code}, {})", seconds(ran_for)),
                None,
                Some(code),
            )
        }
        End::TimedOut => (
            format!("[timed out after {limit} s]"),
            format!("ran {command} (timed out)"),
            Some(timeout_message(limit)),
            None,
        ),
        End::Stopped => (
            "[stopped by the user]".to_owned(),
            format!("ran {command} (stopped)"),
            Some(INTERRUPTED.to_owned()),
            None,
        ),
    };
    text.push_str(&status);
    let requested = req.timeout.requested_seconds.unwrap_or(limit);
    let notes = [
        message,
        copies.lossy.then(|| LOSSY_NOTE.to_owned()),
        cut.then(|| cut_timeout_note(requested, limit)),
        leftovers.then(|| LEFTOVERS_NOTE.to_owned()),
    ];
    for note in notes.into_iter().flatten() {
        text.push('\n');
        text.push_str(&note);
    }
    ShellRun {
        ok: exit_code == Some(0),
        model_text: text,
        log_text: copies.log,
        display,
        exit_code,
        shell: req.shell.kind,
        timed_out: end == End::TimedOut,
        stopped: end == End::Stopped,
        leftovers_stopped: leftovers,
        duration: ran_for,
    }
}
