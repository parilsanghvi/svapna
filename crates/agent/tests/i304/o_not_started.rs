//! A bring-back whose start can't be stored: T-i340-05, 08 and 09.

use std::path::PathBuf;

use serde_json::json;
use svapna_agent::workspace::{self, BringOutcome};

use crate::flog::*;
use crate::m::*;
use crate::n_flush::{FLUSHED_HOLD, all_kept, said, two_and_two};

fn records(w: &W) -> Vec<u8> {
    read(&svapna_store::layout::tasks_path(&w.lab.home, &w.chat))
}

fn edit(w: &W, path: &str) -> Vec<u8> {
    let mut bytes = read(&w.co(path));
    bytes.extend_from_slice(b"after the failure\n");
    put(&w.lab.repo, path, &bytes);
    bytes
}

/// The next start, twice, with a file edited since: nothing is stored and nothing in the folder moves.
fn starts_leave_all(w: &W, what: &str) {
    let old = read(&w.co("src/new.txt"));
    edit(w, "src/new.txt");
    let (files, tasks, copy) = (w.work_snap(), records(w), w.copy());
    for _ in 0..2 {
        assert_eq!(w.repair(), BringOutcome::Nothing, "{what}");
    }
    assert_eq!(w.work_snap(), files, "{what}: the folder");
    assert_eq!(records(w), tasks, "{what}: the records");
    assert_eq!(w.copy(), copy, "{what}: the private copy");
    assert!(w.recs(BROUGHT).is_empty(), "{what}");
    put(&w.lab.repo, "src/new.txt", old);
}

/// T-i340-05: a start that can't be written or flushed is taken back, the press answers with an error, and everything is as before (FS2).
fn t05_row(row: &str, fail: Fail) {
    let (w, tip, h) = mix(&format!("o05{row}"));
    let choices = picks(&h, two_and_two);
    said(&w);
    let (files, tasks, copy) = (w.work_snap(), records(&w), w.copy());
    let log = Flog::on(&w.lab.home, &[fail]);
    let got = w.press_with(&w.lab.env, &choices);
    assert!(got.is_err(), "{row}: {got:?}");
    let entries = log.entries();
    let tail = ["backups gone", "ref gone"];
    let want = match row {
        "a" => tail.to_vec(),
        "e" => vec![
            "flush messages",
            "append bringBackStarted",
            "taken back",
            tail[0],
            tail[1],
        ],
        _ => vec!["flush messages", "taken back", tail[0], tail[1]],
    };
    assert_eq!(entries, want, "{row}");
    drop(log);
    assert_eq!(records(&w), tasks, "{row}: tasks.jsonl");
    assert_eq!(w.work_snap(), files, "{row}: NOWRITE");
    assert_eq!(w.copy(), copy, "{row}: the private copy");
    w.no_backup_folder(row);
    starts_leave_all(&w, row);
    is_brought(&w.press(&choices));
    assert_eq!(w.recs(START).len(), 1, "{row}: one start record");
    w.is_kept(
        &tip,
        &[("src/b.txt", w.mine("src/b.txt")), ("sub/d.txt", None)],
    );
}

rows! { t05_row:
    o05_a_messages("a", Fail::Messages);
    o05_b_nothing_written("b", Fail::Write(START, Cut::Nothing));
    o05_c_half_written("c", Fail::Write(START, Cut::Half));
    o05_d_all_but_its_end("d", Fail::Write(START, Cut::AllButItsEnd));
    o05_e_not_flushed("e", Fail::Flush(START));
}

/// T-i340-08: a start that can't be taken back is closed by a hold, stored each time, and only then do the backups and the ref go (FS3).
fn t08_row(row: &str, fail: Fail) {
    let (w, tip, h) = mix(&format!("o08{row}"));
    let choices = picks(&h, two_and_two);
    said(&w);
    let (files, copy) = (w.work_snap(), w.copy());
    for n in 1..=2 {
        let log = Flog::on(&w.lab.home, &[fail, Fail::Back]);
        let h = held(w.press(&choices));
        assert_eq!((h.reason, h.saved_to), (R::ApplyFailed, None), "{row}");
        assert_eq!(h.paths, s(&["src/a.txt", "src/c.txt", "src/new.txt"]));
        let entries = log.entries();
        let end = entries.len() - 4;
        let want = [FLUSHED_HOLD[0], FLUSHED_HOLD[1], "backups gone", "ref gone"];
        assert_eq!(entries[end..], want, "{row}");
        drop(log);
        let last = w.last(HELD);
        assert_eq!(last["reason"], json!("applyFailed"), "{row}");
        assert_eq!(w.recs(HELD).len(), n + 1, "{row}: stored each time");
        let left = if row == "a" { n } else { 0 };
        assert_eq!(w.recs(START).len(), left, "{row}");
        assert_eq!(w.work_snap(), files, "{row}: NOWRITE");
        assert_eq!(w.copy(), copy, "{row}: the private copy");
        w.no_backup_folder(row);
    }
    starts_leave_all(&w, row);
    is_brought(&w.press(&choices));
    w.is_kept(
        &tip,
        &[("src/b.txt", w.mine("src/b.txt")), ("sub/d.txt", None)],
    );
}

