//! P2.3 launch cases (T-P2.3-21, 23, 28, 29, 45, 46, 47) from docs/specs/p2.3-shell-tests.md: the spy started by `launch` reports its jobs, console and handles.
#![expect(
    unsafe_code,
    reason = "the leak case makes handles inheritable on purpose (winsys tests may use unsafe, P1.0 M2)"
)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Read as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use svapna_winsys::job::KillOnCloseJob;
use svapna_winsys::launch::{Launch, LaunchedProcess, launch};
use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::JobObjects::CreateJobObjectW;

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Lab {
    root: PathBuf,
    spy: PathBuf,
}

impl Lab {
    fn new(label: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("svp23w-{}-{n}-{label}", std::process::id()));
        std::fs::create_dir_all(&root).expect("root");
        let spy = root.join("spy.exe");
        std::fs::copy(spy_exe(), &spy).expect("copy spy");
        std::fs::write(root.join("spy.on"), "").expect("marker");
        Self { root, spy }
    }

    fn start(&self, steps: &str, jobs: &[&KillOnCloseJob]) -> (LaunchedProcess, std::fs::File) {
        let line = OsString::from(format!("\"{}\" {steps}", self.spy.display()));
        let env: Vec<(OsString, OsString)> = std::env::vars_os().collect();
        launch(&Launch {
            application: &self.spy,
            command_line: &line,
            current_dir: &self.root,
            environment: &env,
            jobs,
        })
        .expect("launch")
    }

    fn run(&self, steps: &str, jobs: &[&KillOnCloseJob]) -> Vec<BTreeMap<String, Vec<String>>> {
        let (p, mut out) = self.start(steps, jobs);
        let mut sink = Vec::new();
        let _ = out.read_to_end(&mut sink);
        assert!(
            p.wait(Duration::from_secs(30)).expect("wait").is_some(),
            "the spy did not exit"
        );
        self.reports()
    }

    fn reports(&self) -> Vec<BTreeMap<String, Vec<String>>> {
        let mut all = Vec::new();
        for e in std::fs::read_dir(&self.root)
            .expect("dir")
            .filter_map(Result::ok)
        {
            if e.file_name().to_string_lossy().starts_with("report-") {
                let text = std::fs::read_to_string(e.path()).expect("report");
                let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
                for line in text.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        map.entry(k.to_owned()).or_default().push(v.to_owned());
                    }
                }
                all.push(map);
            }
        }
        all
    }

    fn clear(&self) {
        for e in std::fs::read_dir(&self.root)
            .expect("dir")
            .filter_map(Result::ok)
        {
            if e.file_name().to_string_lossy().starts_with("report-") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.root).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn one(m: &BTreeMap<String, Vec<String>>, k: &str) -> String {
    m.get(k)
        .and_then(|v| v.first())
        .cloned()
        .unwrap_or_default()
}

fn spy_exe() -> PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for root in exe.ancestors().skip(1).take(4) {
        find_spy(root, 3, &mut best);
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, p)| p)
        .expect("p2_3_spy- test binary not built; build the crate's tests first")
}

fn find_spy(dir: &Path, depth: u32, best: &mut Option<(std::time::SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if depth > 0 {
                find_spy(&p, depth - 1, best);
            }
        } else if name.starts_with("p2_3_spy-")
            && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            && let Ok(m) = e.metadata().and_then(|m| m.modified())
            && best.as_ref().is_none_or(|(t, _)| m > *t)
        {
            *best = Some((m, p));
        }
    }
}

/// T-P2.3-21, 23, 28: standard input is the null device, output and error are one pipe, and there is no visible console window (X6, X7, X9).
#[test]
fn t21_t23_t28_standard_handles_and_console() {
    let lab = Lab::new("std");
    let agent = KillOnCloseJob::new().expect("agent");
    let cmd = KillOnCloseJob::new().expect("command");
    let reports = lab.run("readstdin", &[&agent, &cmd]);
    let r = &reports[0];
    assert_eq!(one(r, "stdinType"), "2", "stdin is not a character device");
    assert_eq!(one(r, "stdinRead"), "true");
    assert_eq!(one(r, "stdinBytes"), "0");
    assert_eq!(
        one(r, "sameOut"),
        "true",
        "stdout and stderr are not one pipe"
    );
    assert_eq!(one(r, "stdinIsOut"), "false");
    assert_eq!(
        one(r, "console"),
        "false",
        "the process has a console window"
    );
}

