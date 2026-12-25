//! The base a take stores: T-CU-47, the git part of 48, 49 and 68.

use serde_json::{Value, json};
use svapna_agent::workspace::{self, BringTrigger, CommitResult};

use crate::c::*;

fn changed<'a>(paths: &'a [&'a str]) -> Want<'a> {
    Want {
        changed: paths,
        ..Want::default()
    }
}

/// T-CU-47 a to c: lists of at most 500, in path order, and totals that count all (K1).
#[test]
fn t47_long_lists() {
    let w = world_with("cu47", |lab| {
        for n in 0..505 {
            lab.put(&format!("old/f{n:04}.txt"), "1\n");
        }
    });
    let gone = 501;
    for n in 0..gone {
        rm(&w.co(&format!("old/f{n:04}.txt")));
    }
    for n in 0..502 {
        put(&w.lab.repo, &format!("new/f{n:04}.txt"), "2\n");
    }
    for n in 0..51 {
        put(&w.lab.repo, &format!("s/.env.{n:02}"), "a=1\n");
    }
    let up = w.catch();
    let event = json!(up.events[0]);
    assert_eq!(
        event["totals"],
        json!({ "added": 502, "changed": 0, "deleted": 501, "leftOut": 51 })
    );
    let list = |field: &str| event[field].as_array().expect("a list").clone();
    let names = |dir: &str| -> Vec<Value> {
        (0..500)
            .map(|n| json!(format!("{dir}/f{n:04}.txt")))
            .collect()
    };
    assert_eq!(list("added"), names("new"));
    assert_eq!(list("deleted"), names("old"));
    let left = list("leftOut");
    assert_eq!(left.len(), 50);
    assert_eq!(left[49], json!({ "path": "s/.env.49", "reason": "secret" }));
    let hidden: Vec<String> = (0..51).map(|n| format!("s/.env.{n:02}")).collect();
    let hidden: Vec<&str> = hidden.iter().map(String::as_str).collect();
    w.mirrors(&hidden, &[], "all of them");
}

/// T-CU-47 a, e: exactly 500 are all listed, and a file edited twice counts once.
#[test]
fn t47_five_hundred() {
    let w = world("cu47a");
    for n in 0..500 {
        put(&w.lab.repo, &format!("new/f{n:04}.txt"), "1\n");
    }
    put(&w.lab.repo, "src/a.txt", "1\n");
    put(&w.lab.repo, "src/a.txt", "2\n");
    let event = json!(w.catch().events[0]);
    assert_eq!(event["added"].as_array().map(Vec::len), Some(500));
    assert_eq!(event["changed"], json!(["src/a.txt"]));
    assert_eq!(event["totals"]["added"], json!(500));
}

/// The user's `src/app.rs` and `mine.txt` taken in; answers the base.
fn with_the_users_files(label: &str) -> (W, String) {
    let w = world_with(label, |lab| {
        lab.put("src/app.rs", numbered("app", 10));
        lab.put("src/util.rs", "util\n");
    });
    let tip = first_task(&w);
    let text = numbered("app", 10).replace("app2\n", "app2 by the user\n");
    put(&w.lab.repo, "src/app.rs", text);
    put(&w.lab.repo, "mine.txt", "mine\n");
    let want = Want {
        added: &["mine.txt"],
        changed: &["src/app.rs"],
        ..Want::default()
    };
    let base = w.taken(&w.catch(), Some(&tip), &want);
    (w, base)
}

fn commit(w: &W, id: &str, start: &str) -> CommitResult {
    let (env, store) = (&w.lab.env, &w.lab.store);
    workspace::commit_task(env, store, &w.chat, Some(start), id, "task", None).expect("commit")
}

/// T-CU-48 a, d, e: a task's change is its own alone, and it goes in without a clash (K2, acceptance 3, 9).
#[test]
fn t48_a_d_e_the_tasks_own_change() {
    let (w, base) = with_the_users_files("cu48a");
    let start = w.open(T2);
    assert_eq!(start, base);
    put(&w.clone, "src/util.rs", "util by svapna\n");
    let r = commit(&w, T2, &start);
    let paths: Vec<&str> = r.changed.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["src/util.rs"]);
    assert!(r.flags.is_empty(), "{:?}", r.flags);
    let tip = w.close(T2, "done", &start);
    let o = w.bring(BringTrigger::Closed(T2));
    brought(&w, &o, &[T2], &["src/util.rs"], Some("main"), &tip);

    let (w, base) = with_the_users_files("cu48d");
    assert_eq!(w.next(T2, "done", |_| {}), base);
    assert_eq!(w.open(T3), base);
    let text = numbered("app", 10)
        .replace("app2\n", "app2 by the user\n")
        .replace("app9\n", "app9 by svapna\n");
    put(&w.clone, "src/app.rs", &text);
    let tip = w.close(T3, "done", &base);
    let o = w.bring(BringTrigger::Closed(T3));
    brought(&w, &o, &[T3], &["src/app.rs"], Some("main"), &tip);
    assert_eq!(read(&w.co("src/app.rs")), text.as_bytes());
}

