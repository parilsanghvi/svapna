//! Shared by the cases: folders holding uniquely named copies of the spy, reports, and processes found by name.

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime};

use svapna_winsys::command::{JobChild, JobCommand};
use svapna_winsys::job::{KillOnCloseJob, spawn_in_job};
use svapna_winsys::launch::process_exe_names;
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};

pub const MODE: &str = "SVAPNA_I280";
pub const OUT: &str = "SVAPNA_I280_OUT";
pub const STEPS: &str = "SVAPNA_I280_DO";
pub const CHILD: &str = "SVAPNA_I280_CHILD";
pub const LONG: Duration = Duration::from_secs(30);

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A temp folder and a copy of the spy in it, under a name no other process has.
pub struct Lab {
    pub root: PathBuf,
    pub exe: PathBuf,
    pub name: String,
}

impl Lab {
    pub fn new(label: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let id = format!("svi280-{}-{n}-{label}", std::process::id());
        let root = std::env::temp_dir().join(&id);
        std::fs::create_dir_all(&root).expect("root");
        let name = format!("{id}.exe");
        let exe = root.join(&name);
        std::fs::copy(spy_exe(), &exe).expect("copy spy");
        Self { root, exe, name }
    }

    /// A path in the folder that no earlier call gave.
    pub fn fresh(&self, name: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        self.root.join(format!("{n}-{name}"))
    }

    /// The spy's copy, asked to report to the path given back and then take `steps`.
    pub fn reporter(&self, steps: &str) -> (JobCommand, PathBuf) {
        self.reporter_at(&self.exe, steps)
    }

    pub fn reporter_at(&self, exe: impl AsRef<OsStr>, steps: &str) -> (JobCommand, PathBuf) {
        let out = self.fresh("report");
        let mut cmd = JobCommand::new(exe);
        cmd.env(MODE, "report").env(OUT, &out).env(STEPS, steps);
        (cmd, out)
    }

    pub fn running(&self) -> usize {
        pids_named(&self.name).len()
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        end_named(&self.name);
        for _ in 0..50 {
            if std::fs::remove_dir_all(&self.root).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// What a child said about itself.
#[derive(Debug, Default)]
pub struct Report {
    pub pid: u32,
    pub args: Vec<OsString>,
    pub crt: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
    pub cwd: OsString,
    pub std: Vec<u32>,
}

impl Report {
    pub fn read(path: &Path) -> Self {
        assert!(
            wait_for(LONG, || path.exists()),
            "the child wrote no report"
        );
        let mut r = Self::default();
        for line in std::fs::read_to_string(path).expect("report").lines() {
            let (kind, value) = line.split_once(' ').expect("a report line");
            match kind {
                "pid" => r.pid = value.parse().expect("pid"),
                "arg" => r.args.push(unhex(value)),
                "crt" => r.crt.push(unhex(value)),
                "env" => {
                    let (k, v) = value.split_once('=').expect("a variable");
                    r.env.push((unhex(k), unhex(v)));
                }
                "cwd" => r.cwd = unhex(value),
                "std" => r.std.push(value.parse().expect("a handle type")),
                other => panic!("unknown line {other}"),
            }
        }
        r
    }
}

fn unhex(text: &str) -> OsString {
    let units: Vec<u16> = (0..text.len() / 4)
        .map(|i| u16::from_str_radix(&text[i * 4..i * 4 + 4], 16).expect("hex"))
        .collect();
    OsString::from_wide(&units)
}

pub fn start(cmd: &JobCommand) -> (JobChild, KillOnCloseJob) {
    spawn_in_job(cmd).expect("start")
}

/// Runs a reporting child to its end and reads its report.
pub fn run(cmd: &JobCommand, out: &Path) -> Report {
    let (mut child, _job) = start(cmd);
    assert!(child.wait().expect("wait").success());
    Report::read(out)
}

pub fn wait_for(limit: Duration, done: impl FnMut() -> bool) -> bool {
    poll(limit, Duration::from_millis(5), done)
}

/// Polls as often as it can, for a moment that must not be missed.
pub fn wait_for_fast(limit: Duration, done: impl FnMut() -> bool) -> bool {
    poll(limit, Duration::ZERO, done)
}

fn poll(limit: Duration, pause: Duration, mut done: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + limit;
    loop {
        if done() {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(pause);
    }
}

pub fn pids_named(name: &str) -> Vec<u32> {
    process_exe_names()
        .expect("snapshot")
        .into_iter()
        .filter(|(_, n)| n.eq_ignore_ascii_case(name))
        .map(|(pid, _)| pid)
        .collect()
}

/// Ends the processes running under the unique `name`, and no others.
pub fn end_named(name: &str) {
    assert!(name.starts_with("svi280-"), "only this test's own names");
    for pid in pids_named(name) {
        // SAFETY: plain calls; a null handle is skipped and a valid one is closed once.
        unsafe {
            let process = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if !process.is_null() {
                TerminateProcess(process, 1);
                windows_sys::Win32::Foundation::CloseHandle(process);
            }
        }
    }
}

pub fn alive(pid: u32, name: &str) -> bool {
    pids_named(name).contains(&pid)
}

/// The same child through Rust's own `Command`, the reference for what a child should get.
pub fn reference(lab: &Lab, change: impl Fn(&mut Command)) -> Report {
    let out = lab.fresh("reference");
    let mut cmd = Command::new(&lab.exe);
    cmd.env(MODE, "report").env(OUT, &out).env(STEPS, "");
    change(&mut cmd);
    assert!(cmd.status().expect("reference").success());
    Report::read(&out)
}

pub fn spy_exe() -> PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    exe.ancestors()
        .skip(1)
        .take(4)
        .find_map(|root| {
            let mut found = Vec::new();
            find_spy(root, 3, &mut found);
            found.into_iter().max().map(|(_, path)| path)
        })
        .expect("p2_3_spy- test binary not built; build the crate's tests first")
}

fn find_spy(dir: &Path, depth: u32, found: &mut Vec<(SystemTime, PathBuf)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if depth > 0 {
                find_spy(&path, depth - 1, found);
            }
        } else if name.starts_with("p2_3_spy-")
            && path.extension().is_some_and(|x| x == "exe")
            && let Ok(at) = e.metadata().and_then(|m| m.modified())
        {
            found.push((at, path));
        }
    }
}
