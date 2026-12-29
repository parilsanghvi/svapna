//! The caps on what is written and on what is read (T-D1-05, 06, 72).

use std::fs::OpenOptions;

use serde_json::json;
use svapna_dream::{
    By, Change, Committed, DreamError, ItemStore, Night, Recovery, Status, Trace, Trigger,
};
use svapna_memory::Scope;

use crate::h::*;
use crate::lab::*;

const SMALL: usize = 64 * 1024;
const NOTE: usize = 1024 * 1024;
const ITEMS: usize = 8 * 1024 * 1024;
const LINE: usize = 256 * 1024;
pub const SNAPSHOT: usize = 64 * 1024 * 1024;

/// A put of an item whose words are this long.
fn long(store: ItemStore, scope: Scope, id: &str, len: usize) -> Change {
    Change::Put {
        store,
        scope,
        id: node_id(id),
        item: object(json!({ "chats": [], "id": id, "text": "x".repeat(len) })),
    }
}

/// How many bytes an items file has around these items' words.
fn around(ids: &[&str]) -> usize {
    let one = |id: &&str| format!("\"{id}\":{{\"chats\":[],\"id\":\"{id}\",\"text\":\"\"}}").len();
    let commas = ids.len() - 1;
    "{\"v\":1,\"items\":{}}".len() + ids.iter().map(one).sum::<usize>() + commas
}

fn assert_too_large(what: &str, home: &Home, got: Result<(), DreamError>, name: &str) {
    match got {
        Err(DreamError::TooLarge { path }) => assert_eq!(path, home.file(name), "{what}"),
        other => panic!("{what}: expected tooLarge, got {other:?}"),
    }
}

/// Commits what is one byte too long, which changes nothing, then what just fits.
fn assert_commit_at(home: &Home, what: &str, name: &str, build: impl Fn(usize) -> Night) {
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let before = home.snap_home();
    let got = run.commit(w.at(), |_| Ok(build(1)));
    assert_too_large(what, home, got.map(|_| ()), name);
    assert_eq!(home.snap_home(), before, "{what}: something was written");
    assert_eq!(w.status(), Status::Ready, "{what}");
    assert_paid(what, &run);
    let got = run.commit(w.at(), |_| Ok(build(0)));
    assert_eq!(
        got.unwrap_or_else(|e| panic!("{what}: {e}")),
        Committed::Applied
    );
}

#[test]
fn t05_a_the_note() {
    let home = Home::begun("cap-note");
    let empty = note_text(home.run()).len() - note()["text"].as_str().expect("text").len();
    let words = |over| "x".repeat(NOTE - empty + over);
    let build = |over| Night {
        note: Some(object(json!({ "text": words(over) }))),
        ..Night::default()
    };
    assert_commit_at(&home, "the note", "runs/R/note.json", build);
    assert_eq!(home.text("runs/R/note.json").len(), NOTE);
    let w = home.open_no_git();
    let note = w.note(home.run()).expect("note").expect("a note");
    assert_eq!(note["text"], words(0));
}

#[test]
fn t05_b_the_result() {
    let home = Home::begun("cap-result");
    let scopes = [pa(), pb(), Scope::User];
    let list = |len: usize| -> Vec<Change> {
        let put = |n: usize| {
            let id = format!("c100000{n}");
            let words = if n == 0 { len } else { 700_000 };
            long(ItemStore::Candidates, scopes[n % 3].clone(), &id, words)
        };
        (0..10).map(put).collect()
    };
    let texts = |changes: &[Change]| -> Vec<String> {
        let text = |change: &Change| match change {
            Change::Put {
                id, item, scope, ..
            } => {
                let scope = match scope {
                    Scope::User => "user".to_owned(),
                    Scope::Project(id) => id.to_string(),
                };
                let words = item["text"].as_str().expect("text");
                format!(
                    "{{\"op\":\"put\",\"store\":\"candidates\",\"scope\":\"{scope}\",\"id\":\"{id}\",\"item\":{{\"chats\":[],\"id\":\"{id}\",\"text\":\"{words}\"}}}}"
                )
            }
            other => panic!("{other:?}"),
        };
        changes.iter().map(text).collect()
    };
    let base = home.lab.mem.commit;
    let empty = result_of(home.run(), base, false, T0, &texts(&list(0))).len();
    let build = |over| only(list(ITEMS - empty + over));
    assert_commit_at(&home, "the result", "runs/R/result.json", build);
    let w = home.open_no_git();
    let state = w.read().expect("read");
    let count: usize = state
        .candidates
        .values()
        .map(std::collections::BTreeMap::len)
        .sum();
    assert_eq!(count, 14, "SEED's four and ten");
}

