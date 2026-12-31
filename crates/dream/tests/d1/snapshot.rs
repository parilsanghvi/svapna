//! The snapshot: always the whole ledger's state, rebuilt when it doesn't fit, and never needed (T-D1-25 to 27, 87 to 89).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Once};

use serde_json::Value;
use svapna_dream::{
    Bench, BenchState, Blame, By, Change, Committed, DreamState, Event, FailedPart, LedgerState,
    MAX_SCORE, Recovery, SkippedPart, Source, State, Status, Strike, Trigger,
};
use svapna_memory::Date;
use svapna_store::Clock;

use crate::capped::{SNAPSHOT as CAP, padded};
use crate::h::*;
use crate::lab::*;
use crate::ledger::{cause, not_working, part_failed, part_skipped, source_of_no_task};
use crate::quiet::Draw;

const SNAPSHOT: &str = "ledger.snapshot.json";

/// The ledger's rules once more, written for this test alone.
#[derive(Default)]
struct Model {
    keys: BTreeSet<String>,
    state: LedgerState,
}

fn newest(old: &mut Option<Date>, day: Date) {
    if old.as_ref().is_none_or(|old| *old < day) {
        *old = Some(day);
    }
}

impl Model {
    fn add(&mut self, key: &str, event: &Event) {
        if !self.keys.insert(key.to_owned()) {
            return;
        }
        let state = &mut self.state;
        match event.clone() {
            Event::Watermark { chat, seq } => {
                let old = state.watermarks.get(&chat).copied().unwrap_or(0);
                if state.failed.get(&chat).is_some_and(|part| part.from <= seq) {
                    state.failed.remove(&chat);
                }
                state
                    .watermarks
                    .insert(chat, if seq > old { seq } else { old });
            }
            Event::ScoreSet { node, value, day } => {
                // Only a run sets a score, and this test's clock stands still.
                state.began = Some(T0.to_owned());
                let node = state.nodes.entry(node).or_default();
                node.score = Some(value);
                newest(&mut node.scored, day);
            }
            Event::Score { node, delta, day } => {
                let node = state.nodes.entry(node).or_default();
                let sum = i128::from(node.score.expect("a score")) + i128::from(delta);
                let sum = sum.max(0).min(i128::from(MAX_SCORE));
                node.score = Some(u32::try_from(sum).expect("within its bounds"));
                newest(&mut node.scored, day);
            }
            Event::Bench {
                node,
                state: bench,
                since,
                from,
                until,
            } => {
                let node = state.nodes.entry(node).or_default();
                newest(&mut node.benched, since.clone());
                let on = Bench {
                    state: bench,
                    since,
                    from,
                    until,
                };
                node.bench = Some(on).filter(|on| on.state != BenchState::None);
            }
            Event::Strike { node, task, day } => {
                state
                    .nodes
                    .entry(node)
                    .or_default()
                    .strikes
                    .push(Strike { task, day });
            }
            Event::Source {
                node,
                chat,
                task,
                message,
                day,
                origin,
            } => {
                let source = Source {
                    chat,
                    task,
                    message,
                    day,
                    origin,
                };
                state.nodes.entry(node).or_default().sources.push(source);
            }
            Event::PartFailed {
                chat,
                from,
                to,
                day,
            } => {
                let known = state.failed.remove(&chat);
                let known =
                    known.filter(|part| (part.from, part.to.is_none()) == (from, to.is_none()));
                let mut nights = known.map_or_default(|part| part.nights);
                nights.0.insert(day);
                state.failed.insert(chat, FailedPart { from, to, nights });
            }
            Event::PartSkipped { chat, from, to } => {
                state.failed.remove(&chat);
                let parts = state.skipped.entry(chat).or_default();
                parts.push(SkippedPart { from, to });
            }
            Event::Cause { task, cause, node } => {
                state.causes.insert(task, Blame { cause, node });
            }
            Event::NotWorking { node, task } => {
                let node = state.nodes.entry(node).or_default();
                node.not_working.insert(task);
            }
            _ => unreachable!("not drawn"),
        }
    }
}

