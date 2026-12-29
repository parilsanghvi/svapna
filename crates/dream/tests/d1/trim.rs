//! Trimming answers after 90 days and set-aside folders after 30 (T-D1-17, 18, 84).

use svapna_dream::{Recovery, Status, Trigger};
use svapna_store::RunId;

use crate::h::*;
use crate::lab::*;

const APPLIED: &str = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e01";
const DROPPED: &str = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e02";
const OPEN_RUN: &str = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e03";
const ENDED: &str = "2026-12-18T20:00:00.000Z";
const TRACES: [&str; 4] = [
    "debates.jsonl",
    "debates.jsonl.torn",
    "observations.jsonl",
    "observations.jsonl.torn",
];

/// An applied, a dropped and an open run of one day, each with every file it can have.
fn three_runs(label: &str) -> Home {
    let home = Home::bare_seeded(label);
    for id in [APPLIED, DROPPED, OPEN_RUN] {
        let run = RunId::parse(id).expect("a run id");
        let file = |name: &str, text: String| home.write(&format!("runs/{id}/{name}"), text);
        for name in TRACES {
            let torn = std::path::Path::new(name)
                .extension()
                .is_some_and(|e| e == "torn");
            file(
                name,
                if torn {
                    "torn at x\nhalf\n".to_owned()
                } else {
                    answer_line("o1", "o1")
                },
            );
        }
        file("note.json", note_text(&run));
        match id {
            DROPPED => file("meta.json", dropped_text(&run, ENDED, ENDED, "cancelled")),
            _ => file("meta.json", meta_text(&run, "schedule", ENDED)),
        }
        if id == APPLIED {
            file("applied", applied_text(ENDED));
        }
    }
    home
}

fn trace_paths(id: &str) -> Vec<String> {
    TRACES.map(|name| format!("runs\\{id}\\{name}")).into()
}

#[test]
fn t17_trim_at_89_and_90_days() {
    let home = three_runs("trim");
    let w = home.open_no_git();
    let applied = RunId::parse(APPLIED).expect("a run id");
    assert_eq!(w.runs().expect("runs").len(), 1);
    let before = home.snap();
    w.trim(time("2027-03-18T18:29:59Z")).expect("a");
    assert_eq!(home.snap(), before, "a: day 89");
    w.trim(time("2026-12-01T00:00:00Z")).expect("d");
    assert_eq!(home.snap(), before, "d: before it ended");

    w.trim(time("2027-03-18T18:30:00Z")).expect("b");
    let mut want = before.clone();
    for name in trace_paths(APPLIED).into_iter().chain(trace_paths(DROPPED)) {
        want.remove(&name)
            .unwrap_or_else(|| panic!("{name} was there"));
    }
    assert_eq!(home.snap(), want, "b: day 90");
    assert_eq!(w.note(&applied).expect("note"), Some(note()), "b");
    let runs = w.runs().expect("runs");
    assert_eq!((runs.len(), &runs[0].run), (1, &applied), "b");
    w.trim(time("2027-03-18T18:30:00Z")).expect("c");
    assert_eq!(home.snap(), want, "c: again");
    drop(w);
    assert_eq!(home.open_no_git().status(), Status::Ready);
}

#[test]
fn t17_e_a_locked_trace() {
    let home = three_runs("trim-locked");
    let w = home.open_no_git();
    let name = format!("runs/{DROPPED}/debates.jsonl");
    let locked = crate::tools::held_open(&home.file(&name));
    let day_90 = time("2027-03-18T18:30:00Z");
    assert_io("e", w.trim(day_90), &home.file(&name));
    assert!(home.has(&name), "e");
    drop(locked);
    w.trim(day_90).expect("e, again");
    for name in trace_paths(APPLIED).into_iter().chain(trace_paths(DROPPED)) {
        assert!(!home.d().join(&name).exists(), "{name}");
    }
    assert_eq!(
        home.run_files(&RunId::parse(OPEN_RUN).expect("id")).len(),
        6
    );
}

#[test]
fn t18_a_a_leftover_result() {
    let home = Home::bare_begun("trim-leftover");
    home.write("runs/R/applied", applied_text(T0));
    home.decide(true);
    let mut want = home.snap();
    let w = home.open_no_git();
    w.trim(time("2026-12-23T22:00:00Z")).expect("trim");
    let gone = format!("runs\\{}\\result.json", home.run());
    want.remove(&gone).expect("it was there");
    assert_eq!(home.snap(), want);
}

