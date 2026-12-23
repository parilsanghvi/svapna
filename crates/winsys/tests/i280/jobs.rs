//! The jobs a child is created in and the handles it inherits (PS-T5, PS-T6, PS-T9, PS-T10).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::File;
use std::io::Read as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle, RawHandle};
use std::process::Command;
use std::sync::Barrier;
use std::sync::mpsc::channel;
use std::time::Duration;

use svapna_winsys::command::{JobCommand, Stdio};
use svapna_winsys::job::{KillOnCloseJob, spawn_in_job};
use svapna_winsys::launch::{Launch, LaunchedProcess, launch};
use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
use windows_sys::Win32::System::JobObjects::CreateJobObjectW;

use super::h::{self, LONG, Lab, MODE};

type Facts = BTreeMap<String, Vec<String>>;

/// Starts the plain launch spy through `launch`.
fn launched(
    lab: &Lab,
    steps: &str,
    more: &[(&str, &str)],
    jobs: &[&KillOnCloseJob],
) -> (LaunchedProcess, File) {
    let mut env: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    env.extend(more.iter().map(|(k, v)| (k.into(), v.into())));
    let line = OsString::from(format!("\"{}\" {steps}", lab.exe.display()));
    launch(&Launch {
        application: &lab.exe,
        command_line: &line,
        current_dir: &lab.root,
        environment: &env,
        jobs,
    })
    .expect("launch")
}

/// The launch spy's reports, taken out of the folder.
fn take_reports(lab: &Lab, count: usize) -> Vec<Facts> {
    let files = || {
        std::fs::read_dir(&lab.root)
            .expect("dir")
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("report-"))
                    && std::fs::metadata(p).is_ok_and(|m| m.len() > 0)
            })
            .collect::<Vec<_>>()
    };
    assert!(
        h::wait_for(LONG, || files().len() >= count),
        "{} of {count} reports",
        files().len()
    );
    files()
        .into_iter()
        .map(|path| {
            let mut facts = Facts::new();
            for line in std::fs::read_to_string(&path).expect("report").lines() {
                let (k, v) = line.split_once('=').expect("a fact");
                facts.entry(k.to_owned()).or_default().push(v.to_owned());
            }
            std::fs::remove_file(&path).expect("take the report");
            facts
        })
        .collect()
}

fn one<'a>(facts: &'a Facts, key: &str) -> &'a str {
    facts
        .get(key)
        .and_then(|v| v.first())
        .map_or("", String::as_str)
}

fn spy_lab(label: &str) -> Lab {
    let lab = Lab::new(label);
    std::fs::write(lab.root.join("spy.on"), "").expect("marker");
    lab
}

/// PS-T5: child and grandchild are in a kill-on-close job from their first instruction, and neither can leave it (PS1, J4).
#[test]
fn ps_t5_in_the_job_from_the_start() {
    let lab = spy_lab("t5");
    for i in 0..20 {
        let agent = KillOnCloseJob::new().expect("agent job");
        let command = KillOnCloseJob::new().expect("command job");
        let mut cmd = JobCommand::new(&lab.exe);
        cmd.arg("grandchild=sleep+100;sleep=100");
        let (mut child, job) = h::start(&cmd);
        assert!(child.wait().expect("wait").success());
        let (process, _out) = launched(
            &lab,
            "grandchild=sleep+100;sleep=100",
            &[],
            &[&agent, &command],
        );
        assert_eq!(process.wait(LONG).expect("wait"), Some(0));
        for facts in take_reports(&lab, 4) {
            assert_eq!(one(&facts, "inJob"), "true", "round {i}: {facts:?}");
            assert_eq!(one(&facts, "killOnClose"), "true", "round {i}: {facts:?}");
            assert_eq!(one(&facts, "breakawayOk"), "false", "round {i}");
            assert_eq!(one(&facts, "silentBreakawayOk"), "false", "round {i}");
        }
        drop(job);
    }
    let mut cmd = JobCommand::new(&lab.exe);
    cmd.arg("breakaway");
    let (mut child, _job) = h::start(&cmd);
    child.wait().expect("wait");
    let tried: Vec<Facts> = take_reports(&lab, 2)
        .into_iter()
        .filter(|f| f.contains_key("breakaway"))
        .collect();
    assert_eq!(one(&tried[0], "breakaway"), "5", "leaving wasn't refused");
}

/// PS-T6: each command's job is inside the agent job, and svapna's own process is in neither (PS2, J1, J2, J5).
#[test]
fn ps_t6_command_job_inside_agent_job() {
    let lab = Lab::new("t6");
    let agent = KillOnCloseJob::new().expect("agent job");
    let first_job = KillOnCloseJob::new().expect("first job");
    let second_job = KillOnCloseJob::new().expect("second job");
    let (first, _out1) = launched(&lab, "", &[(MODE, "sleep")], &[&agent, &first_job]);
    let (second, _out2) = launched(&lab, "", &[(MODE, "sleep")], &[&agent, &second_job]);
    let mut cmd = JobCommand::new(&lab.exe);
    cmd.env(MODE, "sleep");
    let (mut own, own_job) = h::start(&cmd);

    let inside = |job: &KillOnCloseJob, pid| job.contains_process(pid).expect("job check");
    assert!(inside(&agent, first.pid()) && inside(&agent, second.pid()));
    assert!(inside(&first_job, first.pid()) && !inside(&first_job, second.pid()));
    assert!(inside(&second_job, second.pid()) && !inside(&second_job, first.pid()));
    assert!(!inside(&agent, own.id()), "svapna's own process (J5)");
    assert!(inside(&own_job, own.id()));

    drop(first_job);
    assert!(
        first.wait(LONG).expect("wait").is_some(),
        "ended by its job"
    );
    assert_eq!(second.wait(Duration::from_millis(300)).expect("wait"), None);
    drop(agent);
    assert!(second.wait(LONG).expect("wait").is_some());
    std::thread::sleep(Duration::from_millis(300));
    assert!(own.try_wait().expect("own").is_none());
    drop(own_job);
    assert!(h::wait_for(LONG, || lab.running() == 0));
}

