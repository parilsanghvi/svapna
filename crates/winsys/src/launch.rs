//! Starting a command's shell windowless, with only its standard handles, inside nested kill-on-close jobs (P2.3 X6, X7, X9, X10, J1).

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::time::Duration;

use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};

use crate::create::{ChildHandles, NewProcess, create, environment_block, open_null, pipe};
use crate::job::KillOnCloseJob;
use crate::wide;

/// What to start.
#[derive(Debug, Clone, Copy)]
pub struct Launch<'a> {
    /// The executable, by absolute path; never searched for.
    pub application: &'a Path,
    /// The whole command line, as the process will read it.
    pub command_line: &'a OsStr,
    /// The working folder.
    pub current_dir: &'a Path,
    /// The whole environment.
    pub environment: &'a [(OsString, OsString)],
    /// The jobs the process is created in, outermost first.
    pub jobs: &'a [&'a KillOnCloseJob],
}

/// A process started by [`launch`].
#[derive(Debug)]
pub struct LaunchedProcess {
    handle: OwnedHandle,
    pid: u32,
}

impl LaunchedProcess {
    /// The process id.
    #[must_use]
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Waits up to `timeout` for the process to exit; its exit code once it has.
    /// # Errors
    /// Fails if the wait or the exit code query fails.
    pub fn wait(&self, timeout: Duration) -> io::Result<Option<u32>> {
        let ms = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: the handle is a valid process handle for the call.
        match unsafe { WaitForSingleObject(self.handle.as_raw_handle(), ms) } {
            WAIT_OBJECT_0 => {
                let mut code = 0u32;
                // SAFETY: valid handle and out pointer.
                if unsafe { GetExitCodeProcess(self.handle.as_raw_handle(), &raw mut code) } == 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(Some(code))
            }
            WAIT_TIMEOUT => Ok(None),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

/// Starts `l` with standard input on the null device and standard output and error on one new pipe, whose read end is returned (X6, X7); the process inherits only those handles (X10), starts windowless (X9) and is in every job from the moment it exists (J1).
/// # Errors
/// Fails if the pipe can't be made or the process can't be created or put in a job; no process is then left.
pub fn launch(l: &Launch<'_>) -> io::Result<(LaunchedProcess, File)> {
    let (read, write) = pipe(0)?;
    let null = open_null()?;
    let application = wide(l.application.as_os_str());
    let mut command_line = wide(l.command_line);
    let current_dir = wide(l.current_dir.as_os_str());
    let environment = environment_block(l.environment);
    let created = create(
        NewProcess {
            application: &application,
            command_line: &mut command_line,
            current_dir: Some(&current_dir),
            environment: &environment,
            jobs: l.jobs,
        },
        ChildHandles {
            stdin: null,
            stdout: write,
            stderr: None,
        },
    )?;
    let process = LaunchedProcess {
        handle: created.process,
        pid: created.pid,
    };
    Ok((process, File::from(read)))
}

/// Every running process's id and executable file name, from one system snapshot, so no process needs opening.
/// # Errors
/// Fails if the snapshot cannot be taken.
pub fn process_exe_names() -> io::Result<Vec<(u32, OsString)>> {
    use std::os::windows::ffi::OsStringExt as _;
    // SAFETY: a process snapshot of the whole system; checked below.
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE || raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` is a valid snapshot handle we own.
    let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
    // SAFETY: plain data; `dwSize` is set before use as the API requires.
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = u32::try_from(size_of::<PROCESSENTRY32W>()).unwrap_or(u32::MAX);
    let mut out = Vec::new();
    // SAFETY: the snapshot handle is valid and `entry` is a valid out pointer with its size set.
    let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &raw mut entry) } != 0;
    while more {
        let len = entry
            .szExeFile
            .iter()
            .position(|&u| u == 0)
            .unwrap_or(entry.szExeFile.len());
        out.push((
            entry.th32ProcessID,
            OsString::from_wide(&entry.szExeFile[..len]),
        ));
        // SAFETY: as for Process32FirstW.
        more = unsafe { Process32NextW(snapshot.as_raw_handle(), &raw mut entry) } != 0;
    }
    Ok(out)
}
