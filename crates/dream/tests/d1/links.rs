//! Links where svapna's own files and folders should be, before a start and while it runs (T-D1-07, 08).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use svapna_dream::{By, Committed, Recovery, Trace, Trigger};

use crate::h::*;
use crate::lab::*;

/// A link of the kind a row names; false when Windows doesn't let this user make one.
fn link(kind: &str, at: &Path, to: &Path) -> bool {
    match kind {
        "junction" => junction(at, to),
        "hard link" => std::fs::hard_link(to, at).expect("a hard link"),
        "folder symlink" => return std::os::windows::fs::symlink_dir(to, at).is_ok(),
        _ => return std::os::windows::fs::symlink_file(to, at).is_ok(),
    }
    true
}

/// Moves the entry to V and puts a link to it in its place.
fn swap(home: &Home, name: &str, kind: &str) -> Option<PathBuf> {
    let (at, twin) = (home.file(name), home.lab.victim().join("twin"));
    move_to(&at, &twin);
    if link(kind, &at, &twin) {
        return Some(twin);
    }
    println!("skipped: {name} as a {kind} needs Developer Mode");
    None
}

fn assert_refused(home: &Home, name: &str, kind: &str) {
    let what = format!("{name} as a {kind}");
    if swap(home, name, kind).is_none() {
        return;
    }
    let (before, victim) = (home.snap(), snap(&home.lab.victim()));
    let w = home.open_no_git();
    assert_all_unavailable(&what, &w, &home.linked(name));
    w.seam.assert_still(&what);
    assert_eq!(home.snap(), before, "{what}");
    assert_eq!(snap(&home.lab.victim()), victim, "{what}: V");
}

#[test]
fn t07_a_folder_that_is_a_link() {
    for name in [".", "runs", "runs/R", "candidates", "pending"] {
        for kind in ["junction", "folder symlink"] {
            let home = Home::bare_begun("link-folder");
            assert_refused(&home, name, kind);
        }
    }
}

#[test]
fn t07_a_file_that_is_a_link() {
    let names = [
        "runs/R/meta.json",
        "runs/R/result.json",
        "runs/R/applied",
        "candidates/PA.json",
        "pending/user.json",
        "ledger.jsonl",
        "ledger.snapshot.json",
        "runs/R/observations.jsonl",
        "runs/R/debates.jsonl",
    ];
    for name in names {
        for kind in ["hard link", "file symlink"] {
            let home = Home::bare_begun("link-file");
            match name {
                "runs/R/result.json" => home.decide(false),
                "runs/R/applied" => home.write(name, applied_text(T0)),
                _ => {}
            }
            assert_refused(&home, name, kind);
        }
    }
}

#[test]
fn t07_the_torn_file() {
    for kind in ["hard link", "file symlink"] {
        let home = Home::bare_seeded("link-torn");
        home.write("ledger.jsonl.torn", "torn at an earlier time\nx\n");
        home.write("ledger.jsonl", seed_lines() + "{\"v\":1,\"key\":");
        if swap(&home, "ledger.jsonl.torn", kind).is_none() {
            continue;
        }
        let (before, victim) = (home.snap(), snap(&home.lab.victim()));
        let w = home.open_no_git();
        let got = w.change(By::User, |_| vec![watermark(CH2, 1)]);
        assert_unavailable(kind, got, &home.linked("ledger.jsonl.torn"));
        assert_eq!(home.snap(), before, "{kind}");
        assert_eq!(snap(&home.lab.victim()), victim, "{kind}: V");
    }
}

#[test]
fn t07_a_trace_while_the_run_is_open() {
    for kind in ["hard link", "file symlink"] {
        let home = Home::begun("link-trace");
        let w = home.open();
        let run = w.begin(Trigger::Now).expect("begin");
        if swap(&home, "runs/R/observations.jsonl", kind).is_none() {
            continue;
        }
        let (before, victim) = (home.snap(), snap(&home.lab.victim()));
        let want = home.linked("runs/R/observations.jsonl");
        assert_unavailable(kind, run.stored(Trace::Observations, "o1"), &want);
        let more = run.append(Trace::Observations, "o2", &[], answer("o2"));
        assert_unavailable(kind, more, &want);
        w.seam.assert_still(kind);
        assert_eq!(home.snap(), before, "{kind}");
        assert_eq!(snap(&home.lab.victim()), victim, "{kind}: V");
    }
}

