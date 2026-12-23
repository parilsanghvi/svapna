//! Bring back and the local check: T-P2.2-116 (bring back) and 120.

use serde_json::json;
use svapna_agent::workspace::{BringOutcome, BringTrigger};
use svapna_protocol::BringBackHeldReason as R;

use crate::local::*;
use crate::w::*;

const REASON: &str = "this project's git data leads somewhere svapna doesn't follow";

fn edit(clone: &std::path::Path) {
    put(clone, "src/b.txt", numbered("B", 10));
    put(clone, "docs/new.md", "new\n");
}

fn assert_held(o: BringOutcome, what: &str) {
    let h = held(o);
    assert_eq!(h.reason, R::CheckoutNotReady, "{what}: {h:?}");
    assert_eq!(h.detail.as_deref(), Some(REASON), "{what}");
    assert_eq!(h.task_ids, [T1], "{what}");
    assert!(h.paths.is_empty(), "{what}: {h:?}");
}

/// T-P2.2-120: a checkout that stopped being local holds the task and nothing changes; local again, the click brings it back (N1, P2.8 G1, H1, M1).
#[test]
fn t120_held_then_brought() {
    let w = world("t120");
    let commit = w.task(T1, "done", edit).expect("commit");
    let settings = Restore::settings(&w.lab.repo);
    not_local(&w.co(".git"));
    let (work, git) = (w.work_snap(), w.git_snap());
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    assert_held(w.bring_with(&env, BringTrigger::Closed(T1)), "at the close");
    assert_held(w.bring_with(&env, BringTrigger::Click), "the click");
    assert!(!spy.calls().iter().any(|c| reads(c, &w.lab.repo)));
    assert_eq!(w.work_snap(), work);
    same_snap(&git, &w.git_snap(), "the git folder");
    assert_eq!(w.lab.hg(&w.clone, &["rev-parse", "HEAD"]), commit);
    drop(settings);
    let o = w.bring(BringTrigger::Click);
    let paths = ["docs/new.md", "src/b.txt"];
    brought(&w, &o, &[T1], &paths, Some("main"), &commit);
}

/// T-P2.2-120: a nested repo that can't be confirmed holds the task too (N1, N2).
#[test]
fn t120_nested() {
    let w = world("t120n");
    w.task(T1, "done", edit).expect("commit");
    let nested = w.co("build/pkg");
    junk(&nested);
    let work = w.work_snap();
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    assert_held(w.bring_with(&env, BringTrigger::Closed(T1)), "nested");
    assert!(!spy.calls().iter().any(lists_tree));
    assert_eq!(w.work_snap(), work);
    std::fs::remove_file(nested.join(".git")).expect("remove");
    let o = w.bring(BringTrigger::Click);
    assert!(matches!(o, BringOutcome::Brought { .. }), "{o:?}");
}

/// T-P2.2-116: a checkout that stops being local during a bring back gets no later call; the task is held, as an apply that failed once the writing began, and every file is as it was (G2, P2.8 W2, H1).
#[test]
fn t116_during_each_call() {
    let dry_world = world("t116dry");
    dry_world.task(T1, "done", edit).expect("commit");
    let dry = dry_world.lab.spy(&json!({}));
    let env = dry_world.lab.env_with_git(Some(dry.exe.clone()));
    let o = dry_world.bring_with(&env, BringTrigger::Closed(T1));
    assert!(matches!(o, BringOutcome::Brought { .. }), "{o:?}");
    let calls = dry.calls();
    let w = world("t116each");
    w.task(T1, "done", edit).expect("commit");
    let work = w.work_snap();
    let read: Vec<bool> = calls
        .iter()
        .map(|c| reads(c, &dry_world.lab.repo))
        .collect();
    let writing = calls
        .iter()
        .position(|c| c["sub"] == "apply")
        .expect("an apply");
    let mut tried = 0;
    for k in 0..calls.len() {
        let Some(next) = (k + 1..calls.len()).find(|n| read[*n]) else {
            break;
        };
        tried += 1;
        let what = format!("after call {k}, `{}`", brief(&calls[k..=k])[0]);
        let settings = Restore::settings(&w.lab.repo);
        let spy = after_call(&w.lab, &calls, k, &stop_action(&w.lab.repo));
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let o = w.bring_with(&env, BringTrigger::Click);
        drop(settings);
        let seen = spy.calls();
        assert!(seen.len() > k, "{what}: {:?}", brief(&seen));
        let late: Vec<_> = seen[k + 1..]
            .iter()
            .filter(|c| reads(c, &w.lab.repo))
            .cloned()
            .collect();
        assert!(late.is_empty(), "{what}: {:?}", brief(&late));
        if calls[next]["sub"] == "symbolic-ref" && next > writing {
            println!("{what}: {o:?}");
            assert!(matches!(o, BringOutcome::Brought { .. }), "{what}: {o:?}");
            break;
        }
        if next < writing {
            assert_held(o, &what);
        } else {
            let h = held(o);
            assert_eq!(h.reason, R::ApplyFailed, "{what}: {h:?}");
        }
        assert_eq!(w.work_snap(), work, "{what}");
    }
    println!("{tried} of {} calls: {:?}", calls.len(), brief(&calls));
    assert!(tried >= 5, "{:?}", brief(&calls));
}