fn random_event(draw: &mut Draw, model: &Model, scored: &mut BTreeSet<String>, n: u64) -> Change {
    let nodes = [K3, P8, NEW, C1, C2];
    let node = draw.of(&nodes);
    // One key in four is an old one, whose event must not count again.
    let key = if draw.below(4) == 0 {
        draw.below(n + 1)
    } else {
        n
    };
    let key = format!("n{key}");
    let known = |change: &Change| match change {
        Change::Event { key, .. } => model.keys.contains(key),
        _ => false,
    };
    let delta = i64::try_from(draw.below(400_000)).expect("small") - 200_000;
    let wanted = score(&key, node, delta);
    match draw.below(12) {
        0 => watermark(draw.of(&[CH1, CH2, CH3]), draw.below(60)),
        1 => {
            let states = [
                BenchState::None,
                BenchState::Probation,
                BenchState::Deletion,
                BenchState::Stale,
                BenchState::Regression,
            ];
            bench(
                &key,
                node,
                draw.of(&states),
                draw.of(&[None, Some("2027-01-02")]),
            )
        }
        2 => strike(node, draw.of(&[TK1, TK2])),
        3 => source(node, draw.of(&[CH1, CH2]), TK1, draw.below(30)),
        6 => part_failed(
            draw.of(&[CH1, CH2]),
            draw.of(&[1, 11, 21]),
            draw.of(&[None, Some(40)]),
            draw.of(&["2026-12-22", "2026-12-23", "2026-12-24"]),
        ),
        7 => part_skipped(
            draw.of(&[CH1, CH2]),
            draw.of(&[1, 11, 21]),
            draw.of(&[None, Some(40)]),
        ),
        8 => cause(draw.of(&[TK1, TK2]), draw.of(&[Some(node), None])),
        9 => not_working(node, draw.of(&[TK1, TK2])),
        10 => source_of_no_task(node, draw.of(&[CH1, CH2]), draw.below(30)),
        4 | 5 if scored.contains(node) || known(&wanted) => wanted,
        _ => {
            scored.insert(node.to_owned());
            let value = u32::try_from(draw.below(100_001)).expect("small");
            score_set(&key, node, value)
        }
    }
}

#[test]
fn t25_the_snapshots_state_is_the_whole_ledgers() {
    for seed in 1..=10 {
        let home = Home::bare("random-ledger");
        let w = home.open_no_git();
        let clock: Arc<dyn Clock> = home.fc.clone();
        let again = || DreamState::open(home.lab.home.clone(), clock.clone(), Arc::clone(&w.mem));
        let mut draw = Draw::new(0x5eed_0025 + seed);
        let (mut model, mut scored) = (Model::default(), BTreeSet::new());
        let mut open = again();
        for n in 0..100 {
            let what = format!("seed {seed}, list {n}");
            let mut list = Vec::new();
            for m in 0..=draw.below(6) {
                let change = random_event(&mut draw, &model, &mut scored, n * 10 + m);
                let Change::Event { key, event } = &change else {
                    unreachable!("only events are drawn");
                };
                model.add(key, event);
                list.push(change);
            }
            open.change(By::User, |_| list)
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            let want = &model.state;
            assert_eq!(
                open.read().expect("read").ledger,
                *want,
                "{what}: in memory"
            );
            let with = again();
            assert_eq!(
                with.read().expect("read").ledger,
                *want,
                "{what}: the snapshot"
            );
            let snapshot = std::fs::read(home.file(SNAPSHOT)).expect("the snapshot");
            std::fs::remove_file(home.file(SNAPSHOT)).expect("the snapshot");
            assert_eq!(again().read().expect("read").ledger, *want, "{what}: whole");
            put(&home.file(SNAPSHOT), snapshot);
            if draw.below(3) == 0 {
                open = with;
            }
        }
        let lines = home.text("ledger.jsonl").lines().count();
        assert_eq!(lines, model.keys.len(), "seed {seed}: each key once");
    }
}

fn change_json(text: &str, name: &str, to: Value) -> String {
    let mut json: Value = serde_json::from_str(text).expect("json");
    json[name] = to;
    json.to_string()
}

fn rebuilds(lines: &[String]) -> usize {
    lines
        .iter()
        .filter(|line| line.contains("snapshot is built again"))
        .count()
}

