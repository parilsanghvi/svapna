//! Starting a command's shell windowless and suspended, with only its standard handles, inside nested kill-on-close jobs (P2.3 X6, X7, X9, X10, J1).

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr;
use std::sync::Mutex;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    GENERIC_READ, HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation,
    WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
    DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION, ResumeThread, STARTF_USESTDHANDLES,
    STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};

use crate::job::KillOnCloseJob;
use crate::wide;

/// Serialises the moments our two handles are inheritable, so two launches never overlap there.
static INHERIT_LOCK: Mutex<()> = Mutex::new(());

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
    /// The jobs to put the process in, in order, before it runs its first instruction.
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

/// Starts `l` with standard input on the null device and standard output and error on one new pipe, whose read end is returned (X6, X7); the process inherits only those handles (X10) and starts windowless (X9), suspended until it is in every job (J1).
/// # Errors
/// Fails if the pipe, the process or a job assignment fails; a process already created is then killed.
pub fn launch(l: &Launch<'_>) -> io::Result<(LaunchedProcess, File)> {
    let (read, write) = pipe()?;
    let null = open_null()?;
    let app = wide(l.application.as_os_str());
    let mut cmdline: Vec<u16> = l.command_line.encode_wide().chain([0]).collect();
    let dir = wide(l.current_dir.as_os_str());
    let env = environment_block(l.environment);
    let pi = {
        let _guard = INHERIT_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        make_inheritable(&write)?;
        make_inheritable(&null)?;
        let created = create(
            &app,
            &mut cmdline,
            &dir,
            &env,
            null.as_raw_handle(),
            write.as_raw_handle(),
        );
        drop(write);
        drop(null);
        created?
    };
    // SAFETY: on success both handles are ours to close.
    let thread = unsafe { OwnedHandle::from_raw_handle(pi.hThread) };
    // SAFETY: as above.
    let handle = unsafe { OwnedHandle::from_raw_handle(pi.hProcess) };
    let process = LaunchedProcess {
        handle,
        pid: pi.dwProcessId,
    };
    let mut started = l
        .jobs
        .iter()
        .try_for_each(|job| job.assign(&process.handle));
    if started.is_ok() {
        // SAFETY: the thread handle is valid and has full access.
        if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
            started = Err(io::Error::last_os_error());
        }
    }
    if let Err(e) = started {
        // SAFETY: the process handle is valid; the process never ran past its first instruction.
        unsafe { TerminateProcess(process.handle.as_raw_handle(), 1) };
        return Err(e);
    }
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

/// An anonymous pipe, neither end inheritable.
fn pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
    let mut read: HANDLE = ptr::null_mut();
    let mut write: HANDLE = ptr::null_mut();
    // SAFETY: valid out pointers; null attributes make both ends non-inheritable.
    if unsafe { CreatePipe(&raw mut read, &raw mut write, ptr::null(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: on success both handles are ours.
    Ok(unsafe {
        (
            OwnedHandle::from_raw_handle(read),
            OwnedHandle::from_raw_handle(write),
        )
    })
}

/// The null device, opened for reading, not inheritable.
fn open_null() -> io::Result<OwnedHandle> {
    let path = wide(OsStr::new("NUL"));
    // SAFETY: `path` is NUL-terminated and outlives the call; null attributes and template are allowed.
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null(),
            OPEN_EXISTING,
            0,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `handle` is valid and ours.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn make_inheritable(handle: &OwnedHandle) -> io::Result<()> {
    // SAFETY: the handle is valid for the call.
    if unsafe {
        SetHandleInformation(
            handle.as_raw_handle(),
            HANDLE_FLAG_INHERIT,
            HANDLE_FLAG_INHERIT,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// `CreateProcessW` with a handle list of exactly the null device and the pipe's write end.
fn create(
    app: &[u16],
    cmdline: &mut [u16],
    dir: &[u16],
    env: &[u16],
    stdin: HANDLE,
    output: HANDLE,
) -> io::Result<PROCESS_INFORMATION> {
    let handles: [HANDLE; 2] = [stdin, output];
    let mut size = 0usize;
    // SAFETY: a null list with count 1 asks for the size only; the expected failure is ignored.
    unsafe { InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &raw mut size) };
    let mut storage: Vec<usize> = vec![0; size.div_ceil(size_of::<usize>()).max(1)];
    let list: LPPROC_THREAD_ATTRIBUTE_LIST = storage.as_mut_ptr().cast();
    // SAFETY: `list` points to at least `size` writable, aligned bytes.
    if unsafe { InitializeProcThreadAttributeList(list, 1, 0, &raw mut size) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let result = (|| {
        // SAFETY: the list is initialised; `handles` outlives the CreateProcessW call below.
        let ok = unsafe {
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                handles.as_ptr().cast(),
                size_of_val(&handles),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: plain data; all-zero is a valid start.
        let mut si: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
        si.StartupInfo.cb = u32::try_from(size_of::<STARTUPINFOEXW>()).unwrap_or(u32::MAX);
        si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        si.StartupInfo.hStdInput = stdin;
        si.StartupInfo.hStdOutput = output;
        si.StartupInfo.hStdError = output;
        si.lpAttributeList = list;
        // SAFETY: plain data filled in by the call.
        let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        let flags = CREATE_SUSPENDED
            | CREATE_NO_WINDOW
            | CREATE_UNICODE_ENVIRONMENT
            | EXTENDED_STARTUPINFO_PRESENT;
        // SAFETY: every string is NUL-terminated and outlives the call, `cmdline` is mutable, `env` is a double-NUL-terminated UTF-16 block, and `si` is a STARTUPINFOEXW whose size is in `cb`.
        let ok = unsafe {
            CreateProcessW(
                app.as_ptr(),
                cmdline.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                1,
                flags,
                env.as_ptr().cast(),
                dir.as_ptr(),
                (&raw const si).cast(),
                &raw mut pi,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(pi)
    })();
    // SAFETY: the list was initialised above and is no longer used.
    unsafe { DeleteProcThreadAttributeList(list) };
    result
}

/// A UTF-16 environment block holding exactly `vars`, sorted by name case-insensitively as Windows expects.
fn environment_block(vars: &[(OsString, OsString)]) -> Vec<u16> {
    let upper = |s: &OsStr| s.to_string_lossy().to_uppercase();
    let mut sorted: Vec<&(OsString, OsString)> = vars.iter().collect();
    sorted.sort_by_cached_key(|(k, _)| upper(k));
    let mut block: Vec<u16> = Vec::new();
    for (k, v) in sorted {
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
