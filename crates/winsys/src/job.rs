//! Child processes in a kill-on-close Job Object, so a timed-out child dies with its whole tree (P1.2 S33).

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::ExitStatus;
use std::ptr;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{ERROR_MORE_DATA, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::JobObjects::{
    CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_BASIC_PROCESS_ID_LIST,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOBOBJECTINFOCLASS, JobObjectBasicAccountingInformation,
    JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation, QueryInformationJobObject,
    SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, WaitForSingleObject,
};

use crate::command::{JobChild, JobCommand};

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

    pub(crate) fn raw(&self) -> HANDLE {
        self.0.as_raw_handle()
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

/// Starts `command` windowless inside a new [`KillOnCloseJob`], so it and every process it starts are in the job from the moment they exist.
/// # Errors
/// Fails if the job or the process can't be created; no process is then left.
pub fn spawn_in_job(command: &JobCommand) -> io::Result<(JobChild, KillOnCloseJob)> {
    let job = KillOnCloseJob::new()?;
    let child = command.start(&[&job])?;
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
    child: &JobChild,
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
        if let Some(status) = child.exit_within(slice)? {
            return Ok(Waited::Exited(status));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use windows_sys::Win32::System::JobObjects::JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};

    use super::*;

    /// A folder with a copy of `cmd.exe` under a name no other process has, so what is left of it is found by name.
    struct Lab {
        dir: PathBuf,
        exe: PathBuf,
        name: String,
    }

    impl Lab {
        fn new() -> Self {
            let id = format!("svapna-full-{}", std::process::id());
            let dir = std::env::temp_dir().join(&id);
            std::fs::create_dir_all(&dir).expect("temp folder");
            let name = format!("{id}.exe");
            let exe = dir.join(&name);
            let system = crate::folders::system_windows_dir().expect("Windows folder");
            std::fs::copy(system.join("System32").join("cmd.exe"), &exe).expect("copy cmd.exe");
            Self { dir, exe, name }
        }

        fn command(&self, line: &str) -> JobCommand {
            let mut cmd = JobCommand::new(&self.exe);
            cmd.args(["/d", "/c", line]).current_dir(&self.dir);
            cmd
        }

        fn running(&self) -> usize {
            crate::launch::process_exe_names()
                .expect("snapshot")
                .iter()
                .filter(|(_, name)| name.eq_ignore_ascii_case(&self.name))
                .count()
        }
    }

    impl Drop for Lab {
        fn drop(&mut self) {
            for _ in 0..50 {
                if std::fs::remove_dir_all(&self.dir).is_ok() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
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
                job.raw(),
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size,
            )
        };
        assert_ne!(ok, 0, "set the process limit");
        job
    }

    fn handles() -> u32 {
        let mut count = 0;
        // SAFETY: the current-process pseudo handle and a valid out pointer.
        let ok = unsafe { GetProcessHandleCount(GetCurrentProcess(), &raw mut count) };
        assert_ne!(ok, 0, "handle count");
        count
    }

    /// PS-T7: a job that is full, the command's own or the agent job around it, refuses the start, and the program never runs (PS4).
    #[test]
    fn ps_t7_full_job_refuses_the_start() {
        let lab = Lab::new();
        let full = one_process_job();
        // A `set /p` on an open pipe waits until its job ends it.
        let mut occupant = lab.command("set /p x=");
        occupant.stdin(crate::command::Stdio::Piped);
        let occupied = occupant
            .start(&[&full])
            .expect("the first process fits the job");
        assert_eq!(full.active_processes().expect("count"), 1);
        assert_eq!(lab.running(), 1);

        let marker = lab.dir.join("ran.txt");
        let cmd = lab.command("echo ran>ran.txt");
        let free = KillOnCloseJob::new().expect("job");
        for (row, jobs) in [
            ("a the command's job is full", [&free, &full]),
            ("b the agent job is full", [&full, &free]),
            ("the full job alone", [&full, &full]),
        ] {
            let jobs = if row.starts_with("the") {
                &jobs[..1]
            } else {
                &jobs[..]
            };
            assert!(cmd.start(jobs).is_err(), "{row}: started");
            assert_eq!(lab.running(), 1, "{row}: a process is left");
            assert_eq!(free.active_processes().expect("count"), 0, "{row}");
        }
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(lab.running(), 1, "a process turned up later");
        assert!(!marker.exists(), "the refused program ran");

        let steady = (0..5).any(|_| {
            let before = handles();
            for _ in 0..50 {
                assert!(cmd.start(&[&free, &full]).is_err());
            }
            handles() < before + 25
        });
        assert!(steady, "failed starts leave handles open");

        drop(full);
        drop(occupied);
        let (mut child, _job) = spawn_in_job(&cmd).expect("the program itself is fine");
        assert!(child.wait().expect("wait").success());
        assert!(marker.exists(), "the control run writes the marker");
    }
}
