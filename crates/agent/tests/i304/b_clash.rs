//! Clashes and what no choice settles: T-i304-06, 08 to 12, 36 and 43.

use std::path::Path;

use serde_json::json;
use svapna_agent::workspace::{BringOutcome, BringTrigger};

use crate::m::*;

/// T-i304-06: every clash is found in one pass, with its kind and both hashes, and nothing is written (C1, C2).
fn t06_row(row: &str) {
    let w = world(&format!("i06{row}"));
    let closed_as = if row == "b" { "abandoned" } else { "done" };
    w.next(T1, closed_as, mix_task);
    mix_user(&w.lab.repo);
    let (files, git, copy) = (w.work_snap(), w.git_snap(), w.copy());
    let o = if row == "b" {
        w.bring(BringTrigger::Click)
    } else {
        w.bring(BringTrigger::Closed(T1))
    };
    w.is_clash(&o, &[T1], &FOUR, 7, 1);
    assert_eq!(w.work_snap(), files, "{row}: NOWRITE");
    same_snap(&git, &w.git_snap(), row);
    assert_eq!(w.copy(), copy, "{row}: the private copy");
    w.no_backup_folder(row);
    let record = json!(w.last("bringBackHeld")).to_string();
    let event = json!(o.event().expect("an event")).to_string();
    for text in [record, event] {
        for never in ["changedSince", "addedExists", "by the user", "by svapna"] {
            assert!(!text.contains(never), "{row}: {never} in {text}");
        }
    }
}

rows! { t06_row:
    t06_a_closed("a");
    t06_b_abandoned_and_pressed("b");
}

/// T-i304-08: another letter case, and a file against a folder, have no choice; once moved away the change comes back (C3).
fn t08_row(row: &str, path: &str, spoil: impl FnOnce(&W), fix: impl FnOnce(&W)) {
    let w = world(&format!("i08{row}"));
    w.next(T1, "done", |c| {
        put(c, path, "by svapna\n");
        put(c, "src/b.txt", b_task());
    });
    put(&w.lab.repo, "src/b.txt", b_user());
    spoil(&w);
    let before = w.work_snap();
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!((h.reason, h.clashes), (R::PathConflict, None), "{row}");
    assert_eq!(h.paths, s(&[path]), "{row}");
    assert_eq!(w.work_snap(), before, "{row}: NOWRITE");
    w.no_backup_folder(row);
    fix(&w);
    let h = held(w.press(&[]));
    assert_eq!(h.paths, s(&["src/b.txt"]), "{row}: {h:?}");
    is_brought(&w.press(&all(&h, Svapna)));
    assert_eq!(read(&w.co(path)), b"by svapna\n", "{row}");
    assert_eq!(read(&w.co("src/b.txt")), b_task().as_bytes(), "{row}");
}

fn mv(w: &W, from: &str, to: &str) {
    std::fs::rename(w.co(from), w.co(to)).expect("rename");
}

rows! { t08_row:
    t08_a_added_other_case("a", "src/new.txt",
        |w| { put(&w.lab.repo, "src/NEW.TXT", "user\n"); },
        |w| mv(w, "src/NEW.TXT", "src/kept.txt"));
    t08_b_edited_other_case("b", "README.md",
        |w| mv(w, "README.md", "Readme.md"),
        |w| mv(w, "Readme.md", "README.md"));
    t08_c_file_for_a_folder("c", "tools/x.txt",
        |w| { put(&w.lab.repo, "tools", "a file\n"); },
        |w| mv(w, "tools", "tools.txt"));
    t08_d_folder_for_a_file("d", "src/new.txt",
        |w| { put(&w.lab.repo, "src/new.txt/mine.txt", "user\n"); },
        |w| mv(w, "src/new.txt", "src/moved"));
    t08_e_empty_folder("e", "src/new.txt",
        |w| std::fs::create_dir(w.co("src/new.txt")).expect("mkdir"),
        |w| mv(w, "src/new.txt", "src/moved"));
}

/// T-i304-08 f: a file whose 8.3 short name is the added name is a path conflict.
#[test]
fn t08_f_short_name() {
    let w = world("i08f");
    put(&w.lab.repo, "src/abcdefghijk.txt", "user\n");
    if std::fs::metadata(w.co("src/ABCDEF~1.TXT")).is_err() {
        skip("T-i304-08 f", "the volume makes no 8.3 short names");
        return;
    }
    w.next(T1, "done", |c| {
        put(c, "src/ABCDEF~1.TXT", "by svapna\n");
    });
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!(h.reason, R::PathConflict);
    assert_eq!(h.paths, s(&["src/ABCDEF~1.TXT"]));
    assert_eq!(read(&w.co("src/abcdefghijk.txt")), b"user\n");
}

