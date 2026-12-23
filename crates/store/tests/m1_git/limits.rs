//! Time limits, output caps, cancel and typed errors in the guarded modes (T-M1-06, 07, 14, 28).

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_store::git::modes::{
    Access, GC_TIMEOUT, GitError, GlobalConfig, GuardedCall, GuardedGit, STDERR_CAP, STDOUT_CAP,
};
use svapna_store::git::run::{Out, READ_TIMEOUT, WRITE_TIMEOUT};

use crate::h::{Flag, Lab, Spy, no_start, wait_gone, warnings};

/// One call in each guarded mode, on a repo both can read.
#[derive(Debug, Clone, Copy)]
enum Mode {
    Memory,
    Checkout,
}

fn run(lab: &Lab, git: &GuardedGit, mode: Mode, call: GuardedCall<'_>) -> Result<Out, GitError> {
    match mode {
        Mode::Memory => git.memory(Access::Shared, call),
        Mode::Checkout => git.checkout(&lab.repo(), GlobalConfig::Off, call),
    }
}

/// Runs a hung call with a scaled limit, longer again if the spy was too slow to get as far as hanging.
fn times_out(lab: &Lab, spy: &Spy, git: &GuardedGit, mode: Mode, args: &[&str]) {
    let had = spy.sleepers().len();
    for limit in [2, 5, 9] {
        let call = GuardedCall::new(args).timeout(Duration::from_secs(limit));
        let out = run(lab, git, mode, call);
        assert!(matches!(out, Err(GitError::TimedOut)), "{args:?}: {out:?}");
        if spy.sleepers().len() > had {
            wait_gone(&spy.wait_hung());
            return;
        }
    }
    panic!("the spy never reached its hang");
}

/// T-M1-14: the limits are 10, 120 and 60 seconds (G4, G7, G8).
#[test]
fn t14_the_limits() {
    assert_eq!(READ_TIMEOUT, Duration::from_secs(10));
    assert_eq!(WRITE_TIMEOUT, Duration::from_secs(120));
    assert_eq!(GC_TIMEOUT, Duration::from_secs(60));
    assert_eq!(STDOUT_CAP, 16_777_216);
    assert_eq!(STDERR_CAP, 65_536);
}

/// T-M1-06 (b), 14: a call past its limit gives `timedOut`, and its whole tree is gone (G3, G4, G8).
#[test]
fn t14_a_hung_call_is_killed_with_its_tree() {
    let lab = Lab::new("t14");
    let spy = lab.spy(true);
    let subs = ["rev-list", "write-tree", "gc", "grep"];
    spy.rules(&json!(subs.map(|s| json!({ "sub": s, "hang": true }))));
    let git = lab.runner_at(Some(spy.located()));
    for args in [
        &["rev-list", "refs/heads/live"][..],
        &["write-tree"],
        &["gc", "--prune=2.weeks.ago"],
    ] {
        times_out(&lab, &spy, &git, Mode::Memory, args);
    }
    let grep = ["grep", "-F", "-q", "-e", "x", lab.mem.commit.as_str()];
    times_out(&lab, &spy, &git, Mode::Checkout, &grep);
}

/// T-M1-14: a checkout read never gets more than 10 seconds, whatever its caller asks for (G8).
#[test]
fn t14_a_checkout_read_is_held_to_ten_seconds() {
    let lab = Lab::new("t14c");
    let spy = lab.spy(false);
    spy.rules(&json!([{ "sub": "rev-parse", "hang": true }]));
    let git = lab.runner_at(Some(spy.located()));
    let stop = Flag::default();
    let done = Flag::default();
    std::thread::scope(|s| {
        s.spawn(|| {
            let until = Instant::now() + Duration::from_secs(45);
            while Instant::now() < until && !done.0.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(50));
            }
            stop.0.store(true, Ordering::SeqCst);
        });
        let call = GuardedCall::new(["rev-parse", "--verify", "HEAD"])
            .timeout(Duration::from_secs(600))
            .cancel(Some(&stop));
        let out = run(&lab, &git, Mode::Checkout, call);
        done.0.store(true, Ordering::SeqCst);
        assert!(matches!(out, Err(GitError::TimedOut)), "{out:?}");
    });
}

/// T-M1-07: output of exactly each cap comes back whole; one byte more ends the call, process and all (G3).
#[test]
fn t07_output_caps() {
    let lab = Lab::new("t07");
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let args = ["cat-file", "-p", lab.mem.commit.as_str()];
    for mode in [Mode::Memory, Mode::Checkout] {
        for (stdout, stderr) in [(STDOUT_CAP, 0), (0, STDERR_CAP)] {
            spy.rules(
                &json!([{ "sub": "cat-file", "fake": true, "stdout": stdout, "stderr": stderr }]),
            );
            let out = run(&lab, &git, mode, GuardedCall::new(args)).expect("within the caps");
            assert_eq!((out.stdout.len(), out.stderr.len()), (stdout, stderr));
        }
        for (stdout, stderr) in [(STDOUT_CAP + 1, 0), (0, STDERR_CAP + 1)] {
            spy.rules(&json!([{
                "sub": "cat-file", "fake": true, "stdout": stdout, "stderr": stderr, "then_hang": true
            }]));
            let out = run(&lab, &git, mode, GuardedCall::new(args));
            assert!(
                matches!(out, Err(GitError::OutputTooLarge)),
                "{mode:?} {stdout} {stderr}: {:?}",
                out.map(|o| o.stdout.len())
            );
            wait_gone(&[spy.calls().last().expect("a call").pid]);
            wait_gone(&spy.sleepers());
        }
    }
}

