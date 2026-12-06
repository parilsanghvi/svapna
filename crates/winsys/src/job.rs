//! Child processes in a kill-on-close Job Object, so a timed-out child dies with its whole tree (P1.2 S33).

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::{ChildExt as _, CommandExt as _};
use std::process::{Child, Command, ExitStatus};
use std::ptr;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{ERROR_MORE_DATA, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_BASIC_PROCESS_ID_LIST,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOBOBJECTINFOCLASS, JobObjectBasicAccountingInformation,
    JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation, QueryInformationJobObject,
    SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    ResumeThread, WaitForSingleObject,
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
    start_in(KillOnCloseJob::new()?, command, resume)
}

/// [`spawn_in_job`] with its job and resume step given, so a test can make either fail.
fn start_in(
    job: KillOnCloseJob,
    command: &mut Command,
    resume: impl Fn(&Child) -> io::Result<()>,
) -> io::Result<(Child, KillOnCloseJob)> {
    command.creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW);
    let mut child = crate::spawn::spawn(command)?;
    // SAFETY: the child's process handle is valid while `child` lives, and the job handle is valid.
    let assigned =
        unsafe { AssignProcessToJobObject(job.0.as_raw_handle(), child.as_raw_handle()) } != 0;
    let started = if assigned {
        resume(&child)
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

/// How long a wait sleeps on the process handle before it checks for a cancel.
const WAIT_SLICE: Duration = Duration::from_millis(50);

/// How a [`wait_for_exit`] ended.
#[derive(Debug)]
pub enum Waited {
    /// The process exited.
    Exited(ExitStatus),
    /// The deadline passed first.
    TimedOut,
    /// `cancelled` returned true first.
    Cancelled,
}

/// Waits on `child`'s handle until it exits, `deadline` passes or `cancelled` returns true, checked every 50 ms; an exit is seen at once.
/// # Errors
/// Fails if the handle can't be waited on or the exit status can't be read.
pub fn wait_for_exit(
    child: &mut Child,
    deadline: Instant,
    cancelled: impl Fn() -> bool,
) -> io::Result<Waited> {
    loop {
        if cancelled() {
            return Ok(Waited::Cancelled);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(Waited::TimedOut);
        }
        let slice = u32::try_from(left.min(WAIT_SLICE).as_millis().max(1)).unwrap_or(u32::MAX);
        // SAFETY: the child's process handle is valid while `child` lives and has SYNCHRONIZE access.
        match unsafe { WaitForSingleObject(child.as_raw_handle(), slice) } {
            WAIT_OBJECT_0 => {
                if let Some(status) = child.try_wait()? {
                    return Ok(Waited::Exited(status));
                }
            }
            WAIT_TIMEOUT => {}
            _ => return Err(io::Error::last_os_error()),
        }
    }
}

/// Resumes the suspended child's main thread, its only thread before it runs.
fn resume(child: &Child) -> io::Result<()> {
    // SAFETY: the child owns a valid handle to its main thread, created with full access.
    if unsafe { ResumeThread(child.main_thread_handle().as_raw_handle()) } == u32::MAX {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::path::PathBuf;
    use std::process::Command;

    use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::JobObjects::{
        JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE, WaitForSingleObject,
    };

    use super::{KillOnCloseJob, SYNCHRONIZE, resume, spawn_in_job, start_in};

    /// A copy of `cmd.exe` under a name no other process has, so a leak can be found by name.
    fn unique_cmd(label: &str) -> (PathBuf, String) {
        let name = format!("svapna-perf12-{label}-{}.exe", std::process::id());
        let dir = std::env::temp_dir().join(format!("svapna-perf12-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp folder");
        let system = crate::folders::system_windows_dir().expect("Windows folder");
        let exe = dir.join(&name);
        std::fs::copy(system.join("System32").join("cmd.exe"), &exe).expect("copy cmd.exe");
        (exe, name)
    }

    /// How many running processes have the executable name `name`.
    fn running(name: &str) -> usize {
        // SAFETY: a process snapshot of the whole system; checked below.
        let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        assert!(!raw.is_null() && raw != INVALID_HANDLE_VALUE, "snapshot");
        // SAFETY: `raw` is a valid snapshot handle we own.
        let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
        // SAFETY: plain data; `dwSize` is set before use.
        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = u32::try_from(size_of::<PROCESSENTRY32W>()).unwrap_or(u32::MAX);
        let mut count = 0;
        // SAFETY: the snapshot handle is valid and `entry` is a valid out pointer with its size set.
        let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &raw mut entry) } != 0;
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&entry.szExeFile[..len]).eq_ignore_ascii_case(name) {
                count += 1;
            }
            // SAFETY: as for Process32FirstW.
            more = unsafe { Process32NextW(snapshot.as_raw_handle(), &raw mut entry) } != 0;
        }
        count
    }

    /// Whether process `pid` still runs.
    fn alive(pid: u32) -> bool {
        // SAFETY: plain call; a null return is checked.
        let raw = unsafe { OpenProcess(SYNCHRONIZE, 0, pid) };
        if raw.is_null() {
            return false;
        }
        // SAFETY: `raw` is a valid process handle we own.
        let process = unsafe { OwnedHandle::from_raw_handle(raw) };
        // SAFETY: the handle has SYNCHRONIZE access.
        unsafe { WaitForSingleObject(process.as_raw_handle(), 0) != WAIT_OBJECT_0 }
    }

    /// A kill-on-close job that holds at most one process.
    fn one_process_job() -> KillOnCloseJob {
        let job = KillOnCloseJob::new().expect("job");
        // SAFETY: the struct is plain data; all-zero is a valid start.
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        info.BasicLimitInformation.ActiveProcessLimit = 1;
        let size =
            u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).unwrap_or(u32::MAX);
        // SAFETY: the handle is valid, and `info` is the struct the class names, `size` bytes long.
        let ok = unsafe {
            SetInformationJobObject(
                job.0.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size,
            )
        };
        assert_ne!(ok, 0, "set the process limit");
        job
    }

    /// T-PERF-12 a: assigning to the job fails, so the suspended child is killed and nothing of it runs.
    #[test]
    fn perf12_assign_failure_leaves_no_process() {
        let (exe, name) = unique_cmd("assign");
        let full = one_process_job();
        let mut occupant = Command::new("ping");
        occupant.args(["-n", "30", "127.0.0.1"]);
        let (child, _occupant_job) = spawn_in_job(&mut occupant).expect("occupant");
        // SAFETY: plain call; a null return is checked.
        let raw = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, child.id()) };
        assert!(!raw.is_null(), "open the occupant");
        // SAFETY: `raw` is a valid process handle we own.
        let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
        full.assign(&handle).expect("the occupant fills the job");
        let resumed = Cell::new(false);
        let mut cmd = Command::new(&exe);
        cmd.args(["/c", "exit", "0"]);
        let r = start_in(full, &mut cmd, |c| {
            resumed.set(true);
            resume(c)
        });
        assert!(r.is_err(), "the assign should fail");
        assert!(!resumed.get(), "a child outside the job was resumed");
        assert_eq!(running(&name), 0, "the unassigned child still runs");
        let _ = std::fs::remove_file(exe);
    }

    /// T-PERF-12 b: resuming fails, so the child (already in the job) is killed and waited for.
    #[test]
    fn perf12_resume_failure_leaves_no_process() {
        let (exe, name) = unique_cmd("resume");
        let pid = Cell::new(0);
        let mut cmd = Command::new(&exe);
        cmd.args(["/c", "exit", "0"]);
        let r = start_in(KillOnCloseJob::new().expect("job"), &mut cmd, |c| {
            pid.set(c.id());
            Err(std::io::Error::other("forced resume failure"))
        });
        assert!(r.is_err(), "the resume failure is returned");
        assert_ne!(pid.get(), 0, "the resume step ran");
        assert!(!alive(pid.get()), "the child outlived its failed start");
        assert_eq!(running(&name), 0, "a copy of the child still runs");
        let _ = std::fs::remove_file(exe);
    }

    /// The real resume starts the child inside its job.
    #[test]
    fn perf12_real_resume_runs_in_job() {
        let mut cmd = Command::new("ping");
        cmd.args(["-n", "2", "127.0.0.1"]);
        let (mut child, job) =
            start_in(KillOnCloseJob::new().expect("job"), &mut cmd, resume).expect("start");
        assert!(
            job.contains_process(child.id()).unwrap_or(false),
            "in the job"
        );
        assert!(child.wait().expect("wait").success());
    }
}
