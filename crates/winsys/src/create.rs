//! `CreateProcessW` with a process's jobs and its exact inherited handles given at creation (P2.3 X6, X10, J1).

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;

use windows_sys::Win32::Foundation::{
    GENERIC_READ, GENERIC_WRITE, HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE,
    SetHandleInformation,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_JOB_LIST, PROCESS_INFORMATION,
    STARTF_USESTDHANDLES, STARTUPINFOEXW, UpdateProcThreadAttribute,
};

use crate::job::KillOnCloseJob;
use crate::wide;

/// A process to create; every string but `command_line` ends in one NUL, and `environment` in two.
pub(crate) struct NewProcess<'a> {
    pub(crate) application: &'a [u16],
    pub(crate) command_line: &'a mut [u16],
    pub(crate) current_dir: Option<&'a [u16]>,
    pub(crate) environment: &'a [u16],
    pub(crate) jobs: &'a [&'a KillOnCloseJob],
}

/// The child's own ends of its standard handles; one may serve as both output and error.
pub(crate) struct ChildHandles {
    pub(crate) stdin: OwnedHandle,
    pub(crate) stdout: OwnedHandle,
    pub(crate) stderr: Option<OwnedHandle>,
}

/// A process just created.
pub(crate) struct Created {
    pub(crate) process: OwnedHandle,
    pub(crate) pid: u32,
}

/// Creates the process windowless, inheriting only `handles` and inside every job from the moment it exists; `handles` are closed under the process-start lock.
/// # Errors
/// Fails if a handle can't be made inheritable or the process can't be created or put in a job; no process is then left.
pub(crate) fn create(new: NewProcess<'_>, handles: ChildHandles) -> io::Result<Created> {
    let _guard = crate::spawn::hold();
    let created = create_with(new, &handles);
    drop(handles);
    created
}

fn create_with(new: NewProcess<'_>, handles: &ChildHandles) -> io::Result<Created> {
    let NewProcess {
        application,
        command_line,
        current_dir,
        environment,
        jobs,
    } = new;
    let mut inherited: Vec<HANDLE> = Vec::with_capacity(3);
    for handle in [
        Some(&handles.stdin),
        Some(&handles.stdout),
        handles.stderr.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        make_inheritable(handle)?;
        inherited.push(handle.as_raw_handle());
    }
    let job_handles: Vec<HANDLE> = jobs.iter().map(|job| job.raw()).collect();
    let mut attributes = AttributeList::new()?;
    attributes.set(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &inherited)?;
    if !job_handles.is_empty() {
        attributes.set(PROC_THREAD_ATTRIBUTE_JOB_LIST, &job_handles)?;
    }
    // SAFETY: plain data; all-zero is a valid start.
    let mut si: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    si.StartupInfo.cb = u32::try_from(size_of::<STARTUPINFOEXW>()).unwrap_or(u32::MAX);
    si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    si.StartupInfo.hStdInput = handles.stdin.as_raw_handle();
    si.StartupInfo.hStdOutput = handles.stdout.as_raw_handle();
    si.StartupInfo.hStdError = handles
        .stderr
        .as_ref()
        .unwrap_or(&handles.stdout)
        .as_raw_handle();
    si.lpAttributeList = attributes.raw();
    // SAFETY: plain data filled in by the call.
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: the strings end as `NewProcess` says and outlive the call, `command_line` is mutable, and `si` is a STARTUPINFOEXW whose size is in `cb` and whose list and handles outlive the call.
    let ok = unsafe {
        CreateProcessW(
            application.as_ptr(),
            command_line.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            1,
            CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT,
            environment.as_ptr().cast(),
            current_dir.map_or(ptr::null(), <[u16]>::as_ptr),
            (&raw const si).cast(),
            &raw mut pi,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: on success the thread handle is ours; it is closed at once.
    drop(unsafe { OwnedHandle::from_raw_handle(pi.hThread) });
    Ok(Created {
        // SAFETY: on success the process handle is ours.
        process: unsafe { OwnedHandle::from_raw_handle(pi.hProcess) },
        pid: pi.dwProcessId,
    })
}

/// Room for two attributes; each value given must outlive the list.
struct AttributeList<'a> {
    storage: Vec<usize>,
    values: std::marker::PhantomData<&'a [HANDLE]>,
}

impl<'a> AttributeList<'a> {
    const COUNT: u32 = 2;

    fn new() -> io::Result<Self> {
        let mut size = 0usize;
        // SAFETY: a null list asks for the size only; the expected failure is ignored.
        unsafe {
            InitializeProcThreadAttributeList(ptr::null_mut(), Self::COUNT, 0, &raw mut size)
        };
        let mut storage: Vec<usize> = vec![0; size.div_ceil(size_of::<usize>()).max(1)];
        // SAFETY: `storage` holds at least `size` writable, aligned bytes.
        if unsafe {
            InitializeProcThreadAttributeList(
                storage.as_mut_ptr().cast(),
                Self::COUNT,
                0,
                &raw mut size,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            storage,
            values: std::marker::PhantomData,
        })
    }

    fn raw(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.storage.as_mut_ptr().cast()
    }

    fn set(&mut self, attribute: u32, value: &'a [HANDLE]) -> io::Result<()> {
        // SAFETY: the list is initialised, and `value` outlives it by its lifetime.
        let ok = unsafe {
            UpdateProcThreadAttribute(
                self.raw(),
                0,
                attribute as usize,
                value.as_ptr().cast(),
                size_of_val(value),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

impl Drop for AttributeList<'_> {
    fn drop(&mut self) {
        // SAFETY: the list was initialised in `new` and is not used again.
        unsafe { DeleteProcThreadAttributeList(self.raw()) };
    }
}

/// An anonymous pipe as (read end, write end), neither inheritable; a `buffer` of 0 is Windows' default size.
pub(crate) fn pipe(buffer: u32) -> io::Result<(OwnedHandle, OwnedHandle)> {
    let mut read: HANDLE = ptr::null_mut();
    let mut write: HANDLE = ptr::null_mut();
    // SAFETY: valid out pointers; null attributes make both ends non-inheritable.
    if unsafe { CreatePipe(&raw mut read, &raw mut write, ptr::null(), buffer) } == 0 {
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

/// The null device, opened for reading and writing, not inheritable.
pub(crate) fn open_null() -> io::Result<OwnedHandle> {
    let path = wide(OsStr::new("NUL"));
    // SAFETY: `path` is NUL-terminated and outlives the call; null attributes and template are allowed.
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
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

/// A UTF-16 environment block holding exactly `vars`, sorted by name case-insensitively as Windows expects.
pub(crate) fn environment_block(vars: &[(OsString, OsString)]) -> Vec<u16> {
    let mut sorted: Vec<&(OsString, OsString)> = vars.iter().collect();
    sorted.sort_by_cached_key(|(k, _)| env_key(k));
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

/// A variable name in the form two spellings of it share.
pub(crate) fn env_key(name: &OsStr) -> String {
    name.to_string_lossy()
        .chars()
        .map(|c| {
            let mut upper = c.to_uppercase();
            match (upper.next(), upper.next()) {
                (Some(one), None) => one,
                _ => c,
            }
        })
        .collect()
}
