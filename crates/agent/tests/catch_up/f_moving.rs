//! A folder that changes while svapna looks, and links put in place of files: T-CU-31, 32 and 36.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use serde_json::json;
use svapna_agent::seams::CatchUpStep;
use svapna_agent::workspace::CatchUp;

use crate::c::*;

/// Runs OPEN with `act` before `path` is read, in the first `times` looks; answers how many looks read it.
fn while_reading(
    w: &W,
    path: &'static str,
    times: u32,
    act: impl Fn(&Path) + 'static,
) -> (CatchUp, u32) {
    let looks = Rc::new(Cell::new(0));
    let (seen, repo) = (looks.clone(), w.lab.repo.clone());
    let hook = on_step(move |step| {
        if *step == CatchUpStep::Reading(path.to_owned()) {
            seen.set(seen.get() + 1);
            if seen.get() <= times {
                act(&repo);
            }
        }
    });
    let up = w.catch_moving();
    drop(hook);
    (up, looks.get())
}

fn write_later(repo: &Path, rel: &str) {
    put(repo, rel, mark("later") + "\n");
}

/// T-CU-31 a, d: a file already read is edited, in one look and in both.
#[test]
fn t31_a_d_edited_after_its_read() {
    let (w, tip) = done1("cu31a");
    w.user_edits();
    let (up, _) = while_reading(&w, "src/b.txt", 1, |r| write_later(r, "src/a.txt"));
    let base = w.taken(&up, Some(&tip), &user_want());
    write_later(&w.lab.repo, "src/a.txt");
    write_later(&w.lab.repo, "src/b.txt");
    let (up, looks) = while_reading(&w, "src/b.txt", 9, |r| write_later(r, "src/a.txt"));
    assert_eq!(looks, 2);
    w.is_skip(&up, "changing", None, &[]);
    let want = Want {
        changed: &["src/a.txt", "src/b.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&base), &want);
}

/// T-CU-31 b: the user commits, stages or resets meanwhile.
#[test]
fn t31_b_git_work_meanwhile() {
    for (row, args) in [
        ("commits", &["commit", "-q", "-am", "u"][..]),
        ("stages", &["add", "src/a.txt"]),
        ("restores", &["restore", "src/a.txt"]),
    ] {
        let (w, tip) = done1(&format!("cu31b{row}"));
        put(&w.lab.repo, "src/a.txt", "u\n");
        put(&w.lab.repo, "src/b.txt", b_user());
        let git = w.quick();
        let (up, _) = while_reading(&w, "src/b.txt", 1, move |_| drop(git.git(args)));
        let changed: &[&str] = if row == "restores" {
            &["src/b.txt"]
        } else {
            &["src/a.txt", "src/b.txt"]
        };
        let want = Want {
            changed,
            ..Want::default()
        };
        w.taken(&up, Some(&tip), &want);
    }
}

/// T-CU-31 c: a file already read is deleted, and a deleted one comes back.
#[test]
fn t31_c_gone_and_back() {
    let (w, tip) = done1("cu31c");
    put(&w.lab.repo, "src/a.txt", "u\n");
    put(&w.lab.repo, "src/b.txt", b_user());
    rm(&w.co("src/c.txt"));
    let (up, _) = while_reading(&w, "src/b.txt", 1, |r| {
        rm(&r.join("src/a.txt"));
        put(r, "src/c.txt", "back\n");
    });
    let want = Want {
        changed: &["src/b.txt", "src/c.txt"],
        deleted: &["src/a.txt"],
        ..Want::default()
    };
    w.taken(&up, Some(&tip), &want);
}

/// T-CU-31 e: other bytes with the old size and time; the commit never holds what wasn't compared (T3).
#[test]
fn t31_e_other_bytes_with_the_old_time() {
    let swap = |r: &Path| {
        let path = r.join("src/a.txt");
        let old = read(&path);
        let time = modified(&path);
        let next: Vec<u8> = old
            .iter()
            .map(|b| if *b == b'\n' { *b } else { b + 1 })
            .collect();
        std::fs::write(&path, next).expect("write");
        set_mtime(&path, time);
    };
    let (w, tip) = done1("cu31e");
    put(&w.lab.repo, "src/a.txt", "0000\n");
    let (up, looks) = while_reading(&w, "src/a.txt", 1, swap);
    assert_eq!(looks, 2);
    let want = Want {
        changed: &["src/a.txt"],
        ..Want::default()
    };
    let base = w.taken(&up, Some(&tip), &want);
    put(&w.lab.repo, "src/a.txt", "5555\n");
    let (up, _) = while_reading(&w, "src/a.txt", 9, swap);
    w.is_skip(&up, "changing", None, &[]);
    w.whole_copy(&base, &[], "changing");
}

/// T-CU-31 f: a file nobody asked about is edited; the next task has it.
#[test]
fn t31_f_another_file() {
    let (w, tip) = done1("cu31f");
    put(&w.lab.repo, "src/a.txt", "u\n");
    let (up, looks) = while_reading(&w, "src/a.txt", 1, |r| {
        put(r, "README.md", "late\n");
    });
    assert_eq!(looks, 1);
    let want = |path: &'static [&'static str]| Want {
        changed: path,
        ..Want::default()
    };
    let base = w.taken(&up, Some(&tip), &want(&["src/a.txt"]));
    w.taken(&w.catch(), Some(&base), &want(&["README.md"]));
}

/// T-CU-32: a file another program has open is named, nothing else is taken, and it never counts as gone (L10).
#[test]
fn t32_locked() {
    let (w, tip) = done1("cu32");
    w.user_edits();
    let copy = w.copy();
    for (what, paths, said) in [
        ("a changed file", &["src/b.txt"][..], true),
        ("a new file", &["src/new.txt"], true),
        ("two files", &["src/b.txt", "src/new.txt"], true),
    ] {
        let locks: Vec<_> = paths.iter().map(|path| lock_all(&w.co(path))).collect();
        let up = w.catch_moving();
        drop(locks);
        assert_eq!(up.events.len() == 1, said, "{what}");
        w.is_skip(&up, "locked", None, &paths[..1]);
        assert_eq!(w.copy(), copy, "{what}");
    }
    let lock = lock_all(&w.co("src/b.txt"));
    let soon = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(900));
        drop(lock);
    });
    let up = w.catch_moving();
    soon.join().expect("let go");
    if json!(up.events[0])["type"] == json!("caughtUp") {
        w.taken(&up, Some(&tip), &user_want());
    } else {
        panic!("let go in time: {:?}", up.events);
    }
}

