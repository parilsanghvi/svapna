//! Where files are, what is in them, whole writes, versions and temporary files (T-D1-01 to 04, 71).

use std::sync::{Arc, Mutex};

use svapna_dream::{
    By, Committed, DreamError, EndReason, Fault, Recovery, Seams, State, Status, Trigger,
};
use svapna_memory::Scope;
use svapna_store::{RunId, temp_path};

use crate::h::*;
use crate::lab::*;
use crate::nodes::PA;
use crate::tools::shut;

fn there(home: &Home) -> Vec<String> {
    let names = home.snap().into_keys();
    names
        .map(|name| name.replace('\\', "/").replace(PA, "PA"))
        .collect()
}

fn assert_grows(home: &Home) {
    let w = home.open();
    w.seam.assert_still("open");
    assert!(!home.d().exists(), "open made a folder");
    assert_eq!(*w.read().expect("read"), State::default());
    w.seam.assert_still("read");
    assert!(!home.d().exists(), "read made a folder");

    w.change(By::User, |state| {
        assert_eq!(*state, State::default());
        vec![watermark(CH1, 10)]
    })
    .expect("an event");
    let ledger = ["ledger.jsonl", "ledger.snapshot.json"];
    assert_eq!(there(home), ledger);

    w.change(By::User, |_| {
        vec![candidate(pa(), C1), waiting(Scope::User, W2)]
    })
    .expect("two items");
    let items = [
        "candidates",
        "candidates/PA.json",
        "ledger.jsonl",
        "ledger.snapshot.json",
        "pending",
        "pending/user.json",
    ];
    assert_eq!(there(home), items);

    let run = w.begin(Trigger::Now).expect("begin");
    let id = run.id().as_str().to_owned();
    let mut with_run: Vec<String> = items.map(str::to_owned).into();
    with_run.extend([
        "runs".to_owned(),
        format!("runs/{id}"),
        format!("runs/{id}/meta.json"),
    ]);
    assert_eq!(there(home), with_run);
    let millis = time(T0).duration_since(std::time::SystemTime::UNIX_EPOCH);
    let hex = format!("{:012x}", millis.expect("a time").as_millis());
    assert_eq!(id.replace('-', "")[..13], format!("{hex}7"));
    assert_eq!(id, id.to_lowercase());
}

#[test]
fn t01_open_does_nothing_and_folders_come_when_needed() {
    assert_grows(&Home::new("grows"));
}

#[test]
fn t01_a_home_that_is_a_link_works_the_same() {
    let home = Home::new("linked-home");
    let real = home.lab.dir.join("real");
    move_to(&home.lab.home, &real);
    junction(&home.lab.home, &real);
    assert_grows(&home);
}

const FIXED: &str = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e01";
const FIXED2: &str = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e02";

fn draws(ids: &'static [&'static str]) -> impl FnOnce(Seams) -> Seams {
    let next = Mutex::new(ids.iter());
    move |seams| Seams {
        run_id: Some(Arc::new(move |_| {
            let id = next.lock().expect("ids").next().expect("an id");
            Ok(RunId::parse(id).expect("a run id"))
        })),
        ..seams
    }
}

#[test]
fn t02_golden_files() {
    for memory in [true, false] {
        let home = Home::new("golden");
        let w = home.starting_with(|o| o, draws(&[FIXED, FIXED2]));
        w.change(By::User, |_| seed()).expect("SEED");
        assert_eq!(home.files(), before_files());

        let run = w.begin(Trigger::Schedule).expect("begin");
        answers(&run);
        let id = run.id().clone();
        assert_eq!(id.as_str(), FIXED);
        let open = meta_text(&id, "schedule", T0);
        let files = [
            ("debates.jsonl", answer_line("d1", "d1")),
            ("meta.json", open.clone()),
            ("observations.jsonl", answer_line("o1", "o1")),
        ];
        let files: Texts = files.map(|(name, text)| (name.to_owned(), text)).into();
        assert_eq!(home.run_files(&id), files);

        let seen = Arc::new(Mutex::new(String::new()));
        let (to, path) = (Arc::clone(&seen), home.d().join("runs").join(FIXED));
        w.seam.on("placed runs/R/result.json", move || {
            let text = std::fs::read_to_string(path.join("result.json"));
            *to.lock().expect("seen") = text.expect("result.json");
        });
        home.fc.set("2026-12-22T22:00:01.500Z");
        let done = run.commit(w.at(), |_| Ok(night(memory))).expect("commit");
        assert_eq!(done, Committed::Applied);
        let at = "2026-12-22T22:00:01.500Z";
        let base = home.lab.mem.commit;
        let want = result_text(&id, base, memory).replace(T0, at);
        let seen = seen.lock().expect("seen").clone();
        assert_eq!(seen, want);
        assert!(!seen.contains("NODE-TEXT"), "memory's bytes");
        assert_eq!(home.files(), after_files(&id, at));
        let mut files = files;
        files.insert("applied".to_owned(), applied_text(at));
        files.insert("note.json".to_owned(), note_text(&id));
        assert_eq!(home.run_files(&id), files);
        drop(run);

        let run = w.begin(Trigger::Now).expect("begin");
        run.drop_run(EndReason::Cancelled).expect("drop");
        let second = run.id().clone();
        let want = dropped_text(&second, at, at, "cancelled").replace("schedule", "now");
        assert_eq!(home.run_files(&second)["meta.json"], want);

        let ledger = home.text("ledger.jsonl");
        let snapshot = home.text("ledger.snapshot.json");
        assert!(snapshot.starts_with("{\"v\":1,"), "{snapshot}");
        let snapshot: serde_json::Value = serde_json::from_str(&snapshot).expect("json");
        assert_eq!(snapshot["len"], ledger.len());
        assert_eq!(snapshot["key"], format!("source:{NEW}:{CH1}:12"));
        drop(w);
        home.assert_snapshot("golden");
        home.assert_quiet("golden");
    }
}

