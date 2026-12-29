//! The move and Clone mode, which stays as it was (T-M1-03 to 05, 07).

use std::path::{Path, PathBuf};

use serde_json::json;
use svapna_store::git::modes::{GitMode, STDERR_CAP, STDOUT_CAP};
use svapna_store::git::run::{At, Call, GitFail};

use crate::h::{Flag, Lab, Logged, git_dir, harness_git, helper, in_helper, wait_gone};

/// An empty checkout in the lab.
fn repo(lab: &Lab) -> PathBuf {
    let root = lab.dir.join("clone");
    std::fs::create_dir_all(&root).expect("clone");
    let made = lab
        .hg_cmd(&root)
        .args(["init", "-q", "--template=", "."])
        .output()
        .expect("git init");
    assert!(made.status.success(), "{made:?}");
    root
}

fn source(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// T-M1-03: the agent's old module re-exports every item it had, and the agent's own token is the runner's `Cancel` (G1).
#[test]
fn t03_the_old_path_still_names_every_item() {
    let old = source("agent/src/workspace/git.rs");
    assert!(old.contains("pub(crate) use svapna_store::git::run::{"));
    for item in [
        "At",
        "CLONE_TIMEOUT",
        "Call",
        "Git",
        "GitFail",
        "Out",
        "READ_TIMEOUT",
        "WRITE_TIMEOUT",
        "parse_version",
        "starts",
    ] {
        assert!(
            old.split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|w| w == item),
            "{item} is gone from the agent's module"
        );
    }
    assert!(source("agent/src/cancel.rs").contains("impl Cancel for CancelToken"));
    assert!(
        !old.contains("Command::new"),
        "the agent starts no git of its own"
    );
}

/// T-M1-03: a hung Clone-mode call ends when its caller cancels, with its whole tree (G1, G3).
#[test]
fn t03_a_cancelled_clone_call_leaves_no_process() {
    let lab = Lab::new("t03");
    let root = repo(&lab);
    let spy = lab.spy(true);
    spy.rules(&json!([{ "sub": "status", "hang": true }]));
    let git = harness_git(&lab, spy.located());
    let stop = Flag::default();
    std::thread::scope(|s| {
        let run = s.spawn(|| {
            git.run(
                At::Clone {
                    root: &root,
                    index: None,
                },
                Call::new(["status"]).cancel(Some(&stop)),
            )
        });
        let pids = spy.wait_hung();
        stop.0.store(true, std::sync::atomic::Ordering::SeqCst);
        let out = run.join().expect("runner");
        assert!(matches!(out, Err(GitFail::Cancelled)), "{out:?}");
        wait_gone(&pids);
    });
}

/// Clone mode's arguments up to the call's own, from P2.2 G1, G3, G4 and Y12.
fn clone_args(lab: &Lab, root: &Path, rest: &[&str]) -> Vec<String> {
    let mut args = vec!["--no-pager".to_owned()];
    let hooks = format!("core.hooksPath={}", lab.home.join("no-hooks").display());
    for pair in [
        "core.fsmonitor=false",
        "gc.auto=0",
        "maintenance.auto=false",
        "core.symlinks=false",
        "core.logAllRefUpdates=false",
        "core.commitGraph=false",
        hooks.as_str(),
        "core.excludesFile=NUL",
        "core.attributesFile=NUL",
    ] {
        args.extend(["-c".to_owned(), pair.to_owned()]);
    }
    args.push(git_dir(&root.join(".git")));
    args.push(format!("--work-tree={}", root.display()));
    args.extend(rest.iter().map(|s| (*s).to_owned()));
    args
}

/// Clone mode's `GIT_*` and message language (P2.2 G1, G3).
fn assert_clone_call(lab: &Lab, call: &Logged, args: &[String], index: Option<&Path>) {
    assert_eq!(call.name, "cmd", "Clone mode runs the located git");
    assert_eq!(call.args, args);
    assert_eq!(PathBuf::from(&call.cwd), lab.home);
    assert_eq!(call.stdin.as_deref(), Some(""), "stdin is closed");
    let mut want = vec![
        ("GIT_ATTR_NOSYSTEM", "1".to_owned()),
        ("GIT_CONFIG_GLOBAL", "NUL".to_owned()),
        ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
        ("GIT_NO_LAZY_FETCH", "1".to_owned()),
        ("GIT_NO_REPLACE_OBJECTS", "1".to_owned()),
        ("GIT_OPTIONAL_LOCKS", "0".to_owned()),
        ("GIT_TERMINAL_PROMPT", "0".to_owned()),
        ("LC_ALL", "C".to_owned()),
    ];
    if let Some(index) = index {
        want.push(("GIT_INDEX_FILE", index.display().to_string()));
    }
    want.sort();
    let got: Vec<(&str, String)> = call
        .env
        .iter()
        .filter(|(k, _)| *k != "LANGUAGE")
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    assert_eq!(got, want);
}

