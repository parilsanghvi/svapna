//! Starting the daemon detached from its caller (P1.1 C1, K21, K23).

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
use windows_sys::Win32::System::Threading::{
    CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, CREATE_UNICODE_ENVIRONMENT,
    CreateProcessW, DETACHED_PROCESS, PROCESS_INFORMATION, STARTF_USESHOWWINDOW,
    STARTF_USESTDHANDLES, STARTUPINFOW,
};

use crate::wide;

/// `SW_HIDE` for `STARTUPINFOW.wShowWindow`.
const SW_HIDE: u16 = 0;

/// A process started by [`spawn_detached`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnedProcess {
    /// The new process's id.
    pub pid: u32,
    /// False if breakaway from the caller's Job Object was refused and the
    /// process was started without it (K21).
    pub broke_away: bool,
}

/// Starts `exe` detached from the caller (K21, K23): with breakaway from any
/// Job Object the caller runs in (falling back to a start without breakaway
/// if that is refused), no console and no window, no inherited handles, and
/// null standard handles. The working folder is `cwd`. `env_overrides` are
/// set in the child's environment on top of the caller's; with none, the
/// child inherits the caller's environment unchanged. The process and thread
/// handles are closed at once; the child outlives the caller.
///
/// # Errors
///
/// Fails if the process cannot be created.
pub fn spawn_detached(
    exe: &Path,
    cwd: &Path,
    env_overrides: &[(OsString, OsString)],
) -> io::Result<SpawnedProcess> {
    let base = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_UNICODE_ENVIRONMENT;
    match create(exe, cwd, env_overrides, base | CREATE_BREAKAWAY_FROM_JOB) {
        Ok(pid) => Ok(SpawnedProcess {
            pid,
            broke_away: true,
        }),
        Err(e) if e.raw_os_error() == i32::try_from(ERROR_ACCESS_DENIED).ok() => {
            let pid = create(exe, cwd, env_overrides, base)?;
            Ok(SpawnedProcess {
                pid,
                broke_away: false,
            })
        }
        Err(e) => Err(e),
    }
}

fn create(
    exe: &Path,
    cwd: &Path,
    env_overrides: &[(OsString, OsString)],
    flags: u32,
) -> io::Result<u32> {
    let app = wide(exe.as_os_str());
    let mut cmdline = quoted_command_line(exe.as_os_str());
    let dir = wide(cwd.as_os_str());
    let env = (!env_overrides.is_empty()).then(|| environment_block(env_overrides));

    // SAFETY: STARTUPINFOW is plain data; all-zero is a valid starting value.
    let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
    si.cb = u32::try_from(size_of::<STARTUPINFOW>()).unwrap_or(u32::MAX);
    // Null standard handles and a hidden window.
    si.dwFlags = STARTF_USESTDHANDLES | STARTF_USESHOWWINDOW;
    si.wShowWindow = SW_HIDE;
    si.hStdInput = ptr::null_mut();
    si.hStdOutput = ptr::null_mut();
    si.hStdError = ptr::null_mut();
    // SAFETY: PROCESS_INFORMATION is plain data filled in by the call.
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

    // SAFETY: every string is NUL-terminated and lives until after the call;
    // `cmdline` is a mutable buffer as CreateProcessW requires; handles are
    // not inherited (bInheritHandles is FALSE).
    let ok = unsafe {
        CreateProcessW(
            app.as_ptr(),
            cmdline.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            flags,
            env.as_ref().map_or(ptr::null(), |e| e.as_ptr().cast()),
            dir.as_ptr(),
            &raw const si,
            &raw mut pi,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: on success both handles are ours to close; OwnedHandle closes
    // them on drop.
    drop(unsafe { OwnedHandle::from_raw_handle(pi.hThread) });
    // SAFETY: as above.
    drop(unsafe { OwnedHandle::from_raw_handle(pi.hProcess) });
    Ok(pi.dwProcessId)
}

/// The command line: the executable path, quoted, and no arguments.
fn quoted_command_line(exe: &OsStr) -> Vec<u16> {
    let mut v: Vec<u16> = Vec::new();
    v.push(u16::from(b'"'));
    v.extend(exe.encode_wide());
    v.push(u16::from(b'"'));
    v.push(0);
    v
}

/// The caller's environment with `overrides` applied (names compared without
/// case, as Windows does), sorted by name, as a UTF-16 environment block.
fn environment_block(overrides: &[(OsString, OsString)]) -> Vec<u16> {
    let upper = |s: &OsStr| s.to_string_lossy().to_uppercase();
    let mut vars: Vec<(OsString, OsString)> = std::env::vars_os()
        .filter(|(k, _)| !overrides.iter().any(|(o, _)| upper(o) == upper(k)))
        .collect();
    vars.extend(overrides.iter().cloned());
    vars.sort_by_key(|(k, _)| upper(k));
    let mut block: Vec<u16> = Vec::new();
    for (k, v) in vars {
        block.extend(k.encode_wide());
        block.push(u16::from(b'='));
        block.extend(v.encode_wide());
        block.push(0);
    }
    block.push(0);
    if block.len() == 1 {
        block.push(0);
    }
    block
}
