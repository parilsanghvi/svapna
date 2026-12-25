//! `headCommit` on a bring-back with choices (T-D2-61 h to k, and 77, of d2-task-labels-tests.md): nothing written, a kept commit, a crash after each step, and a checkout that stops being local.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_agent::workspace::{BringOutcome, BringTrigger};
use svapna_store::SystemClock;
use svapna_store::git::history::{History, Oid};
use svapna_store::git::modes::GuardedGit;

use crate::h::git_exe;
use crate::i_crash::run;
use crate::local::*;
use crate::m::*;

fn head(w: &W) -> String {
    w.lab.hg(&w.lab.repo, &["rev-parse", "HEAD"])
}

/// The place the newest bring-back names.
fn place(w: &W) -> (Value, Value) {
    let record = w.last("broughtBack");
    let commit = record.get("headCommit").expect("a headCommit, or null");
    (record["branch"].clone(), commit.clone())
}

/// T1 whose only file is already the same in the folder.
fn all_same(label: &str) -> W {
    let w = world(label);
    w.next(T1, "done", |c| {
        put(c, "src/a.txt", a_task());
    });
    put(&w.lab.repo, "src/a.txt", a_task());
    w
}

/// T-D2-61 h: with every file already the same, the record names the place read then.
#[test]
fn t61_h_nothing_to_write() {
    let w = all_same("h61h");
    is_brought(&w.bring(BringTrigger::Closed(T1)));
    assert!(w.recs("bringBackStarted").is_empty(), "nothing was written");
    assert_eq!(place(&w), (json!("main"), json!(head(&w))));
}

/// T-D2-61 i: the id is the user's own commit, whichever versions they chose, and never the kept one.
#[test]
fn t61_i_with_a_kept_commit() {
    for (row, all_mine) in [("some", false), ("all", true)] {
        let (w, _, h) = mix(&format!("h61i{row}"));
        let choices = picks(&h, |path| {
            if all_mine || path == "src/b.txt" {
                Mine
            } else {
                Svapna
            }
        });
        is_brought(&w.press(&choices));
        let head = json!(head(&w));
        assert_eq!(place(&w), (json!("main"), head.clone()), "{row}");
        assert_eq!(w.last("bringBackStarted")["headCommit"], head, "{row}");
        let base = &w.last("broughtBack")["base"];
        assert!(base.is_string() && *base != head, "{row}: {base}");
    }
    let w = world("h61iall");
    w.next(T1, "done", |c| {
        put(c, "src/b.txt", b_task());
    });
    put(&w.lab.repo, "src/b.txt", b_user());
    let h = held(w.press(&[]));
    is_brought(&w.press(&all(&h, Mine)));
    let record = w.last("broughtBack");
    assert_eq!(record["nothingWritten"], json!(true));
    assert_eq!(place(&w), (json!("main"), json!(head(&w))));
}

/// T-D2-61 j: a press finished after a crash names the commit read before the write, not one the user made since.
fn t61_j_row(row: &str) {
    let r = run(&format!("h61j{row}"), row == "j");
    let w = &r.w;
    let before = head(w);
    r.at(row);
    let commit = ["commit", "-q", "--allow-empty", "-am", "after the crash"];
    w.lab.hg(&w.lab.repo, &commit);
    assert_ne!(head(w), before);
    is_brought(&w.repair());
    assert_eq!(w.last("bringBackStarted")["headCommit"], json!(before));
    assert_eq!(place(w), (json!("main"), json!(before)), "{row}");
    assert_eq!(w.last("broughtBack")["base"], json!(r.kept), "{row}");
}

rows! { t61_j_row:
    t61_j_written("d");
    t61_j_branch_moved("e");
    t61_j_half_moved("f");
    t61_j_moved("g");
    t61_j_nothing_to_write("j");
}

/// T-D2-61 j: after a crash the files are on the branch the user switched to, and the commit stays the one from before the write.
#[test]
fn t61_j_on_another_branch() {
    let r = run("h61jother", false);
    let w = &r.w;
    let before = head(w);
    r.at("d");
    w.lab.hg(&w.lab.repo, &["checkout", "-q", "-b", "other"]);
    let commit = ["commit", "-q", "--allow-empty", "-am", "after the crash"];
    w.lab.hg(&w.lab.repo, &commit);
    is_brought(&w.repair());
    assert_eq!(place(w), (json!("other"), json!(before)));
}

