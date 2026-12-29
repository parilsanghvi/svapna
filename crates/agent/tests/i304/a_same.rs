//! Already the same: T-i304-01 to 05.

use serde_json::{Value, json};
use svapna_agent::workspace::{self, BringOutcome, BringTrigger, Unbrought};

use crate::m::*;

fn five(c: &std::path::Path) {
    put(c, "src/a.txt", a_task());
    put(c, "src/b.txt", b_task());
    put(c, "src/new.txt", "new\n");
    rm(&c.join("src/c.txt"));
    put(c, "img/logo.png", b"\x89PNG\0\r\n by svapna");
}

const FIVE: [&str; 5] = [
    "img/logo.png",
    "src/a.txt",
    "src/b.txt",
    "src/c.txt",
    "src/new.txt",
];

/// T-i304-01: a file the user already has as svapna made it is done: not written, not backed up, listed with its hash (S1, S3, C1).
fn t01_row(row: &str, same: &[&str]) {
    let w = world(&format!("i01{row}"));
    let tip = w.next(T1, "done", |c| {
        five(c);
        if row == "f" {
            put(c, "src/new.txt", b"");
        }
    });
    for path in same {
        if *path == "src/c.txt" {
            rm(&w.co(path));
        } else {
            put(&w.lab.repo, path, read(&w.clone.join(path)));
        }
    }
    let there: Vec<&&str> = same.iter().filter(|p| **p != "src/c.txt").collect();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let before: Vec<_> = there.iter().map(|p| modified(&w.co(p))).collect();
    let git = w.git_snap();
    let patch = w.lab.base().join("patch");
    let spy = w.lab.spy(&json!({ "hooks": [
        { "sub": "apply", "before": [{ "saveArg": p(&patch) }] },
    ] }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let o = w.bring_with(&env, BringTrigger::Closed(T1));
    brought(&w, &o, &[T1], &FIVE, Some("main"), &tip);
    let after: Vec<_> = there.iter().map(|p| modified(&w.co(p))).collect();
    assert_eq!(before, after, "{row}: a done file isn't written");
    let text = String::from_utf8_lossy(&read(&patch)).into_owned();
    let backups = w.backups();
    for path in same {
        assert!(!text.contains(path), "{row}: {path} is in the patch");
        assert!(
            backups.keys().all(|k| !k.ends_with(path)),
            "{row}: {path} has a backup"
        );
    }
    let rec = w.last("broughtBack");
    for field in ["kept", "replaced", "nothingWritten", "base", "backupDir"] {
        assert!(rec.get(field).is_none(), "{row}: {field}");
    }
    same_snap(&git, &w.git_snap(), row);
}

rows! { t01_row:
    t01_a_edit("a", &["src/b.txt"]);
    t01_b_added("b", &["src/new.txt"]);
    t01_c_deleted("c", &["src/c.txt"]);
    t01_d_binary("d", &["img/logo.png"]);
    t01_e_four("e", &["src/b.txt", "src/new.txt", "src/c.txt", "img/logo.png"]);
    t01_f_empty("f", &["src/new.txt"]);
}

/// T-i304-02: line endings alone never make a file look different (S1).
fn t02_row(row: &str) {
    let label = format!("i02{row}");
    let w = match row {
        "a" | "b" | "d" => crlf_world(&label),
        "c" => world_with(&label, |lab| {
            lab.put(".gitattributes", "*.txt eol=crlf\n");
            lab.put("src/a.txt", crlf(&numbered("a", 10)));
        }),
        _ => world(&label),
    };
    let path = if row == "d" {
        "src/new.txt"
    } else {
        "src/a.txt"
    };
    let tip = w.next(T1, "done", |c| {
        let text = if row == "e" {
            a_task()
        } else {
            crlf(&a_task())
        };
        put(c, path, text);
        put(c, "src/b.txt", b_task());
    });
    let user = if row == "b" {
        a_task()
    } else {
        crlf(&a_task())
    };
    put(&w.lab.repo, path, &user);
    let o = w.bring(BringTrigger::Closed(T1));
    assert_eq!(read(&w.co(path)), user.as_bytes(), "{row}: untouched");
    if row == "e" {
        w.is_clash(&o, &[T1], &[(path, K::Changed)], 2, 1);
        return;
    }
    is_brought(&o);
    let rec = w.last("broughtBack");
    assert_eq!(rec["hashes"][path], json!(w.blob(&tip, path)), "{row}");
}

rows! { t02_row:
    t02_a_crlf("a");
    t02_b_saved_as_lf("b");
    t02_c_attributes("c");
    t02_d_added("d");
    t02_e_control("e");
}

/// T-i304-03: with every file already the same nothing is written and the task counts as brought back (S3).
fn t03_row(row: &str) {
    let w = world(&format!("i03{row}"));
    let tip = w.next(T1, "done", |c| {
        put(c, "src/a.txt", a_task());
        rm(&c.join("src/c.txt"));
        put(c, "src/new.txt", "new\n");
    });
    if row == "b" {
        put(&w.lab.repo, "src/a.txt", "user\n");
        held(w.bring(BringTrigger::Closed(T1)));
    }
    put(&w.lab.repo, "src/a.txt", a_task());
    rm(&w.co("src/c.txt"));
    put(&w.lab.repo, "src/new.txt", "new\n");
    let before = w.work_snap();
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let trigger = if row == "b" {
        BringTrigger::Click
    } else {
        BringTrigger::Closed(T1)
    };
    let o = w.bring_with(&env, trigger);
    is_brought(&o);
    assert_eq!(applies(&spy), 0, "{row}");
    assert_eq!(w.work_snap(), before, "{row}");
    w.no_backup_folder(row);
    assert!(w.recs("bringBackStarted").is_empty(), "{row}");
    let rec = w.last("broughtBack");
    assert_eq!(
        rec["paths"],
        json!(["src/a.txt", "src/c.txt", "src/new.txt"])
    );
    assert_eq!(rec["hashes"]["src/a.txt"], json!(w.blob(&tip, "src/a.txt")));
    assert!(rec["hashes"]["src/c.txt"].is_null());
    assert!(rec.get("nothingWritten").is_none() && rec.get("base").is_none());
    assert_eq!(w.press(&[]), BringOutcome::Nothing, "{row}");
    assert_eq!(
        workspace::check_unbrought(&w.lab.env, &w.lab.store, &w.chat),
        Unbrought::Clear
    );
    w.copy_at(&tip, row);
}

rows! { t03_row:
    t03_a_closed("a");
    t03_b_pressed("b");
}

/// T-i304-04: the other checks still run on a file that is already the same (S2, C3).
fn t04_row(row: &str, reason: R) {
    let w = world(&format!("i04{row}"));
    let path = match row {
        "a" => "sub/d.txt",
        "b" => ".husky/pre-commit",
        _ => "README.md",
    };
    let tip = w.next(T1, "done", |c| {
        put(c, path, "same on both sides\n");
    });
    put(&w.lab.repo, path, "same on both sides\n");
    match row {
        "a" => {
            put(&w.out, "sub/d.txt", "same on both sides\n");
            std::fs::remove_dir_all(w.co("sub")).expect("rm sub");
            junction(&w.co("sub"), &w.out.join("sub"));
        }
        "c" => std::fs::rename(w.co("README.md"), w.co("README.MD")).expect("rename"),
        "d" => {
            let head = w.lab.hg(&w.lab.repo, &["rev-parse", "HEAD"]);
            put(&w.lab.repo, ".git/MERGE_HEAD", format!("{head}\n"));
        }
        _ => {}
    }
    let (before, out) = (w.work_snap(), w.out_snap());
    let h = held(w.bring(BringTrigger::Closed(T1)));
    assert_eq!((h.reason, h.clashes.clone()), (reason, None), "{row}");
    assert_eq!((w.work_snap(), w.out_snap()), (before, out), "{row}");
    w.no_backup_folder(row);
    if row == "b" {
        is_brought(&w.press(&[]));
        w.copy_at(&tip, row);
    }
}

rows! { t04_row:
    t04_a_link("a", R::Link);
    t04_b_risky("b", R::RiskyPath);
    t04_c_letter_case("c", R::PathConflict);
    t04_d_merge("d", R::CheckoutNotReady);
}

/// T-i304-04 e: a change that also adds a symbolic link is still refused whole.
#[test]
fn t04_e_unsupported() {
    let w = world("i04e");
    let start = w.open(T1);
    put(&w.clone, "src/a.txt", a_task());
    let tip = w.close(T1, "done", &start);
    w.link_commit(T2, &tip);
    put(&w.lab.repo, "src/a.txt", a_task());
    let h = held(w.press(&[]));
    assert_eq!((h.reason, h.clashes), (R::UnsupportedChange, None));
    assert_eq!(h.paths, s(&["ln"]));
}

/// T-i304-04 control: a done file with a second hard link is still done, and neither link is touched.
#[test]
fn t04_control_hard_link() {
    let w = world("i04h");
    w.next(T1, "done", |c| {
        put(c, "src/a.txt", a_task());
    });
    put(&w.lab.repo, "src/a.txt", a_task());
    std::fs::hard_link(w.co("src/a.txt"), w.out.join("a-link.txt")).expect("link");
    let before = modified(&w.co("src/a.txt"));
    is_brought(&w.bring(BringTrigger::Closed(T1)));
    assert_eq!(modified(&w.co("src/a.txt")), before);
    assert_eq!(read(&w.out.join("a-link.txt")), a_task().as_bytes());
}

/// T-i304-05: the restore and the repair leave a done file alone (S1, W2, W5).
fn t05_row(row: &str) {
    let w = world(&format!("i05{row}"));
    w.next(T1, "done", |c| {
        put(c, "src/a.txt", a_task());
        put(c, "src/b.txt", b_task());
    });
    put(&w.lab.repo, "src/b.txt", b_task());
    let newest = b_task() + "later\n";
    let o = if row == "a" {
        let spy = w.lab.spy(&json!({ "hooks": [{
            "sub": "apply", "exit": 1,
            "before": [{ "append": p(&w.co("src/b.txt")), "text": "later\n" }],
        }] }));
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        w.bring_with(&env, BringTrigger::Closed(T1))
    } else {
        is_brought(&w.bring(BringTrigger::Closed(T1)));
        w.cut(w.tasks().len() - 1);
        if row == "b" {
            put(&w.lab.repo, "src/a.txt", numbered("a", 10));
        }
        put(&w.lab.repo, "src/b.txt", &newest);
        w.repair()
    };
    assert_eq!(read(&w.co("src/b.txt")), newest.as_bytes(), "{row}");
    assert!(
        w.backups().keys().all(|k| !k.ends_with("src/b.txt")),
        "{row}: no copy of the done file"
    );
    let want = if row == "c" {
        a_task()
    } else {
        numbered("a", 10)
    };
    assert_eq!(read(&w.co("src/a.txt")), want.as_bytes(), "{row}");
    match row {
        "a" => assert_eq!(held(o).reason, R::ApplyFailed),
        "b" => assert_eq!(held(o).reason, R::Interrupted),
        _ => {
            is_brought(&o);
            let hashes: Value = w.last("broughtBack")["hashes"].clone();
            assert!(hashes["src/b.txt"].is_string(), "{hashes}");
        }
    }
}

rows! { t05_row:
    t05_a_restore("a");
    t05_b_repair_puts_back("b");
    t05_c_repair_finishes("c");
}