#[test]
fn t26_a_snapshot_that_does_not_fit_is_rebuilt() {
    let other = Home::bare("other-home");
    let w = other.open_no_git();
    w.change(By::User, |_| {
        vec![watermark(CH3, 77), score_set("other", P8, 1)]
    })
    .expect("change");
    let foreign = other.text(SNAPSHOT);
    drop(w);

    let home = Home::bare("misfit");
    let w = home.open_no_git();
    w.change(By::User, |_| seed()).expect("SEED");
    let state = w.read().expect("read");
    drop(w);
    let right = home.text(SNAPSHOT);
    let len = home.text("ledger.jsonl").len();
    let json = |name: &str, to: Value| Some(change_json(&right, name, to));
    let rows: [(&str, Option<String>); 9] = [
        ("missing", None),
        ("empty", Some(String::new())),
        ("not JSON", Some("{\"v\":1,".to_owned())),
        ("a list", Some("[]".to_owned())),
        ("`len` in a line", json("len", (len - 9).into())),
        ("another key", json("key", "watermark:x".into())),
        ("`len` 0 with a key", json("len", 0.into())),
        (
            "no state",
            Some("{\"v\":1,\"len\":1,\"key\":\"x\"}".to_owned()),
        ),
        ("another home's", Some(foreign)),
    ];
    for (row, text) in rows {
        match text {
            Some(text) => home.write(SNAPSHOT, text),
            None => std::fs::remove_file(home.file(SNAPSHOT)).expect("the snapshot"),
        }
        let before = home.snap();
        let w = home.open_no_git();
        let (read, lines) = log_lines(|| w.read().unwrap_or_else(|e| panic!("{row}: {e}")));
        assert_eq!(read, state, "{row}");
        assert_eq!(rebuilds(&lines), 1, "{row}: {lines:?}");
        assert_eq!(home.snap(), before, "{row}: a read writes nothing");
        w.change(By::User, |_| vec![candidate(pb(), C5)])
            .expect(row);
        w.change(By::User, |_| {
            vec![remove_item(svapna_dream::ItemStore::Candidates, pb(), C5)]
        })
        .expect(row);
        drop(w);
        let w = home.open_no_git();
        let (_, lines) = log_lines(|| w.read().expect("read"));
        assert_eq!(rebuilds(&lines), 0, "{row}: it fits again");
        assert_eq!(w.read().expect("read"), state, "{row}");
        home.write(SNAPSHOT, &right);
    }
}

#[test]
fn t26_an_older_snapshot_is_used() {
    let home = Home::bare("older");
    let w = home.open_no_git();
    w.change(By::User, |_| {
        vec![watermark(CH1, 1), score_set("a", K3, 500)]
    })
    .expect("change");
    let older = home.text(SNAPSHOT);
    let at = home.text("ledger.jsonl").len();
    w.change(By::User, |_| vec![score("b", K3, 7), watermark(CH1, 9)])
        .expect("change");
    let state = w.read().expect("read");
    drop(w);
    home.write(SNAPSHOT, older);
    let w = home.open_no_git();
    let (read, lines) = log_lines(|| w.read().expect("read"));
    assert_eq!(read, state, "an older one");
    assert_eq!(rebuilds(&lines), 0, "an older one is used");
    assert!(
        w.seam.take().contains(&format!("read ledger.jsonl @{at}")),
        "only what follows"
    );
}

const LEDGER: &str = "ledger.jsonl";

/// The home's ledger is less than its snapshot says, in the way of this row.
fn lose(home: &Home, row: &str) {
    let text = home.text(LEDGER);
    let snapshot = home.text(SNAPSHOT);
    let says = |len: u64| home.write(SNAPSHOT, change_json(&snapshot, "len", len.into()));
    let len = text.len() as u64;
    let (last, _) = text.trim_end().rsplit_once('\n').expect("two lines");
    match row {
        "b" => home.write(LEDGER, ""),
        "c" => home.write(LEDGER, format!("{last}\n")),
        "d" => home.write(LEDGER, &text[..text.len() - 1]),
        "e, one byte" => says(len + 1),
        "e, 1 TiB" => says(1 << 40),
        "e, all but the sign" => says(i64::MAX.unsigned_abs()),
        "e, the sign" => says(1 << 63),
        "e, the most" => says(u64::MAX),
        _ => std::fs::remove_file(home.file(LEDGER)).expect("the ledger"),
    }
    match row {
        "f, empty" => home.write(SNAPSHOT, ""),
        "f, not JSON" => home.write(SNAPSHOT, "{\"v\":1,"),
        "f, over its cap" => home.write(SNAPSHOT, padded(&snapshot, CAP + 1)),
        _ => {}
    }
}

