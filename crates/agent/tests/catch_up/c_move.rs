//! Moving a chat to another branch, and held work that can go in: the library part of T-CU-14, 17, 18 and 19.

use serde_json::json;
use svapna_agent::workspace::{self, BringTrigger, CatchUpLimits, MoveRefused};

use crate::a_when::{MERGE, merge_over, merging};
use crate::b_branch::X;
use crate::c::*;

fn can_go(w: &W) -> bool {
    workspace::held_can_go(&w.lab.env, &w.lab.store, &w.chat).expect("held_can_go")
}

/// T1 on `src/b.txt`, held for the branch while the folder was on X; the folder is on `main` again.
fn held_on_x(label: &str) -> W {
    let w = world(label);
    w.next(T1, "done", |c| {
        put(c, "src/b.txt", b_task());
    });
    w.goes_to_new(X);
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.reason, R::OtherBranch);
    assert!(!can_go(&w), "still on X");
    w.goes_to("main");
    w
}

/// T-CU-14 a, b, g, i, j: when work held for the branch is tried by the next message (B6).
#[test]
fn t14_when_held_work_is_tried() {
    let w = held_on_x("cu14a");
    let before = w.state();
    assert!(can_go(&w), "back on main");
    merging(&w);
    assert!(!can_go(&w), "a merge going on");
    merge_over(&w);
    assert_eq!(w.state(), before, "asking stores nothing");
    is_brought(&w.press(&[]));
    assert!(!can_go(&w), "all in");
    w.next(T2, "abandoned", |c| {
        put(c, "src/a.txt", a_task());
    });
    assert!(!can_go(&w), "that hold is over");

    let w = held_on_x("cu14b");
    put(&w.lab.repo, "src/b.txt", b_user());
    assert!(can_go(&w));
    assert_eq!(held(w.press(&[])).reason, R::Clash);
    assert!(!can_go(&w), "held on a clash since");
}

/// T-CU-14 h of 11: a hold behind an earlier task doesn't hide the one for the branch (B6).
#[test]
fn t14_behind_an_earlier_task() {
    let w = held_on_x("cu14e");
    w.append(&json!({
        "type": "bringBackHeld", "taskIds": [T2], "reason": "earlierNotBroughtBack", "paths": [],
    }));
    assert!(can_go(&w));
}

/// T-CU-14 k: held on X and brought in there after a move, then another task waits on a clash.
#[test]
fn t14_k_after_a_move() {
    let w = held_on_x("cu14k");
    w.goes_to(X);
    w.moves_here();
    assert!(can_go(&w), "the chat is on X now");
    is_brought(&w.press(&[]));
    w.next(T2, "done", |c| {
        put(c, "src/a.txt", a_task());
    });
    put(&w.lab.repo, "src/a.txt", "by the user\n");
    assert_eq!(held(w.bring(BringTrigger::Closed(T2))).reason, R::Clash);
    assert!(!can_go(&w));
}

fn refused(w: &W, to: &BranchAt, task_open: bool) -> MoveRefused {
    let before = w.state();
    let answer =
        workspace::move_chat(&w.lab.env, &w.lab.store, &w.chat, to, task_open).expect_err("no");
    let after = w.state();
    assert_eq!(after, before, "a refused move changes nothing");
    answer
}

fn changed(why: &MoveRefused) -> &BranchAt {
    match why {
        MoveRefused::BranchChanged(to) => to,
        other => panic!("expected branchChanged, got {other:?}"),
    }
}

