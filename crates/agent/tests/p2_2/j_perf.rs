//! Perf PR 1 (T-PERF-14 to 17 of perf-speed-tests.md): timeouts kill the tree in all three git callers, cancel is seen within a slice, output still drains, and `--exec-path` runs once without a registry install.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_agent::CancelToken;
use svapna_agent::shell::ShellLocatorInputs;
use svapna_agent::workspace::{self, Prepared};
use svapna_protocol::{ReadOnlyReason, WorkspaceState};
use svapna_store::{GitStatus, ProjectResolver, Resolution, Store};

use crate::h::{Lab, Spy, alive, files};

/// The hung spy's grandchild is gone within 3 s.
fn grandchild_gone(spy: &Spy) {
    let pid: u32 = std::fs::read_to_string(spy.dir.join("grandchild.pid"))
        .expect("grandchild pid")
        .trim()
        .parse()
        .expect("pid");
    let deadline = Instant::now() + Duration::from_secs(3);
    while alive(pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!alive(pid), "the grandchild survived the timeout");
}

/// Waits until the hung spy has started its grandchild.
fn hung(spy: &Spy) -> bool {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !spy.dir.join("grandchild.pid").exists() {
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

/// T-PERF-14 a: a hung workspace read is killed with its tree at 10 s, within a slice and the kill.
#[test]
fn perf14_workspace_timeout() {
    let lab = Lab::new("perf14a");
    let _ = lab.r1();
    let spy = lab.spy(&json!({ "hang": "rev-parse" }));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let chat = lab.chat();
    let start = Instant::now();
    let out = workspace::prepare(
        &env,
        &lab.store,
        &chat,
        &lab.repo,
        0,
        &CancelToken::new(),
        &mut |_| {},
    );
    let took = start.elapsed();
    let Prepared::Done(rec) = out else {
        panic!("cancelled");
    };
    assert_eq!(rec.reason, Some(ReadOnlyReason::GitRefused), "{rec:?}");
    assert!(
        took >= Duration::from_secs(10) && took < Duration::from_secs(12),
        "{took:?}"
    );
    grandchild_gone(&spy);
}

/// T-PERF-14 b: the store's probe with a 3 s timeout gives `Refused { timeout: true }` and kills the tree.
#[test]
fn perf14_store_timeout() {
    let lab = Lab::new("perf14b");
    let _ = lab.r1();
    let spy = lab.spy(&json!({ "hang": "rev-parse" }));
    let home = lab.base().join("probe-home");
    std::fs::create_dir_all(&home).expect("probe home");
    let resolver = ProjectResolver::new(Arc::new(Store::open(&home)), Some(spy.exe.clone()))
        .with_git_timeout(Duration::from_secs(3));
    let start = Instant::now();
    let r = resolver
        .resolve(&lab.repo.display().to_string())
        .expect("resolve");
    let took = start.elapsed();
    let git = match r {
        Resolution::Project { git, .. } | Resolution::Ask { git, .. } => git,
    };
    assert_eq!(git, GitStatus::Refused { timeout: true });
    assert!(
        took >= Duration::from_secs(3) && took < Duration::from_secs(5),
        "{took:?}"
    );
    grandchild_gone(&spy);
}

/// T-PERF-14 c: a hung `--exec-path` (no subcommand, so the spy's `hang: ""`) is killed at 10 s; no exec path, no shell from it.
#[test]
fn perf14_exec_path_timeout() {
    let lab = Lab::new("perf14c");
    let spy = lab.spy(&json!({ "hang": "" }));
    let start = Instant::now();
    let inputs = ShellLocatorInputs::detect(None, None, || Some(spy.exe.clone()));
    let took = start.elapsed();
    assert!(inputs.git_exec_path.is_none(), "{:?}", inputs.git_exec_path);
    assert!(
        took >= Duration::from_secs(10) && took < Duration::from_secs(12),
        "{took:?}"
    );
    grandchild_gone(&spy);
}

/// T-PERF-15: cancelling a prepare during a hung git call returns `Cancelled` within one slice plus the kill; a token cancelled before the call leaves no git running.
#[test]
fn perf15_cancel_latency() {
    let mut latencies = Vec::new();
    for i in 0..5 {
        let lab = Lab::new(&format!("perf15-{i}"));
        let _ = lab.r1();
        let spy = lab.spy(&json!({ "hang": "init" }));
        let env = lab.env_with_git(Some(spy.exe.clone()));
        let chat = lab.chat();
        let cancel = Arc::new(CancelToken::new());
        let canceller = {
            let cancel = Arc::clone(&cancel);
            let spy = Spy {
                dir: spy.dir.clone(),
                exe: spy.exe.clone(),
            };
            std::thread::spawn(move || {
                let started = hung(&spy);
                let at = Instant::now();
                cancel.cancel();
                (started, at)
            })
        };
        let out = workspace::prepare(&env, &lab.store, &chat, &lab.repo, 0, &cancel, &mut |_| {});
        let done = Instant::now();
        let (started, at) = canceller.join().expect("canceller");
        assert!(started, "the hung init never started");
        assert!(matches!(out, Prepared::Cancelled), "{out:?}");
        let latency = done.saturating_duration_since(at);
        assert!(latency <= Duration::from_secs(1), "run {i}: {latency:?}");
        latencies.push(latency);
        grandchild_gone(&spy);
    }
    latencies.sort();
    let median = latencies[latencies.len() / 2];
    println!("perf15: cancel to return {latencies:?}");
    assert!(median <= Duration::from_millis(250), "median {median:?}");
    let lab = Lab::new("perf15-before");
    let _ = lab.r1();
    let spy = lab.spy(&json!({ "hang": "init" }));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let chat = lab.chat();
    let cancel = CancelToken::new();
    cancel.cancel();
    let start = Instant::now();
    let out = workspace::prepare(&env, &lab.store, &chat, &lab.repo, 0, &cancel, &mut |_| {});
    assert!(matches!(out, Prepared::Cancelled), "{out:?}");
    assert!(
        start.elapsed() < Duration::from_secs(9),
        "waited for a timeout"
    );
    if spy.dir.join("grandchild.pid").exists() {
        grandchild_gone(&spy);
    }
}

/// T-PERF-16 a: git output far larger than a pipe buffer still drains: 2,000 files with long names give a `ready` clone equal to the checkout.
#[test]
fn perf16_large_output_drains() {
    let lab = Lab::new("perf16");
    lab.hg(&lab.repo, &["init", "-q"]);
    lab.hg(&lab.repo, &["config", "core.autocrlf", "false"]);
    let long = "n".repeat(120);
    for i in 0..2_000 {
        crate::h::put(
            &lab.repo,
            &format!("d{:02}/{long}-{i:04}.txt", i / 100),
            format!("{i}\n"),
        );
    }
    lab.hg(&lab.repo, &["add", "-A"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "base"]);
    let (_, rec, clone) = lab.ready();
    assert_eq!(rec.state, WorkspaceState::Ready);
    assert_eq!(files(&clone), files(&lab.repo), "the clone differs");
}

/// T-PERF-17 (spy row): with no registry install, detection runs exactly one `git --exec-path` and finds the install it names.
#[test]
fn perf17_exec_path_runs_once() {
    let lab = Lab::new("perf17s");
    let spy = lab.spy(&json!({}));
    let inputs = ShellLocatorInputs::detect(None, None, || Some(spy.exe.clone()));
    let calls = spy.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0]["args"], json!(["--exec-path"]));
    let exec = inputs.git_exec_path.expect("an exec path");
    assert!(
        Path::new(&exec).ends_with("libexec/git-core")
            || Path::new(&exec).ends_with(r"libexec\git-core"),
        "{exec:?}"
    );
    let live = ShellLocatorInputs::from_system();
    let (machine, user) = (live.machine_install_path, live.user_install_path);
    let accepted = ShellLocatorInputs::detect(machine.clone(), user.clone(), || None);
    if svapna_agent::shell::git_bash_install(&accepted).is_none() {
        println!("perf17 registry row skipped: no accepted Git for Windows in the registry");
        return;
    }
    let spy2 = lab.spy(&json!({}));
    let inputs = ShellLocatorInputs::detect(machine, user, || Some(spy2.exe.clone()));
    assert!(inputs.git_exec_path.is_none());
    assert!(
        spy2.calls().is_empty(),
        "--exec-path ran with a registry install"
    );
}
