//! The snapshot: always the whole ledger's state, rebuilt when it doesn't fit, and never needed (T-D1-25 to 27).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::Value;
use svapna_dream::{
    Bench, BenchState, Blame, By, Change, Committed, DreamState, Event, FailedPart, LedgerState,
    MAX_SCORE, SkippedPart, Source, State, Strike,
};
use svapna_memory::Date;
use svapna_store::Clock;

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
    let rows: [(&str, Option<String>); 10] = [
        ("missing", None),
        ("empty", Some(String::new())),
        ("not JSON", Some("{\"v\":1,".to_owned())),
        ("a list", Some("[]".to_owned())),
        ("`len` past the end", json("len", (len + 1).into())),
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
fn t26_a_snapshot_with_a_huge_len_is_rebuilt() {
    for len in [1 << 40, i64::MAX.unsigned_abs(), 1 << 63, u64::MAX] {
        let home = Home::bare("huge-len");
        let w = home.open_no_git();
        w.change(By::User, |_| seed()).expect("SEED");
        let state = w.read().expect("read");
        drop(w);
        let right = home.text(SNAPSHOT);
        home.write(SNAPSHOT, change_json(&right, "len", len.into()));
        let w = home.open_no_git();
        let (read, lines) = log_lines(|| w.read().unwrap_or_else(|e| panic!("{len}: {e}")));
        assert_eq!(read, state, "{len}");
        assert_eq!(rebuilds(&lines), 1, "{len}: {lines:?}");
    }
}

#[test]
fn t26_a_snapshot_without_its_ledger_and_an_older_one() {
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
    drop(w);
    std::fs::remove_file(home.file("ledger.jsonl")).expect("the ledger");
    let w = home.open_no_git();
    assert_eq!(*w.read().expect("read"), State::default(), "no ledger");
    w.change(By::User, |_| vec![watermark(CH2, 3)])
        .expect("change");
    let marks: BTreeMap<_, _> = [(chat(CH2), 3)].into();
    assert_eq!(
        home.open_no_git().read().expect("read").ledger.watermarks,
        marks
    );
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