/// T-CU-17: when a move is refused, and which refusal comes first (M2, Q10).
#[test]
fn t17_refused() {
    let (w, _) = done1("cu17");
    let c1 = w.head();
    w.goes_to_new("feature-y");
    w.goes_to_new(X);
    let x = w.place();
    merging(&w);
    let y = at(Some("feature-y"), Some(&c1));
    let why = refused(&w, &y, true);
    assert!(
        matches!(&why, MoveRefused::NotReady(d) if d == MERGE),
        "{why:?}"
    );
    merge_over(&w);
    let why = refused(&w, &y, true);
    assert!(matches!(why, MoveRefused::TaskOpen), "{why:?}");
    assert_eq!(changed(&refused(&w, &y, false)), &x);
    assert_eq!(changed(&refused(&w, &at(None, Some(&c1)), false)), &x);
    w.user(&["checkout", "-q", "--detach"]);
    w.user(&["commit", "-q", "--allow-empty", "-m", "c2"]);
    let here = w.place();
    assert_eq!(here.branch, None);
    assert_eq!(changed(&refused(&w, &x, false)), &here);
    assert_eq!(changed(&refused(&w, &at(None, Some(&c1)), false)), &here);
    w.goes_to(X);
    w.user(&["commit", "-q", "--allow-empty", "-m", "newer"]);
    let event = w.move_to(&x).expect("an old headCommit is fine");
    assert_eq!(json!(event)["headCommit"], json!(w.head()));
    assert_eq!(w.recs("chatMoved").len(), 1);
    let record = w.last("chatMoved");
    assert_eq!(
        (&record["branch"], &record["headCommit"]),
        (&json!(X), &json!(w.head()))
    );
}

/// T-CU-17 b, 16: a chat with no ready copy has nothing to move, and a move never changes `workspace.json`.
#[test]
fn t17_b_and_the_record() {
    let (w, _) = done1("cu17b");
    let before = w.lab.record(&w.chat);
    w.goes_to_new(X);
    w.moves_here();
    assert_eq!(w.lab.record(&w.chat), before);
    let now = workspace::chat_branch(&w.lab.store, &w.chat).expect("a branch");
    assert_eq!(now, Some(w.place()));
    let bare = w.lab.chat();
    let why = workspace::move_chat(&w.lab.env, &w.lab.store, &bare, &w.place(), false);
    assert!(matches!(why, Err(MoveRefused::ReadOnly)), "{why:?}");
}

/// T-CU-17 i: a cut-off bring-back is repaired before a move, and when that can't be done nothing is moved (M3).
#[test]
fn t17_i_the_repair_comes_first() {
    let w = world("cu17i");
    w.next(T1, "done", |c| {
        put(c, "src/b.txt", b_task());
    });
    is_brought(&w.press(&[]));
    let kinds = w.kinds();
    w.cut(kinds.len() - 1);
    w.goes_to_new(X);
    let git = w.co(".git");
    let away = w.lab.base().join("git-away");
    std::fs::rename(&git, &away).expect("away");
    let why = w.move_to(&at(Some(X), None)).expect_err("no repair yet");
    assert!(matches!(why, MoveRefused::NotReady(_)), "{why:?}");
    std::fs::rename(&away, &git).expect("back");
    assert!(w.recs("chatMoved").is_empty());
    assert!(w.move_to(&w.place()).expect("a move").is_some());
    let kinds = w.kinds();
    assert_eq!(
        kinds[kinds.len() - 2..],
        ["broughtBack", "chatMoved"],
        "{kinds:?}"
    );
}

/// T-CU-18 e, f: a press while the folder is back on the chat's branch stores nothing.
#[test]
fn t18_back_on_the_chats_branch() {
    let w = held_on_x("cu18e");
    let before = w.state();
    let x = at(Some(X), Some(&w.head()));
    assert_eq!(w.move_to(&x).expect("no error"), None);
    assert_eq!(w.state(), before);
}

/// T-CU-18 a, b, g: what a move lets in, and that it chose nothing.
#[test]
fn t18_work_after_a_move() {
    let w = held_on_x("cu18a");
    w.goes_to(X);
    put(&w.lab.repo, "src/b.txt", b_user());
    w.user(&["commit", "-q", "-am", "x"]);
    w.moves_here();
    assert_eq!(held(w.press(&[])).reason, R::Clash);
    w.user(&["reset", "-q", "--hard", "HEAD~1"]);
    let x = w.place();
    w.goes_to_new("feature-y");
    let moved = w.last("chatMoved");
    let chat = at(Some(X), moved["headCommit"].as_str());
    w.is_held_b(&w.press(&[]), &[T1], &chat);
    w.goes_to(X);
    assert_eq!(w.place(), x);
    is_brought(&w.press(&[]));
    assert_eq!(w.last("broughtBack")["branch"], json!(X));
}

fn moved_note(w: &W) -> Vec<String> {
    let notes = w.notes("caughtUp");
    let sentence = "This chat moved from ";
    notes.into_iter().filter(|n| n.contains(sentence)).collect()
}