/// T-P2.3-29: a child inherits only its three standard handles, even when the daemon holds inheritable ones (X10, J1, J3).
#[test]
fn t29_only_standard_handles() {
    let lab = Lab::new("leak");
    let leak = std::fs::File::create(lab.root.join("leak-p23.txt")).expect("leak file");
    // SAFETY: the handle is valid; this marks it inheritable on purpose.
    let ok = unsafe {
        SetHandleInformation(
            leak.as_raw_handle(),
            HANDLE_FLAG_INHERIT,
            HANDLE_FLAG_INHERIT,
        )
    };
    assert_ne!(ok, 0);
    let sa = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).expect("size"),
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: 1,
    };
    // SAFETY: inheritable attributes, no name.
    let raw = unsafe { CreateJobObjectW(&raw const sa, std::ptr::null()) };
    assert!(!raw.is_null());
    // SAFETY: a valid job handle we own.
    let leaked_job = unsafe { OwnedHandle::from_raw_handle(raw) };
    let agent = KillOnCloseJob::new().expect("agent");
    let cmd = KillOnCloseJob::new().expect("command");
    let other = Lab::new("other");
    let (other_p, _other_out) = other.start("sleep=3000", &[&agent]);
    let reports = lab.run("", &[&agent, &cmd]);
    let r = &reports[0];
    assert_eq!(one(r, "jobs"), "0", "a job handle was inherited");
    assert_eq!(one(r, "processes"), "0", "a process handle was inherited");
    assert_eq!(one(r, "threads"), "0", "a thread handle was inherited");
    assert_eq!(
        one(r, "pipes"),
        "0",
        "another pipe was inherited (another run's output?)"
    );
    let files = r.get("file").cloned().unwrap_or_default();
    assert!(!files.iter().any(|f| f.contains("leak-p23")), "{files:?}");
    drop(leaked_job);
    drop(leak);
    let _ = other_p.wait(Duration::from_secs(10));
}

/// T-P2.3-45, 47: the process is inside both jobs from its first instruction, the jobs kill on close and allow no breakaway, and a grandchild started at once is inside too (J1, J2, J3, J4, N2).
#[test]
fn t45_t47_jobs_from_first_instruction() {
    let lab = Lab::new("jobs");
    let agent = KillOnCloseJob::new().expect("agent");
    let cmd = KillOnCloseJob::new().expect("command");
    let (p, _out) = lab.start("sleep=1500", &[&agent, &cmd]);
    assert!(agent.contains_process(p.pid()).expect("agent check"));
    assert!(cmd.contains_process(p.pid()).expect("command check"));
    assert!(!agent.contains_process(std::process::id()).expect("self"));
    assert!(p.wait(Duration::from_secs(10)).expect("wait").is_some());
    let r = &lab.reports()[0];
    assert_eq!(one(r, "inJob"), "true");
    assert_eq!(one(r, "limitsQueried"), "true");
    assert_eq!(one(r, "killOnClose"), "true");
    assert_eq!(one(r, "breakawayOk"), "false");
    assert_eq!(one(r, "silentBreakawayOk"), "false");
    lab.clear();
    for i in 0..100 {
        let agent = KillOnCloseJob::new().expect("agent");
        let cmd = KillOnCloseJob::new().expect("command");
        let (p, _out) = lab.start("grandchild=sleep+300", &[&agent, &cmd]);
        assert!(p.wait(Duration::from_secs(10)).expect("wait").is_some());
        let mut grandchild = None;
        for _ in 0..200 {
            let reps = lab.reports();
            grandchild = reps.into_iter().find(|m| !m.contains_key("grandchild"));
            if grandchild.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let g = grandchild.unwrap_or_else(|| panic!("iteration {i}: no grandchild report"));
        assert_eq!(
            one(&g, "inJob"),
            "true",
            "iteration {i}: a grandchild started outside the jobs"
        );
        assert_eq!(one(&g, "killOnClose"), "true", "iteration {i}");
        drop(cmd);
        drop(agent);
        lab.clear();
    }
}

/// T-P2.3-46: a request to break away is refused with access denied, and a plain child starts inside (J4, A10).
#[test]
fn t46_breakaway_refused() {
    let lab = Lab::new("break");
    let agent = KillOnCloseJob::new().expect("agent");
    let cmd = KillOnCloseJob::new().expect("command");
    let reports = lab.run("breakaway", &[&agent, &cmd]);
    let r = reports
        .iter()
        .find(|m| m.contains_key("breakaway"))
        .expect("report");
    assert_eq!(
        one(r, "breakaway"),
        "5",
        "breakaway was not refused with access denied"
    );
    assert_eq!(one(r, "plain"), "true");
}

/// T-P2.3-47 (static): both jobs are created without a name, so no process can open them by name (J1, J4).
#[test]
fn t47_jobs_unnamed() {
    let src = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("job.rs"),
    )
    .expect("job.rs");
    assert!(
        src.contains("CreateJobObjectW(ptr::null(), ptr::null())"),
        "a job is created with a name or attributes"
    );
}
