//! One open run, what its folder means, its answers, and dropping it (T-D1-10, 11, 13, 14, 16, 19).

use std::sync::{Arc, Mutex};

use svapna_dream::{
    By, Committed, DreamError, EndReason, Fault, Recovery, Run, RunEnd, Seams, Status, Trace,
    Trigger,
};
use svapna_memory::{LiveRef, MemoryError, StateName};
use svapna_store::RunId;

use crate::h::*;
use crate::lab::*;
use crate::nodes::PA;

fn run_folders(home: &Home) -> usize {
    std::fs::read_dir(home.d().join("runs")).map_or(0, Iterator::count)
}

#[test]
fn t10_one_open_run_and_one_caller_at_a_time() {
    let home = Home::seeded("one-run");
    let w = home.open();
    let run = w.begin(Trigger::Schedule).expect("1");
    assert!(!run.resumed());
    let id = run.id().clone();
    let meta = meta_text(&id, "schedule", T0);
    let meta_file = format!("runs/{id}/meta.json");
    assert_eq!(home.text(&meta_file), meta);
    std::thread::scope(|s| {
        let other = s.spawn(|| w.begin(Trigger::Now).map(|_| ()));
        let got = other.join().expect("join");
        assert!(matches!(got, Err(DreamError::Busy)), "2: {got:?}");
    });
    assert_eq!(run_folders(&home), 1, "2");
    answers(&run);
    drop(run);
    home.fc.forward(std::time::Duration::from_secs(60));
    let run = w.begin(Trigger::Now).expect("3");
    assert_eq!((run.id(), run.resumed()), (&id, true), "3");
    assert_eq!(home.text(&meta_file), meta, "3");
    drop((run, w));
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("4");
    assert_eq!((run.id(), run.resumed()), (&id, true), "4");
    drop(run);

    let outside = home.lab.moved();
    w.reader.check_live(far()).expect("a look");
    let before = home.snap();
    match memory_error("5, held", w.begin(Trigger::Now)) {
        MemoryError::Held { live, last } => {
            assert_eq!(
                (live, last),
                (LiveRef::At(outside), Some(home.lab.mem.commit))
            );
        }
        other => panic!("5, held: {other:?}"),
    }
    assert_eq!(home.snap(), before, "5, held");
    w.put_back();
    drop(w);
    let w = home.open_no_git();
    let got = memory_error("5, unavailable", w.begin(Trigger::Now));
    assert!(matches!(got, MemoryError::Unavailable { .. }), "{got:?}");
    assert_eq!(home.snap(), before, "5, unavailable");
    drop(w);

    let w = home.open();
    let run = w.begin(Trigger::Now).expect("6");
    assert_paid("6", &run);
    run.commit(w.at(), |_| Ok(night(false))).expect("6");
    drop(run);
    let next = w.begin(Trigger::Now).expect("6");
    assert!(!next.resumed() && next.id().as_str() > id.as_str(), "6");
}

