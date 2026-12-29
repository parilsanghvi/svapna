//! The order of a bring-back's flushes: T-i340-01 to 04 and 11.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use svapna_agent::workspace::BringOutcome;

use crate::flog::*;
use crate::i_crash::run;
use crate::m::*;

pub const FLUSHED_START: [&str; 3] = [
    "flush messages",
    "append bringBackStarted",
    "flush bringBackStarted",
];
pub const FLUSHED_HOLD: [&str; 2] = ["append bringBackHeld", "flush bringBackHeld"];
const FLUSHED_END: [&str; 2] = ["append broughtBack", "flush broughtBack"];

/// The end of a task in the chat's messages, which a bring-back flushes.
pub fn said(w: &W) {
    let end = json!({ "type": "taskFinished", "taskId": T1 });
    let end = end.as_object().expect("object");
    w.lab.store.append_message(&w.chat, end).expect("a message");
}

pub fn two_and_two(path: &str) -> BringBackKeep {
    if matches!(path, "src/b.txt" | "sub/d.txt") {
        Mine
    } else {
        Svapna
    }
}

/// T1 changes two files the user has too, and both are kept.
pub fn all_kept(label: &str) -> (W, String, Vec<BringBackChoice>) {
    let w = world(label);
    let tip = w.next(T1, "done", |c| {
        put(c, "src/b.txt", b_task());
        put(c, "src/new.txt", "new by svapna\n");
    });
    put(&w.lab.repo, "src/b.txt", b_user());
    put(&w.lab.repo, "src/new.txt", "new by the user\n");
    let h = held(w.press(&[]));
    let choices = all(&h, Mine);
    (w, tip, choices)
}

/// What is on the disk at one entry of the log.
struct Disk {
    files: BTreeMap<String, Vec<u8>>,
    new_folder: bool,
    tasks: Vec<Value>,
    messages: Vec<Value>,
    backups: BTreeMap<String, Vec<u8>>,
}

type Disks = Arc<Mutex<BTreeMap<String, Disk>>>;

/// A log that also looks at the disk at each entry.
fn watched(w: &W) -> (Flog, Disks) {
    let disks = Disks::default();
    let (repo, home, chat) = (w.lab.repo.clone(), w.lab.home.clone(), w.chat.clone());
    let list = disks.clone();
    let log = Flog::with(&w.lab.home, &[], move |entry| {
        let lines = |path: PathBuf| -> Vec<Value> {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            text.lines()
                .map(|l| serde_json::from_str(l).expect("a whole line"))
                .collect()
        };
        let disk = Disk {
            files: files_but_git(&repo),
            new_folder: repo.join("deep").exists(),
            tasks: lines(svapna_store::layout::tasks_path(&home, &chat)),
            messages: lines(svapna_store::layout::messages_path(&home, &chat)),
            backups: files_but_git(&svapna_store::layout::backups_dir(&home)),
        };
        list.lock().expect("disks").insert(entry.to_owned(), disk);
    });
    (log, disks)
}

/// T-i340-01: the messages and the start record are on the disk before the folder or the copy's branch changes, and the end before the ref goes, in three flushes (FS1, FS5).
fn t01_row(row: &str) {
    let label = format!("n01{row}");
    let mut choices = Vec::new();
    let w = match row {
        "d" => {
            let (w, _, h) = mix(&label);
            choices = picks(&h, two_and_two);
            w
        }
        "e" => {
            let (w, _, kept) = all_kept(&label);
            choices = kept;
            w
        }
        _ => {
            let w = world(&label);
            w.next(T1, "done", |c| match row {
                "a" => {
                    put(c, "src/a.txt", a_task());
                    put(c, "src/new.txt", "new\n");
                    rm(&c.join("src/c.txt"));
                }
                "b" => {
                    rm(&c.join("src/c.txt"));
                    rm(&c.join("sub/d.txt"));
                }
                "c" => {
                    put(c, "deep/er/new.txt", "new\n");
                }
                "f" => {
                    put(c, "src/a.txt", a_task());
                }
                _ => {
                    for n in 0..60 {
                        put(c, &format!("many/f{n:02}.txt"), format!("{n}\n"));
                    }
                }
            });
            if row == "f" {
                w.next(T2, "done", |c| {
                    put(c, "src/b.txt", b_task());
                });
            }
            w
        }
    };
    said(&w);
    let before = w.work_snap();
    let (log, disks) = watched(&w);
    is_brought(&w.press(&choices));
    let mut want = FLUSHED_START.to_vec();
    if row != "e" {
        want.push("folder");
    }
    if matches!(row, "d" | "e") {
        want.push("branch");
    }
    want.extend(FLUSHED_END);
    if matches!(row, "d" | "e") {
        want.push("ref gone");
    }
    log.is(&want, row);
    assert_eq!(log.flushes(), 3, "{row}");
    let disks = disks.lock().expect("disks");
    let at = &disks["flush bringBackStarted"];
    assert_eq!(at.files, before, "{row}: nothing is written yet");
    assert!(!at.new_folder, "{row}: no folder is made yet");
    let started = at.tasks.last().expect("a record");
    assert_eq!(started["type"], json!(START), "{row}");
    let ids = if row == "f" { vec![T1, T2] } else { vec![T1] };
    assert_eq!(started["taskIds"], json!(ids), "{row}");
    let said = disks["flush messages"].messages.last().expect("a message");
    assert_eq!(said["type"], json!("taskFinished"), "{row}");
    let folder = PathBuf::from(started["backup"].as_str().expect("backup"));
    let folder = folder.file_name().expect("name").to_string_lossy();
    for path in started["paths"].as_array().expect("paths") {
        let path = path.as_str().expect("path");
        assert_eq!(
            at.backups.get(&format!("{folder}/files/{path}")),
            before.get(path),
            "{row}: the backup of {path}"
        );
    }
    if row != "e" {
        assert_eq!(disks["folder"].files, before, "{row}: the first change");
    }
}