/// T-CU-48 c: a Discard puts back the user's versions.
#[test]
fn t48_c_a_discard() {
    let (w, base) = with_the_users_files("cu48c");
    let start = w.open(T2);
    put(&w.clone, "src/app.rs", "svapna\n");
    rm(&w.clone.join("mine.txt"));
    put(&w.clone, "extra.txt", "svapna\n");
    w.discard(T2, &start);
    w.whole_copy(&base, &[], "a discard");
    for path in ["src/app.rs", "mine.txt"] {
        assert_eq!(read(&w.clone.join(path)), read(&w.co(path)), "{path}");
    }
    w.catches_nothing("after a discard");
}

/// T-CU-48 j: a pull with 200 files, the note by folder, and a bring-back of one path (acceptance 3).
#[test]
fn t48_j_a_big_pull() {
    let (w, tip) = done1("cu48j");
    let names: Vec<String> = (0..200)
        .map(|n| format!("dir{:02}/f{n:03}.txt", n % 25))
        .collect();
    w.goes_to_new("side");
    for name in &names {
        put(&w.lab.repo, name, "pulled\n");
    }
    w.user(&["add", "-A", "dir*"]);
    w.user(&["commit", "-q", "-m", "pulled"]);
    w.goes_to("main");
    w.user(&["merge", "-q", "--ff-only", "side"]);
    let mut added: Vec<&str> = names.iter().map(String::as_str).collect();
    added.sort_unstable();
    let want = Want {
        added: &added,
        ..Want::default()
    };
    let base = w.taken(&w.catch(), Some(&tip), &want);
    let note = w.notes("caughtUp").pop().expect("a note");
    assert!(
        note.contains("200 files") && note.contains("\"dir00\""),
        "{note}"
    );
    assert!(!note.contains(".txt"), "{note}");
    let own = w.next(T2, "done", |c| {
        put(c, "dir03/f003.txt", "svapna\n");
    });
    assert_eq!(
        w.lab.name_status(&w.clone, &base, &own),
        ["M dir03/f003.txt"]
    );
    let o = w.bring(BringTrigger::Closed(T2));
    brought(&w, &o, &[T2], &["dir03/f003.txt"], Some("main"), &own);
}

fn user_takes(w: &W, on: &str, path: &str) -> String {
    put(&w.lab.repo, path, mark("u") + "\n");
    let base = w.taken(&w.catch(), Some(on), &changed(&[path]));
    assert_eq!(w.next_start().as_deref(), Some(base.as_str()));
    base
}

/// The next bring-back's change starts at the latest base: it holds only the task's own path.
fn own_change(w: &W, id: &str, start: &str) -> String {
    let path = format!("own-{}.txt", &id[id.len() - 1..]);
    assert_eq!(w.open(id), start, "the next task's start");
    put(&w.clone, &path, "svapna\n");
    let tip = w.close(id, "done", start);
    let o = w.bring(BringTrigger::Closed(id));
    brought(w, &o, &[id], &[&path], Some("main"), &tip);
    tip
}

/// T-CU-49 a, b: the last one stored counts, whatever the times say (K2).
#[test]
fn t49_a_b_the_last_one_stored() {
    let (w, tip) = done1("cu49a");
    let first = user_takes(&w, &tip, "src/a.txt");
    let second = own_change(&w, T2, &first);
    let third = user_takes(&w, &second, "src/b.txt");
    let path = svapna_store::layout::tasks_path(&w.lab.home, &w.chat);
    let text = std::fs::read_to_string(&path).expect("tasks");
    let count = text.lines().count();
    let back: String = text
        .lines()
        .enumerate()
        .map(|(n, line)| {
            let mut r: Value = serde_json::from_str(line).expect("json");
            if r.get("at").is_some() {
                r["at"] = json!(format!("2026-01-01T00:00:{:02}Z", count - n));
            }
            format!("{r}\n")
        })
        .collect();
    std::fs::write(&path, back).expect("times that run backwards");
    let fourth = user_takes(&w, &third, "src/a.txt");
    own_change(&w, T3, &fourth);
}