fn mklink(kind: &str, link: &Path, target: &Path) {
    let out = Command::new("cmd")
        .args(["/c", "mklink", kind])
        .arg(link)
        .arg(target)
        .output()
        .expect("mklink");
    assert!(out.status.success(), "mklink {}", link.display());
}

/// `sub/d.txt` and `src/a.txt` edited by the user, and the file outside with a mark.
fn swapping(label: &str) -> (W, String, String) {
    let (w, tip) = done1(label);
    let mark = mark("outside");
    std::fs::write(w.out.join("sub/d.txt"), format!("{mark}\n")).expect("outside");
    put(&w.lab.repo, "sub/d.txt", "d by the user\n");
    put(&w.lab.repo, "src/a.txt", "u\n");
    (w, tip, mark)
}

/// T-CU-36 a to c: a link put in place of a file between the look and the read (T2, L6).
fn t36_row(row: &str, reason: &str, swap: impl Fn(&Path, &Path) + 'static) {
    let (w, tip, mark) = swapping(&format!("cu36{row}"));
    let (out, before) = (w.out.clone(), w.out_snap());
    let (up, looks) = while_reading(&w, "sub/d.txt", 1, move |r| swap(r, &out));
    assert!(looks >= 1, "{row}");
    let left = json!(up.events[0])["leftOut"].clone();
    let list = left.as_array().unwrap_or_else(|| panic!("{:?}", up.events));
    let named = json!({ "path": "sub/d.txt", "reason": reason });
    assert!(list.contains(&named), "{row}: {left}");
    let known: Vec<(&str, &str)> = list
        .iter()
        .map(|l| {
            let text = |f: &str| l[f].as_str().expect("text");
            (text("path"), text("reason"))
        })
        .collect();
    let want = Want {
        changed: &["src/a.txt"],
        left: &known,
        ..Want::default()
    };
    w.taken(&up, Some(&tip), &want);
    w.no_leak(&mark, row);
    assert_eq!(w.out_snap(), before, "{row}: outside");
    let sub = w.co("sub");
    if std::fs::symlink_metadata(&sub).is_ok_and(|m| !m.is_dir()) {
        std::fs::remove_dir(&sub).expect("the junction itself");
    }
}

