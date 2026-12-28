//! Starting dream state fresh (T-D1-75 to 79).

use std::path::PathBuf;

use svapna_dream::{By, DreamError, Reason, Recovery, Spent, Status, Trigger, Wait};
use svapna_memory::{CommitId, MemoryError, StateName};
use svapna_store::RunId;

use crate::cut::Told;
use crate::h::*;
use crate::lab::*;
use crate::nodes::PA;
use crate::tools::held_open;

const AT_T0: &str = "20261222T220000Z";
const APPLIED: &str = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e01";

/// OLD but for the damage: SEED, an applied run, and an open run with two answers.
fn whole(label: &str) -> Home {
    let home = Home::begun(label);
    let run = RunId::parse(APPLIED).expect("a run id");
    let file = |name: &str, text: String| home.write(&format!("runs/{APPLIED}/{name}"), text);
    file(
        "meta.json",
        meta_text(&run, "schedule", "2026-12-20T22:00:00.000Z"),
    );
    file("note.json", note_text(&run));
    file("applied", applied_text("2026-12-20T22:30:00.000Z"));
    home
}

/// Makes line 2 of SEED's ledger an object without a key, as long as the line was; a last line that isn't JSON would only be torn.
fn break_line_2(home: &Home) -> Reason {
    let text = home.text("ledger.jsonl");
    let (first, second) = text.split_once('\n').expect("a line");
    let width = second.len() - 1;
    let broken = format!("{first}\n{:width$}\n", "{\"v\":1}");
    assert_eq!(broken.len(), text.len(), "no line is lost");
    home.write("ledger.jsonl", broken);
    home.damaged_line("ledger.jsonl", 2)
}

fn old(label: &str) -> (Home, Reason) {
    let home = whole(label);
    let reason = break_line_2(&home);
    (home, reason)
}

/// Every set-aside folder in the home, by name.
fn asides(home: &Home) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(&home.lab.home).expect("home");
    let mut found: Vec<PathBuf> = entries
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| {
            let name = path.file_name().expect("a name").to_string_lossy();
            name.starts_with("dreams.broken-")
        })
        .collect();
    found.sort();
    found
}

/// The one line a fresh start writes.
fn fresh_line(time: &str, at: &str, day: &str, base: CommitId) -> String {
    let event = format!("{{\"kind\":\"fresh\",\"day\":\"{day}\",\"base\":\"{base}\"}}");
    line(&format!("fresh:{time}"), at, "user", &event)
}

fn line_at_t0(base: CommitId) -> String {
    fresh_line(AT_T0, T0, TODAY, base)
}

/// Everything in svapna home but dream state and what was set aside.
fn others(home: &Home) -> Snapped {
    let mut all = home.snap_home();
    all.retain(|name, _| !name.starts_with("dreams"));
    all
}

/// Fails unless dream state is empty but for this fresh start.
fn assert_empty(what: &str, w: &World, at: &str, day_: &str, base: CommitId) {
    assert_eq!(w.status(), Status::Ready, "{what}");
    let state = w.read().unwrap_or_else(|e| panic!("{what}: {e}"));
    assert!(
        state.ledger.nodes.is_empty(),
        "{what}: {:?}",
        state.ledger.nodes
    );
    assert!(state.ledger.watermarks.is_empty(), "{what}");
    assert!(
        state.candidates.is_empty() && state.pending.is_empty(),
        "{what}"
    );
    let fresh = state
        .ledger
        .fresh
        .as_ref()
        .unwrap_or_else(|| panic!("{what}: no fresh start"));
    assert_eq!(
        (fresh.at.as_str(), &fresh.day, fresh.base),
        (at, &day(day_), base),
        "{what}"
    );
    assert!(w.runs().expect(what).is_empty(), "{what}");
}

fn assert_not_allowed(what: &str, got: &Result<(), DreamError>) {
    assert!(
        matches!(got, Err(DreamError::NotAllowed)),
        "{what}: {got:?}"
    );
}

