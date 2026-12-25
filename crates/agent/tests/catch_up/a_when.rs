//! When a catch-up looks, how long, what it says first, and finished work that waits: T-CU-04 to 06.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_agent::CancelToken;
use svapna_agent::seams::CatchUpStep;
use svapna_agent::workspace::{self, BringTrigger, CatchUpLimits};

use crate::c::*;

pub const MERGE: &str = "a merge, rebase, cherry-pick or revert is in progress there";

fn within(time: Duration) -> CatchUpLimits {
    CatchUpLimits {
        time,
        ..CatchUpLimits::default()
    }
}

/// T-CU-04: the limits themselves (W2, L11).
#[test]
fn t04_the_limits() {
    let limits = CatchUpLimits::default();
    assert_eq!(limits.time, Duration::from_secs(30));
    assert_eq!(limits.files, 20_000);
    assert_eq!(limits.bytes, 200 * 1024 * 1024);
}

/// T-CU-04 a: git's list hangs; the process ends and the folder's lock is free after.
#[test]
fn t04_a_a_hanging_list() {
    let (w, tip) = done1("cu04a");
    w.user_edits();
    let spy = w.lab.spy(&json!({ "hang": "status" }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let up = w.catch_with(&env, within(Duration::from_secs(6)));
    w.is_skip(&up, "tooSlow", None, &[]);
    let pid = std::fs::read_to_string(spy.dir.join("grandchild.pid")).expect("the list hung");
    assert!(!crate::h::alive(pid.trim().parse().expect("a pid")));
    w.whole_copy(&tip, &[], "after tooSlow");
    w.taken(&w.catch(), Some(&tip), &user_want());
}

/// T-CU-04 b: the reads take too long.
#[test]
fn t04_b_slow_reads() {
    let (w, tip) = done1("cu04b");
    w.user_edits();
    let end = Instant::now() + Duration::from_secs(8);
    let hook = on_step(move |step| {
        if matches!(step, CatchUpStep::Reading(_)) {
            std::thread::sleep((end + Duration::from_millis(200)) - Instant::now());
        }
    });
    let up = w.catch_with(
        &w.lab.env,
        within(end.saturating_duration_since(Instant::now())),
    );
    drop(hook);
    w.is_skip(&up, "tooSlow", None, &[]);
    w.whole_copy(&tip, &[], "after tooSlow");
}

/// T-CU-04 c: another chat holds the folder's lock past the limit.
#[test]
fn t04_c_the_lock_is_held() {
    let (w, tip) = done1("cu04c");
    w.user_edits();
    let other = w.lab.chat();
    w.lab.prepare(&other, &w.lab.repo);
    put(&w.lab.repo, "src/a.txt", "later than the other chat\n");
    let (env, home) = (w.lab.env.clone(), w.lab.home.clone());
    let (reading, is_reading) = mpsc::channel();
    let (go, wait) = mpsc::channel::<()>();
    let thread = std::thread::spawn(move || {
        let hook = on_step(move |step| {
            if matches!(step, CatchUpStep::Reading(_)) {
                reading.send(()).expect("reading");
                let _ = wait.recv();
            }
        });
        let store = svapna_store::Store::open(&home);
        let request = workspace::CatchUpRequest {
            env: &env,
            store: &store,
            chat: &other,
            task_id: T3,
            cancel: None,
            limits: CatchUpLimits::default(),
        };
        let up = workspace::catch_up(&request, &mut |_, _| Ok(())).expect("the other chat");
        drop(hook);
        up
    });
    is_reading.recv().expect("the other chat reads");
    let before = w.folder();
    let up = w.catch_with(&w.lab.env, within(Duration::from_secs(4)));
    w.is_skip(&up, "tooSlow", None, &[]);
    go.send(()).expect("go on");
    let other = thread.join().expect("the other chat");
    assert_eq!(json!(other.events[0])["type"], json!("caughtUp"));
    w.same_folder(&before, "two chats");
    w.taken(&w.catch(), Some(&tip), &user_want());
}

/// T-CU-04 d: the limit passes while the copy is moved; the move runs to its end.
#[test]
fn t04_d_a_move_runs_to_its_end() {
    let (w, tip) = done1("cu04d");
    w.user_edits();
    let limit = Duration::from_secs(12);
    let end = Instant::now() + limit;
    let hook = on_step(move |step| {
        if *step == CatchUpStep::Started {
            std::thread::sleep((end + Duration::from_millis(200)) - Instant::now());
        }
    });
    let up = w.catch_with(&w.lab.env, within(limit));
    drop(hook);
    w.taken(&up, Some(&tip), &user_want());
}

/// T-CU-03 b to e: a Stop before the copy moves takes nothing and leaves nothing, one while it moves waits for the end (R2).
fn t03_row(row: &str, stop: impl Fn(&CatchUpStep) -> bool + 'static, ends: bool) {
    let (w, tip) = done1(&format!("cu03{row}"));
    w.user_edits();
    let before = w.state();
    let cancel = std::sync::Arc::new(CancelToken::new());
    let press = cancel.clone();
    let hook = on_step(move |step| {
        if stop(step) {
            press.cancel();
        }
    });
    let up = w
        .catch_raw(&w.lab.env, CatchUpLimits::default(), Some(&cancel))
        .expect("a stopped catch-up");
    drop(hook);
    assert!(cancel.is_cancelled(), "{row}: the control");
    assert!(up.stopped, "{row}: {up:?}");
    if ends {
        w.took(&json!(up.events[0]), Some(&tip), &user_want());
        assert_eq!(w.notes("caughtUp").len(), 1);
        w.catches_nothing(row);
        return;
    }
    assert!(up.events.is_empty(), "{row}: {:?}", up.events);
    assert!(!w.has_own_ref(), "{row}: a stray ref");
    assert_eq!(w.state(), before, "{row}: NOTHING");
    w.taken(&w.catch(), Some(&tip), &user_want());
}

rows! { t03_row:
    t03_c_between_two_files("c", |s| *s == CatchUpStep::Reading("src/a.txt".to_owned()), false);
    t03_c_after_the_look("c2", |s| *s == CatchUpStep::Looked, false);
    t03_d_the_commit_exists("d", |s| *s == CatchUpStep::Committed, false);
    t03_e_the_copy_moves("e", |s| *s == CatchUpStep::Started, true);
}

/// A merge the user hasn't finished, as git marks it; removed by [`merge_over`].
pub fn merging(w: &W) {
    put(&w.lab.repo, ".git/MERGE_HEAD", w.head() + "\n");
}

pub fn merge_over(w: &W) {
    rm(&w.co(".git/MERGE_HEAD"));
}

/// T1 waits: closed with Close task, on `src/a.txt`; answers its commit.
pub fn waiting(w: &W) -> String {
    w.next(T1, "abandoned", |c| {
        put(c, "src/a.txt", a_task());
    })
}

/// T-CU-05 a to d: the first thing that is wrong is the one that is said (W3).
#[test]
fn t05_the_order() {
    let w = world("cu05");
    waiting(&w);
    w.goes_to_new("feature-x");
    put(&w.lab.repo, "src/b.txt", b_user());
    merging(&w);
    w.skips("checkoutNotReady", Some(MERGE), &[]);
    assert!(w.recs("folderBranch").is_empty());
    merge_over(&w);
    w.elsewhere("on X with waiting work");
    w.user(&["switch", "-q", "main"]);
    w.skips("waiting", None, &[]);
    let head = w.head();
    w.user(&["checkout", "-q", "--detach"]);
    put(&w.lab.repo, ".git/rebase-merge/onto", head);
    let up = w.catch();
    w.is_skip(&up, "checkoutNotReady", Some(MERGE), &[]);
}

/// T-CU-05 e: a look that can't finish while work waits says nothing (W4).
#[test]
fn t05_e_a_look_that_cannot_finish() {
    let w = world("cu05e");
    waiting(&w);
    put(&w.lab.repo, "src/b.txt", b_user());
    put(&w.lab.repo, "later.txt", "later\n");
    let few = CatchUpLimits {
        files: 1,
        ..CatchUpLimits::default()
    };
    let before = w.state();
    w.nothing(&w.catch_with(&w.lab.env, few), &before, "too many files");
    let lock = lock_all(&w.co("later.txt"));
    let before = w.copy();
    let up = w.catch();
    assert!(up.events.is_empty(), "a locked file: {:?}", up.events);
    assert_eq!(w.copy(), before);
    drop(lock);
    w.user(&["config", "core.autocrlf", "true"]);
    w.catches_nothing("other line endings");
    w.user(&["config", "core.autocrlf", "false"]);
    w.skips("waiting", None, &[]);
}

/// T-CU-05 f: a folder that is a linked worktree is refused, and said once (Q21).
#[test]
fn t05_f_a_linked_worktree() {
    let (w, _) = worktree_world("cu05f");
    let up = w.catch();
    let detail = json!(up.events[0])["detail"].clone();
    assert!(
        detail.as_str().is_some_and(|d| d.contains(".git")),
        "{detail}"
    );
    w.is_skip(&up, "checkoutNotReady", detail.as_str(), &[]);
    w.catches_nothing("a linked worktree again");
}

/// T-CU-06: finished work that waits keeps the folder's changes out until it is in (W4, acceptance 5).
fn t06_row(row: &str, end: impl FnOnce(&W)) {
    let w = world(&format!("cu06{row}"));
    let tip = waiting(&w);
    end(&w);
    w.catches_nothing("nothing changed in the folder");
    put(&w.lab.repo, "src/b.txt", b_user());
    w.skips("waiting", None, &[]);
    assert_eq!(w.next_start().as_deref(), Some(tip.as_str()));
    assert_eq!(
        read(&w.clone.join("src/b.txt")),
        numbered("b", 10).as_bytes()
    );
    w.catches_nothing("said once");
    is_brought(&w.press(&[]));
    let want = Want {
        changed: &["src/b.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&tip), &want);
}

fn stored_hold(w: &W, reason: &str) {
    w.append(&json!({ "type": "bringBackHeld", "taskIds": [T1], "reason": reason, "paths": [] }));
}

rows! { t06_row:
    t06_b_on_a_review_card("b", |_| {});
    t06_c_closed_with_close_task("c", |w| {
        let o = w.bring(BringTrigger::Closed(T1));
        assert!(matches!(o, svapna_agent::workspace::BringOutcome::Nothing), "{o:?}");
    });
    t06_d_interrupted("d1", |w| stored_hold(w, "interrupted"));
    t06_d_apply_failed("d2", |w| stored_hold(w, "applyFailed"));
    t06_d_risky_path("d3", |w| stored_hold(w, "riskyPath"));
}

/// T-CU-06 a: held on a clash, then svapna's version chosen.
#[test]
fn t06_a_held_on_a_clash() {
    let w = world("cu06a");
    let tip = w.next(T1, "done", |c| {
        put(c, "src/a.txt", a_task());
    });
    put(&w.lab.repo, "src/a.txt", "by the user\n");
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.reason, R::Clash);
    w.skips("waiting", None, &[]);
    is_brought(&w.press(&all(&h, Svapna)));
    put(&w.lab.repo, "src/b.txt", b_user());
    let want = Want {
        changed: &["src/b.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&tip), &want);
}

/// T-CU-06 e: a task that was discarded, made no commit or is in the folder doesn't wait.
#[test]
fn t06_e_does_not_wait() {
    let want = Want {
        changed: &["src/b.txt"],
        ..Want::default()
    };
    let w = world("cu06e1");
    let start = w.open(T1);
    put(&w.clone, "src/a.txt", a_task());
    w.discard(T1, &start);
    put(&w.lab.repo, "src/b.txt", b_user());
    w.taken(&w.catch(), Some(&start), &want);

    let w = world("cu06e2");
    let start = w.next(T1, "done", |_| {});
    put(&w.lab.repo, "src/b.txt", b_user());
    w.taken(&w.catch(), Some(&start), &want);

    let w = world("cu06e3");
    let tip = waiting(&w);
    is_brought(&w.press(&[]));
    put(&w.lab.repo, "src/b.txt", b_user());
    w.taken(&w.catch(), Some(&tip), &want);
}

/// T-CU-06 f: work the user put in by hand waits until the press, which writes nothing (Q18).
#[test]
fn t06_f_put_in_by_hand() {
    let w = world("cu06f");
    let tip = waiting(&w);
    put(&w.lab.repo, "src/a.txt", a_task());
    w.skips("waiting", None, &[]);
    let folder = w.work_snap();
    is_brought(&w.press(&[]));
    assert!(w.recs("bringBackStarted").is_empty(), "nothing to write");
    assert_eq!(w.work_snap(), folder);
    assert_eq!(w.next_start().as_deref(), Some(tip.as_str()));
    w.catches_nothing("all in");
}