rows! { t01_row:
    n01_a_every_kind("a");
    n01_b_deleted_only("b");
    n01_c_new_folders("c");
    n01_d_choices("d");
    n01_e_all_kept("e");
    n01_f_two_tasks("f");
    n01_g_many_files("g");
}

/// T-i340-02: a bring-back with nothing to write stores no start record and flushes nothing.
#[test]
fn n02_nothing_to_write() {
    let w = world("n02");
    w.next(T1, "done", |c| {
        put(c, "src/a.txt", a_task());
        rm(&c.join("src/c.txt"));
    });
    put(&w.lab.repo, "src/a.txt", a_task());
    rm(&w.co("src/c.txt"));
    said(&w);
    let log = Flog::on(&w.lab.home, &[]);
    is_brought(&w.press(&[]));
    log.is(&["append broughtBack"], "nothing to write");
}

/// T-i340-03: a hold after the start record is on the disk, and the folder put back, before the backups or the ref go (FS5).
fn t03_row(row: &str) {
    let w = world_with(&format!("n03{row}"), |lab| {
        lab.put("zz.txt", "last\n");
    });
    w.next(T1, "done", |c| {
        mix_task(c);
        put(c, "zz.txt", "last by svapna\n");
    });
    mix_user(&w.lab.repo);
    let choices = picks(&held(w.press(&[])), two_and_two);
    said(&w);
    let mut before = w.work_snap();
    let edited = w.co("zz.txt");
    let (repo, seen) = (w.lab.repo.clone(), Arc::new(Mutex::new(None)));
    let (at_hold, edits) = (seen.clone(), row == "a");
    let log = Flog::with(&w.lab.home, &[], move |entry| match entry {
        "flush bringBackStarted" if edits => {
            std::fs::write(&edited, "edited by the user\n").expect("edit");
        }
        "flush bringBackHeld" => *at_hold.lock().expect("seen") = Some(files_but_git(&repo)),
        _ => {}
    });
    let lock = (row == "b").then(|| lock_writes(&w.co("zz.txt")));
    let hooks = if row == "c" {
        json!([{ "sub": "update-ref", "arg": "refs/heads/", "real": false, "exit": 1 }])
    } else {
        json!([])
    };
    let (o, _) = w.press_hooked(&hooks, &choices);
    drop(lock);
    let h = held(o);
    let mut want = FLUSHED_START.to_vec();
    match row {
        "a" => {
            assert_eq!(h.reason, R::Clash);
            before.insert("zz.txt".to_owned(), b"edited by the user\n".to_vec());
        }
        "b" => {
            assert_eq!(h.reason, R::ApplyFailed);
            want.push("folder");
        }
        _ => {
            assert_eq!(h.reason, R::ApplyFailed);
            want.extend(["folder", "branch"]);
        }
    }
    let entries = log.entries();
    assert_eq!(entries[..want.len()], want, "{row}");
    let end = entries
        .iter()
        .position(|e| e == FLUSHED_HOLD[0])
        .expect("a hold");
    want = FLUSHED_HOLD.to_vec();
    if row == "a" {
        want.push("backups gone");
    }
    want.push("ref gone");
    assert_eq!(entries[end..], want, "{row}");
    assert_eq!(log.flushes(), 3, "{row}");
    assert_eq!(*seen.lock().expect("seen"), Some(before), "{row}: put back");
}

