//! The P2.3 launch spy: alone it does nothing; copied next to a `spy.on` marker and launched, it records its jobs, console, standard handles and every other handle it holds, then acts on its steps.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    unsafe_code,
    reason = "the spy inspects its own handles, jobs and console through Win32 (winsys tests may use unsafe, P1.0 M2)"
)]

#[path = "i280/helper.rs"]
mod i280;

use std::io::Read as _;
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use windows_sys::Win32::Foundation::{CompareObjectHandles, GetHandleInformation, HANDLE};
use windows_sys::Win32::Storage::FileSystem::{GetFileType, GetFinalPathNameByHandleW};
use windows_sys::Win32::System::Console::{
    GetConsoleWindow, GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::System::JobObjects::{
    IsProcessInJob, JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicAccountingInformation,
    JobObjectExtendedLimitInformation, QueryInformationJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_BREAKAWAY_FROM_JOB, GetCurrentProcess, GetProcessId, GetThreadId,
};

fn main() -> ExitCode {
    if let Some(mode) = std::env::var_os(i280::MODE) {
        return i280::run(&mode);
    }
    let Ok(exe) = std::env::current_exe() else {
        return ExitCode::SUCCESS;
    };
    let dir = exe.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    if !dir.join("spy.on").exists() {
        return ExitCode::SUCCESS;
    }
    let steps = std::env::args().next_back().unwrap_or_default();
    let mut report: Vec<(String, String)> = inspect();
    let mut put = |k: &str, v: String| report.push((k.to_owned(), v));
    let mut code = 0u8;
    for step in steps.split(';').filter(|s| !s.is_empty()) {
        let (name, value) = step.split_once('=').unwrap_or((step, ""));
        match name {
            "sleep" => std::thread::sleep(Duration::from_millis(value.parse().unwrap_or(0))),
            "exit" => code = value.parse().unwrap_or(0),
            "grandchild" => {
                let started = std::process::Command::new(&exe)
                    .arg(value.replace('+', ";"))
                    .spawn();
                put(
                    "grandchild",
                    started.map_or_else(|_| String::new(), |c| c.id().to_string()),
                );
            }
            "breakaway" => {
                let r = std::process::Command::new(&exe)
                    .arg("exit=0")
                    .creation_flags(CREATE_BREAKAWAY_FROM_JOB)
                    .spawn();
                let outcome = match r {
                    Ok(mut c) => {
                        let _ = c.wait();
                        "started".to_owned()
                    }
                    Err(e) => e.raw_os_error().unwrap_or(-1).to_string(),
                };
                put("breakaway", outcome);
                let plain = std::process::Command::new(&exe).arg("exit=0").spawn();
                put(
                    "plain",
                    plain.is_ok_and(|mut c| c.wait().is_ok()).to_string(),
                );
            }
            "readstdin" => {
                let mut buf = Vec::new();
                let ok = std::io::stdin().read_to_end(&mut buf).is_ok();
                put("stdinRead", ok.to_string());
                put("stdinBytes", buf.len().to_string());
            }
            _ => {}
        }
    }
    let text: String = report.iter().fold(String::new(), |mut t, (k, v)| {
        t.push_str(k);
        t.push('=');
        t.push_str(v);
        t.push('\n');
        t
    });
    let _ = std::fs::write(dir.join(format!("report-{}.txt", std::process::id())), text);
    ExitCode::from(code)
}

#[expect(clippy::too_many_lines, reason = "one probe of every handle kind")]
fn inspect() -> Vec<(String, String)> {
    let mut in_job = 0;
    // SAFETY: the current-process pseudo handle, a null job meaning any job, and a valid out pointer.
    unsafe { IsProcessInJob(GetCurrentProcess(), std::ptr::null_mut(), &raw mut in_job) };
    // SAFETY: plain data; all-zero is valid.
    let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    let size = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).unwrap_or(0);
    // SAFETY: a null job queries the job this process is in; `info` is the struct the class names.
    let queried = unsafe {
        QueryInformationJobObject(
            std::ptr::null_mut(),
            JobObjectExtendedLimitInformation,
            (&raw mut info).cast(),
            size,
            std::ptr::null_mut(),
        )
    } != 0;
    let flags = info.BasicLimitInformation.LimitFlags;
    // SAFETY: plain calls on this process's standard handles.
    let (stdin, stdout, stderr) = unsafe {
        (
            GetStdHandle(STD_INPUT_HANDLE),
            GetStdHandle(STD_OUTPUT_HANDLE),
            GetStdHandle(STD_ERROR_HANDLE),
        )
    };
    // SAFETY: plain calls on handles this process holds.
    let same_out = unsafe { CompareObjectHandles(stdout, stderr) } != 0;
    // SAFETY: as above.
    let in_is_out = unsafe { CompareObjectHandles(stdin, stdout) } != 0;
    // SAFETY: plain call.
    let console = !unsafe { GetConsoleWindow() }.is_null();
    let std_values = [stdin as usize, stdout as usize, stderr as usize];
    let mut jobs = 0;
    let mut processes = 0;
    let mut threads = 0;
    let mut pipes = 0;
    let mut files: Vec<String> = Vec::new();
    for v in (4usize..=16_384).step_by(4) {
        if std_values.contains(&v) {
            continue;
        }
        let h = v as HANDLE;
        let mut f = 0u32;
        // SAFETY: probing a handle value; an invalid one just fails.
        if unsafe { GetHandleInformation(h, &raw mut f) } == 0 {
            continue;
        }
        // SAFETY: plain data; all-zero is valid.
        let mut acct: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { std::mem::zeroed() };
        let asize = u32::try_from(size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>()).unwrap_or(0);
        // SAFETY: succeeds only when `h` is a job handle.
        if unsafe {
            QueryInformationJobObject(
                h,
                JobObjectBasicAccountingInformation,
                (&raw mut acct).cast(),
                asize,
                std::ptr::null_mut(),
            )
        } != 0
        {
            jobs += 1;
            continue;
        }
        // SAFETY: returns 0 unless `h` is a process handle.
        if unsafe { GetProcessId(h) } != 0 {
            processes += 1;
            continue;
        }
        // SAFETY: returns 0 unless `h` is a thread handle.
        if unsafe { GetThreadId(h) } != 0 {
            threads += 1;
            continue;
        }
        // SAFETY: valid for any handle; unknown for non-files.
        match unsafe { GetFileType(h) } {
            3 => pipes += 1,
            1 => {
                let mut buf = vec![0u16; 1024];
                // SAFETY: `buf` has room for 1024 units.
                let n = unsafe { GetFinalPathNameByHandleW(h, buf.as_mut_ptr(), 1024, 0) } as usize;
                if n > 0 && n < buf.len() {
                    files.push(String::from_utf16_lossy(&buf[..n]));
                }
            }
            _ => {}
        }
    }
    // SAFETY: plain call.
    let stdin_type = unsafe { GetFileType(stdin) };
    let mut out: Vec<(String, String)> = vec![
        ("pid".into(), std::process::id().to_string()),
        ("inJob".into(), (in_job != 0).to_string()),
        ("limitsQueried".into(), queried.to_string()),
        (
            "killOnClose".into(),
            (flags & JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE != 0).to_string(),
        ),
        (
            "breakawayOk".into(),
            (flags & JOB_OBJECT_LIMIT_BREAKAWAY_OK != 0).to_string(),
        ),
        (
            "silentBreakawayOk".into(),
            (flags & JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK != 0).to_string(),
        ),
        ("stdinType".into(), stdin_type.to_string()),
        ("sameOut".into(), same_out.to_string()),
        ("stdinIsOut".into(), in_is_out.to_string()),
        ("console".into(), console.to_string()),
        ("jobs".into(), jobs.to_string()),
        ("processes".into(), processes.to_string()),
        ("threads".into(), threads.to_string()),
        ("pipes".into(), pipes.to_string()),
    ];
    out.extend(files.into_iter().map(|f| ("file".to_owned(), f)));
    out
}
