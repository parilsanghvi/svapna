//! What the agent is told: the library part of T-CU-10, and T-CU-51 and 52.

use std::path::Path;

use serde_json::json;
use svapna_agent::workspace::{self, BringTrigger, CatchUpLimits};

use crate::b_branch::X;
use crate::c::*;

const TAIL: &str = " Read them before you rely on what you remember.";
const CHANGED: &str = "The user's folder changed since your last task.";
const HAS: &str = "Your copy now has these files as they are there:";
const LOG: &str = " git log in your copy still ends where this chat began.";

fn last_note(w: &W, kind: &str) -> String {
    w.notes(kind).pop().unwrap_or_else(|| panic!("no {kind}"))
}

/// The branch the last `folderBranch` note says the copy holds; every other word is checked.
fn holds(w: &W, folder: &str) -> String {
    let note = last_note(w, "folderBranch");
    let head = format!("{NOTE} The user's folder is on {folder} now. Your copy still holds ");
    let tail = format!(
        ". If the task seems meant for {folder}, tell the user they can press 'Move this chat to {folder}'. You can't move it."
    );
    let rest = note.strip_prefix(&head).unwrap_or_else(|| panic!("{note}"));
    let rest = rest.strip_suffix(&tail).unwrap_or_else(|| panic!("{note}"));
    let (branch, time) = rest.split_once(" as it was at ").expect("a time");
    assert!(time.contains("20") && time.contains(':'), "{note}");
    branch.to_owned()
}

/// T-CU-10: the branch note's words, and what the copy holds (B4, Q12, Q24).
#[test]
fn t10_the_branch_note() {
    let w = world("cu10a");
    let odd = "a'b&(b)-ünï";
    w.goes_to_new(odd);
    w.elsewhere("a chat with nothing brought back");
    assert_eq!(holds(&w, odd), "main");
    w.user(&["checkout", "-q", "--detach"]);
    w.elsewhere("on no branch");
    let name = format!("commit {}", &w.head()[..7]);
    assert_eq!(holds(&w, &name), "main");

    let (w, _) = done1("cu10c");
    w.goes_to_new(X);
    w.moves_here();
    put(&w.lab.repo, "src/a.txt", "on X\n");
    w.catch();
    w.goes_to_new("feature-y");
    w.elsewhere("after a catch-up on X");
    assert_eq!(holds(&w, "feature-y"), X, "c: the base's branch");

    let (w, _) = done1("cu10f");
    w.goes_to_new(X);
    w.moves_here();
    w.catch();
    w.goes_to_new("feature-y");
    w.elsewhere("after a move with nothing changed");
    assert_eq!(holds(&w, "feature-y"), X, "f: the chat's branch");

    let (w, _) = done1("cu10g");
    w.goes_to_new(X);
    put(&w.lab.repo, "src/a.txt", "on X\n");
    w.moves_here();
    let few = CatchUpLimits {
        files: 0,
        ..CatchUpLimits::default()
    };
    let up = w.catch_with(&w.lab.env, few);
    w.is_skip(&up, "tooMuch", None, &[]);
    w.goes_to_new("feature-y");
    w.elsewhere("after a look that could not finish");
    assert_eq!(holds(&w, "feature-y"), "main", "g: nothing came in");
}

/// One catch-up's note after the user's edits, without its mark.
fn note_after(w: &W, user: impl FnOnce(&W)) -> String {
    user(w);
    let up = w.catch();
    assert_eq!(json!(up.events[0])["type"], json!("caughtUp"));
    let note = last_note(w, "caughtUp");
    let text = note.strip_prefix(&format!("{NOTE} "));
    text.unwrap_or_else(|| panic!("{note}")).to_owned()
}