#[test]
fn t11_what_a_folder_means() {
    let rows: [(&str, &[&str], bool); 7] = [
        ("a", &["applied"], true),
        ("b", &["applied", "result.json"], true),
        ("c", &["dropped"], false),
        ("d", &["dropped", "result.json"], false),
        ("f", &["note.json"], false),
        ("g", &["empty"], false),
        ("g, a temporary file", &["temp"], false),
    ];
    for (row, has, applied) in rows {
        let home = Home::begun("folder");
        let run = home.run().clone();
        for name in has {
            match *name {
                "applied" => home.write("runs/R/applied", applied_text(T0)),
                "result.json" => home.write(
                    "runs/R/result.json",
                    result_text(&run, home.lab.mem.commit, false),
                ),
                "note.json" => home.write("runs/R/note.json", note_text(&run)),
                "dropped" => {
                    home.write("runs/R/meta.json", dropped_text(&run, T0, T0, "cancelled"));
                }
                _ => {
                    remove_folder(&home.file("runs/R"));
                    std::fs::create_dir(home.file("runs/R")).expect("the folder");
                    if *name == "temp" {
                        home.write("runs/R/meta.json.tmp.77.0a1b", "{\"v\":1");
                    }
                }
            }
        }
        let w = home.open();
        assert_eq!(w.status(), Status::Ready, "{row}");
        let runs = w.runs().expect("runs");
        assert_eq!(
            runs.iter()
                .any(|r| r.run == run && r.end == RunEnd::Applied),
            applied,
            "{row}"
        );
        assert_eq!(runs.len(), usize::from(applied), "{row}");
        assert_eq!(w.note(&run).expect("note"), None, "{row}: no note is shown");
        let open = w.begin(Trigger::Now).expect(row);
        assert_eq!(open.resumed(), row == "f", "{row}");
        assert_eq!(*open.id() == run, row == "f", "{row}");
        assert_eq!(home.files(), before_files(), "{row}: nothing was applied");
        assert_eq!(home.file("runs/R").exists(), !row.starts_with('g'), "{row}");
        if row == "f" {
            assert_paid(row, &open);
        }
    }
}

#[test]
fn t11_a_result_means_in_doubt() {
    for (row, meta) in [("e", true), ("h", false)] {
        let home = Home::begun("folder-doubt");
        home.decide(false);
        if !meta {
            std::fs::remove_file(home.file("runs/R/meta.json")).expect("meta.json");
        }
        let run = home.run().clone();
        let w = home.open_no_git();
        assert_eq!(
            w.status(),
            Status::InDoubt {
                run: Some(run.clone())
            },
            "{row}"
        );
        assert_eq!(w.runs().expect("runs").len(), 0, "{row}: not shown yet");
        assert_eq!(w.note(&run).expect("note"), None, "{row}");
        assert_eq!(home.files(), before_files(), "{row}");
        assert_eq!(w.recover().expect(row), Recovery::Applied { run }, "{row}");
        assert_eq!(home.files(), after_files(home.run(), T0), "{row}");
        assert_eq!(w.runs().expect("runs").len(), 1, "{row}");
    }
}

#[test]
fn t13_a_folder_that_cannot_be_read_is_never_deleted() {
    let home = Home::begun("unreadable");
    let keys: Vec<String> = (0..10).map(|n| format!("paid{n}")).collect();
    let lines: String = keys.iter().map(|key| answer_line(key, key)).collect();
    home.write("runs/R/observations.jsonl", lines);
    let whole = home.text("runs/R/meta.json");
    let other = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e01";
    let rows = [
        ("a", Some(whole[..whole.len() / 2].to_owned())),
        ("b", Some(String::new())),
        ("c", Some(whole.replacen("\"run\"", "\"ran\"", 1))),
        ("d", Some(whole.replace(home.run().as_str(), other))),
        ("e", None),
    ];
    for (row, text) in rows {
        match text {
            Some(text) => home.write("runs/R/meta.json", text),
            None => std::fs::remove_file(home.file("runs/R/meta.json")).expect("meta.json"),
        }
        let before = home.snap();
        let w = home.open_no_git();
        assert_all_unavailable(row, &w, &home.damaged("runs/R/meta.json"));
        w.seam.assert_still(row);
        assert_eq!(home.snap(), before, "{row}");
        drop(w);
        home.write("runs/R/meta.json", &whole);
        let w = home.open();
        let run = w.begin(Trigger::Now).expect(row);
        assert_eq!(run.id(), home.run(), "{row}");
        for key in &keys {
            let stored = run.stored(Trace::Observations, key).expect("stored");
            assert_eq!(stored, Some(answer(key)), "{row}");
        }
    }
}