#[test]
fn t05_c_d_an_items_file() {
    for (store, scope, name) in [
        (ItemStore::Candidates, pa(), "candidates/PA.json"),
        (ItemStore::Pending, Scope::User, "pending/user.json"),
    ] {
        let home = Home::begun("cap-items");
        std::fs::remove_file(home.file(name)).expect("SEED's file");
        let first = 5_000_000;
        let w = home.open();
        w.change(By::User, |_| {
            vec![long(store, scope.clone(), "a1000001", first)]
        })
        .expect("a big item");
        drop(w);
        let rest = ITEMS - around(&["a1000001", "a1000002"]) - first;
        let build = |over| only(vec![long(store, scope.clone(), "a1000002", rest + over)]);
        assert_commit_at(&home, name, name, build);
        assert_eq!(home.text(name).len(), ITEMS, "{name}");
        assert_eq!(
            home.open_no_git().read().expect("read").items(store)[&scope].len(),
            2
        );
    }
}

#[test]
fn t05_f_an_items_file_through_change() {
    let home = Home::bare("cap-change");
    let w = home.open_no_git();
    for (store, name) in [
        (ItemStore::Candidates, "candidates/PA.json"),
        (ItemStore::Pending, "pending/PA.json"),
    ] {
        let first = 5_000_000;
        w.change(By::User, |_| vec![long(store, pa(), "a1000001", first)])
            .expect("a big item");
        let rest = ITEMS - around(&["a1000001", "a1000002"]) - first;
        let more = |over| {
            vec![
                watermark(CH1, 7),
                long(store, pa(), "a1000002", rest + over),
            ]
        };
        let before = home.snap_home();
        let got = w.change(By::User, |_| more(1));
        assert_too_large(name, &home, got, name);
        assert_eq!(home.snap_home(), before, "{name}");
        w.change(By::User, |_| more(0)).expect(name);
        assert_eq!(home.text(name).len(), ITEMS, "{name}");
        assert_eq!(
            home.open_no_git().read().expect("read"),
            w.read().expect("read")
        );
    }
}

#[test]
fn t05_e_a_trace_line() {
    let home = Home::begun("cap-trace");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let empty = "{\"v\":1,\"key\":\"big\",\"chats\":[],\"text\":\"\"}".len();
    for (trace, name) in [
        (Trace::Observations, "runs/R/observations.jsonl"),
        (Trace::Debates, "runs/R/debates.jsonl"),
    ] {
        let words = |over| object(json!({ "text": "x".repeat(LINE - empty + over) }));
        let before = home.snap_home();
        let got = run.append(trace, "big", &[], words(1));
        assert_too_large(name, &home, got, name);
        assert_eq!(home.snap_home(), before, "{name}");
        assert_eq!(run.stored(trace, "big").expect("stored"), None);
        run.append(trace, "big", &[], words(0)).expect(name);
    }
    drop((run, w));
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    for trace in [Trace::Observations, Trace::Debates] {
        let big = run.stored(trace, "big").expect("stored").expect("the line");
        assert_eq!(big["text"].as_str().expect("text").len(), LINE - empty);
    }
    assert_paid("the long lines", &run);
}

/// Valid JSON, padded with spaces to this many bytes.
pub fn padded(text: &str, len: usize) -> String {
    let body = text.trim_end().strip_suffix('}').expect("an object");
    format!("{body}{}}}", " ".repeat(len - body.len() - 1))
}

#[test]
fn t06_a_file_at_its_cap_and_one_byte_over() {
    let rows: [(&str, usize); 5] = [
        ("runs/R/meta.json", SMALL),
        ("runs/R/applied", SMALL),
        ("runs/R/result.json", ITEMS),
        ("candidates/PA.json", ITEMS),
        ("pending/user.json", ITEMS),
    ];
    for (name, cap) in rows {
        let home = Home::bare_begun("over");
        let text = match name {
            "runs/R/applied" => applied_text(T0),
            "runs/R/result.json" => result_text(home.run(), home.lab.mem.commit, true),
            name => home.text(name),
        };
        home.write(name, padded(&text, cap));
        let w = home.open_no_git();
        assert!(
            !matches!(w.status(), Status::Unavailable { .. }),
            "{name}: {:?}",
            w.status()
        );

        home.write(name, padded(&text, cap + 1));
        let before = home.snap();
        let w = home.open_no_git();
        assert_all_unavailable(name, &w, &home.damaged(name));
        w.seam.assert_still(name);
        assert_eq!(home.snap(), before, "{name}");
    }
}