#[test]
fn t75_from_damaged_files_and_a_newer_format() {
    for row in ["a", "b", "c", "d", "e", "f"] {
        let home = whole("fresh");
        for (name, text) in [
            ("settings.json", "{\"theme\":\"dark\"}"),
            ("dream-consent.json", "{\"v\":1,\"yes\":true}"),
            ("projects\\some\\chats\\a.jsonl", "{\"v\":1}\n"),
            ("memory.broken-20261201T000000Z\\HEAD", "x"),
        ] {
            put(&home.lab.home.join(name), text);
        }
        if row == "f" {
            home.cut(&["night-m"], "memory LastRecorded");
        }
        let v2 = |name: &str| {
            let text = home.text(name);
            home.write(name, text.replacen("\"v\":1", "\"v\":2", 1));
            home.newer(name)
        };
        let reason = match row {
            "a" => break_line_2(&home),
            "b" => {
                home.write("candidates/PA.json", "not json");
                home.damaged("candidates/PA.json")
            }
            "c" => v2("candidates/PA.json"),
            "d" => v2("ledger.snapshot.json"),
            "e" => {
                let text = home.text("runs/R/meta.json");
                home.write("runs/R/meta.json", &text[..text.len() / 2]);
                home.damaged("runs/R/meta.json")
            }
            _ => {
                home.write("pending/user.json", "not json");
                home.damaged("pending/user.json")
            }
        };
        let w = home.open();
        assert_eq!(
            w.status(),
            Status::Unavailable {
                reason: reason.clone()
            },
            "{row}"
        );
        let base = w.at();
        let (before, beside) = (home.snap(), others(&home));
        w.seam.take();
        w.start_fresh(&reason)
            .unwrap_or_else(|e| panic!("{row}: {e}"));

        let aside = home.lab.home.join(format!("dreams.broken-{AT_T0}"));
        assert_eq!(asides(&home), std::slice::from_ref(&aside), "{row}");
        assert_eq!(snap(&aside), before, "{row}: what was set aside");
        assert_eq!(others(&home), beside, "{row}: everything else in the home");
        assert_eq!(home.text("ledger.jsonl"), line_at_t0(base), "{row}");
        let log = plain(&w.seam.changes());
        let at = |what: &str| log.iter().position(|line| line == what);
        let renamed = at(&format!("aside ~dreams.broken-{AT_T0}"));
        assert!(
            renamed.is_some() && renamed < at("append ledger.jsonl"),
            "{row}: {log:?}"
        );
        assert_empty(row, &w, T0, TODAY, base);
        assert_eq!(
            w.spent(&day("2026-12-22")).expect(row),
            Spent::Full,
            "{row}: this night"
        );
        assert_eq!(
            w.spent(&day(TODAY)).expect(row),
            Spent::Tokens(0),
            "{row}: the next"
        );
        let run = w.begin(Trigger::Now).expect(row);
        assert!(!run.resumed(), "{row}");
        drop((run, w));

        let w = home.open();
        assert_eq!(
            w.recover().expect(row),
            Recovery::Nothing,
            "{row}: a restart"
        );
        assert_empty(&format!("{row}, a restart"), &w, T0, TODAY, base);
        assert_eq!(
            home.text("ledger.jsonl"),
            line_at_t0(base),
            "{row}: a restart"
        );
        assert_eq!(home.lab.live(), base, "{row}: memory");
        assert_eq!(snap(&aside), before, "{row}: a restart");
    }
}

/// Fails unless the call is refused so and changes nothing.
fn assert_refused(what: &str, home: &Home, w: &World, seen: &Reason) -> DreamError {
    let (before, victim) = (home.snap_home(), snap(&home.lab.victim()));
    let status = w.status();
    let got = w.start_fresh(seen).expect_err(what);
    assert_eq!(home.snap_home(), before, "{what}: H");
    assert_eq!(snap(&home.lab.victim()), victim, "{what}: V");
    assert_eq!(asides(home), Vec::<PathBuf>::new(), "{what}");
    assert_eq!(w.status(), status, "{what}: status");
    got
}