const LOST: [&str; 12] = [
    "a",
    "b",
    "c",
    "d",
    "e, one byte",
    "e, 1 TiB",
    "e, all but the sign",
    "e, the sign",
    "e, the most",
    "f, empty",
    "f, not JSON",
    "f, over its cap",
];

/// The open run of the fixture, with its two answers, is row g.
#[test]
fn t87_a_ledger_that_lost_lines_is_damage() {
    for row in LOST {
        let home = Home::begun("lost-lines");
        let (ledger, snapshot) = (home.text(LEDGER), home.text(SNAPSHOT));
        lose(&home, row);
        let (before, reason) = (home.snap(), home.damaged(LEDGER));
        for start in ["a start", "a restart"] {
            let what = format!("{row}, {start}");
            let w = home.open_no_git();
            assert_all_unavailable(&what, &w, &reason);
            w.seam.assert_still(&what);
            assert_eq!(home.snap(), before, "{what}: nothing is touched");
        }
        let w = home.open();
        assert!(matches!(w.status(), Status::Unavailable { .. }), "{row}");
        if row.starts_with('e') {
            home.write(SNAPSHOT, snapshot);
        } else {
            home.write(LEDGER, &ledger);
        }
        assert_eq!(w.status(), Status::Ready, "{row}: it is back");
        let state = w.read().unwrap_or_else(|e| panic!("{row}: {e}"));
        assert_eq!(state.ledger.watermarks[&chat(CH1)], 10, "{row}");
        let score = state.ledger.nodes[&node_id(K3)].score;
        assert_eq!(score, Some(50_000), "{row}");
        home.assert_open_again(row, &w);
        assert_eq!(home.text(LEDGER), ledger, "{row}");
    }
}

#[test]
fn t87_a_fresh_start_from_a_ledger_that_lost_lines() {
    for row in LOST {
        let home = Home::begun("lost-fresh");
        lose(&home, row);
        let w = home.open();
        let Status::Unavailable { reason } = w.status() else {
            panic!("{row}: {:?}", w.status());
        };
        assert_eq!(reason, home.damaged(LEDGER), "{row}");
        let before = home.snap();
        w.start_fresh(&reason)
            .unwrap_or_else(|e| panic!("{row}: {e}"));
        let aside = home.lab.home.join("dreams.broken-20261222T220000Z");
        assert_eq!(snap(&aside), before, "{row}: all of it is set aside");
        drop(w);
        let w = home.open();
        assert_eq!(w.status(), Status::Ready, "{row}: after a restart");
        let state = w.read().unwrap_or_else(|e| panic!("{row}: {e}"));
        assert!(state.ledger.fresh.is_some(), "{row}");
        assert!(state.ledger.watermarks.is_empty(), "{row}");
        assert!(!w.begin(Trigger::Now).expect(row).resumed(), "{row}");
    }
}

#[test]
fn t88_a_b_no_ledger_and_no_snapshot() {
    let home = Home::bare_seeded("no-ledger");
    std::fs::remove_file(home.file(LEDGER)).expect("the ledger");
    assert!(!home.has(SNAPSHOT), "the fixture");
    let w = home.open_no_git();
    assert_eq!(w.status(), Status::Ready, "a");
    let state = w.read().expect("a");
    assert_eq!(state.ledger, LedgerState::default(), "a");
    assert_eq!(state.candidates[&pa()].len(), 2, "a");
    assert_eq!(state.pending[&pa()].len(), 1, "a");

    let home = Home::bare("no-dreams");
    let w = home.open_no_git();
    assert_eq!(w.status(), Status::Ready, "b");
    assert_eq!(*w.read().expect("b"), State::default(), "b");
}