#[test]
fn t13_f_other_names_are_ignored_and_left() {
    let home = Home::begun("other-names");
    home.write("runs/notes/x.txt", "someone else's");
    home.write("runs/x.txt", "someone else's");
    home.write(&format!("runs/{PA}/x.txt"), "a UUID, but no run's");
    let before = home.snap();
    let w = home.open();
    assert_eq!(w.recover().expect("recover"), Recovery::Nothing);
    let run = w.begin(Trigger::Now).expect("begin");
    assert_eq!(run.id(), home.run());
    assert_eq!(home.snap(), before);
}

#[test]
fn t14_answers_and_their_keys() {
    let home = Home::seeded("answers");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let store = |trace, key: &str, text: &str| {
        run.append(trace, key, &[chat(CH1)], answer(text))
            .expect("append");
    };
    store(Trace::Observations, "o1", "first");
    store(Trace::Observations, "o2", "o2");
    store(Trace::Debates, "o1", "of the debate");
    store(Trace::Observations, "o1", "second");
    let assert_all = |what: &str, run: &Run| {
        let stored = |trace, key| run.stored(trace, key).expect("stored");
        assert_eq!(
            stored(Trace::Observations, "o1"),
            Some(answer("first")),
            "{what}"
        );
        assert_eq!(
            stored(Trace::Observations, "o2"),
            Some(answer("o2")),
            "{what}"
        );
        assert_eq!(
            stored(Trace::Debates, "o1"),
            Some(answer("of the debate")),
            "{what}"
        );
        assert_eq!(stored(Trace::Debates, "o2"), None, "{what}");
        assert_eq!(stored(Trace::Observations, "o3"), None, "{what}");
    };
    assert_all("at once", &run);
    for (what, key) in [
        ("empty", ""),
        ("a space", "o 1"),
        ("long", &*"k".repeat(201)),
    ] {
        let got = run.append(Trace::Debates, key, &[], answer("x"));
        assert!(
            matches!(got, Err(DreamError::InvalidChange { .. })),
            "{what}: {got:?}"
        );
    }
    for name in ["v", "key", "chats"] {
        let fields = object(serde_json::json!({ name: 1 }));
        let got = run.append(Trace::Debates, "k", &[], fields);
        assert!(
            matches!(got, Err(DreamError::InvalidChange { .. })),
            "{name}: {got:?}"
        );
    }
    let id = run.id().clone();
    drop(run);
    drop(w);
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    assert_all("after a restart", &run);
    let lines =
        answer_line("o1", "first") + &answer_line("o2", "o2") + &answer_line("o1", "second");
    let name = format!("runs/{id}/observations.jsonl");
    assert_eq!(home.text(&name), lines);
}

#[test]
fn t14_a_bad_line_in_the_middle() {
    let good = answer_line("o1", "o1");
    let rows = [
        ("broken", "{\"v\":1,\"key\":\n".to_owned()),
        ("blank", "\n".to_owned()),
        ("no key", good.replace("\"key\"", "\"kay\"")),
        ("no chats", good.replace("\"chats\"", "\"cats\"")),
    ];
    for (what, bad) in rows {
        let home = Home::begun("bad-answer");
        let name = "runs/R/observations.jsonl";
        let text = format!("{good}{bad}{}", answer_line("o2", "o2"));
        let w = home.open();
        let run = w.begin(Trigger::Now).expect("begin");
        home.write(name, &text);
        assert_unavailable(
            what,
            run.stored(Trace::Observations, "o2"),
            &home.damaged_line(name, 2),
        );
        let more = run.append(Trace::Observations, "o3", &[], answer("o3"));
        assert_unavailable(what, more, &home.damaged_line(name, 2));
        assert_eq!(home.text(name), text, "{what}");
        assert!(!home.has("runs/R/observations.jsonl.torn"), "{what}");
    }
}