/// T-CU-19 a: the first catch-up after a move names it, in the record and in the note (M4, K1).
#[test]
fn t19_a_with_changes() {
    let (w, tip) = done1("cu19a");
    let main = w.place();
    w.goes_to_new(X);
    put(&w.lab.repo, "src/a.txt", "on X\n");
    w.user(&["commit", "-q", "-am", "x"]);
    w.moves_here();
    let up = w.catch();
    let want = Want {
        changed: &["src/a.txt"],
        ..Want::default()
    };
    let base = w.taken(&up, Some(&tip), &want);
    assert_eq!(
        json!(up.events[0])["moved"],
        json!({ "from": main, "to": w.place() })
    );
    let notes = w.notes("caughtUp");
    assert_eq!(notes.len(), 1);
    let end = format!(" This chat moved from main to {X}.");
    assert!(notes[0].ends_with(&end), "{}", notes[0]);
    put(&w.lab.repo, "src/a.txt", "on X again\n");
    let up = w.catch();
    w.taken(&up, Some(&base), &want);
    assert_eq!(json!(up.events[0]).get("moved"), None, "told once");
    assert_eq!(moved_note(&w).len(), 1);
}

/// T-CU-19 b: with nothing to take in the sentence is a note of its own, once, with no event.
#[test]
fn t19_b_with_no_changes() {
    let (w, tip) = done1("cu19b");
    w.goes_to_new(X);
    w.moves_here();
    let (tasks, copy) = (w.tasks(), w.copy());
    let up = w.catch();
    assert!(up.events.is_empty(), "{:?}", up.events);
    assert_eq!((w.tasks(), w.copy()), (tasks, copy));
    let want = format!("{NOTE} This chat moved from main to {X}.");
    assert_eq!(w.notes("caughtUp"), std::slice::from_ref(&want));
    w.catches_nothing("told already");
    put(&w.lab.repo, "src/a.txt", "on X\n");
    let want = Want {
        changed: &["src/a.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&tip), &want);
    assert_eq!(moved_note(&w).len(), 1, "never twice");
}

/// T-CU-19 c, d: two moves are one sentence, and there and back is none (Q15).
#[test]
fn t19_c_d_two_moves() {
    for (row, back) in [("c", false), ("d", true)] {
        let (w, tip) = done1(&format!("cu19{row}"));
        let main = w.place();
        w.goes_to_new(X);
        w.moves_here();
        if back {
            w.goes_to("main");
        } else {
            w.goes_to_new("feature-y");
        }
        w.moves_here();
        put(&w.lab.repo, "src/a.txt", "by the user\n");
        let up = w.catch();
        let want = Want {
            changed: &["src/a.txt"],
            ..Want::default()
        };
        w.taken(&up, Some(&tip), &want);
        let moved = json!(up.events[0]).get("moved").cloned();
        if back {
            assert_eq!((moved, moved_note(&w).len()), (None, 0));
        } else {
            assert_eq!(moved, Some(json!({ "from": main, "to": w.place() })));
            assert!(moved_note(&w)[0].ends_with(" This chat moved from main to feature-y."));
        }
    }
}

/// T-CU-19 e, f: a look that can't take after a move, and the sentence with the first one that can.
#[test]
fn t19_e_f_later() {
    let (w, tip) = done1("cu19e");
    w.goes_to_new(X);
    put(&w.lab.repo, "one.txt", "1\n");
    put(&w.lab.repo, "two.txt", "2\n");
    w.moves_here();
    let few = CatchUpLimits {
        files: 1,
        ..CatchUpLimits::default()
    };
    let up = w.catch_with(&w.lab.env, few);
    w.is_skip(&up, "tooMuch", None, &[]);
    assert!(moved_note(&w).is_empty());
    let want = Want {
        added: &["one.txt", "two.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&tip), &want);
    assert_eq!(moved_note(&w).len(), 1);

    let w = held_on_x("cu19f");
    w.goes_to(X);
    w.moves_here();
    put(&w.lab.repo, "one.txt", "1\n");
    w.skips("waiting", None, &[]);
    assert!(moved_note(&w).is_empty());
    is_brought(&w.press(&[]));
    w.catch();
    assert_eq!(moved_note(&w).len(), 1);
}
