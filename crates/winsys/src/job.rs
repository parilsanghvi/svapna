//! Child processes in a kill-on-close Job Object, so a timed-out child dies with its whole tree (P1.2 S33).

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt as _;
use std::process::{Child, Command};
use std::ptr;

use windows_sys::Win32::Foundation::{
    ERROR_MORE_DATA, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_BASIC_PROCESS_ID_LIST,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOBOBJECTINFOCLASS, JobObjectBasicAccountingInformation,
    JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation, QueryInformationJobObject,
    SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenProcess, OpenThread, PROCESS_QUERY_LIMITED_INFORMATION,
    ResumeThread, THREAD_SUSPEND_RESUME, WaitForSingleObject,
};

/// An anonymous Job Object that kills every process in it when terminated or when its last handle closes.
#[derive(Debug)]
pub struct KillOnCloseJob(OwnedHandle);

impl KillOnCloseJob {
    /// Creates the job.
    /// # Errors
    /// Fails if the job cannot be created or configured.
    pub fn new() -> io::Result<Self> {
        // SAFETY: null attributes and name create an anonymous job with default security; a null return is checked below.
        let raw = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is a valid job handle we own; OwnedHandle closes it.
        let job = Self(unsafe { OwnedHandle::from_raw_handle(raw) });
        // SAFETY: the struct is plain data; all-zero is a valid start.
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size =
            u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).unwrap_or(u32::MAX);
        // SAFETY: the handle is valid, and `info` is the struct the class names, `size` bytes long, alive for the call.
        let ok = unsafe {
            SetInformationJobObject(
                job.0.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }

    /// Kills every process in the job.
    /// # Errors
    /// Fails if the job cannot be terminated.
    pub fn terminate(&self) -> io::Result<()> {
        // SAFETY: the handle is a valid job handle for the call.
        if unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// How many processes are in the job now, nested jobs included.
    /// # Errors
    /// Fails if the job cannot be queried.
    pub fn active_processes(&self) -> io::Result<u32> {
        // SAFETY: plain data; all-zero is valid.
        let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { std::mem::zeroed() };
        query(
            self,
            JobObjectBasicAccountingInformation,
            (&raw mut info).cast(),
            size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>(),
        )?;
        Ok(info.ActiveProcesses)
    }

    /// The ids of the processes in the job now, nested jobs included.
    /// # Errors
    /// Fails if the job cannot be queried.
    pub fn process_ids(&self) -> io::Result<Vec<u32>> {
        let header = size_of::<JOBOBJECT_BASIC_PROCESS_ID_LIST>() - size_of::<usize>();
        let mut slots = 64usize;
        loop {
            let mut buf: Vec<usize> = vec![0; header.div_ceil(size_of::<usize>()) + slots];
            let bytes = buf.len() * size_of::<usize>();
            match query(
                self,
                JobObjectBasicProcessIdList,
                buf.as_mut_ptr().cast(),
                bytes,
            ) {
                Ok(()) => {
                    let list: *const JOBOBJECT_BASIC_PROCESS_ID_LIST = buf.as_ptr().cast();
                    // SAFETY: the buffer is aligned for the struct and the call filled its header.
                    let count = unsafe { (*list).NumberOfProcessIdsInList } as usize;
                    // SAFETY: the call wrote `count` ids, which fit in the buffer, from the list field on.
                    let ids = unsafe {
                        std::slice::from_raw_parts(
                            (&raw const (*list).ProcessIdList).cast::<usize>(),
                            count.min(slots),
                        )
                    };
                    return Ok(ids
                        .iter()
                        .map(|&id| u32::try_from(id).unwrap_or(u32::MAX))
                        .collect());
                }
                Err(e)
                    if e.raw_os_error() == i32::try_from(ERROR_MORE_DATA).ok()
                        && slots < 1 << 20 =>
                {
                    slots *= 4;
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Whether process `pid` is in this job or a job nested in it.
    /// # Errors
    /// Fails if the process cannot be opened, for example because it has gone.
    pub fn contains_process(&self, pid: u32) -> io::Result<bool> {
        // SAFETY: plain call; a null return is checked.
        let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is a valid process handle we own.
        let process = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut result = 0;
        // SAFETY: both handles are valid for the call and `result` is a valid out pointer.
        if unsafe {
            IsProcessInJob(
                process.as_raw_handle(),
                self.0.as_raw_handle(),
                &raw mut result,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(result != 0)
    }

    /// Whether the live process `pid` is in this job or a job nested in it; one that has exited is an error (P2.4 C1).
    /// # Errors
    /// Fails if the process can't be opened with limited query rights, has exited, or the job can't be queried.
    pub fn contains_live_process(&self, pid: u32) -> io::Result<bool> {
        // SAFETY: plain call; a null return is checked.
        let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, pid) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is a valid process handle we own.
        let process = unsafe { OwnedHandle::from_raw_handle(raw) };
        // SAFETY: the handle is valid and has SYNCHRONIZE access; a zero wait only polls.
        match unsafe { WaitForSingleObject(process.as_raw_handle(), 0) } {
            WAIT_TIMEOUT => {}
            WAIT_OBJECT_0 => return Err(io::Error::other("the process has exited")),
            _ => return Err(io::Error::last_os_error()),
        }
        let mut result = 0;
        // SAFETY: both handles are valid for the call and `result` is a valid out pointer.
        if unsafe {
            IsProcessInJob(
                process.as_raw_handle(),
                self.0.as_raw_handle(),
                &raw mut result,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(result != 0)
    }

    /// Adds a process to the job.
    pub(crate) fn assign(&self, process: &OwnedHandle) -> io::Result<()> {
        // SAFETY: both handles are valid for the call.
        if unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), process.as_raw_handle()) } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

/// `QueryInformationJobObject` into `len` bytes at `out`.
fn query(
    job: &KillOnCloseJob,
    class: JOBOBJECTINFOCLASS,
    out: *mut std::ffi::c_void,
    len: usize,
) -> io::Result<()> {
    let len = u32::try_from(len).unwrap_or(u32::MAX);
    // SAFETY: the handle is a valid job handle and `out` points to `len` writable bytes of the struct the class names.
    if unsafe { QueryInformationJobObject(job.0.as_raw_handle(), class, out, len, ptr::null_mut()) }
        == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Spawns `command` windowless, suspended, assigned to a new [`KillOnCloseJob`] and then resumed, so every process it starts is in the job.
/// # Errors
/// Fails if the process cannot be created, put in the job, or resumed; it is killed in those cases.
pub fn spawn_in_job(command: &mut Command) -> io::Result<(Child, KillOnCloseJob)> {
    let job = KillOnCloseJob::new()?;
    command.creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW);
    let mut child = crate::spawn::spawn(command)?;
    // SAFETY: the child's process handle is valid while `child` lives, and the job handle is valid.
    let assigned =
        unsafe { AssignProcessToJobObject(job.0.as_raw_handle(), child.as_raw_handle()) } != 0;
    let started = if assigned {
        resume_threads(child.id())
    } else {
        Err(io::Error::last_os_error())
    };
    if let Err(e) = started {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e);
    }
    Ok((child, job))
}

/// Resumes every thread of the (suspended) process `pid`.
fn resume_threads(pid: u32) -> io::Result<()> {
    // SAFETY: a thread snapshot of the whole system; checked below.
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if raw == INVALID_HANDLE_VALUE || raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` is a valid snapshot handle we own.
    let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
    // SAFETY: plain data; `dwSize` is set before use as the API requires.
    let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
    entry.dwSize = u32::try_from(size_of::<THREADENTRY32>()).unwrap_or(u32::MAX);
    let mut resumed = 0usize;
    // SAFETY: the snapshot handle is valid and `entry` is a valid out pointer with its size set.
    let mut more = unsafe { Thread32First(snapshot.as_raw_handle(), &raw mut entry) } != 0;
    while more {
        if entry.th32OwnerProcessID == pid {
            // SAFETY: plain call; a null return is checked.
            let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID) };
            if !thread.is_null() {
                // SAFETY: `thread` is a valid thread handle we own.
                let thread = unsafe { OwnedHandle::from_raw_handle(thread) };
                // SAFETY: the handle has THREAD_SUSPEND_RESUME access.
                if unsafe { ResumeThread(thread.as_raw_handle()) } != u32::MAX {
                    resumed += 1;
                }
            }
        }
        // SAFETY: as for Thread32First.
        more = unsafe { Thread32Next(snapshot.as_raw_handle(), &raw mut entry) } != 0;
    }
    if resumed == 0 {
        return Err(io::Error::other(
            "the new process's thread could not be resumed",
        ));
    }
    Ok(())
}