/// T-i304-08 control: only a file's own name counts, so a folder in another letter case is fine and keeps its name.
#[test]
fn t08_control_folder_case() {
    let w = world("i08g");
    put(&w.lab.repo, "Docs/mine.md", "user\n");
    w.next(T1, "done", |c| {
        put(c, "docs/x.md", "by svapna\n");
    });
    is_brought(&w.bring(BringTrigger::Closed(T1)));
    assert_eq!(read(&w.co("Docs/x.md")), b"by svapna\n");
    let names: Vec<String> = std::fs::read_dir(&w.lab.repo)
        .expect("list")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.eq_ignore_ascii_case("docs"))
        .collect();
    assert_eq!(names, ["Docs"]);
}

/// T-i304-09: a clashing file with a second hard link, or online only, has no choice; one that doesn't clash goes on (C3).
fn t09_row(row: &str) {
    let w = world(&format!("i09{row}"));
    let clashes = matches!(row, "a" | "b");
    w.next(T1, "done", |c| {
        put(c, "src/a.txt", a_task());
    });
    if clashes {
        put(&w.lab.repo, "src/a.txt", "user\n");
    }
    let other = w.out.join("a-link.txt");
    let bytes = read(&w.co("src/a.txt"));
    if matches!(row, "a" | "c") {
        std::fs::hard_link(w.co("src/a.txt"), &other).expect("hard link");
    } else {
        online_only(&w.co("src/a.txt"));
    }
    let o = w.bring(BringTrigger::Closed(T1));
    if !clashes {
        is_brought(&o);
        assert_eq!(read(&w.co("src/a.txt")), a_task().as_bytes(), "{row}");
        if row == "c" {
            assert_eq!(read(&other), bytes, "the other link");
        }
        return;
    }
    let why = if row == "a" {
        "it has more than one hard link"
    } else {
        "it is online only"
    };
    let pressed = w.press(&[BringBackChoice {
        path: "src/a.txt".to_owned(),
        keep: Svapna,
        mine: w.mine("src/a.txt"),
        theirs: Some(w.blob(&w.newest(T1), "src/a.txt")),
    }]);
    for o in [o, pressed] {
        let h = held(o);
        assert_eq!((h.reason, h.clashes), (R::PathConflict, None), "{row}");
        assert_eq!(h.paths, s(&["src/a.txt"]), "{row}");
        assert_eq!(h.detail.as_deref(), Some(why), "{row}");
    }
    assert_eq!(read(&w.co("src/a.txt")), bytes, "{row}: NOWRITE");
    w.no_backup_folder(row);
}

rows! { t09_row:
    t09_a_hard_link("a");
    t09_b_online_only("b");
    t09_c_hard_link_no_clash("c");
    t09_d_online_only_no_clash("d");
}

fn to_folder(c: &Path) {
    rm(&c.join("src/b.txt"));
    put(c, "src/b.txt/one.txt", "one\n");
    put(c, "src/b.txt/two.txt", "two\n");
}

fn to_file(c: &Path) {
    std::fs::remove_dir_all(c.join("pair")).expect("rm pair");
    put(c, "pair", "one file\n");
}

/// T-i304-10: a change that turns a file into a folder or back is fine unless one of those paths clashes (C3, V3).
fn t10_row(row: &str) {
    let w = world_with(&format!("i10{row}"), |lab| {
        lab.put("pair/one.txt", "one\n");
        lab.put("pair/two.txt", "two\n");
        lab.put("zz.txt", "last\n");
    });
    let folder_to_file = matches!(row, "b" | "d" | "e");
    w.next(T1, "done", |c| {
        if folder_to_file {
            to_file(c);
        } else {
            to_folder(c);
        }
        if row == "g" {
            put(c, "zz.txt", "last by svapna\n");
        }
        if row == "h" {
            put(c, "src/a.txt", a_task());
        }
    });
    match row {
        "c" => {
            put(&w.lab.repo, "src/b.txt", b_user());
        }
        "d" => {
            put(&w.lab.repo, "pair/two.txt", "two by the user\n");
        }
        "e" => {
            put(&w.lab.repo, "pair/extra.txt", "extra\n");
        }
        "f" => to_folder(&w.lab.repo),
        "h" => {
            put(&w.lab.repo, "src/a.txt", "user\n");
        }
        _ => {}
    }
    let before = w.work_snap();
    let lock = (row == "g").then(|| lock_writes(&w.co("zz.txt")));
    let mut o = w.bring(BringTrigger::Closed(T1));
    drop(lock);
    if row == "h" {
        o = w.press(&all(&held(o), Svapna));
        assert_eq!(read(&w.co("src/a.txt")), a_task().as_bytes());
    }
    match row {
        "c" | "d" | "e" => {
            let h = held(o);
            assert_eq!((h.reason, h.clashes), (R::PathConflict, None), "{row}");
            assert_eq!(w.work_snap(), before, "{row}: NOWRITE");
        }
        "g" => {
            assert_eq!(held(o).reason, R::ApplyFailed);
            assert_eq!(w.work_snap(), before, "g: all back");
            assert!(w.co("src/b.txt").is_file());
        }
        "b" => {
            is_brought(&o);
            assert_eq!(read(&w.co("pair")), b"one file\n");
        }
        _ => {
            is_brought(&o);
            assert_eq!(read(&w.co("src/b.txt/one.txt")), b"one\n");
            assert_eq!(read(&w.co("src/b.txt/two.txt")), b"two\n");
        }
    }
    w.tidy(row);
}

