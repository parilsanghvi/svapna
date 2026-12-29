//! `JobChild`, its job and `wait_for_exit` (PS-T18 to PS-T21).

use std::io::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use svapna_winsys::command::{JobCommand, Stdio};
use svapna_winsys::job::{Waited, wait_for_exit};

use super::h::{self, LONG, Lab, MODE, Report};

fn sleeper(lab: &Lab) -> JobCommand {
    let mut cmd = JobCommand::new(&lab.exe);
    cmd.env(MODE, "sleep");
    cmd
}

/// PS-T18: the pid, and the exit code from `wait` and `try_wait` (PS12).
#[test]
fn ps_t18_id_and_exit_codes() {
    let lab = Lab::new("t18");
    for code in [0u32, 3, 259, 0xC000_0005] {
        let (cmd, out) = lab.reporter(&format!("exit={code}"));
        let (mut child, _job) = h::start(&cmd);
        assert_eq!(Report::read(&out).pid, child.id());
        let mut polled = None;
        assert!(
            h::wait_for(LONG, || {
                polled = child.try_wait().expect("try_wait");
                polled.is_some()
            }),
            "exit code {code} was taken for a running child"
        );
        let want = Some(code.cast_signed());
        assert_eq!(polled.and_then(|s| s.code()), want);
        assert_eq!(child.wait().expect("wait").code(), want);
        assert_eq!(child.wait().expect("second wait").code(), want);
        let after = child.try_wait().expect("try_wait after wait");
        assert_eq!(after.and_then(|s| s.code()), want);
    }
    let (mut child, _job) = h::start(&sleeper(&lab));
    assert!(child.try_wait().expect("try_wait").is_none());
}

/// PS-T18 e: `wait` closes standard input first, so a child that reads it to the end exits (PS12).
#[test]
fn ps_t18_wait_closes_the_input() {
    let lab = Lab::new("t18e");
    let (mut cmd, _) = lab.reporter("eof");
    cmd.stdin(Stdio::Piped);
    let (mut child, job) = h::start(&cmd);
    let input = child.stdin.as_mut().expect("a piped input");
    input.write_all(b"text").expect("write");
    std::thread::sleep(Duration::from_millis(200));
    assert!(child.try_wait().expect("try_wait").is_none());
    let (done, waited) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(child.wait().map(|s| s.code()));
    });
    let code = waited.recv_timeout(LONG).expect("wait never returned");
    assert_eq!(code.expect("wait"), Some(0));
    drop(job);
}

/// PS-T19: `kill` ends a running child and is no error for one that has exited (PS12).
#[test]
fn ps_t19_kill() {
    let lab = Lab::new("t19");
    let (mut child, _job) = h::start(&sleeper(&lab));
    child.kill().expect("kill");
    assert!(!child.wait().expect("wait").success());
    child.kill().expect("a second kill");
    let (cmd, _) = lab.reporter("exit=7");
    let (mut child, _job) = h::start(&cmd);
    assert_eq!(child.wait().expect("wait").code(), Some(7));
    child.kill().expect("kill after the exit");
    assert_eq!(child.wait().expect("wait").code(), Some(7));
}

/// PS-T20: dropping the child neither ends nor waits for it, and dropping the job ends it with what it started (PS12, J3).
#[test]
fn ps_t20_dropping_child_and_job() {
    let lab = Lab::new("t20");
    let (cmd, out) = lab.reporter("grandchild;sleep=120000");
    let (child, job) = h::start(&cmd);
    let noted = out.with_extension("grandchild");
    assert!(h::wait_for(LONG, || noted.exists()), "no grandchild");
    let grandchild: u32 = std::fs::read_to_string(&noted)
        .expect("pid")
        .parse()
        .expect("pid");
    let pid = child.id();
    let t = Instant::now();
    drop(child);
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    std::thread::sleep(Duration::from_millis(500));
    assert!(h::alive(pid, &lab.name) && h::alive(grandchild, &lab.name));
    drop(job);
    assert!(
        h::wait_for(Duration::from_secs(5), || lab.running() == 0),
        "a process outlived its job"
    );
}

/// PS-T21: `wait_for_exit` says how the wait ended and leaves a running child alone (PS12, Z1.2).
#[test]
fn ps_t21_wait_for_exit() {
    let lab = Lab::new("t21");
    let far = || Instant::now() + LONG;
    let (cmd, _) = lab.reporter("sleep=200;exit=5");
    let (child, _job) = h::start(&cmd);
    for _ in 0..2 {
        let waited = wait_for_exit(&child, far(), || false).expect("wait");
        assert!(
            matches!(waited, Waited::Exited(s) if s.code() == Some(5)),
            "{waited:?}"
        );
    }
    let (mut child, _job) = h::start(&sleeper(&lab));
    let limit = Duration::from_millis(300);
    let t = Instant::now();
    let waited = wait_for_exit(&child, t + limit, || false).expect("wait");
    let took = t.elapsed();
    assert!(matches!(waited, Waited::TimedOut), "{waited:?}");
    assert!(
        took >= limit && took < limit + Duration::from_secs(5),
        "{took:?}"
    );
    assert!(child.try_wait().expect("still running").is_none());
    let cancelled = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(200));
            cancelled.store(true, Ordering::SeqCst);
        });
        let t = Instant::now();
        let waited =
            wait_for_exit(&child, far(), || cancelled.load(Ordering::SeqCst)).expect("wait");
        assert!(matches!(waited, Waited::Cancelled), "{waited:?}");
        assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
    });
    assert!(child.try_wait().expect("still running").is_none());
}