#[test]
fn t88_c_d_half_a_line_after_a_snapshot_that_fits() {
    let home = Home::bare_begun("torn-end");
    let whole = home.text(LEDGER);
    home.write(LEDGER, format!("{whole}{{\"v\":1,\"key\":\"half"));
    let assert_marks = |what: &str, w: &World, want: &[(&str, u64)]| {
        assert_eq!(w.status(), Status::Ready, "{what}");
        let want: BTreeMap<_, _> = want.iter().map(|(id, seq)| (chat(id), *seq)).collect();
        assert_eq!(w.read().expect(what).ledger.watermarks, want, "{what}");
    };
    let w = home.open_no_git();
    assert_marks("c", &w, &[(CH1, 10)]);
    w.change(By::User, |_| vec![watermark(CH2, 3)]).expect("c");
    drop(w);
    let text = home.text(LEDGER);
    assert!(text.starts_with(&whole), "c: {text}");
    assert!(!text.contains("half"), "c: {text}");
    for start in ["d", "d, again"] {
        assert_marks(start, &home.open_no_git(), &[(CH1, 10), (CH2, 3)]);
    }
}

#[test]
fn t88_g_changes_that_write_no_ledger_line() {
    let home = Home::bare("items-alone");
    let w = home.open_no_git();
    w.change(By::User, |_| vec![candidate(pa(), C1), waiting(pa(), W1)])
        .expect("two items");
    w.change(By::User, |_| {
        vec![remove_item(svapna_dream::ItemStore::Pending, pa(), W1)]
    })
    .expect("one goes");
    drop(w);
    let w = home.open_no_git();
    assert_eq!(w.status(), Status::Ready);
    assert_eq!(w.read().expect("read").candidates[&pa()].len(), 1);
    w.change(By::User, |_| vec![watermark(CH1, 4)])
        .expect("the first line");
    drop(w);
    let w = home.open_no_git();
    assert_eq!(w.status(), Status::Ready, "with a line");
    let state = w.read().expect("read");
    assert_eq!(state.ledger.watermarks[&chat(CH1)], 4);
    assert_eq!(state.candidates[&pa()].len(), 1);
}

const LESS: [&str; 3] = ["gone", "a line less", "a byte less"];

/// What another program does to the ledger while svapna runs.
fn take_away(ledger: &Path, how: &str) {
    if how == "gone" {
        std::fs::remove_file(ledger).expect("the ledger");
        return;
    }
    let text = std::fs::read_to_string(ledger).expect("the ledger");
    let less = if how == "a line less" {
        let (rest, _) = text.trim_end().rsplit_once('\n').expect("two lines");
        format!("{rest}\n")
    } else {
        text[..text.len() - 1].to_owned()
    };
    put(ledger, less);
}

/// The home with svapna running on it: as a start leaves it, or once a change has read every line.
fn opened(label: &str, has_changed: bool) -> (Home, World) {
    let home = Home::begun(label);
    let w = home.open();
    w.read().expect("read");
    if has_changed {
        w.change(By::User, |_| vec![watermark(CH2, 3)])
            .expect("a change");
    }
    (home, w)
}

fn mark_line(chat_id: &str, seq: u64) -> String {
    let event = format!("{{\"kind\":\"watermark\",\"chat\":\"{chat_id}\",\"seq\":{seq}}}");
    line(&format!("watermark:{chat_id}:{seq}"), T0, "user", &event)
}

#[test]
fn t89_a_change_never_goes_on_a_ledger_that_lost_lines() {
    for how in LESS {
        for has_changed in [false, true] {
            let what = format!("{how}, changed before: {has_changed}");
            let (home, w) = opened("lost-open", has_changed);
            let ledger = home.text(LEDGER);
            take_away(&home.file(LEDGER), how);
            let (before, reason) = (home.snap(), home.damaged(LEDGER));
            w.seam.take();
            for _ in 0..2 {
                let got = w.change(By::User, |_| vec![watermark(CH3, 1)]);
                assert_unavailable(&what, got, &reason);
            }
            assert_unavailable(&what, w.recover(), &reason);
            assert_unavailable(&what, w.read(), &reason);
            w.seam.assert_still(&what);
            assert_eq!(home.snap(), before, "{what}: nothing is touched");

            home.write(LEDGER, &ledger);
            assert_eq!(w.status(), Status::Ready, "{what}: it is back");
            w.change(By::User, |_| vec![watermark(CH3, 1)])
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            let want = ledger + &mark_line(CH3, 1);
            assert_eq!(home.text(LEDGER), want, "{what}");
            let run = w.begin(Trigger::Now).expect(&what);
            assert!(run.resumed(), "{what}");
            assert_paid(&what, &run);
            drop((run, w));
            home.assert_snapshot(&what);
        }
    }
}