rows! { t10_row:
    t10_a_file_to_folder("a");
    t10_b_folder_to_file("b");
    t10_c_file_edited("c");
    t10_d_folder_edited("d");
    t10_e_extra_file("e");
    t10_f_same_swap("f");
    t10_g_failed_write("g");
    t10_h_beside_a_clash("h");
}

/// T-i304-11: while another reason holds, no choice is offered or used; once it is gone the same choices work (C3, S2, P1).
fn t11_row(row: &str, reason: R, path: Option<&str>) {
    let w = world(&format!("i11{row}"));
    let tip = w.next(T1, "done", mix_task);
    mix_user(&w.lab.repo);
    let choices: Vec<BringBackChoice> = FOUR
        .iter()
        .map(|(path, _)| BringBackChoice {
            path: (*path).to_owned(),
            keep: Svapna,
            mine: w.mine(path),
            theirs: w.in_copy(&tip, path),
        })
        .collect();
    let before = w.work_snap();
    let head = w.lab.hg(&w.lab.repo, &["rev-parse", "HEAD"]);
    let mut lock = None;
    match row {
        "a" => {
            std::fs::remove_dir(w.co("sub")).expect("rm sub");
            junction(&w.co("sub"), &w.out.join("sub"));
        }
        "b" => w.link_commit(T2, &tip),
        "c" => {
            put(&w.lab.repo, ".git/MERGE_HEAD", format!("{head}\n"));
        }
        "d" => mv(&w, "src/new.txt", "src/NEW.txt"),
        "e" | "f" => lock = Some(lock_all(&w.co(path.expect("a path")))),
        _ => unreachable!(),
    }
    let first = if row == "b" {
        w.press(&[])
    } else {
        w.bring(BringTrigger::Closed(T1))
    };
    for o in [first, w.press(&choices)] {
        let h = held(o);
        assert_eq!((h.reason, h.clashes), (reason, None), "{row}");
        if let Some(path) = path {
            assert_eq!(h.paths, s(&[path]), "{row}");
        }
        if lock.is_some() {
            let want = format!(
                "svapna can't read {}, maybe because another program has it open",
                path.expect("a path")
            );
            assert_eq!(h.detail, Some(want), "{row}");
        }
    }
    drop(lock);
    w.no_backup_folder(row);
    w.copy_at(&tip, row);
    match row {
        "a" => std::fs::remove_dir(w.co("sub")).expect("unlink"),
        "b" => return,
        "c" => rm(&w.co(".git/MERGE_HEAD")),
        "d" => mv(&w, "src/NEW.txt", "src/new.txt"),
        _ => {}
    }
    assert_eq!(w.work_snap(), before, "{row}: NOWRITE");
    w.is_clash(&w.press(&[]), &[T1], &FOUR, 7, 1);
    is_brought(&w.press(&choices));
}

rows! { t11_row:
    t11_a_link("a", R::Link, Some("sub/d.txt"));
    t11_b_unsupported("b", R::UnsupportedChange, Some("ln"));
    t11_c_merge("c", R::CheckoutNotReady, None);
    t11_d_letter_case("d", R::PathConflict, Some("src/new.txt"));
    t11_e_clashing_file_locked("e", R::CheckoutNotReady, Some("src/b.txt"));
    t11_f_ordinary_file_locked("f", R::CheckoutNotReady, Some("src/a.txt"));
}

/// T-i304-12: the same clash is stored once and a changed one again (C4, R1.1).
fn t12_row(row: &str) {
    let (w, _, _) = mix(&format!("i12{row}"));
    let first = read(&w.co("src/b.txt"));
    let stored = w.recs("bringBackHeld").len();
    let mut want = stored;
    match row {
        "a" => {}
        "d" => {
            std::fs::File::options()
                .write(true)
                .open(w.co("src/b.txt"))
                .and_then(|f| f.set_modified(std::time::UNIX_EPOCH))
                .expect("touch");
        }
        "c" => {
            put(&w.lab.repo, "src/a.txt", a_task());
            want += 1;
        }
        _ => {
            put(&w.lab.repo, "src/b.txt", b_user() + "again\n");
            want += 1;
        }
    }
    let others = u32::from(row != "c");
    let press = |want: usize, new: bool| {
        let o = w.press(&[]);
        let h = w.is_clash(&o, &[T1], &FOUR, 7, others);
        assert_eq!(h.repeat, !new, "{row}");
        assert_eq!(o.event().is_some(), new, "{row}: the event");
        assert_eq!(w.recs("bringBackHeld").len(), want, "{row}");
    };
    press(want, want > stored);
    press(want, false);
    if row == "e" {
        put(&w.lab.repo, "src/b.txt", first);
        press(want + 1, true);
        press(want + 1, false);
    }
}

