//! The chat's branch: T-CU-07, 08, 09, 11, 12, 13 and 70.

use std::cell::Cell;
use std::rc::Rc;

use serde_json::{Value, json};
use svapna_agent::seams::CatchUpStep;
use svapna_agent::workspace::{self, BringOutcome, BringTrigger};

use crate::a_when::{MERGE, merge_over, merging};
use crate::c::*;

pub const X: &str = "feature-x";

/// An empty commit on the folder's branch, or on none.
fn commits(w: &W, text: &str) {
    w.user(&["commit", "-q", "--allow-empty", "-m", text]);
}

/// A commit after `HEAD` with the same files, that nothing points to.
fn after_head(w: &W) -> String {
    w.user(&["commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "after"])
}

/// T-CU-07: which places are the chat's branch (B1, B2).
fn t07_row(row: &str, before: impl FnOnce(&W), user: impl FnOnce(&W), same: bool) {
    let w = world(&format!("cu07{row}"));
    before(&w);
    let w = again(w);
    user(&w);
    put(&w.lab.repo, "src/a.txt", "by the user\n");
    if !same {
        w.elsewhere(row);
        return;
    }
    let up = w.catch();
    let event = json!(up.events[0]);
    assert_eq!(event["type"], json!("caughtUp"), "{row}: {event}");
    let here = w.place();
    assert_eq!(event["branch"], json!(here.branch), "{row}");
    assert_eq!(event["headCommit"], json!(here.head_commit), "{row}");
    w.mirrors(&[], &[], row);
}

fn side_commit(w: &W) {
    w.goes_to_new("side");
    put(&w.lab.repo, "side.txt", "side\n");
    w.user(&["add", "-A"]);
    w.user(&["commit", "-q", "-m", "side"]);
    w.goes_to("main");
}

fn detach(w: &W) {
    w.user(&["checkout", "-q", "--detach"]);
}

rows! { t07_row:
    t07_a_a_commit("a1", |_| {}, |w| {
        put(&w.lab.repo, "src/b.txt", b_user());
        w.user(&["commit", "-q", "-am", "u"]);
    }, true);
    t07_a_a_pull("a2", side_commit, |w| { w.user(&["merge", "-q", "--ff-only", "side"]); }, true);
    t07_a_a_rebase("a3", side_commit, |w| {
        put(&w.lab.repo, "src/b.txt", b_user());
        w.user(&["commit", "-q", "-am", "u"]);
        w.user(&["rebase", "-q", "side"]);
    }, true);
    t07_a_a_reset("a4", |w| {
        put(&w.lab.repo, "src/b.txt", b_user());
        w.user(&["commit", "-q", "-am", "u"]);
    }, |w| { w.user(&["reset", "-q", "--hard", "HEAD~1"]); }, true);
    t07_a_an_amend("a5", |_| {}, |w| {
        put(&w.lab.repo, "src/b.txt", b_user());
        w.user(&["commit", "-q", "-a", "--amend", "-m", "c1 again"]);
    }, true);
    t07_b_another_branch_at_the_same_commit("b", |_| {}, |w| w.goes_to_new(X), false);
    t07_c_only_the_letter_case("c", |_| {}, |w| {
        put(&w.lab.repo, ".git/HEAD", "ref: refs/heads/Main\n");
    }, false);
    t07_d_on_no_branch("d", |_| {}, detach, false);
    t07_e_renamed("e", |_| {}, |w| { w.user(&["branch", "-m", "trunk"]); }, false);
    t07_f_none_at_the_same_commit("f1", detach, |_| {}, true);
    t07_f_none_at_another_commit("f2", detach, |w| commits(w, "c2"), false);
    t07_f_none_then_on_a_branch("f3", detach, |w| w.goes_to("main"), false);
    t07_g_a_tag_of_the_same_name("g1", |w| {
        w.goes_to_new("v1");
        w.user(&["tag", "v1"]);
    }, |w| { w.user(&["checkout", "-q", "refs/tags/v1"]); }, false);
    t07_g_the_branch_beside_that_tag("g2", |w| {
        w.goes_to_new("v1");
        w.user(&["tag", "v1"]);
    }, |_| {}, true);
    t07_i_other_letters("i", |w| w.goes_to_new("feature/ünï"), |_| {}, true);
    t07_j_made_again("j", side_commit, |w| {
        w.goes_to("side");
        w.user(&["branch", "-q", "-D", "main"]);
        w.goes_to_new("main");
    }, true);
}

/// A chat on a repo with no commit and no file.
pub fn empty_world(label: &str) -> W {
    let lab = Lab::new(&format!("p28-{label}"));
    for args in [
        &["init", "-q"][..],
        &["config", "core.autocrlf", "false"],
        &["config", "core.symlinks", "false"],
    ] {
        lab.hg(&lab.repo, args);
    }
    let (chat, _, clone) = lab.ready();
    let out = lab.victim.clone();
    W {
        lab,
        chat,
        clone,
        out,
    }
}

/// T-CU-07 h, 23 l: a repo with no commit yet is compared by name.
#[test]
fn t07_h_no_commit_yet() {
    let w = empty_world("cu07h");
    for name in ["one.txt", "sub/two.txt", "three.txt"] {
        put(&w.lab.repo, name, format!("{name}\n"));
    }
    let names = ["one.txt", "sub/two.txt", "three.txt"];
    let sorted = ["one.txt", "sub/two.txt", "three.txt"];
    let mut sorted = sorted;
    sorted.sort_unstable();
    let on = w.next_start();
    let want = Want {
        added: &sorted,
        ..Want::default()
    };
    let up = w.catch();
    let first = w.taken(&up, on.as_deref(), &want);
    let event = json!(up.events[0]);
    assert_eq!(
        (&event["branch"], &event["headCommit"]),
        (&json!("main"), &Value::Null)
    );
    w.user(&["add", "-A"]);
    w.user(&["commit", "-q", "-m", "c1"]);
    w.catches_nothing("the first commit on it, with the same files");
    put(&w.lab.repo, names[0], "edited\n");
    let want = Want {
        changed: &["one.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&first), &want);

    let w = empty_world("cu07h2");
    put(&w.lab.repo, ".git/HEAD", "ref: refs/heads/other\n");
    put(&w.lab.repo, "one.txt", "one\n");
    w.elsewhere("another branch with no commit");
}

/// T-CU-08: on another branch nothing is taken, and all of it once the folder is back (B3).
#[test]
fn t08_another_branch() {
    let (w, tip) = done1("cu08");
    w.goes_to_new(X);
    put(&w.lab.repo, "src/a.txt", "by the user\n");
    w.elsewhere("on X");
    assert_eq!(w.next_start().as_deref(), Some(tip.as_str()));
    assert_eq!(
        read(&w.clone.join("src/a.txt")),
        numbered("a", 10).as_bytes()
    );
    w.goes_to("main");
    let want = Want {
        changed: &["src/a.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&tip), &want);
}

/// Runs a chain of steps: `x`, `y`, `m` go to a branch, `d` leaves every branch by a new commit, `o` opens a task, `e` edits, `c` commits, `h` closes T2 whose work is held, `p` presses, `v` moves the chat here, `1` and `0` begin and end a merge.
fn chain(w: &W, steps: &str) {
    for step in steps.chars() {
        match step {
            'x' => w.goes_to(X),
            'y' => w.goes_to("feature-y"),
            'm' => w.goes_to("main"),
            'd' => {
                detach(w);
                commits(w, "on no branch");
            }
            'o' => drop(w.catch()),
            'e' => drop(put(&w.lab.repo, "src/a.txt", mark("edit") + "\n")),
            'c' => commits(w, "u"),
            'h' => {
                w.next(T2, "done", |c| {
                    put(c, "src/b.txt", b_task());
                });
                let h = held(w.bring(BringTrigger::Closed(T2)));
                assert_eq!(h.reason, R::OtherBranch);
            }
            'p' => is_brought(&w.press(&[])),
            'v' => w.moves_here(),
            '1' => merging(w),
            '0' => merge_over(w),
            other => panic!("no step {other}"),
        }
    }
}

/// T-CU-09: one line and one note for each move of the folder (B3, B4).
fn t09_row(row: &str, before: &str, line: bool, note: bool) {
    let (w, _) = done1(&format!("cu09{row}"));
    w.user(&["branch", X]);
    w.user(&["branch", "feature-y"]);
    chain(&w, before);
    let count = |w: &W| {
        (
            w.recs("folderBranch").len(),
            w.stored("folderBranch").len(),
            w.notes("folderBranch").len(),
        )
    };
    let (records, events, notes) = count(&w);
    w.catch();
    let more = usize::from(line);
    let want = (records + more, events + more, notes + usize::from(note));
    assert_eq!(count(&w), want, "{row}: {:?}", w.kinds());
}

rows! { t09_row:
    t09_a_first("a", "x", true, true);
    t09_b_still_there("b", "xo", false, false);
    t09_b_with_commits("b2", "xoc", false, false);
    t09_c_on_to_y("c", "xoy", true, true);
    t09_d_back_with_an_edit("d", "xomeox", true, true);
    t09_e_back_with_nothing("e", "xomox", false, false);
    t09_f_after_held_work("f", "xh", false, true);
    t09_g_held_and_told("g", "xho", false, false);
    t09_h_held_and_brought_in("h", "xhmpx", true, true);
    t09_i_two_commits_on_no_branch("i", "dod", true, true);
    t09_j_there_and_back("j", "xoyox", true, true);
    t09_k_moved_then_back("k", "xvm", true, true);
    t09_l_a_merge_in_between("l", "xo1o0", false, false);
}

/// T-CU-11 a, c, f, g and the repeats: work made for another branch is held, whoever asks (B5, acceptance 7).
#[test]
fn t11_held_on_another_branch() {
    let w = world("cu11");
    let main = w.place();
    w.next(T1, "done", |c| {
        put(c, "src/b.txt", b_task());
    });
    w.goes_to_new(X);
    let before = w.folder();
    let h = w.is_held_b(&w.bring(BringTrigger::Closed(T1)), &[T1], &main);
    assert!(!h.repeat);
    let again = w.press(&[]);
    assert!(w.is_held_b(&again, &[T1], &main).repeat, "the same answer");
    assert_eq!(w.recs("bringBackHeld").len(), 1, "stored once");
    let ids = [T1.to_owned()];
    let card = BringTrigger::Answered {
        task_ids: &ids,
        consented_risky_paths: &[],
    };
    w.is_held_b(&w.bring(card), &[T1], &main);
    merging(&w);
    let h = held(w.press(&[]));
    assert_eq!(h.reason, R::CheckoutNotReady, "a merge comes first");
    assert_eq!(h.detail.as_deref(), Some(MERGE));
    merge_over(&w);
    w.same_folder(&before, "held");
    put(&w.lab.repo, "src/b.txt", b_user());
    let h = w.is_held_b(&w.press(&[]), &[T1], &main);
    assert!(h.clashes.is_none(), "no list on another branch");
    w.user(&["checkout", "-q", "src/b.txt"]);
    let stored = w.recs("bringBackHeld").len();
    w.goes_to_new("feature-y");
    assert!(!w.is_held_b(&w.press(&[]), &[T1], &main).repeat);
    w.user(&["checkout", "-q", "--detach"]);
    assert!(!w.is_held_b(&w.press(&[]), &[T1], &main).repeat);
    commits(&w, "on no branch");
    assert!(!w.is_held_b(&w.press(&[]), &[T1], &main).repeat);
    assert!(w.is_held_b(&w.press(&[]), &[T1], &main).repeat);
    assert_eq!(w.recs("bringBackHeld").len(), stored + 3);
    let tip = w.lab.hg(&w.lab.repo, &["rev-parse", "main"]);
    w.user(&["branch", "-q", "-D", "main"]);
    let h = w.is_held_b(&w.press(&[]), &[T1], &main);
    assert!(h.branch_gone && !h.repeat, "the chat's branch is gone");
    assert!(w.is_held_b(&w.press(&[]), &[T1], &main).repeat);
    w.user(&["branch", "main", &tip]);
    assert!(!w.is_held_b(&w.press(&[]), &[T1], &main).branch_gone);
    w.goes_to("main");
    is_brought(&w.press(&[]));
}

/// T-CU-11 h: work behind a task closed with Close task says so, as before.
#[test]
fn t11_h_an_earlier_task_waits() {
    let w = world("cu11h");
    w.next(T1, "abandoned", |c| {
        put(c, "src/b.txt", b_task());
    });
    w.next(T2, "done", |c| {
        put(c, "src/a.txt", a_task());
    });
    w.goes_to_new(X);
    let h = held(w.bring(BringTrigger::Closed(T2)));
    assert_eq!(h.reason, R::EarlierNotBroughtBack);
}

/// T1 with an edit, a new file and a deletion; the chat stays where `before` puts the folder.
fn three(label: &str, before: impl FnOnce(&W)) -> W {
    let w = world(label);
    before(&w);
    let w = again(w);
    w.next(T1, "done", |c| {
        put(c, "src/a.txt", a_task());
        put(c, "src/new.txt", "new by svapna\n");
        rm(&c.join("src/c.txt"));
    });
    w
}

const PLACE_ARG: &str = "--symbolic-full-name";

fn has_arg(call: &Value, arg: &str) -> bool {
    let args = call["args"].as_array().expect("args");
    args.iter().any(|a| a == arg)
}

/// How many times a bring-back reads the folder's branch before it writes.
fn branch_reads(calls: &[Value]) -> usize {
    let apply = calls.iter().position(|c| c["sub"] == "apply");
    let apply = apply.expect("the write");
    let reads = calls[..apply]
        .iter()
        .filter(|c| c["sub"] == "rev-parse" && has_arg(c, PLACE_ARG));
    reads.count()
}

/// T-CU-12: the folder's place changes right before each reading of it; `file` in `.git` then holds `text`.
fn t12_run(
    label: &str,
    before: impl Fn(&W) + std::marker::Copy,
    change: impl Fn(&W) -> (&'static str, String),
    held_by: Option<bool>,
    keep: Option<BringBackKeep>,
) {
    let ready = |label: &str| {
        let w = three(label, before);
        let mut choices = Vec::new();
        if let Some(keep) = keep {
            put(&w.lab.repo, "src/a.txt", "a by the user\n");
            put(&w.lab.repo, "src/new.txt", "new by the user\n");
            let h = held(w.press(&[]));
            choices = picks(&h, |p| if p == "src/a.txt" { keep } else { Svapna });
        }
        (w, choices)
    };
    let (dry, choices) = ready(&format!("{label}dry"));
    let (o, spy) = dry.press_hooked(&json!([]), &choices);
    is_brought(&o);
    let count = branch_reads(&spy.calls());
    assert!(count >= 2, "read at the check and again: {count}");
    for nth in 1..=count {
        let what = format!("{label}: reading {nth} of {count}");
        let (w, choices) = ready(&format!("{label}{nth}"));
        let chat = w.place();
        let (file, text) = change(&w);
        let (files, copy) = (w.work_snap(), w.copy());
        let seen = w.lab.base().join("seen.jsonl");
        let tasks = svapna_store::layout::tasks_path(&w.lab.home, &w.chat);
        let hooks = json!([{ "sub": "rev-parse", "arg": PLACE_ARG, "nth": nth, "before": [
            { "copy": [p(&tasks), p(&seen)] },
            { "write": p(&w.co(&format!(".git/{file}"))), "text": text },
        ] }]);
        let (o, _) = w.press_hooked(&hooks, &choices);
        let stored = std::fs::read_to_string(&seen).expect("the reading was reached");
        assert_eq!(
            stored.contains("bringBackStarted"),
            nth == count,
            "{what}: the last reading comes once the start is stored"
        );
        if held_by.is_none() {
            is_brought(&o);
            assert!(
                w.recs("bringBackHeld")
                    .iter()
                    .all(|r| r["reason"] != json!("otherBranch"))
            );
            continue;
        }
        w.is_held_b(&o, &[T1], &chat);
        assert_eq!(w.work_snap(), files, "{what}: the folder");
        assert_eq!(w.copy(), copy, "{what}: the copy, and no kept ref");
        w.tidy(&what);
    }
}

fn to_x(w: &W) -> (&'static str, String) {
    w.user(&["branch", X]);
    ("HEAD", format!("ref: refs/heads/{X}\n"))
}

/// T-CU-12 a to c: a switch at any reading, the last right before the write (B5, B7, acceptance 11).
#[test]
fn t12_a_to_c_a_switch_before_the_write() {
    t12_run("cu12a", |_| {}, to_x, Some(true), None);
}

/// T-CU-12 d: the same with choices.
#[test]
fn t12_d_with_choices() {
    t12_run("cu12d", |_| {}, to_x, Some(true), Some(Mine));
}

/// T-CU-12 e: a new commit on the same branch is no reason to hold.
#[test]
fn t12_e_a_commit_on_the_branch() {
    let change = |w: &W| ("refs/heads/main", after_head(w) + "\n");
    t12_run("cu12e", |_| {}, change, None, None);
}

/// T-CU-12 f: for a chat on no branch another commit is another branch.
#[test]
fn t12_f_on_no_branch() {
    let change = |w: &W| ("HEAD", after_head(w) + "\n");
    t12_run("cu12f", detach, change, Some(true), None);
}

/// X has twenty files that `main` has otherwise; the folder is on `main` with USER's edits.
fn far_apart(label: &str) -> (W, String) {
    let (w, tip) = done1(label);
    w.goes_to_new(X);
    for n in 0..20 {
        put(&w.lab.repo, &format!("far/f{n:02}.txt"), "on X\n");
    }
    w.user(&["add", "far"]);
    w.user(&["commit", "-q", "-m", "x"]);
    w.goes_to("main");
    w.user_edits();
    (w, tip)
}

/// T-CU-13 a: a switch right after git listed the changes.
#[test]
fn t13_a_while_git_lists() {
    let (w, tip) = far_apart("cu13a");
    let head = p(&w.co(".git/HEAD"));
    let spy = w.lab.spy(&json!({ "hooks": [{ "sub": "status", "after": [
        { "write": head, "text": format!("ref: refs/heads/{X}\n") },
    ] }] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let up = w
        .catch_raw(&env, workspace::CatchUpLimits::default(), None)
        .expect("a catch-up");
    w.is_elsewhere(&up, "a");
    w.whole_copy(&tip, &[], "a");
}

/// T-CU-13 b, c: a switch at a step of the look; nothing of the mixed read is used.
fn t13_row(row: &str, at_step: impl Fn(&CatchUpStep) -> bool + 'static) {
    let (w, tip) = far_apart(&format!("cu13{row}"));
    let git = w.quick();
    let done = Cell::new(false);
    let hook = on_step(move |step| {
        if at_step(step) && !done.replace(true) {
            git.git(&["switch", "-q", X]);
        }
    });
    let up = w.catch_moving();
    drop(hook);
    w.is_elsewhere(&up, row);
    w.whole_copy(&tip, &[], row);
    assert!(w.recs("catchUpStarted").is_empty(), "{row}");
    assert!(w.notes("caughtUp").is_empty(), "{row}");
}

rows! { t13_row:
    t13_b_between_two_files("b", |s| *s == CatchUpStep::Reading("src/a.txt".to_owned()));
    t13_c_after_the_last_read("c", |s| *s == CatchUpStep::Looked);
}

/// T-CU-13 d, e: to X and back between two reads, in the first look and then in both.
#[test]
fn t13_d_e_there_and_back() {
    for (row, times) in [("d", 1), ("e", 2)] {
        let (w, tip) = far_apart(&format!("cu13{row}"));
        let git = w.quick();
        let looks = Rc::new(Cell::new(0));
        let seen = looks.clone();
        let hook = on_step(move |step| {
            if *step == CatchUpStep::Reading("src/a.txt".to_owned()) {
                seen.set(seen.get() + 1);
                if seen.get() <= times {
                    git.git(&["switch", "-q", X]);
                    git.git(&["switch", "-q", "main"]);
                }
            }
        });
        let up = w.catch_moving();
        drop(hook);
        assert_eq!(looks.get(), 2, "{row}: two looks");
        if times == 1 {
            w.taken(&up, Some(&tip), &user_want());
        } else {
            w.is_skip(&up, "changing", None, &[]);
            w.whole_copy(&tip, &[], row);
        }
    }
}

/// T1's bring-back cut off after its files were placed, then the folder on X; `moved` first moves the chat to Y.
fn cut_off(label: &str, moved: bool) -> (W, String) {
    let w = three(label, |_| {});
    let mut chat = "main";
    if moved {
        w.goes_to_new("feature-y");
        w.moves_here();
        chat = "feature-y";
    }
    is_brought(&w.press(&[]));
    let kinds = w.kinds();
    assert_eq!(
        kinds[kinds.len() - 2..],
        ["bringBackStarted", "broughtBack"]
    );
    w.cut(kinds.len() - 1);
    w.goes_to_new(X);
    (w, chat.to_owned())
}

/// T-CU-70 e: with every file as svapna wrote it the repair ends the write, and names the branch the chat had then (Q23).
#[test]
fn t70_e_all_as_written() {
    for moved in [false, true] {
        let (w, chat) = cut_off(&format!("cu70e{moved}"), moved);
        let before = w.folder();
        let o = w.repair();
        is_brought(&o);
        assert_eq!(
            w.last("broughtBack")["branch"],
            json!(chat),
            "moved: {moved}"
        );
        w.same_folder(&before, "all as written");
        assert!(matches!(w.repair(), BringOutcome::Nothing));
    }
}

/// T-CU-70 a to c: away from the chat's branch only files that hold what svapna wrote are put back (Q23).
#[test]
fn t70_a_to_c_only_svapnas_own_files() {
    let old = numbered("a", 10);
    for (row, path, now) in [
        ("another version", "src/a.txt", Some("on X\n")),
        ("the old one", "src/a.txt", Some(old.as_str())),
        ("missing", "src/a.txt", None),
        ("a new file edited", "src/new.txt", Some("on X\n")),
        ("a deleted one back", "src/c.txt", Some("on X\n")),
    ] {
        let (w, _) = cut_off(&format!("cu70a{}", row.len()), false);
        match now {
            Some(text) => drop(put(&w.lab.repo, path, text)),
            None => rm(&w.co(path)),
        }
        let git = w.git_snap();
        let h = held(w.repair());
        assert_eq!(h.reason, R::Interrupted, "{row}");
        let is = |path: &str| std::fs::read(w.co(path)).ok();
        assert_eq!(is(path).as_deref(), now.map(str::as_bytes), "{row}: left");
        if path != "src/a.txt" {
            assert_eq!(is("src/a.txt").as_deref(), Some(old.as_bytes()), "{row}");
        }
        if path != "src/new.txt" {
            assert_eq!(is("src/new.txt"), None, "{row}: svapna's own new file");
        }
        if path != "src/c.txt" {
            let c = numbered("c", 5);
            assert!(is("src/c.txt").is_none_or(|b| b == c.as_bytes()), "{row}");
        }
        if now != Some(old.as_str()) {
            let saved = h.saved_to.expect("the backups' folder");
            assert!(std::path::Path::new(&saved).is_dir(), "{row}: {saved}");
        }
        w.safe("src/a.txt", old.as_bytes(), row);
        same_snap(&git, &w.git_snap(), row);
        let after = w.work_snap();
        assert!(matches!(w.repair(), BringOutcome::Nothing), "{row}: once");
        assert_eq!(w.work_snap(), after, "{row}: the second repair");
        w.tidy(row);
    }
}