/// T-CU-51 a, b, e, f, i: the words for a few files (N1, N3).
#[test]
fn t51_a_few_files() {
    let w = world("cu51a");
    let said = note_after(&w, |w| {
        put(&w.lab.repo, "src/a.txt", "u\n");
        put(&w.lab.repo, "src/b.txt", "u\n");
        put(&w.lab.repo, "src/new.txt", "u\n");
        rm(&w.co("src/c.txt"));
    });
    let gone = "These are gone: \"src/c.txt\".";
    let files = "\"src/a.txt\", \"src/b.txt\", \"src/new.txt\"";
    assert_eq!(said, format!("{CHANGED} {HAS} {files}. {gone}{TAIL}"));
    let said = note_after(&w, |w| rm(&w.co("src/b.txt")));
    assert_eq!(
        said,
        format!("{CHANGED} These are gone: \"src/b.txt\".{TAIL}")
    );
    let said = note_after(&w, |w| drop(put(&w.lab.repo, "src/a.txt", "u2\n")));
    assert_eq!(said, format!("{CHANGED} {HAS} \"src/a.txt\".{TAIL}"));
    let said = note_after(&w, |w| {
        put(&w.lab.repo, "src/a.txt", "u3\n");
        w.user(&["commit", "-q", "-am", "u"]);
    });
    assert_eq!(said, format!("{CHANGED} {HAS} \"src/a.txt\".{TAIL}{LOG}"));
    let said = note_after(&w, |w| {
        put(&w.lab.repo, "src/a.txt", "u4\n");
        put(&w.lab.repo, ".env", "a=1\n");
        put(&w.lab.repo, "two.txt", "2\n");
        std::fs::hard_link(w.co("two.txt"), w.lab.base().join("two")).expect("a hard link");
    });
    let left = " These changed too, but you can't see them: \".env\", \"two.txt\".";
    assert_eq!(said, format!("{CHANGED} {HAS} \"src/a.txt\".{TAIL}{left}"));
    let said = note_after(&w, |w| {
        rm(&w.co(".env"));
        rm(&w.co("two.txt"));
        put(&w.lab.repo, "a b/ünï 'q'.txt", "u\n");
    });
    assert_eq!(said, format!("{CHANGED} {HAS} \"a b/ünï 'q'.txt\".{TAIL}"));
    for note in w.notes("caughtUp") {
        assert_eq!(note.lines().count(), 1, "{note}");
    }
}

/// T-CU-51 c, d: up to 50 paths by name, above that the number and at most 20 folders (N2).
#[test]
fn t51_c_d_many_files() {
    let w = world("cu51c");
    let make = |w: &W, text: &str, n: usize| {
        for n in 0..n {
            put(
                &w.lab.repo,
                &format!("many/f{n:02}.txt"),
                format!("{text}\n"),
            );
        }
    };
    let said = note_after(&w, |w| make(w, "1", 50));
    assert_eq!(said.matches(".txt\"").count(), 50, "{said}");
    assert!(!said.contains("50 files"), "{said}");
    let said = note_after(&w, |w| make(w, "2", 51));
    assert!(!said.contains(".txt"), "{said}");
    assert!(
        said.contains("51 files") && said.contains("\"many\""),
        "{said}"
    );
    let said = note_after(&w, |w| {
        for n in 0..58 {
            put(&w.lab.repo, &format!("d{:02}/f{n}.txt", n % 24), "3\n");
        }
        put(&w.lab.repo, "root1.txt", "3\n");
        put(&w.lab.repo, "root2.txt", "3\n");
    });
    assert!(
        said.contains("60 files") && !said.contains(".txt"),
        "{said}"
    );
    let named = (0..24).filter(|n| said.contains(&format!("\"d{n:02}\"")));
    assert_eq!(named.count(), 20, "{said}");
    assert!(said.contains("and 5 more"), "{said}");
}

/// A done task with a title of its own, brought back.
fn titled(w: &W, id: &str, title: &str, closed_as: &str, edit: impl FnOnce(&Path)) {
    let start = w.open(id);
    edit(&w.clone);
    let (env, store) = (&w.lab.env, &w.lab.store);
    let r = workspace::commit_task(env, store, &w.chat, Some(&start), id, title, None);
    let r = r.expect("commit");
    w.append(&json!({
        "type": "finished", "taskId": id, "closedAs": closed_as, "by": "user",
        "startCommit": start, "commit": r.commit, "patchId": r.patch_id,
    }));
    if closed_as == "done" {
        is_brought(&w.bring(BringTrigger::Closed(id)));
    } else {
        is_brought(&w.press(&[]));
    }
}