fn inheritable(handle: RawHandle) {
    // SAFETY: a valid handle, marked inheritable on purpose.
    let ok = unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
    assert_ne!(ok, 0, "mark a handle inheritable");
}

/// PS-T9: with a file, a pipe, a job and a process open and inheritable here, a child gets only its three standard handles (PS6, X10).
#[test]
fn ps_t9_only_standard_handles() {
    let lab = spy_lab("t9");
    let file = File::create(lab.root.join("other-file.txt")).expect("file");
    let (read, write) = std::io::pipe().expect("pipe");
    // SAFETY: null attributes and name; the handle is checked and owned.
    let job = unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        assert!(!raw.is_null(), "job");
        OwnedHandle::from_raw_handle(raw)
    };
    let sleeper_lab = Lab::new("t9s");
    let mut sleeper = Command::new(&sleeper_lab.exe)
        .env(MODE, "sleep")
        .spawn()
        .expect("sleeper");
    for handle in [
        file.as_raw_handle(),
        read.as_raw_handle(),
        write.as_raw_handle(),
        job.as_raw_handle(),
        sleeper.as_raw_handle(),
    ] {
        inheritable(handle);
    }

    let has_file = |f: &Facts| {
        f.get("file")
            .is_some_and(|all| all.iter().any(|p| p.contains("other-file")))
    };
    let out = Command::new(&lab.exe)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("reference");
    assert!(out.status.success());
    let reference = take_reports(&lab, 1).remove(0);
    assert!(has_file(&reference), "the probe can't see an extra file");
    assert_ne!(one(&reference, "jobs"), "0", "nor an extra job");
    assert_ne!(one(&reference, "processes"), "0", "nor a process");

    let mut cmd = JobCommand::new(&lab.exe);
    cmd.stdout(Stdio::Piped).stderr(Stdio::Piped);
    let (mut child, _job) = h::start(&cmd);
    assert!(child.wait().expect("wait").success());
    let agent = KillOnCloseJob::new().expect("agent job");
    let command = KillOnCloseJob::new().expect("command job");
    let (process, _out) = launched(&lab, "", &[], &[&agent, &command]);
    assert_eq!(process.wait(LONG).expect("wait"), Some(0));
    for facts in take_reports(&lab, 2) {
        assert!(!has_file(&facts), "{facts:?}");
        for kind in ["jobs", "processes", "threads", "pipes"] {
            assert_eq!(one(&facts, kind), "0", "{kind}: {facts:?}");
        }
    }
    sleeper.kill().expect("end the sleeper");
    sleeper.wait().expect("sleeper");
}

/// PS-T10: children started at the same moment don't hold each other's pipes (PS6, X10).
#[test]
fn ps_t10_children_started_together() {
    const TOGETHER: usize = 8;
    let lab = Lab::new("t10");
    for round in 0..10 {
        let together = Barrier::new(TOGETHER);
        let mut started: Vec<_> = std::thread::scope(|s| {
            let threads: Vec<_> = (0..TOGETHER)
                .map(|_| {
                    s.spawn(|| {
                        let (mut cmd, _) = lab.reporter("eof");
                        cmd.stdin(Stdio::Piped)
                            .stdout(Stdio::Piped)
                            .stderr(Stdio::Piped);
                        together.wait();
                        spawn_in_job(&cmd).expect("start")
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().expect("t")).collect()
        });
        while let Some((mut child, _job)) = started.pop() {
            drop(child.stdin.take());
            let mut pipes = [child.stdout.take(), child.stderr.take()];
            let (ended, end) = channel();
            std::thread::spawn(move || {
                for pipe in pipes.iter_mut().flatten() {
                    let _ = pipe.read_to_end(&mut Vec::new());
                }
                let _ = ended.send(());
            });
            assert!(
                end.recv_timeout(Duration::from_secs(5)).is_ok(),
                "round {round}: {} other children hold a pipe of this one",
                started.len()
            );
            assert!(child.wait().expect("wait").success());
            for (other, _) in &mut started {
                assert!(
                    other.try_wait().expect("other").is_none(),
                    "round {round}: closing one input ended another child"
                );
            }
        }
    }
}

/// A running child is in the process list under its unique name, so an empty answer means that none is left (PS-T1 to PS-T4).
#[test]
fn ps_t1_a_running_child_is_found_by_name() {
    let lab = Lab::new("named");
    let mut cmd = JobCommand::new(&lab.exe);
    cmd.env(MODE, "sleep");
    let (child, job) = h::start(&cmd);
    assert_eq!(h::pids_named(&lab.name), [child.id()]);
    drop(job);
    assert!(h::wait_for(LONG, || lab.running() == 0));
}