/// T-M1-07: a call whose output is thrown away may write past the stdout cap, never past the stderr one (M1 H3).
#[test]
fn t07_output_that_is_thrown_away() {
    let lab = Lab::new("t07d");
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    for (stdout, stderr) in [(STDOUT_CAP + 1, 0), (0, STDERR_CAP + 1)] {
        spy.rules(
            &json!([{ "sub": "cat-file", "fake": true, "stdout": stdout, "stderr": stderr }]),
        );
        let args = ["cat-file", "-p", lab.mem.commit.as_str()];
        let call = GuardedCall::new(args).discard_stdout();
        let out = run(&lab, &git, Mode::Memory, call);
        if stderr == 0 {
            assert_eq!(out.expect("no stdout cap").stdout, b"");
        } else {
            let too_much = matches!(out, Err(GitError::OutputTooLarge));
            assert!(too_much, "the stderr cap stays");
        }
    }
}

/// T-M1-28: a cancelled call in either guarded mode gives `cancelled`, and its tree is gone (G10).
#[test]
fn t28_cancel() {
    let lab = Lab::new("t28c");
    let spy = lab.spy(true);
    spy.rules(&json!([{ "sub": "cat-file", "hang": true }]));
    let git = lab.runner_at(Some(spy.located()));
    for mode in [Mode::Memory, Mode::Checkout] {
        let stop = Flag::default();
        let had = spy.sleepers().len();
        std::thread::scope(|s| {
            let ran = s.spawn(|| {
                let call = GuardedCall::new(["cat-file", "-e", lab.mem.commit.as_str()])
                    .timeout(Duration::from_secs(60))
                    .cancel(Some(&stop));
                run(&lab, &git, mode, call)
            });
            crate::h::wait_until("the call hangs", || spy.sleepers().len() > had);
            stop.0.store(true, Ordering::SeqCst);
            let out = ran.join().expect("runner");
            assert!(matches!(out, Err(GitError::Cancelled)), "{mode:?}: {out:?}");
            wait_gone(&spy.wait_hung());
        });
    }
}

/// T-M1-28: a failed git gives its exit code and at most the first 2,000 bytes of stderr, and nothing of it is logged or shown (G10, D2).
#[test]
fn t28_exit_carries_the_head_of_stderr() {
    let lab = Lab::new("t28e");
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let mark = "NODE-TEXT-9 ";
    let ascii = |n: usize| format!("{mark}{}", "e".repeat(n - mark.len()));
    let wide = format!("{}\u{e9}{}", ascii(1999), "tail");
    let rows = [
        (ascii(2000), ascii(2000)),
        (ascii(2001), ascii(2000)),
        (wide, ascii(1999)),
        (String::new(), String::new()),
    ];
    for (stderr, head) in rows {
        spy.rules(&json!([{ "sub": "write-tree", "fake": true, "stderr": stderr, "exit": 128 }]));
        let (out, logged) =
            warnings(|| git.memory(Access::Shared, GuardedCall::new(["write-tree"])));
        let Err(e) = out else {
            panic!("exit 128 is an error")
        };
        assert!(!e.to_string().contains("NODE-TEXT"), "{e}");
        assert!(
            !logged.iter().any(|l| l.contains("NODE-TEXT")),
            "{logged:?}"
        );
        let GitError::Exit { code, stderr_head } = e else {
            panic!("{e:?}")
        };
        assert_eq!(code, Some(128));
        assert_eq!(stderr_head, head);
    }
}

/// T-M1-28: a call Checkout mode doesn't make, and a home without `memory-tmp`, fail before any process (G8, G10).
#[test]
fn t28_not_allowed_and_io() {
    let lab = Lab::new("t28n");
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let out = no_start("status", || {
        git.checkout(&lab.repo(), GlobalConfig::Off, GuardedCall::new(["status"]))
    });
    assert!(matches!(out, Err(GitError::NotAllowed)), "{out:?}");
    assert!(spy.all().is_empty(), "not even a version check");
    git.binary(svapna_store::git::modes::GitMode::Memory)
        .expect("git");
    std::fs::remove_dir(lab.tmp()).expect("remove memory-tmp");
    let out = no_start("no memory-tmp", || {
        git.memory(Access::Shared, GuardedCall::new(["write-tree"]))
    });
    assert!(matches!(out, Err(GitError::Io(_))), "{out:?}");
    assert!(spy.calls().is_empty());
}