/// T-M1-04: Clone mode's arguments, environment, folder and stdin are P2.2's, and it runs the located git in both layouts (G2 to G4).
#[test]
fn t04_clone_calls_are_unchanged() {
    let lab = Lab::new("t04");
    let root = repo(&lab);
    let index = lab.home.join("other-index");
    for inner in [true, false] {
        let spy = lab.spy(inner);
        spy.set_all("read_stdin", &json!(true));
        let git = harness_git(&lab, spy.located());
        let at = |index| At::Clone { root: &root, index };
        let out = git
            .run(at(None), Call::new(["status", "--porcelain"]))
            .expect("status");
        assert!(out.ok, "{out:?}");
        let out = git
            .run(at(Some(&index)), Call::new(["read-tree", "--empty"]))
            .expect("read-tree");
        assert!(out.ok, "{out:?}");
        let calls = spy.calls();
        assert_eq!(calls.len(), 2);
        assert_clone_call(
            &lab,
            &calls[0],
            &clone_args(&lab, &root, &["status", "--porcelain"]),
            None,
        );
        assert_clone_call(
            &lab,
            &calls[1],
            &clone_args(&lab, &root, &["read-tree", "--empty"]),
            Some(&index),
        );
        let guarded = lab.runner_at(Some(spy.located()));
        assert_eq!(
            guarded.binary(GitMode::Clone).expect("a path"),
            spy.located()
        );
        assert_eq!(
            spy.all().len(),
            2,
            "Clone mode's version check stays with its callers"
        );
    }
}

/// T-M1-07: Clone mode has no output cap (MR21).
#[test]
fn t07_clone_output_is_read_whole() {
    let lab = Lab::new("t07c");
    let root = repo(&lab);
    let spy = lab.spy(false);
    let git = harness_git(&lab, spy.located());
    let at = At::Clone {
        root: &root,
        index: None,
    };
    for (stdout, stderr) in [(0, STDERR_CAP + 1), (0, 200_000), (STDOUT_CAP + 1, 0)] {
        spy.rules(&json!([{ "sub": "add", "fake": true, "stdout": stdout, "stderr": stderr }]));
        let out = git.run(at, Call::new(["add", "-A"])).expect("no cap");
        assert!(out.ok);
        assert_eq!((out.stdout.len(), out.stderr.len()), (stdout, stderr));
    }
}

/// T-M1-05: no inherited `GIT_*` reaches git in any mode, and the guarded modes speak English (G3).
#[test]
fn t05_the_inherited_environment_is_cleared() {
    let lab = Lab::new("t05");
    let root = repo(&lab);
    let spy = lab.spy(true);
    let hooks = lab.dir.join("hooks");
    lab.put_hook(&hooks, "reference-transaction");
    let elsewhere = lab.dir.join("x").display().to_string();
    let env = [
        ("GIT_DIR", elsewhere.clone()),
        ("GIT_EXEC_PATH", elsewhere),
        (
            "GIT_CONFIG_PARAMETERS",
            format!("'core.hooksPath'='{}'", crate::h::slash(&hooks)),
        ),
        ("GIT_TRACE", "1".to_owned()),
        ("GIT_CONFIG_COUNT", "0".to_owned()),
        ("git_pager", "cat".to_owned()),
        ("LANGUAGE", "de".to_owned()),
        ("LC_ALL", "de_DE.UTF-8".to_owned()),
    ];
    let git_folder = root.join(".git");
    let ops = json!([
        { "mode": "memory", "args": ["update-ref", "refs/svapna/kept/1", lab.mem.commit] },
        { "mode": "checkoutOff", "args": ["symbolic-ref", "HEAD"], "root": git_folder },
        { "mode": "clone", "args": ["symbolic-ref", "HEAD"], "root": root },
    ]);
    let results = in_helper(&lab, &spy.located(), &ops, &env);
    assert!(results.iter().all(Result::is_ok), "{results:?}");
    let calls = spy.calls();
    assert_eq!(calls.len(), 3);
    crate::h::assert_gm(&lab, &calls[0], None);
    crate::h::assert_gk(
        &lab,
        &calls[1],
        &git_folder,
        svapna_store::git::modes::GlobalConfig::Off,
    );
    let mut clone = calls[2].clone();
    clone.stdin = Some(String::new());
    assert_clone_call(
        &lab,
        &clone,
        &clone_args(&lab, &root, &["symbolic-ref", "HEAD"]),
        None,
    );
    assert_eq!(lab.marks(), Vec::<String>::new());
}

/// T-M1-06 (a): when svapna's process ends, a git it started ends with everything git started (G3).
#[test]
fn t06_nothing_outlives_svapna() {
    let lab = Lab::new("t06a");
    let spy = lab.spy(true);
    spy.rules(&json!([{ "sub": "rev-list", "hang": true }]));
    let ops = json!([{ "mode": "memory", "args": ["rev-list", "refs/heads/live"] }]);
    let mut stand_in = helper(&lab, &spy.located(), &ops, &[]);
    let pids = spy.wait_hung();
    assert!(pids.iter().all(|p| crate::h::git_runs(*p)));
    stand_in.kill().expect("end the stand-in");
    let _ = stand_in.wait();
    wait_gone(&pids);
}