/// The calls that read the commit of the user's `HEAD`, by their place among all calls.
fn head_reads(calls: &[Value]) -> Vec<usize> {
    let is_read = |call: &Value| {
        let args = call["args"].as_array().expect("args");
        args.iter().any(|arg| arg == "--end-of-options")
            && args.iter().any(|arg| arg == "HEAD^{commit}")
    };
    (0..calls.len()).filter(|n| is_read(&calls[*n])).collect()
}

/// T-D2-61 k, T-P2.2-116: a checkout that stops being local while its place is read holds the task before anything is written or stored.
#[test]
fn t61_k_no_longer_local() {
    let (dry, _, h) = mix("h61kdry");
    let choices = picks(&h, |path| if path == "src/b.txt" { Mine } else { Svapna });
    let (o, spy) = dry.press_hooked(&json!([]), &choices);
    is_brought(&o);
    let calls = spy.calls();
    let reads_of_head = head_reads(&calls);
    let [first, second] = reads_of_head[..] else {
        panic!("{:?}", brief(&calls))
    };
    let (w, tip, h) = mix("h61k");
    let choices = picks(&h, |path| if path == "src/b.txt" { Mine } else { Svapna });
    let (folder, before) = (w.work_snap(), w.copy());
    for k in first - 1..second {
        let what = format!("after call {k}, `{}`", brief(&calls[k..=k])[0]);
        let settings = Restore::settings(&w.lab.repo);
        let spy = after_call(&w.lab, &calls, k, &stop_action(&w.lab.repo));
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let o = w.press_with(&env, &choices).expect("press");
        drop(settings);
        let h = held(o);
        assert_eq!(h.reason, R::CheckoutNotReady, "{what}: {h:?}");
        let seen = spy.calls();
        assert!(!seen[k + 1..].iter().any(|c| reads(c, &w.lab.repo)));
        assert!(w.recs("bringBackStarted").is_empty(), "{what}");
        assert_eq!(w.work_snap(), folder, "{what}");
        assert_eq!(w.copy(), before, "{what}");
        w.no_backup_folder(&what);
    }
    w.copy_at(&tip, "after the holds");
    let h = held(w.press(&[]));
    assert_eq!(h.reason, R::Clash);
    is_brought(&w.press(&choices));
    assert_eq!(place(&w), (json!("main"), json!(head(&w))));
}

/// T-D2-61 k: with nothing to write the task is brought back all the same, and no place is named.
#[test]
fn t61_k_nothing_to_write_and_no_longer_local() {
    let dry = all_same("h61ksdry");
    let (o, spy) = dry.press_hooked(&json!([]), &[]);
    is_brought(&o);
    let calls = spy.calls();
    let first = head_reads(&calls)[0];
    let w = all_same("h61ks");
    let folder = w.work_snap();
    let settings = Restore::settings(&w.lab.repo);
    let spy = after_call(&w.lab, &calls, first - 1, &stop_action(&w.lab.repo));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let o = w.press_with(&env, &[]).expect("press");
    drop(settings);
    assert!(matches!(o, BringOutcome::Brought { .. }), "{o:?}");
    assert_eq!(place(&w), (Value::Null, Value::Null));
    assert_eq!(w.work_snap(), folder);
}

/// T-D2-77: after a kept commit the nightly look still reads the private copy, and the next task's change is its own alone.
#[test]
fn t77_a_copy_with_a_kept_commit_is_read() {
    let (w, _, h) = mix("h77");
    is_brought(&w.press(&all(&h, Mine)));
    let base = w.last("broughtBack")["base"].clone();
    let commit = w.next(T2, "done", |c| {
        put(c, "later.txt", "later\n");
    });
    let start = w.last("finished")["startCommit"].clone();
    assert_eq!(start, base, "the next task starts from the user's version");
    let id = |text: &str| Oid::parse(text).expect("an id");
    let git = GuardedGit::new(Some(git_exe()), w.lab.home.clone(), Arc::new(SystemClock));
    let question = History::Change {
        from: Some(&id(start.as_str().expect("an id"))),
        to: &id(&commit),
    };
    let limit = Duration::from_secs(10);
    let said = git.history(&w.clone.join(".git"), &question, limit, None);
    let said = String::from_utf8(said.expect("not refused").expect("bytes")).expect("text");
    assert!(
        said.starts_with("diff --git a/later.txt b/later.txt\n"),
        "{said}"
    );
    assert_eq!(said.matches("diff --git ").count(), 1, "{said}");
}