#[test]
fn t76_a_b_c_not_from_other_states() {
    let (home, reason) = old("fresh-ready");
    let w = home.open();
    assert_unavailable("a", w.recover(), &reason);
    home.write("ledger.jsonl", seed_lines());
    assert_eq!(w.recover().expect("a"), Recovery::Nothing);
    assert_eq!(w.status(), Status::Ready, "a");
    assert_not_allowed("a", &Err(assert_refused("a", &home, &w, &reason)));

    let home = whole("fresh-doubt");
    home.decide(true);
    home.lab.moved();
    home.lab.set_live(home.lab.mem.commit);
    let w = home.open();
    let in_doubt = Status::InDoubt {
        run: Some(home.run().clone()),
    };
    assert_eq!(
        (w.mem.status().state, w.status()),
        (StateName::Ok, in_doubt),
        "b"
    );
    for seen in [
        reason,
        home.damaged("runs/R/result.json"),
        home.newer("ledger.jsonl"),
    ] {
        assert_not_allowed("b", &Err(assert_refused("b", &home, &w, &seen)));
    }

    let home = whole("fresh-linked");
    let moved = home.lab.victim().join("candidates");
    move_to(&home.file("candidates"), &moved);
    junction(&home.file("candidates"), &moved);
    let w = home.open();
    let linked = home.linked("candidates");
    assert_eq!(
        w.status(),
        Status::Unavailable {
            reason: linked.clone()
        },
        "c"
    );
    assert_not_allowed("c", &Err(assert_refused("c", &home, &w, &linked)));
}

#[test]
fn t76_d_e_not_for_another_reason() {
    for row in ["d", "e"] {
        let home = whole("fresh-other");
        let name = "candidates/PA.json";
        let text = if row == "d" {
            "not json"
        } else {
            "{\"v\":2,\"items\":{}}"
        };
        home.write(name, text);
        let (seen, other) = match row {
            "d" => (home.damaged(name), home.newer(name)),
            _ => (home.newer(name), home.damaged(name)),
        };
        let w = home.open();
        assert_eq!(
            w.status(),
            Status::Unavailable {
                reason: seen.clone()
            },
            "{row}"
        );
        assert_not_allowed(row, &Err(assert_refused(row, &home, &w, &other)));
        w.start_fresh(&seen)
            .unwrap_or_else(|e| panic!("{row}: {e}"));
        assert_empty(row, &w, T0, TODAY, w.at());
    }
}

#[test]
fn t76_f_g_not_without_memory() {
    for accept in [true, false] {
        let what = format!("f, accept: {accept}");
        let (home, reason) = old("fresh-held");
        home.lab.moved();
        let w = home.open();
        let got = memory_error(
            &what,
            Err::<(), _>(assert_refused(&what, &home, &w, &reason)),
        );
        assert!(matches!(got, MemoryError::Held { .. }), "{what}: {got:?}");
        if accept {
            w.accept();
        } else {
            w.put_back();
        }
        let base = w.at();
        assert_eq!(base == home.lab.mem.commit, !accept, "{what}");
        w.start_fresh(&reason)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(home.text("ledger.jsonl"), line_at_t0(base), "{what}");
    }
    let (home, reason) = old("fresh-no-memory");
    let w = home.open_no_git();
    let got = memory_error("g", Err::<(), _>(assert_refused("g", &home, &w, &reason)));
    assert!(matches!(got, MemoryError::Unavailable { .. }), "g: {got:?}");
    assert_eq!(w.mem.recheck(Some(real_git())).state, StateName::Ok);
    w.start_fresh(&reason).expect("g, with git");
    assert_empty("g", &w, T0, TODAY, home.lab.mem.commit);
}

#[test]
fn t76_h_i_a_held_run_and_a_repair_by_hand() {
    let home = whole("fresh-busy");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let reason = break_line_2(&home);
    assert_unavailable("h", w.recover(), &reason);
    let got = assert_refused("h", &home, &w, &reason);
    assert!(matches!(got, DreamError::Busy), "h: {got:?}");
    drop(run);
    w.start_fresh(&reason).expect("h, released");
    assert_empty("h", &w, T0, TODAY, w.at());

    let (home, reason) = old("fresh-repaired");
    let w = home.open();
    assert_eq!(
        w.status(),
        Status::Unavailable {
            reason: reason.clone()
        },
        "i"
    );
    home.write("ledger.jsonl", seed_lines());
    let before = home.snap_home();
    assert_not_allowed("i", &w.start_fresh(&reason));
    assert_eq!(home.snap_home(), before, "i");
    assert_eq!(w.status(), Status::Ready, "i");
    assert_eq!(home.files(), before_files(), "i");
    let state = w.read().expect("i");
    assert_eq!(state.ledger.nodes[&node_id(K3)].score, Some(50_000), "i");
    let run = w.begin(Trigger::Now).expect("i");
    assert!(run.resumed(), "i");
    assert_paid("i", &run);
}