rows! { t36_row:
    t36_a_a_junction("a", "link", |r, out| {
        rm(&r.join("sub/d.txt"));
        std::fs::remove_dir(r.join("sub")).expect("sub");
        mklink("/J", &r.join("sub"), &out.join("sub"));
    });
    t36_c_a_hard_link_to_another_file("c1", "hardLink", |r, out| {
        rm(&r.join("sub/d.txt"));
        std::fs::hard_link(out.join("sub/d.txt"), r.join("sub/d.txt")).expect("a hard link");
    });
    t36_c_a_second_name_of_its_own("c2", "hardLink", |r, _| {
        std::fs::hard_link(r.join("sub/d.txt"), r.with_file_name("second")).expect("a hard link");
    });
}

/// T-CU-36 b: a symbolic link, where this PC can make one.
#[test]
fn t36_b_a_symbolic_link() {
    let probe = crate::fixture::Root::new("cu36probe");
    if !symlink_file(&probe.path.join("ln"), Path::new("nowhere")) {
        skip("T-CU-36 b", "no symbolic links on this PC");
        return;
    }
    t36_row("b", "link", |r, out| {
        rm(&r.join("sub/d.txt"));
        assert!(symlink_file(&r.join("sub/d.txt"), &out.join("sub/d.txt")));
    });
}

/// T-CU-36 d: a junction after the last read; the bytes from before it, or nothing.
#[test]
fn t36_d_after_the_last_read() {
    let (w, tip, mark) = swapping("cu36d");
    let (repo, out): (PathBuf, PathBuf) = (w.lab.repo.clone(), w.out.clone());
    let done = Cell::new(false);
    let hook = on_step(move |step| {
        if *step == CatchUpStep::Looked && !done.replace(true) {
            rm(&repo.join("sub/d.txt"));
            std::fs::remove_dir(repo.join("sub")).expect("sub");
            mklink("/J", &repo.join("sub"), &out.join("sub"));
        }
    });
    let up = w.catch_moving();
    drop(hook);
    w.no_leak(&mark, "after the last read");
    let event = json!(up.events[0]);
    if event["type"] == json!("caughtUp") {
        let base = w.last("caughtUp")["base"]
            .as_str()
            .expect("base")
            .to_owned();
        let mine = w.lab.blob_id(b"d by the user\n");
        assert_eq!(w.in_copy(&base, "sub/d.txt"), Some(mine));
        w.whole_copy(&base, &[], "d");
    } else {
        w.is_skip(&up, "changing", None, &[]);
        w.whole_copy(&tip, &[], "d");
    }
    std::fs::remove_dir(w.co("sub")).expect("the junction itself");
}

/// T-CU-36 e: a junction the agent left in the copy goes as itself.
#[test]
fn t36_e_a_junction_in_the_copy() {
    let (w, tip, mark) = swapping("cu36e");
    let before = w.out_snap();
    rm(&w.clone.join("sub/d.txt"));
    std::fs::remove_dir(w.clone.join("sub")).expect("sub");
    mklink("/J", &w.clone.join("sub"), &w.out.join("sub"));
    let want = Want {
        changed: &["src/a.txt", "sub/d.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&tip), &want);
    assert_eq!(read(&w.clone.join("sub/d.txt")), b"d by the user\n");
    w.no_leak(&mark, "a junction in the copy");
    assert_eq!(w.out_snap(), before, "outside");
}