type MakeFault = fn() -> Fault;

fn broken_ways() -> [(&'static str, &'static str, MakeFault); 4] {
    [
        ("half", "write", || Fault::Keep(9)),
        ("the write", "write", || Fault::Refuse(full())),
        ("the flush", "write", || Fault::Report(full())),
        ("the rename", "rename", || Fault::Refuse(full())),
    ]
}

#[test]
fn t03_a_whole_file_is_never_half_written() {
    let names = [
        "runs/R/note.json",
        "runs/R/result.json",
        "candidates/PA.json",
        "pending/user.json",
        "runs/R/applied",
        "ledger.snapshot.json",
    ];
    for name in names {
        for (what, op, fault) in broken_ways() {
            let what = format!("{name}, {what}");
            let home = Home::begun("whole");
            let before = std::fs::read(home.file(name)).ok();
            let w = home.open();
            w.seam.fault(&format!("{op} {name}"), fault);
            let (run, done) = w.commit_night(false);
            let counts = name != "ledger.snapshot.json";
            assert_eq!(done.is_err(), counts, "{what}: {done:?}");
            let now = std::fs::read(home.file(name)).ok();
            assert_eq!(now, before, "{what}");
            let left = |name: &String| name.contains(".tmp.");
            assert!(!home.snap().keys().any(left), "{what}");
            drop(run);
            w.seam.calm();
            w.recover().unwrap_or_else(|e| panic!("{what}: {e}"));
        }
    }
}

#[test]
fn t03_meta_json_is_never_half_written() {
    for (what, op, fault) in broken_ways() {
        let home = Home::new("whole-meta");
        let w = home.open();
        w.seam.fault(&format!("{op} runs/R/meta.json"), fault);
        let got = w.begin(Trigger::Now).map(|run| run.id().clone());
        assert!(matches!(got, Err(DreamError::Io { .. })), "{what}: {got:?}");
        let left = home.snap().into_keys().any(|name| name.contains("meta"));
        assert!(!left, "{what}");
        w.seam.calm();
        let run = w.begin(Trigger::Now).expect(what);
        assert!(!run.resumed(), "{what}");
        let runs = std::fs::read_dir(home.d().join("runs")).expect("runs");
        assert_eq!(runs.count(), 1, "{what}: no leftovers");
    }
}

#[test]
fn t03_a_flushed_temporary_file_then_the_rename() {
    let home = Home::begun("whole-order");
    let w = home.open();
    w.seam.take();
    let (_run, done) = w.commit_night(false);
    done.expect("commit");
    let log = plain(&w.seam.changes());
    let whole = [
        "runs/R/note.json",
        "runs/R/result.json",
        "candidates/PA.json",
        "candidates/user.json",
        "pending/user.json",
        "runs/R/applied",
        "ledger.snapshot.json",
    ];
    for name in whole {
        let of: Vec<_> = log
            .iter()
            .filter(|line| line.ends_with(&format!(" {name}")))
            .collect();
        let want = ["write", "temp", "rename", "placed"].map(|word| format!("{word} {name}"));
        assert_eq!(of[..4], want.iter().collect::<Vec<_>>(), "{name}");
    }
}

/// `text` as a newer svapna would mark it.
fn newer(text: &str) -> String {
    text.replacen("\"v\":1", "\"v\":2", 1)
}

type MakeText = fn(&Home) -> String;