#[test]
fn t77_the_rename_fails() {
    for row in ["a", "b"] {
        let (home, reason) = old("fresh-refused");
        let w = home.open();
        let before = home.snap_home();
        let held = (row == "b").then(|| held_open(&home.file("ledger.jsonl")));
        if row == "a" {
            w.seam.refuse("rename ~dreams.broken-");
        }
        let got = w.start_fresh(&reason);
        assert!(matches!(got, Err(DreamError::Io { .. })), "{row}: {got:?}");
        assert_eq!(home.snap_home(), before, "{row}");
        assert_eq!(
            w.status(),
            Status::Unavailable {
                reason: reason.clone()
            },
            "{row}"
        );
        drop(held);
        w.seam.calm();
        w.start_fresh(&reason)
            .unwrap_or_else(|e| panic!("{row}: {e}"));
        assert_eq!(asides(&home).len(), 1, "{row}");
        assert_empty(row, &w, T0, TODAY, w.at());
    }
}

const NEXT_DAY: &str = "2026-12-23T22:00:00.000Z";

/// Recovers twice and adds one event, on a home whose fresh start has no line yet.
fn assert_line_written(what: &str, home: &Home, w: &World, old: &Snapped, base: CommitId) {
    let aside = home.lab.home.join(format!("dreams.broken-{AT_T0}"));
    let (found, lines) = log_lines(|| w.recover());
    found.unwrap_or_else(|e| panic!("{what}: {e}"));
    let said = lines
        .iter()
        .filter(|line| line.contains("was started fresh"))
        .count();
    assert_eq!(said, 1, "{what}: {lines:?}");
    let log = plain(&w.seam.changes());
    let first = log
        .iter()
        .find(|line| !line.starts_with("mkdir") && !line.starts_with("made"));
    let first = first.map(String::as_str);
    assert_eq!(first, Some("append ledger.jsonl"), "{what}: {log:?}");
    assert_eq!(home.text("ledger.jsonl"), line_at_t0(base), "{what}");
    assert_empty(what, w, T0, TODAY, base);
    let after = home.snap();
    assert_eq!(w.recover().expect(what), Recovery::Nothing, "{what}: twice");
    assert_eq!(home.snap(), after, "{what}: twice");
    w.seam.assert_still(what);
    w.change(By::User, |_| vec![watermark(CH2, 1)]).expect(what);
    let mark = format!("{{\"kind\":\"watermark\",\"chat\":\"{CH2}\",\"seq\":1}}");
    let added = line(
        &format!("watermark:{CH2}:1"),
        &home.fc.text(),
        "user",
        &mark,
    );
    assert_eq!(
        home.text("ledger.jsonl"),
        line_at_t0(base) + &added,
        "{what}"
    );
    assert_eq!(asides(home), std::slice::from_ref(&aside), "{what}");
    assert_eq!(snap(&aside), *old, "{what}: what was set aside");
}

#[test]
fn t78_a_cut_between_the_rename_and_the_line() {
    for (row, at) in [
        ("a", "aside ~dreams.broken-"),
        ("b", "part ledger.jsonl"),
        ("c", "appended ledger.jsonl"),
    ] {
        let (home, _) = old("fresh-cut");
        let before = home.snap();
        let keep = [("append ledger.jsonl", 40)];
        let keep = if row == "b" { &keep[..] } else { &[] };
        home.cut_as(&Told {
            acts: &["fresh"],
            at,
            nth: 1,
            keep,
            report: &[],
        });
        home.fc.set(NEXT_DAY);
        let w = home.open();
        if row == "c" {
            assert_eq!(w.recover().expect(row), Recovery::Nothing, "{row}");
            assert_eq!(home.text("ledger.jsonl"), line_at_t0(w.at()), "{row}");
            assert_empty(row, &w, T0, TODAY, w.at());
            let aside = home.lab.home.join(format!("dreams.broken-{AT_T0}"));
            assert_eq!(snap(&aside), before, "{row}");
            continue;
        }
        assert_eq!(w.status(), Status::InDoubt { run: None }, "{row}");
        w.seam.take();
        assert_line_written(row, &home, &w, &before, home.lab.mem.commit);
    }
}