rows! { t03_row:
    n03_a_an_edit_after_the_start("a");
    n03_b_half_written("b");
    n03_c_the_branch("c");
}

/// T-i340-03, the control: a hold found before the start record flushes nothing.
#[test]
fn n03_held_before_the_start() {
    let (w, ..) = mix("n03x");
    said(&w);
    put(&w.lab.repo, "src/b.txt", "another edit\n");
    let log = Flog::on(&w.lab.home, &[]);
    assert_eq!(held(w.press(&[])).reason, R::Clash);
    log.is(&["append bringBackHeld"], "a hold before the start");
}

/// T-i340-04: a repair's own record is on the disk before the ref goes, in one flush (FS5).
fn t04_row(row: &str) {
    let r = run(&format!("n04{row}"), row == "j");
    let w = &r.w;
    r.at(row);
    let log = Flog::on(&w.lab.home, &[]);
    let o = w.repair();
    let end = if row == "c" {
        assert_eq!(held(o).reason, R::Interrupted);
        FLUSHED_HOLD
    } else {
        is_brought(&o);
        FLUSHED_END
    };
    let entries = log.entries();
    assert_eq!(entries[entries.len() - 3..], [end[0], end[1], "ref gone"]);
    assert_eq!(log.flushes(), 1, "{row}: {entries:?}");
    drop(log);
    let log = Flog::on(&w.lab.home, &[]);
    assert_eq!(w.repair(), BringOutcome::Nothing);
    log.is(&[], "a second start");
}

rows! { t04_row:
    n04_c_put_back("c");
    n04_d_finished("d");
    n04_j_all_kept("j");
}

fn has_ref(w: &W) -> bool {
    w.copy().refs.contains("refs/svapna/kept")
}

/// T-i340-11: when the end can't be flushed the backups and the ref wait for the next start, and the bring-back is reported as it ended (FS5).
fn t11_row(row: &str, lost: bool) {
    let (w, tip, h) = mix(&format!("n11{row}{lost}"));
    let choices = picks(&h, two_and_two);
    said(&w);
    let edited = w.co("src/a.txt");
    let edits = row == "b";
    let log = Flog::with(
        &w.lab.home,
        &[Fail::Flush(BROUGHT), Fail::Flush(HELD)],
        move |entry| {
            if edits && entry == "flush bringBackStarted" {
                std::fs::write(&edited, "edited by the user\n").expect("edit");
            }
        },
    );
    let o = w.press(&choices);
    let entries = log.entries();
    assert!(!entries.iter().any(|e| e.ends_with(" gone")), "{entries:?}");
    drop(log);
    assert!(has_ref(&w), "{row}: the ref waits");
    assert!(!w.backups().is_empty(), "{row}: the backups wait");
    let files = w.work_snap();
    if row == "a" {
        is_brought(&o);
    } else {
        assert_eq!(held(o).reason, R::Clash);
    }
    if lost {
        w.cut(w.tasks().len() - 1);
        is_brought(&w.repair());
    } else {
        let tasks = w.tasks();
        assert_eq!(w.repair(), BringOutcome::Nothing);
        assert_eq!(w.tasks(), tasks, "{row}: one closing record");
    }
    assert!(!has_ref(&w), "{row}: the start drops the ref");
    assert_eq!(w.work_snap(), files, "{row}: the folder");
    if row == "a" {
        assert_eq!(w.recs(BROUGHT).len(), 1);
        w.is_kept(
            &tip,
            &[("src/b.txt", w.mine("src/b.txt")), ("sub/d.txt", None)],
        );
    } else {
        let h = held(w.press(&[]));
        is_brought(&w.press(&all(&h, Svapna)));
    }
}

rows! { t11_row:
    n11_a_brought_back("a", false);
    n11_a_brought_back_and_lost("a", true);
    n11_b_held("b", false);
}

/// T-i340-11 c: the same for the record a repair stores.
#[test]
fn n11_c_repaired() {
    let r = run("n11c", false);
    let w = &r.w;
    r.at("d");
    let log = Flog::on(&w.lab.home, &[Fail::Flush(BROUGHT)]);
    is_brought(&w.repair());
    drop(log);
    assert!(has_ref(w));
    let tasks = w.tasks();
    assert_eq!(w.repair(), BringOutcome::Nothing);
    assert_eq!(w.tasks(), tasks);
    w.is_kept(&r.tip, &r.mine());
}