#[test]
fn t04_a_newer_version_stops_everything_and_is_left_alone() {
    let rows: [(&str, &str, MakeText); 8] = [
        ("a", "candidates/PA.json", |h| {
            newer(&h.text("candidates/PA.json"))
        }),
        ("b", "pending/user.json", |h| {
            newer(&h.text("pending/user.json"))
        }),
        ("c", "ledger.jsonl", |h| {
            let text = h.text("ledger.jsonl");
            let (first, last) = text.split_once('\n').expect("two lines");
            let event = "{\"kind\":\"mood\",\"x\":1}";
            let mid = newer(&line("mood:x", T0, "user", event));
            format!("{first}\n{mid}{last}")
        }),
        ("d", "ledger.jsonl", |h| {
            let event = format!("{{\"kind\":\"watermark\",\"chat\":\"{CH2}\",\"seq\":1}}");
            h.text("ledger.jsonl")
                + &newer(&line(&format!("watermark:{CH2}:1"), T0, "user", &event))
        }),
        ("e", "ledger.snapshot.json", |h| {
            newer(&h.text("ledger.snapshot.json"))
        }),
        ("f", "runs/R/meta.json", |h| {
            newer(&h.text("runs/R/meta.json"))
        }),
        ("g", "runs/R/result.json", |h| {
            newer(&result_text(h.run(), h.lab.mem.commit, false))
        }),
        ("h", "runs/R/applied", |_| newer(&applied_text(T0))),
    ];
    for (row, name, text) in rows {
        let home = Home::bare_begun("newer");
        if row == "c" {
            std::fs::remove_file(home.file("ledger.snapshot.json")).expect("no snapshot");
        }
        let text = text(&home);
        home.write(name, text);
        let before = home.snap();
        let w = home.open_no_git();
        assert_all_unavailable(row, &w, &home.newer(name));
        w.seam.assert_still(row);
        assert_eq!(home.snap(), before, "{row}");
    }
}

/// A temporary name for this file, as a cut leaves it, holding a quote from a chat.
fn leave(home: &Home, name: &str) -> std::path::PathBuf {
    let temp = temp_path(&home.file(name)).expect("a name");
    put(&temp, format!("{{\"v\":1,\"text\":\"{MARK} quote"));
    temp
}

#[test]
fn t71_temporary_files_of_a_cut_go_at_the_next_start() {
    let home = Home::bare_begun("temps");
    let (applied, dropped) = (FIXED, FIXED2);
    for (id, name, text) in [
        (applied, "applied", applied_text(T0)),
        (dropped, "meta.json", String::new()),
    ] {
        let run = RunId::parse(id).expect("a run id");
        let text = if text.is_empty() {
            dropped_text(&run, T0, T0, "cancelled")
        } else {
            text
        };
        home.write(&format!("runs/{id}/{name}"), text);
    }
    home.write(
        &format!("runs/{applied}/meta.json"),
        meta_text(&RunId::parse(applied).expect("id"), "now", T0),
    );
    let mine = [
        "runs/R/meta.json".to_owned(),
        "runs/R/note.json".to_owned(),
        "runs/R/result.json".to_owned(),
        format!("runs/{applied}/applied"),
        format!("runs/{applied}/result.json"),
        format!("runs/{dropped}/meta.json"),
        "candidates/PA.json".to_owned(),
        "candidates/user.json".to_owned(),
        "pending/PB.json".to_owned(),
        "ledger.snapshot.json".to_owned(),
    ];
    let foreign = [
        "runs/R/notes.tmp",
        "candidates/backup.json",
        "candidates/backup.json.tmp.12.ab",
        "todo.txt",
        "todo.txt.tmp.12.ab",
    ];
    for name in foreign {
        home.write(name, "someone else's");
    }
    let kept = home.snap();
    let temps: Vec<_> = mine.iter().map(|name| leave(&home, name)).collect();
    let victim = home.lab.victim().join("v.txt");
    let linked = temp_path(&home.file("runs/R/note.json")).expect("a name");
    std::fs::hard_link(&victim, &linked).expect("a hard link");

    let locked = shut(&temps[1]);
    let w = home.open_no_git();
    assert_eq!(w.recover().expect("recover"), Recovery::Nothing);
    let left: Vec<_> = temps.iter().filter(|temp| temp.exists()).collect();
    assert_eq!(left, [&temps[1]], "only the locked one stays");
    assert!(
        linked.symlink_metadata().is_err(),
        "the link's name is gone"
    );
    assert_eq!(std::fs::read(&victim).expect("the victim"), b"victim\n");
    drop(locked);
    assert_eq!(w.status(), Status::Ready);
    assert_eq!(w.recover().expect("recover"), Recovery::Nothing);
    assert_eq!(home.snap(), kept, "everything else is as it was");
}

#[test]
fn t71_a_write_in_progress_keeps_its_temporary_file() {
    let home = Home::begun("temps-busy");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let gate = w.seam.gate("temp runs/R/result.json");
    std::thread::scope(|s| {
        let commit = s.spawn(|| run.commit(w.at(), |_| Ok(night(false))));
        gate.wait();
        let recover = s.spawn(|| w.recover());
        std::thread::yield_now();
        assert!(!recover.is_finished(), "it waits");
        let there = home.snap().into_keys();
        assert_eq!(
            there
                .filter(|name| name.contains("result.json.tmp."))
                .count(),
            1
        );
        gate.open();
        assert_eq!(
            commit.join().expect("join").expect("commit"),
            Committed::Applied
        );
        assert_eq!(
            recover.join().expect("join").expect("recover"),
            Recovery::Nothing
        );
    });
    home.assert_after("after both");
}