#[test]
fn t78_d_the_line_is_refused() {
    let (home, reason) = old("fresh-line-refused");
    let before = home.snap();
    let w = home.open();
    w.seam.refuse("append ledger.jsonl");
    assert_unapplied("d", w.start_fresh(&reason), None);
    assert_eq!(w.status(), Status::InDoubt { run: None }, "d");
    assert_unapplied("d", w.change(By::User, |_| panic!("`f` was called")), None);
    assert_unapplied("d", w.begin(Trigger::Now), None);
    assert_not_allowed("d", &w.start_fresh(&reason));
    w.seam.calm();
    w.seam.take();
    home.fc.set(NEXT_DAY);
    assert_line_written("d", &home, &w, &before, home.lab.mem.commit);
}

#[test]
fn t78_e_f_the_line_waits_for_memory() {
    for row in ["e, accepted", "e, reverted", "f"] {
        let (home, _) = old("fresh-waits");
        let before = home.snap();
        home.cut(&["fresh"], "aside ~dreams.broken-");
        home.fc.set(NEXT_DAY);
        let w = if row == "f" {
            home.open_no_git()
        } else {
            home.lab.moved();
            home.open()
        };
        let why = if row == "f" {
            Wait::MemoryUnavailable
        } else {
            Wait::MemoryHeld
        };
        let all = home.snap_home();
        for _ in 0..3 {
            assert_eq!(
                w.recover().expect(row),
                Recovery::Waiting { run: None, why },
                "{row}"
            );
            assert_eq!(w.status(), Status::InDoubt { run: None }, "{row}");
        }
        assert_eq!(home.snap_home(), all, "{row}: nothing is written");
        match row {
            "e, accepted" => drop(w.accept()),
            "e, reverted" => w.put_back(),
            _ => assert_eq!(w.mem.recheck(Some(real_git())).state, StateName::Ok),
        }
        w.seam.take();
        assert_line_written(row, &home, &w, &before, w.at());
    }
}

#[test]
fn t79_twice_in_a_row() {
    let (home, reason) = old("fresh-twice");
    let w = home.open();
    w.start_fresh(&reason).expect("1");
    let first = home.lab.home.join(format!("dreams.broken-{AT_T0}"));
    let old = snap(&first);
    let before = home.snap_home();
    assert_not_allowed("2", &w.start_fresh(&reason));
    assert_eq!(home.snap_home(), before, "2");
    let b0 = w.at();
    let b1 = w.user_edit("the user's own");
    let broken = line_at_t0(b0) + "{\"v\":1}\n";
    home.write("ledger.jsonl", &broken);
    let reason = home.damaged_line("ledger.jsonl", 2);
    drop(w);
    let (cut, same) = (home.twin("fresh-twice-cut"), home.twin("fresh-twice-same"));

    for (row, home) in [("3", &home), ("4", &cut), ("5", &same)] {
        let (time, at, name) = if row == "5" {
            (AT_T0, T0, format!("dreams.broken-{AT_T0}-2"))
        } else {
            let (time, at) = ("20261222T230000Z", "2026-12-22T23:00:00.000Z");
            home.fc.set(at);
            (time, at, format!("dreams.broken-{time}"))
        };
        if row == "4" {
            home.cut(&["fresh"], "aside ~dreams.broken-");
            home.fc.set(NEXT_DAY);
        }
        let w = home.open();
        match row {
            "3" => w.start_fresh(&reason).expect(row),
            "4" => drop(w.recover().expect(row)),
            _ => w
                .start_fresh(&home.damaged_line("ledger.jsonl", 2))
                .expect(row),
        }
        let first = home.lab.home.join(format!("dreams.broken-{AT_T0}"));
        let second = home.lab.home.join(name);
        assert_eq!(asides(home), [first.clone(), second.clone()], "{row}");
        assert_eq!(snap(&first), old, "{row}: the first is unchanged");
        let moved = std::fs::read_to_string(second.join("ledger.jsonl")).expect(row);
        assert_eq!(moved, broken, "{row}: the second holds step 1's ledger");
        assert_eq!(
            home.text("ledger.jsonl"),
            fresh_line(time, at, TODAY, b1),
            "{row}"
        );
        assert_empty(row, &w, at, TODAY, b1);
        drop(w);
        let before = home.snap_home();
        let w = home.open();
        assert_eq!(
            w.recover().expect(row),
            Recovery::Nothing,
            "{row}: a restart"
        );
        assert_eq!(home.snap_home(), before, "{row}: a restart adds nothing");
    }
    assert!(first.join("candidates").join(format!("{PA}.json")).exists());
}