fn first(w: &W, closed_as: &str) {
    titled(w, T1, "Say hello", closed_as, |c| {
        put(c, "src/a.txt", a_task());
        put(c, "src/new.txt", "new by svapna\n");
    });
}

fn before_t1(w: &W) {
    put(&w.lab.repo, "src/a.txt", numbered("a", 10));
    rm(&w.co("src/new.txt"));
}

/// The titles the last catch-up's note names as not there any more.
fn missing(w: &W, branch: &str) -> Vec<String> {
    let note = last_note(w, "caughtUp");
    let mark = format!(" {branch} doesn't have the changes from the task '");
    let found: Vec<String> = note
        .split(&mark)
        .skip(1)
        .map(|rest| rest.split_once("'.").expect("a title").0.to_owned())
        .collect();
    assert_eq!(note.matches("doesn't have").count(), found.len(), "{note}");
    found
}

/// T-CU-52: when a task's work isn't in the folder any more (N4).
fn t52_row(row: &str, closed_as: &str, before: impl FnOnce(&W), titles: &[&str]) {
    let w = world(&format!("cu52{row}"));
    first(&w, closed_as);
    before(&w);
    let up = w.catch();
    assert_eq!(json!(up.events[0])["type"], json!("caughtUp"), "{row}");
    let here = w.place().branch.expect("a branch");
    assert_eq!(missing(&w, &here), titles, "{row}");
}

rows! { t52_row:
    t52_a_put_back("a", "done", before_t1, &["Say hello"]);
    t52_b_committed_elsewhere("b", "done", |w| {
        w.goes_to_new(X);
        w.user(&["add", "-A"]);
        w.user(&["commit", "-q", "-m", "on X"]);
        w.elsewhere("on X");
        w.goes_to("main");
    }, &["Say hello"]);
    t52_c_one_of_two("c", "done", |w| drop(put(&w.lab.repo, "src/a.txt", numbered("a", 10))), &[]);
    t52_d_a_further_edit("d", "done", |w| drop(put(&w.lab.repo, "src/a.txt", "more\n")), &[]);
    t52_e_one_catch_up_later("e", "done", |w| {
        put(&w.lab.repo, "src/b.txt", "u\n");
        w.catch();
        before_t1(w);
    }, &[]);
    t52_g_closed_with_close_task("g", "abandoned", before_t1, &["Say hello"]);
    t52_h_moved("h", "done", |w| {
        w.goes_to_new("feature-y");
        w.moves_here();
        before_t1(w);
    }, &[]);
    t52_i_undone_by_a_task("i", "done", |w| {
        titled(w, T2, "Undo it", "done", |c| {
            put(c, "src/a.txt", numbered("a", 10));
            rm(&c.join("src/new.txt"));
        });
        put(&w.lab.repo, "src/b.txt", "u\n");
    }, &[]);
    t52_j_half_by_a_task("j", "done", |w| {
        titled(w, T2, "Undo half", "done", |c| drop(put(c, "src/a.txt", numbered("a", 10))));
        rm(&w.co("src/new.txt"));
    }, &["Say hello"]);
}

/// T-CU-52 f: two tasks on one file, put back as before the first and as before the second.
#[test]
fn t52_f_two_tasks() {
    for (row, back, want) in [
        ("f1", numbered("a", 10), &["One"][..]),
        ("f2", a_task(), &["Two"]),
    ] {
        let w = world(&format!("cu52{row}"));
        titled(&w, T1, "One", "done", |c| {
            put(c, "src/a.txt", a_task());
        });
        titled(&w, T2, "Two", "done", |c| {
            put(c, "src/a.txt", a_task() + "more\n");
        });
        put(&w.lab.repo, "src/a.txt", back);
        w.catch();
        assert_eq!(missing(&w, "main"), want, "{row}");
    }
}