#[test]
fn t89_a_fresh_start_after_a_refused_change() {
    for how in LESS {
        let (home, w) = opened("lost-open-fresh", true);
        take_away(&home.file(LEDGER), how);
        let (before, reason) = (home.snap(), home.damaged(LEDGER));
        let got = w.change(By::User, |_| vec![watermark(CH3, 1)]);
        assert_unavailable(how, got, &reason);
        w.start_fresh(&reason)
            .unwrap_or_else(|e| panic!("{how}: {e}"));
        let aside = home.lab.home.join("dreams.broken-20261222T220000Z");
        assert_eq!(snap(&aside), before, "{how}: all of it is set aside");
        assert_eq!(w.status(), Status::Ready, "{how}");
        w.change(By::User, |_| vec![watermark(CH3, 1)])
            .unwrap_or_else(|e| panic!("{how}: {e}"));
        let marks: BTreeMap<_, _> = [(chat(CH3), 1)].into();
        let state = w.read().unwrap_or_else(|e| panic!("{how}: {e}"));
        assert_eq!(state.ledger.watermarks, marks, "{how}");
    }
}

/// The lines went before the night was committed, so it isn't: neither to memory nor to dream state.
#[test]
fn t89_a_night_is_refused_before_its_commit() {
    for how in LESS {
        for (memory, has_changed) in [(false, false), (false, true), (true, false), (true, true)] {
            let what = format!("{how}, memory: {memory}, changed before: {has_changed}");
            let (home, w) = opened("lost-night", has_changed);
            let run = w.begin(Trigger::Schedule).expect(&what);
            let (ledger, base) = (home.text(LEDGER), w.at());
            take_away(&home.file(LEDGER), how);
            let before = home.snap();
            let got = run.commit(base, |_| Ok(night(memory)));
            assert_unavailable(&what, got, &home.damaged(LEDGER));
            assert_eq!(home.snap(), before, "{what}: nothing is touched");
            assert_eq!(home.lab.live(), base, "{what}: no commit of memory");

            home.write(LEDGER, &ledger);
            assert_eq!(w.status(), Status::Ready, "{what}: it is back");
            assert_paid(&what, &run);
            let done = run.commit(base, |_| Ok(night(memory)));
            assert_eq!(done.expect(&what), Committed::Applied, "{what}");
            let want = ledger + &night_lines(home.run().as_str(), T0);
            assert_eq!(home.text(LEDGER), want, "{what}");
            if memory {
                home.assert_dreamt(&what);
            }
            drop((run, w));
            home.assert_snapshot(&what);
        }
    }
}

/// The night has happened by then: with memory's commit, or without one once its result is stored.
#[test]
fn t89_a_night_that_happened_waits_for_the_ledger() {
    let points = [
        (true, "memory LastRecorded"),
        (false, "placed runs/R/result.json"),
    ];
    for how in LESS {
        for (memory, point) in points {
            for restart in [false, true] {
                let what = format!("{how}, memory: {memory}, restart: {restart}");
                let (home, mut w) = opened("lost-applying", false);
                let (ledger, snapshot) = (home.text(LEDGER), home.text(SNAPSHOT));
                let (file, once) = (home.file(LEDGER), Once::new());
                w.seam
                    .on(point, move || once.call_once(|| take_away(&file, how)));
                let (run, done) = w.commit_night(memory);
                assert_unapplied(&what, done, Some(home.run()));
                w.seam.calm();
                drop(run);
                if restart {
                    drop(w);
                    w = home.open();
                }
                let before = home.snap();
                let reason = home.damaged(LEDGER);
                assert_unavailable(&what, w.recover(), &reason);
                let got = w.change(By::User, |_| panic!("{what}: `f` was called"));
                assert_unavailable(&what, got, &reason);
                assert_unavailable(&what, w.begin(Trigger::Now), &reason);
                assert_eq!(home.snap(), before, "{what}: nothing is touched");
                assert_eq!(home.text(SNAPSHOT), snapshot, "{what}: the snapshot");
                assert_eq!(home.has(LEDGER), how != "gone", "{what}: no new one");

                home.write(LEDGER, &ledger);
                let run = home.run().clone();
                let in_doubt = Status::InDoubt {
                    run: Some(run.clone()),
                };
                assert_eq!(w.status(), in_doubt, "{what}: it is back");
                assert_eq!(
                    w.recover().expect(&what),
                    Recovery::Applied { run },
                    "{what}"
                );
                home.assert_after(&what);
                if memory {
                    home.assert_dreamt(&what);
                }
                assert_eq!(w.recover().expect(&what), Recovery::Nothing, "{what}");
                drop(w);
                home.assert_snapshot(&what);
            }
        }
    }
}