#[test]
fn t18_b_c_links_in_an_old_run() {
    for kind in ["hard link", "junction"] {
        let home = three_runs("trim-links");
        let day_90 = time("2027-03-18T18:30:00Z");
        let linked = if kind == "hard link" {
            let name = format!("runs/{APPLIED}/observations.jsonl");
            std::fs::remove_file(home.file(&name)).expect("the trace");
            let twin = home.lab.victim().join("observations.jsonl");
            put(&twin, answer_line("o1", "o1"));
            std::fs::hard_link(&twin, home.file(&name)).expect("a hard link");
            name
        } else {
            let name = format!("runs/{APPLIED}");
            move_to(&home.file(&name), &home.lab.victim().join("run"));
            junction(&home.file(&name), &home.lab.victim().join("run"));
            name
        };
        let victim = snap(&home.lab.victim());
        let w = home.open_no_git();
        assert_unavailable(kind, w.trim(day_90), &home.linked(&linked));
        assert_eq!(snap(&home.lab.victim()), victim, "{kind}: V");
        assert!(home.has(&linked), "{kind}");
    }
}

#[test]
fn t18_d_a_run_in_doubt_is_never_trimmed() {
    let home = Home::bare_begun("trim-doubt");
    home.decide(true);
    let before = home.snap();
    let w = home.open_no_git();
    w.trim(time("2027-04-01T22:00:00Z")).expect("trim");
    assert_eq!(home.snap(), before);
    assert_eq!(
        w.status(),
        Status::InDoubt {
            run: Some(home.run().clone())
        }
    );
}

const FIRST: &str = "dreams.broken-20261222T220000Z";

/// A home that was started fresh at T0, with a junction into V in what was set aside.
fn aside(label: &str) -> Home {
    let home = Home::seeded(label);
    home.write("ledger.jsonl", "{\"v\":1}\n");
    let w = home.open();
    let reason = home.damaged_line("ledger.jsonl", 1);
    w.start_fresh(&reason).expect("fresh");
    drop(w);
    let link = home.lab.home.join(FIRST).join("runs");
    junction(&link, &home.lab.victim());
    home
}

#[test]
fn t84_the_old_folder_goes_after_30_days() {
    let (day_29, day_30) = ("2027-01-21T18:29:59Z", "2027-01-21T18:30:00Z");
    let home = aside("aside-days");
    let first = home.lab.home.join(FIRST);
    let old = snap(&first);
    let victim = snap(&home.lab.victim());
    let w = home.open();
    for (row, at) in [("a", day_29), ("f", "2026-12-20T00:00:00Z")] {
        home.fc.set(at);
        w.trim(time(at)).expect(row);
        assert_eq!(snap(&first), old, "{row}");
    }
    drop(w);
    home.fc.set(day_29);
    let w = home.open();
    assert_eq!(w.recover().expect("b"), Recovery::Nothing);
    assert_eq!(snap(&first), old, "b: a restart on day 29");

    home.fc.set("2026-12-23T18:30:00Z");
    let ledger = home.text("ledger.jsonl");
    home.write("ledger.jsonl", "{\"v\":1}\n".to_owned() + &ledger);
    let reason = home.damaged_line("ledger.jsonl", 1);
    assert_unavailable("damaged again", w.recover(), &reason);
    w.start_fresh(&reason)
        .expect("a second fresh start, on 24 Dec");
    let second = home.lab.home.join("dreams.broken-20261223T183000Z");
    let (younger, new) = (snap(&second), home.snap());
    home.fc.set(day_30);
    w.trim(time(day_30)).expect("c, e");
    assert!(first.symlink_metadata().is_err(), "c, e: day 30");
    assert_eq!(snap(&second), younger, "e: the one from 24 Dec stays");
    assert_eq!(snap(&home.lab.victim()), victim, "c: V");
    assert_eq!(home.snap(), new, "the new files");
    assert_eq!(w.recover().expect("again"), Recovery::Nothing);
    assert_eq!(home.snap(), new, "no second `fresh` line");
}

#[test]
fn t84_d_a_restart_on_day_30() {
    let home = aside("aside-restart");
    let first = home.lab.home.join(FIRST);
    let (new, victim) = (home.snap(), snap(&home.lab.victim()));
    home.fc.set("2027-01-21T18:30:00Z");
    let w = home.open_no_git();
    assert_eq!(w.recover().expect("d"), Recovery::Nothing);
    assert!(first.symlink_metadata().is_err(), "d");
    assert_eq!(snap(&home.lab.victim()), victim, "d: V");
    assert_eq!(home.snap(), new, "d: the new files");
    drop(w);
    let w = home.open();
    assert!(!w.begin(Trigger::Now).expect("begin").resumed());
}