#[test]
fn t06_a_note_over_its_cap() {
    let home = Home::bare_begun("over-note");
    home.write("runs/R/applied", applied_text(T0));
    home.write("runs/R/note.json", padded(&note_text(home.run()), NOTE));
    let w = home.open_no_git();
    assert_eq!(w.note(home.run()).expect("at the cap"), Some(note()));
    home.write("runs/R/note.json", padded(&note_text(home.run()), NOTE + 1));
    let before = home.snap();
    let got = w.note(home.run());
    assert_unavailable("the note", got, &home.damaged("runs/R/note.json"));
    assert_eq!(home.snap(), before);
}

#[test]
fn t06_a_line_over_its_cap() {
    let rows = [
        ("ledger.jsonl", 2),
        ("runs/R/observations.jsonl", 2),
        ("runs/R/debates.jsonl", 2),
    ];
    for (name, number) in rows {
        let home = Home::bare_begun("over-line");
        let _ = std::fs::remove_file(home.file("ledger.snapshot.json"));
        let text = home.text(name);
        let (first, rest) = text.split_once('\n').expect("a line");
        let first = first.to_owned();
        let last = if rest.is_empty() {
            format!("{first}\n")
        } else {
            rest.to_owned()
        };
        let at_cap = format!("{first}\n{}\n{last}", padded(&first, LINE));
        home.write(name, at_cap);
        let w = home.open_no_git();
        assert_eq!(w.status(), Status::Ready, "{name}");
        let long = format!("{first}\n{}\n{last}", padded(&first, 300 * 1024));
        home.write(name, long);
        let before = home.snap();
        let w = home.open_no_git();
        assert_all_unavailable(name, &w, &home.damaged_line(name, number));
        w.seam.assert_still(name);
        assert_eq!(home.snap(), before, "{name}");
    }
}

#[test]
fn t06_a_huge_file_is_refused_by_its_size() {
    let home = Home::bare_begun("huge");
    let file = OpenOptions::new()
        .write(true)
        .open(home.file("runs/R/meta.json"));
    file.expect("meta.json")
        .set_len(200 * 1024 * 1024)
        .expect("200 MiB");
    let w = home.open_no_git();
    let want = Status::Unavailable {
        reason: home.damaged("runs/R/meta.json"),
    };
    assert_eq!(w.status(), want);
    assert_unavailable("recover", w.recover(), &home.damaged("runs/R/meta.json"));
}

#[test]
fn t72_the_snapshots_cap() {
    let home = Home::bare_seeded("cap-snapshot");
    let w = home.open_no_git();
    w.change(By::User, |_| vec![watermark(CH2, 1)])
        .expect("change");
    let state = w.read().expect("read");
    drop(w);
    let right = home.text("ledger.snapshot.json");

    home.write("ledger.snapshot.json", padded(&right, SNAPSHOT));
    let w = home.open_no_git();
    assert_eq!(w.read().expect("read"), state);
    let len = home.text("ledger.jsonl").len();
    let log = w.seam.take();
    assert!(
        log.contains(&format!("read ledger.jsonl @{len}")),
        "used: {log:?}"
    );

    home.write("ledger.snapshot.json", padded(&right, SNAPSHOT + 1));
    let w = home.open_no_git();
    let (read, lines) = log_lines(|| w.read().expect("read"));
    assert_eq!(read, state);
    assert_eq!(w.status(), Status::Ready);
    let log = w.seam.take();
    assert!(
        !log.contains(&format!("read ledger.jsonl @{len}")),
        "not used: {log:?}"
    );
    let rebuilt = lines
        .iter()
        .filter(|line| line.contains("snapshot"))
        .count();
    assert_eq!(rebuilt, 1, "{lines:?}");
    assert_eq!(w.recover().expect("recover"), Recovery::Nothing);
    w.change(By::User, |_| vec![watermark(CH2, 2)])
        .expect("change");
    drop(w);
    assert!(home.text("ledger.snapshot.json").len() < 10_000);
    home.assert_snapshot("the next apply");
}