rows! { t12_row:
    t12_a_unchanged("a");
    t12_b_edited_again("b");
    t12_c_only_others("c");
    t12_d_only_the_time("d");
    t12_e_there_and_back("e");
}

/// T-i304-36: many clashes are held once and settled by one press (C1, P1, K2, V1).
#[test]
fn t36_many() {
    let names: Vec<String> = (0..125).map(|i| format!("many/f{i:03}.txt")).collect();
    let w = world_with("i36", |lab| {
        for n in &names {
            lab.put(n, format!("{n}\n"));
        }
    });
    let tip = w.next(T1, "done", |c| {
        for n in &names {
            put(c, n, format!("{n} by svapna\n"));
        }
    });
    let (clashing, plain) = names.split_at(100);
    for n in clashing {
        put(&w.lab.repo, n, format!("{n} by the user\n"));
    }
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!((h.total, h.others), (Some(125), Some(25)));
    assert_eq!(h.clashes.as_ref().map(Vec::len), Some(100));
    let kept = |n: &str| {
        n.trim_end_matches(".txt")
            .ends_with(['0', '2', '4', '6', '8'])
    };
    let choices = picks(&h, |n| if kept(n) { Mine } else { Svapna });
    let (o, spy) = w.press_hooked(&json!([]), &choices);
    is_brought(&o);
    println!("T-i304-36: {} git calls for 100 clashes", spy.calls().len());
    assert!(applies(&spy) <= 2, "one change, not one for each file");
    for n in clashing {
        let user = format!("{n} by the user\n");
        w.safe(n, user.as_bytes(), "36");
        let want = if kept(n) {
            user
        } else {
            format!("{n} by svapna\n")
        };
        assert_eq!(read(&w.co(n)), want.as_bytes(), "{n}");
    }
    for n in plain {
        assert_eq!(read(&w.co(n)), format!("{n} by svapna\n").as_bytes());
    }
    let mine: Vec<(&str, Option<String>)> = clashing
        .iter()
        .filter(|n| kept(n))
        .map(|n| (n.as_str(), w.mine(n)))
        .collect();
    w.is_kept(&tip, &mine);
}

/// T-i304-43: tasks held together are one list and one press (B2, K4, R1).
fn t43_row(row: &str, keep: BringBackKeep) {
    let w = world(&format!("i43{row}"));
    let text = |n: usize| numbered("a", 10).replace("a3\n", &format!("A3 task {n}\n"));
    w.next(T1, "done", |c| {
        put(c, "src/a.txt", text(1));
        put(c, "src/b.txt", b_task());
    });
    put(&w.lab.repo, "src/a.txt", "user\n");
    held(w.bring(BringTrigger::Closed(T1)));
    w.next(T2, "abandoned", |c| {
        put(c, "src/a.txt", text(2));
    });
    let tip = w.next(T3, "done", |c| {
        put(c, "src/a.txt", text(3));
        put(c, "src/new.txt", "new\n");
    });
    let ids = [T1, T2, T3];
    let h = w.is_clash(&w.press(&[]), &ids, &[("src/a.txt", K::Changed)], 3, 2);
    let (o, spy) = w.press_hooked(&json!([]), &all(&h, keep));
    let BringOutcome::Brought { task_ids, .. } = &o else {
        panic!("{o:?}")
    };
    assert_eq!(task_ids, &s(&ids));
    assert!(applies(&spy) <= 2, "one change, not one for each task");
    assert_eq!(read(&w.co("src/b.txt")), b_task().as_bytes());
    assert_eq!(read(&w.co("src/new.txt")), b"new\n");
    if keep == Mine {
        assert_eq!(read(&w.co("src/a.txt")), b"user\n");
        w.is_kept(&tip, &[("src/a.txt", w.mine("src/a.txt"))]);
    } else {
        assert_eq!(read(&w.co("src/a.txt")), text(3).as_bytes());
        w.safe("src/a.txt", b"user\n", row);
    }
    assert_eq!(w.press(&[]), BringOutcome::Nothing);
}

rows! { t43_row:
    t43_keep("a", Mine);
    t43_svapna("b", Svapna);
}