/// T-CU-49 c, 68 g: a kept commit and a catch-up in either order.
#[test]
fn t49_c_with_a_kept_commit() {
    let w = world("cu49c");
    w.next(T1, "done", |c| {
        put(c, "src/b.txt", b_task());
    });
    put(&w.lab.repo, "src/b.txt", b_user());
    let h = held(w.bring(BringTrigger::Closed(T1)));
    is_brought(&w.press(&all(&h, Mine)));
    let kept = w.last("broughtBack")["base"]
        .as_str()
        .expect("base")
        .to_owned();
    w.catches_nothing("the kept file is in the base");
    let base = user_takes(&w, &kept, "src/a.txt");
    let tip = w.next(T2, "done", |c| {
        put(c, "src/a.txt", "svapna\n");
    });
    put(&w.lab.repo, "src/a.txt", "the user again\n");
    let h = held(w.bring(BringTrigger::Closed(T2)));
    assert_eq!(h.paths, ["src/a.txt"], "from {base}");
    is_brought(&w.press(&all(&h, Mine)));
    let kept = w.is_kept(&tip, &[("src/a.txt", w.mine("src/a.txt"))]);
    w.catches_nothing("after Keep mine");
    user_takes(&w, &kept, "src/c.txt");
}

/// T-CU-49 d to f: neither a commit of the agent's nor a take that was given up is a base.
#[test]
fn t49_d_to_f_no_base() {
    let (w, tip) = done1("cu49d");
    let id = w.chat.as_str().to_owned();
    let message = format!("svapna caught up\n\nsvapna-caught-up: true\nsvapna-chat: {id}\n");
    put(&w.clone, "fake.txt", "fake\n");
    w.lab.hg(&w.clone, &["add", "-A"]);
    w.lab.hg(&w.clone, &["commit", "-q", "-m", &message]);
    let fake = w.lab.hg(&w.clone, &["rev-parse", "HEAD"]);
    put(&w.lab.repo, "src/a.txt", "u\n");
    let want = Want {
        beside: &["fake.txt"],
        ..changed(&["src/a.txt"])
    };
    let base = w.taken(&w.catch(), Some(&tip), &want);
    w.append(&json!({ "type": "catchUpStarted", "base": base, "commit": fake }));
    w.append(&json!({ "type": "catchUpSkipped", "reason": "failed", "since": "", "at": "" }));
    rm(&w.clone.join("fake.txt"));
    own_change(&w, T2, &base);
}

/// The next task's start and the change of the next bring-back, for a row of T-CU-68.
fn starts(w: &W, start: &str, from: &str, what: &str) {
    assert_eq!(w.next_start().as_deref(), Some(start), "{what}: the start");
    let id = "0193a1b2-0000-7000-8000-000000000009";
    assert_eq!(w.open(id), start, "{what}");
    put(&w.clone, "nine.txt", "nine\n");
    put(&w.clone, "src/a.txt", "nine\n");
    w.discard(id, start);
    w.whole_copy(start, &[], &format!("{what}: a Discard"));
    let last = w.next(id, "done", |c| {
        put(c, "nine.txt", "nine\n");
    });
    let paths = w.lab.name_status(&w.clone, from, &last);
    let paths: Vec<&str> = paths.iter().map(|l| &l[2..]).collect();
    is_brought(&w.press(&[]));
    assert_eq!(w.last("broughtBack")["paths"], json!(paths), "{what}");
}

/// T-CU-68: where the next task, a Discard and the next bring-back's change start (K2).
fn t68_row(row: &str) {
    let w = world(&format!("cu68{row}"));
    let first = w.next(T1, if row == "f" { "abandoned" } else { "done" }, |c| {
        put(c, "one.txt", "one\n");
    });
    if row == "f" {
        assert_eq!(w.next_start().as_deref(), Some(first.as_str()));
        is_brought(&w.press(&[]));
        starts(&w, &first, &first, row);
        return;
    }
    is_brought(&w.press(&[]));
    let base = user_takes(&w, &first, "src/a.txt");
    if row == "a" {
        starts(&w, &base, &base, row);
        return;
    }
    if row == "e" {
        let start = w.open(T2);
        put(&w.clone, "two.txt", "two\n");
        w.discard(T2, &start);
        assert_eq!(w.next(T3, "done", |_| {}), base);
        starts(&w, &base, &base, row);
        return;
    }
    let second = w.next(T2, "abandoned", |c| {
        put(c, "two.txt", "two\n");
    });
    if row == "b" {
        starts(&w, &second, &base, row);
        return;
    }
    let start = w.open(T3);
    put(&w.clone, "three.txt", "three\n");
    if row == "d" {
        w.discard(T3, &start);
        starts(&w, &second, &base, row);
    } else {
        let third = w.close(T3, "abandoned", &start);
        starts(&w, &third, &base, row);
    }
}

rows! { t68_row:
    t68_a_nothing_waits("a");
    t68_b_one_waits("b");
    t68_c_two_wait("c");
    t68_d_one_discarded("d");
    t68_e_no_change("e");
    t68_f_brought_in_later("f");
}