rows! { t08_row:
    o08_a_not_flushed("a", Fail::Flush(START));
    o08_b_half_written("b", Fail::Write(START, Cut::Half));
}

/// A press that can store neither its start nor a hold, nor take the start back.
fn nothing_stored(w: &W, choices: &[BringBackChoice], fail: Fail) {
    said(w);
    let files = w.work_snap();
    let log = Flog::on(
        &w.lab.home,
        &[fail, Fail::Back, Fail::Write(HELD, Cut::Nothing)],
    );
    let got = w.press_with(&w.lab.env, choices);
    assert!(got.is_err(), "{got:?}");
    let entries = log.entries();
    assert!(!entries.iter().any(|e| e.ends_with(" gone")), "{entries:?}");
    assert_eq!(w.work_snap(), files, "NOWRITE");
    assert!(w.copy().refs.contains("refs/svapna/kept"), "the ref stays");
}

/// T-i340-09 a, b: with nothing stored the next start puts the old versions back and saves what the user changed since (FS3).
fn t09_put_back(row: &str) {
    let (w, tip, h) = mix(&format!("o09{row}"));
    let choices = picks(&h, two_and_two);
    nothing_stored(&w, &choices, Fail::Flush(START));
    let files = w.work_snap();
    let backup = PathBuf::from(w.last(START)["backup"].as_str().expect("backup"));
    for path in ["src/a.txt", "src/c.txt", "src/new.txt"] {
        let saved = read(&backup.join("files").join(path));
        assert_eq!(Some(&saved), files.get(path), "{path} is backed up");
    }
    let edited = (row == "b").then(|| edit(&w, "src/new.txt"));
    let log = Flog::on(&w.lab.home, &[]);
    let h = held(w.repair());
    let entries = log.entries();
    let want = [FLUSHED_HOLD[0], FLUSHED_HOLD[1], "ref gone"];
    assert_eq!(entries[entries.len() - 3..], want, "{row}");
    assert_eq!(h.reason, R::Interrupted, "{row}");
    assert_eq!(w.work_snap(), files, "{row}: the old versions are back");
    let saved = h
        .saved_to
        .map(|dir| read(&PathBuf::from(dir).join("src/new.txt")));
    assert_eq!(saved, edited, "{row}: the edit is saved");
    w.copy_at(&tip, row);
    assert_eq!(w.repair(), BringOutcome::Nothing, "{row}: a second start");
    is_brought(&w.press(&choices));
}

rows! { t09_put_back:
    o09_a_not_edited("a");
    o09_b_edited_since("b");
}

/// T-i340-09 c: the same for a press that kept every file: the next start finishes it, the folder untouched.
#[test]
fn o09_c_all_kept() {
    let (w, tip, choices) = all_kept("o09c");
    nothing_stored(&w, &choices, Fail::Flush(START));
    let files = w.work_snap();
    is_brought(&w.repair());
    assert_eq!(w.repair(), BringOutcome::Nothing);
    assert_eq!(w.recs(BROUGHT).len(), 1);
    assert_eq!(w.last(BROUGHT)["nothingWritten"], json!(true));
    w.is_kept(
        &tip,
        &[
            ("src/b.txt", w.mine("src/b.txt")),
            ("src/new.txt", w.mine("src/new.txt")),
        ],
    );
    assert_eq!(w.work_snap(), files);
    let events = workspace::missing_events(&w.lab.store, &w.chat).expect("events");
    assert_eq!(events.len(), 2, "one event and one note: {events:?}");
}

/// T-i340-09 d: a start of which only half a line is there names nothing: its ref is dropped and nothing is stored.
#[test]
fn o09_d_half_a_line() {
    let (w, _, h) = mix("o09d");
    let choices = picks(&h, two_and_two);
    nothing_stored(&w, &choices, Fail::Write(START, Cut::Half));
    let copy = w.copy();
    starts_leave_all_but_the_ref(&w);
    assert!(!w.copy().refs.contains("refs/svapna"));
    assert_eq!(w.copy().files, copy.files);
    is_brought(&w.press(&choices));
}

fn starts_leave_all_but_the_ref(w: &W) {
    let (files, tasks) = (w.work_snap(), w.tasks());
    for _ in 0..2 {
        assert_eq!(w.repair(), BringOutcome::Nothing);
    }
    assert_eq!((w.work_snap(), w.tasks()), (files, tasks));
}