#[test]
fn t27_a_a_refused_snapshot_is_only_logged() {
    let home = Home::begun("no-snapshot");
    let w = home.open();
    w.seam.refuse("write ledger.snapshot.json");
    let ((run, done), lines) = log_lines(|| w.commit_night(true));
    assert_eq!(done.expect("commit"), Committed::Applied);
    let said = lines
        .iter()
        .filter(|line| line.contains("snapshot isn't written"))
        .count();
    assert_eq!(said, 1, "{lines:?}");
    let state = w.read().expect("read");
    drop((run, w));
    home.assert_after("a");
    assert_eq!(home.open_no_git().read().expect("read"), state);
}

#[test]
fn t27_b_c_what_is_read_of_a_long_ledger() {
    let home = Home::bare("long-ledger");
    let mark = |seq: usize| format!("{{\"kind\":\"watermark\",\"chat\":\"{CH1}\",\"seq\":{seq}}}");
    let lines: String = (1..=10_000)
        .map(|n| line(&format!("watermark:{CH1}:{n}"), T0, "user", &mark(n)))
        .collect();
    let len = lines.len() as u64;
    home.write("ledger.jsonl", lines);
    let w = home.open_no_git();
    w.change(By::User, |_| vec![candidate(pa(), C1)])
        .expect("this writes the snapshot");
    drop(w);

    let w = home.open_no_git();
    assert_eq!(
        w.read().expect("read").ledger.watermarks[&chat(CH1)],
        10_000
    );
    let reads = |w: &World| -> Vec<u64> {
        let log = w.seam.take();
        let reads = log
            .iter()
            .filter_map(|line| line.strip_prefix("read ledger.jsonl @"));
        reads.map(|from| from.parse().expect("a number")).collect()
    };
    let first = reads(&w);
    let least = len - 256 * 1024 - 3;
    assert!(
        !first.is_empty() && first.iter().all(|from| *from >= least),
        "{first:?}"
    );

    w.change(By::User, |_| vec![watermark(CH1, 1), watermark(CH2, 1)])
        .expect("the first");
    assert_eq!(reads(&w), [0], "the first change reads it once");
    let text = home.text("ledger.jsonl");
    assert_eq!(text.lines().count(), 10_001, "the oldest key is known");
    w.change(By::User, |_| vec![watermark(CH1, 2), watermark(CH2, 2)])
        .expect("the second");
    assert_eq!(reads(&w), Vec::<u64>::new(), "the second reads none");
    assert_eq!(home.text("ledger.jsonl").lines().count(), 10_002);
}

/// T-D1-90: a snapshot from before the order of the runs was kept is made again from the ledger, and nothing is lost.
#[test]
fn t90_a_snapshot_without_the_order() {
    let home = Home::begun("older-snapshot");
    let w = home.open();
    let (run, done) = w.commit_night(false);
    done.expect("commit");
    let first = run.id().clone();
    drop(run);
    let run = w.begin(Trigger::Now).expect("begin");
    let second = run.id().clone();
    let base = w.at();
    let done = run.commit(base, |_| Ok(only(vec![watermark(CH2, 3)])));
    done.expect("the second commit");
    drop(run);
    let state = w.read().expect("read");
    assert_eq!(state.ledger.order, [first, second]);
    drop(w);
    let mut old: Value = serde_json::from_str(&home.text(SNAPSHOT)).expect("JSON");
    let ledger = old.pointer_mut("/state").or(None).expect("the state");
    let fields = ledger.as_object_mut().expect("an object");
    fields.remove("order").expect("the order");
    home.write(SNAPSHOT, old.to_string());
    let w = home.open();
    assert_eq!(w.read().expect("read"), state);
}