#[test]
fn t07_the_note_of_an_applied_run() {
    for kind in ["hard link", "file symlink"] {
        let home = Home::bare_begun("link-note");
        home.write("runs/R/applied", applied_text(T0));
        home.write("runs/R/note.json", note_text(home.run()));
        if swap(&home, "runs/R/note.json", kind).is_none() {
            continue;
        }
        let w = home.open_no_git();
        assert_unavailable(kind, w.note(home.run()), &home.linked("runs/R/note.json"));
    }
}

type Planted = Arc<Mutex<Option<std::io::Result<()>>>>;

/// Runs `plant` at that point of the commit and keeps whether Windows let it.
fn plant_at(
    w: &World,
    point: &str,
    plant: impl Fn() -> std::io::Result<()> + Send + Sync + 'static,
) -> Planted {
    let planted = Planted::default();
    let to = Arc::clone(&planted);
    w.seam.on(point, move || {
        to.lock().expect("planted").get_or_insert_with(&plant);
    });
    planted
}

fn outcome(planted: &Planted) -> std::io::Result<()> {
    planted
        .lock()
        .expect("planted")
        .take()
        .expect("the point was reached")
}

/// A folder that a call uses can't be swapped for a link: its rename is refused, and the night goes on.
#[test]
fn t08_a_c_a_folder_in_use_cannot_be_swapped() {
    for (row, point, name) in [
        ("a", "checked", "runs/R"),
        ("a, dreams", "checked", "."),
        ("c", "appended ledger.jsonl", "candidates"),
        ("c, runs", "appended ledger.jsonl", "runs"),
    ] {
        let home = Home::begun("swap-folder");
        let w = home.open();
        let victim = snap(&home.lab.victim());
        let (from, aside) = (home.file(name), home.lab.dir.join("aside"));
        let planted = plant_at(&w, point, move || std::fs::rename(&from, &aside));
        let (_run, done) = w.commit_night(true);
        assert!(
            outcome(&planted).is_err(),
            "{row}: the folder could be moved away"
        );
        assert_eq!(
            done.unwrap_or_else(|e| panic!("{row}: {e}")),
            Committed::Applied
        );
        home.assert_after(row);
        home.assert_dreamt(row);
        assert_eq!(snap(&home.lab.victim()), victim, "{row}: V");
    }
}

#[test]
fn t08_b_d_a_second_name_for_a_file() {
    for (row, point, name) in [
        ("b", "memory LastRecorded", "ledger.jsonl"),
        ("d", "placed pending/user.json", "runs/R/applied"),
    ] {
        let home = Home::begun("swap-file");
        let w = home.open();
        let (at, twin) = (home.file(name), home.lab.victim().join("twin"));
        if row == "d" {
            put(&twin, applied_text(T0));
        }
        let before = snap(&home.lab.victim());
        let (from, to) = if row == "b" {
            (at.clone(), twin.clone())
        } else {
            (twin.clone(), at.clone())
        };
        let planted = plant_at(&w, point, move || std::fs::hard_link(&from, &to));
        let (run, done) = w.commit_night(true);
        outcome(&planted).expect("a hard link");
        assert_unapplied(row, done, Some(home.run()));
        home.assert_dreamt(row);
        drop(run);
        if row == "b" {
            assert_eq!(
                std::fs::read_to_string(&twin).expect("the twin"),
                seed_lines(),
                "b"
            );
            assert_eq!(home.files(), before_files(), "b: nothing was applied");
        } else {
            let victim = snap(&home.lab.victim());
            let bytes = |snap: &Snapped| snap["twin"].1.clone();
            assert_eq!(bytes(&victim), bytes(&before), "d: V");
        }
        assert_unavailable(row, w.recover(), &home.linked(name));
        w.seam.calm();
        std::fs::remove_file(if row == "b" { &twin } else { &at }).expect("the plant");
        let run = home.run().clone();
        assert_eq!(w.recover().expect(row), Recovery::Applied { run });
        home.assert_after(row);
        assert_eq!(w.recover().expect(row), Recovery::Nothing);
    }
}