#[test]
fn t16_dropping_a_run() {
    let home = Home::begun("drop");
    for (row, why, word) in [
        ("a", EndReason::Cancelled, "cancelled"),
        ("b, after a restart", EndReason::Empty, "empty"),
    ] {
        let w = home.open();
        let run = w.begin(Trigger::Now).expect("begin");
        let id = run.id().clone();
        let at = home.run_files(&id)["meta.json"].clone();
        run.append(Trace::Debates, "more", &[], answer("more"))
            .expect("append");
        let mut want = home.run_files(&id);
        home.fc.forward(std::time::Duration::from_secs(5));
        run.drop_run(why).expect(row);
        let ended = format!(
            "\"ended\":{{\"at\":\"{}\",\"why\":\"{word}\"}}",
            home.fc.text()
        );
        want.insert("meta.json".to_owned(), at.replace("\"ended\":null", &ended));
        assert_eq!(home.run_files(&id), want, "{row}");
        let before = home.snap();
        assert_ended(
            &format!("{row}, e: twice"),
            run.drop_run(EndReason::Cancelled),
        );
        assert_eq!(home.snap(), before, "{row}, e");
        drop(run);
        let next = w.begin(Trigger::Now).expect("begin");
        assert!(!next.resumed() && *next.id() != id, "{row}");
        assert_eq!(home.files(), before_files(), "{row}");
    }
}

#[test]
fn t16_d_f_an_applied_run_and_a_locked_file() {
    let home = Home::begun("drop-locked");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    w.seam.fault("rename runs/R/meta.json", || {
        Fault::Refuse(std::io::Error::from_raw_os_error(32))
    });
    let before = home.snap();
    assert_io(
        "f",
        run.drop_run(EndReason::Cancelled),
        &home.file("runs/R/meta.json"),
    );
    assert_eq!(home.snap(), before, "f");
    w.seam.calm();
    assert_paid("f: still open", &run);
    run.commit(w.at(), |_| Ok(night(false))).expect("commit");
    let before = home.snap();
    assert_ended("d", run.drop_run(EndReason::Cancelled));
    assert_eq!(home.snap(), before, "d");
}

#[test]
fn t19_a_clock_that_goes_back() {
    let home = Home::begun("back");
    let w = home.open();
    let (run, done) = w.commit_night(false);
    assert_eq!(done.expect("commit"), Committed::Applied);
    drop(run);
    let old = home.snap();
    let back = "2026-12-19T22:00:00.000Z";
    home.fc.set(back);
    let run = w.begin(Trigger::Now).expect("begin");
    let id = run.id().clone();
    assert_ne!(&id, home.run());
    let late = watermark(CH1, 20);
    run.commit(w.at(), |_| Ok(only(vec![late])))
        .expect("commit");
    let state = w.read().expect("read");
    assert_eq!(state.ledger.watermarks[&chat(CH1)], 25);
    assert_eq!(home.run_files(&id)["applied"], applied_text(back));
    let now = home.snap();
    let own = |name: &&String| name.starts_with("runs\\") && !name.contains(id.as_str());
    for (name, was) in old.iter().filter(|(name, _)| own(name)) {
        assert_eq!(&now[name], was, "{name}");
    }
}

#[test]
fn t19_a_run_id_in_use_is_drawn_again() {
    let home = Home::begun("same-id");
    let taken = home.run().clone();
    let fresh = RunId::parse("019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e01").expect("an id");
    let drawn = Arc::new(Mutex::new(vec![
        fresh.clone(),
        taken.clone(),
        taken.clone(),
    ]));
    let w = home.starting_with(
        |o| o,
        |seams| Seams {
            run_id: Some(Arc::new(move |_| {
                Ok(drawn.lock().expect("ids").pop().expect("an id"))
            })),
            ..seams
        },
    );
    let run = w.begin(Trigger::Now).expect("begin");
    run.drop_run(EndReason::Cancelled).expect("drop");
    drop(run);
    let before = home.run_files(&taken);
    let run = w.begin(Trigger::Now).expect("begin");
    assert_eq!((run.id(), run.resumed()), (&fresh, false));
    assert_eq!(home.run_files(&taken), before);
    assert_eq!(w.mem.status().state, StateName::Ok);
    w.change(By::User, |_| Vec::new()).expect("nothing");
}
