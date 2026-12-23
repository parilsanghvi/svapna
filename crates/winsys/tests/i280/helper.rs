//! The launch spy's second role (issue 280): a child that reports how it was started, or a starter that runs until it is killed.

use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{Read as _, Write as _};
use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::os::windows::process::{ChildExt as _, CommandExt as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use svapna_winsys::command::JobCommand;
use svapna_winsys::job::{KillOnCloseJob, spawn_in_job};
use svapna_winsys::launch::{Launch, launch};
use windows_sys::Win32::Storage::FileSystem::GetFileType;
use windows_sys::Win32::System::Console::{
    GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED, ResumeThread};

pub const MODE: &str = "SVAPNA_I280";
const OUT: &str = "SVAPNA_I280_OUT";
const STEPS: &str = "SVAPNA_I280_DO";
const CHILD: &str = "SVAPNA_I280_CHILD";
const SLEEP: Duration = Duration::from_secs(120);

pub fn run(mode: &OsStr) -> ExitCode {
    let out = PathBuf::from(std::env::var_os(OUT).unwrap_or_default());
    match mode.to_str() {
        Some("report") => {
            report(&out);
            steps(&out);
        }
        Some("sleep") => std::thread::sleep(SLEEP),
        Some(how) => start_until_killed(how, &out),
        None => {}
    }
    ExitCode::SUCCESS
}

fn hex(text: &OsStr) -> String {
    text.encode_wide().fold(String::new(), |mut s, unit| {
        let _ = write!(s, "{unit:04x}");
        s
    })
}

unsafe extern "C" {
    fn _configure_wide_argv(mode: i32) -> i32;
    fn __p___argc() -> *mut i32;
    fn __p___wargv() -> *mut *mut *mut u16;
}

/// The arguments as Microsoft's C runtime splits them, wildcards left alone.
fn crt_args() -> Vec<OsString> {
    // SAFETY: mode 1 is `_crt_argv_unexpanded_arguments`; the runtime then holds `argc` NUL-terminated strings for the process's life.
    unsafe {
        if _configure_wide_argv(1) != 0 {
            return Vec::new();
        }
        let argv = *__p___wargv();
        (0..usize::try_from(*__p___argc()).unwrap_or(0))
            .map(|i| {
                let text = *argv.add(i);
                let mut len = 0;
                while *text.add(len) != 0 {
                    len += 1;
                }
                OsString::from_wide(std::slice::from_raw_parts(text, len))
            })
            .collect()
    }
}

fn report(out: &Path) {
    let mut text = format!("pid {}\n", std::process::id());
    for arg in std::env::args_os() {
        let _ = writeln!(text, "arg {}", hex(&arg));
    }
    for arg in crt_args() {
        let _ = writeln!(text, "crt {}", hex(&arg));
    }
    for (name, value) in std::env::vars_os() {
        let _ = writeln!(text, "env {}={}", hex(&name), hex(&value));
    }
    if let Ok(dir) = std::env::current_dir() {
        let _ = writeln!(text, "cwd {}", hex(dir.as_os_str()));
    }
    for which in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: plain calls on this process's standard handles.
        let _ = writeln!(text, "std {}", unsafe { GetFileType(GetStdHandle(which)) });
    }
    put(out, &text);
}

/// Writes the file whole, so a reader never sees half of it.
fn put(path: &Path, text: &str) {
    let part = path.with_extension("part");
    let _ = std::fs::write(&part, text);
    let _ = std::fs::rename(&part, path);
}

fn steps(out: &Path) {
    let steps = std::env::var(STEPS).unwrap_or_default();
    for step in steps.split(';') {
        let (name, value) = step.split_once('=').unwrap_or((step, ""));
        match name {
            "sleep" => std::thread::sleep(Duration::from_millis(value.parse().unwrap_or(0))),
            "exit" => std::process::exit(value.parse::<u32>().unwrap_or(0).cast_signed()),
            "eof" => drop(std::io::stdin().read_to_end(&mut Vec::new())),
            "echo" => {
                let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::stdout());
            }
            "say" => {
                let _ = std::io::stdout().write_all(b"out-text\n");
                let _ = std::io::stderr().write_all(b"err-text\n");
            }
            "grandchild" => {
                let exe = std::env::current_exe().unwrap_or_default();
                if let Ok(child) = Command::new(exe).env(MODE, "sleep").spawn() {
                    put(&out.with_extension("grandchild"), &child.id().to_string());
                }
            }
            _ => {}
        }
    }
}

/// Starts sleeping children one after another, writing one byte to `out` as each start begins and an error between `!` when one fails.
fn start_until_killed(how: &str, out: &Path) {
    let child = PathBuf::from(std::env::var_os(CHILD).unwrap_or_default());
    let (Ok(mut log), Ok(agent)) = (File::create(out), KillOnCloseJob::new()) else {
        return;
    };
    loop {
        let _ = log.write_all(b".");
        let started = match how {
            "loop-job" => by_spawn_in_job(&child),
            "loop-launch" => by_launch(&child, &agent),
            "loop-old" => suspended_then_assigned(&child),
            _ => return,
        };
        if let Err(error) = started {
            let _ = log.write_all(format!("!{error}!").as_bytes());
        }
    }
}

fn by_spawn_in_job(child: &Path) -> std::io::Result<()> {
    let mut cmd = JobCommand::new(child);
    cmd.env(MODE, "sleep");
    spawn_in_job(&cmd).map(drop)
}

fn by_launch(child: &Path, agent: &KillOnCloseJob) -> std::io::Result<()> {
    let command = KillOnCloseJob::new()?;
    let mut env: Vec<(OsString, OsString)> =
        std::env::vars_os().filter(|(k, _)| k != MODE).collect();
    env.push((MODE.into(), "sleep".into()));
    launch(&Launch {
        application: child,
        command_line: OsStr::new("child"),
        current_dir: child.parent().unwrap_or(child),
        environment: &env,
        jobs: &[agent, &command],
    })
    .map(drop)
}

/// What svapna did before issue 280, kept so the kill test is seen to fail on it.
fn suspended_then_assigned(child: &Path) -> std::io::Result<()> {
    let job = plain_job()?;
    let mut child = Command::new(child)
        .env(MODE, "sleep")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW)
        .spawn()?;
    // SAFETY: the job and process handles are valid for the call.
    if unsafe { AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) } == 0 {
        let error = std::io::Error::last_os_error();
        let _ = child.kill();
        return Err(error);
    }
    // SAFETY: the child owns a valid handle to its main thread.
    unsafe { ResumeThread(child.main_thread_handle().as_raw_handle()) };
    Ok(())
}

fn plain_job() -> std::io::Result<OwnedHandle> {
    // SAFETY: null attributes and name make an anonymous job; a null return is checked.
    let raw = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if raw.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: a valid job handle we own.
    let job = unsafe { OwnedHandle::from_raw_handle(raw) };
    // SAFETY: plain data; all-zero is valid.
    let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let size = u32::try_from(size_of_val(&info)).unwrap_or(0);
    // SAFETY: `info` is the struct the class names, `size` bytes long.
    let set = unsafe {
        SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&raw const info).cast(),
            size,
        )
    };
    if set == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(job)
}
