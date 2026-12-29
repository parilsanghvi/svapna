//! What a cut leaves of an undo, a reject and a cleaning: svapna ends at any of their steps, and the next start makes the same of it (T-D10a-27, 36 and 41, as far as dream state and memory go).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;
use svapna_dream::Change;
use svapna_memory::{DeleteReason, Kind};
use svapna_protocol::DreamAcceptParams;
use svapna_store::{ChatId, RunId};

use crate::build::opens;
use crate::cast::*;
use crate::home::{CH1, CH2, Seam};
use crate::rig::{Pc, Tonight, base_seed, traced};

const L1: &str = "ch1a0001";
const L2: &str = "ch2b0001";
const CHANGES: [&str; 5] = ["mkdir ", "write ", "append ", "rename ", "delete "];

/// From the step with this number on, no file of dream state changes any more.
pub fn cut_after(seam: &Seam, step: usize) {
    let (count, own) = (AtomicUsize::new(0), seam.clone());
    seam.on("", move || {
        if count.fetch_add(1, Ordering::SeqCst) == step {
            for what in CHANGES {
                own.refuse(what);
            }
        }
    });
}

/// All of memory, dream state and its traces; the ledger's lines in any order.
#[derive(Debug, PartialEq)]
struct Home {
    memory: BTreeMap<String, Vec<u8>>,
    dreams: BTreeMap<String, String>,
    ledger: Vec<String>,
}

fn all_of(pc: &Pc, runs: &[RunId]) -> Home {
    let memory = pc.files().0.into_iter();
    let mut dreams: BTreeMap<_, _> = pc.home.files().into_iter().collect();
    let ledger = dreams.remove("ledger.jsonl").expect("the ledger");
    for run in runs {
        let own = pc.home.run_files(run).into_iter();
        dreams.extend(own.map(|(name, text)| (format!("{run}/{name}"), text)));
    }
    let mut ledger: Vec<String> = ledger.lines().map(str::to_owned).collect();
    ledger.sort();
    let mut keys = pc.keys();
    keys.sort();
    let count = keys.len();
    keys.dedup();
    assert_eq!(keys.len(), count, "a key is there twice: {ledger:#?}");
    Home {
        memory: memory.map(|(at, text)| (at.to_string(), text)).collect(),
        dreams,
        ledger,
    }
}

#[track_caller]
fn same(row: &str, found: &Home, want: &Home) {
    let paths = found.memory.keys().chain(want.memory.keys());
    for path in paths {
        let is_same = found.memory.get(path) == want.memory.get(path);
        assert!(is_same, "{row}: memory's {path}");
    }
    assert_eq!(found.ledger, want.ledger, "{row}");
    for name in found.dreams.keys().chain(want.dreams.keys()) {
        assert_eq!(
            found.dreams.get(name),
            want.dreams.get(name),
            "{row}: {name}"
        );
    }
}

/// Cuts `act` after each of its steps; when nothing of it is there at the next start, it is made again.
fn cut_everywhere(pc: &mut Pc, runs: &[RunId], act: impl Fn(&Pc) -> bool) -> usize {
    let before = all_of(pc, runs);
    let mut whole = pc.twin("d10cutw");
    whole.open();
    whole.seam().take();
    assert!(act(&whole), "without a cut");
    let log = whole.seam().take();
    let own = |line: &String| !line.starts_with("read ") && !line.starts_with("list ");
    let steps: Vec<usize> = (0..log.len()).filter(|n| own(&log[*n])).collect();
    whole.restart();
    let want = all_of(&whole, runs);
    let mut undone = 0;
    for step in &steps {
        let mut cut = pc.twin("d10cut");
        cut.open();
        cut_after(cut.seam(), *step);
        act(&cut);
        cut.restart();
        let row = format!("cut after {} of {log:#?}", log[*step]);
        let found = all_of(&cut, runs);
        if found.memory == before.memory && found != want {
            same(&row, &found, &before);
            undone += 1;
            assert!(act(&cut), "{row}: again");
            cut.restart();
        }
        same(&row, &all_of(&cut, runs), &want);
    }
    println!("{} cuts, {undone} before anything happened", steps.len());
    steps.len()
}

#[test]
fn t36_an_undo_cut_at_each_step() {
    let mut pc = Pc::new("t36c");
    let run = pc.night(3, Tonight::full);
    pc.set("2026-12-26T02:30:00Z");
    let count = cut_everywhere(&mut pc, &[run], |pc| pc.undo().is_ok());
    assert!(count > 5, "{count}");
}

/// T-D10a-91: the night dropped two from the bench with their records, one of them with the user's yes.
#[test]
fn t91_the_undo_of_a_drop_cut_at_each_step() {
    let (hold, wait) = ([hold_said()], [wait_said()]);
    let files = base().with(|t| {
        let node = memory("Push after the tests pass", Kind::Behavior, &hold);
        t.add(&bench(HOLD), node);
        t.add(&bench(WAIT), preference("Short commit messages", &wait));
    });
    let mut seed = base_seed();
    for (node, kind, said) in [(HOLD, "behavior", &hold), (WAIT, "preference", &wait)] {
        let file = files.node(&bench(node));
        seed.extend(crate::rig::on_the_bench(node, &file, said));
        let claim = Claim::new(node, kind, "MARK-CL a claim", said);
        seed.push(claim.benched(node == HOLD).put("PA"));
    }
    let mut pc = Pc::of("t91c", &files, seed);
    crate::lost::accept(&pc, HOLD).expect("the yes");
    let run = pc.night(3, |t| {
        t.delete("PA/psh00001", DeleteReason::Dropped);
        t.delete("PA/cmmt0001", DeleteReason::Dropped);
    });
    let own = ["PA/psh00001", "PA/cmmt0001"];
    assert!(own.iter().all(|at| pc.record(at).is_none()), "the control");
    pc.set("2026-12-26T02:30:00Z");
    let count = cut_everywhere(&mut pc, &[run], |pc| pc.undo().is_ok());
    assert!(count > 3, "{count}");

    pc.open();
    pc.undo().expect("the undo");
    pc.restart();
    let needs_yes = own.map(|at| pc.record(at).expect("its record")["bench"]["held"].clone());
    assert_eq!(needs_yes, [json!(false), json!(true)]);
    let texts = pc.home.files();
    pc.restart();
    assert_eq!(pc.home.files(), texts, "a second start changes nothing");
}

#[test]
fn t27_a_reject_cut_at_each_step() {
    let mut pc = Pc::new("t27c");
    let run = pc.night(3, Tonight::bench_wait);
    pc.set("2026-12-26T02:30:00Z");
    let reject = |pc: &Pc| {
        let made = pc.takes_out("PA/cmmt0001", DeleteReason::UserRejected);
        made.is_ok()
    };
    let count = cut_everywhere(&mut pc, &[run], reject);
    assert!(count > 3, "{count}");
}

fn one(message: u64) -> Said {
    typed(CH1, message, "MARK-C1 from the first chat")
}

fn two(message: u64) -> Said {
    typed(CH2, message, "MARK-C2 from the second chat")
}

/// CH1 is behind L1, L2, two memories on the bench, two candidates, a waiting item and the traces of a night.
fn behind_everything() -> (Pc, RunId) {
    let benched = [
        ("bbbb0001", vec![one(1)]),
        ("bbbb0002", vec![one(2), two(2)]),
    ];
    let files = base().with(|t| {
        t.add(&live(L1), convention("From the first chat", &[one(3)]));
        t.add(&live(L2), convention("From both chats", &[one(4), two(4)]));
        t.join(&live(IDX), opens([L1, L2]));
        for (node, said) in &benched {
            t.add(&bench(node), convention(&format!("Benched {node}"), said));
        }
    });
    let mut seed = base_seed();
    for (node, said) in [(L1, vec![one(3)]), (L2, vec![one(4), two(4)])] {
        seed.push(score(node, 40_000));
        seed.extend(said.iter().map(|one| one.line(node)));
    }
    for (node, said) in &benched {
        let file = files.node(&bench(node));
        seed.extend(crate::rig::on_the_bench(node, &file, said));
        let claim = Claim::new(node, "convention", "MARK-CL a claim", said);
        seed.push(claim.benched(false).put("PA"));
    }
    let alone = Claim::new("cand0001", "convention", "MARK-C1 alone", &[one(5)]);
    let both = Claim::new("cand0002", "convention", "a claim", &[one(6), two(6)]);
    let against = both.with("against", json!([one(7).proof()]));
    seed.extend([alone.put("PA"), against.put("PA")]);
    seed.extend(waiting("w0000004", "MARK-C1 the first", &one(8), None));
    let pc = Pc::of("t41c", &files, seed);
    let run = pc.night(1, |t| t.evidence("PA/tests001", &[two(9)]));
    let lines = [
        traced("part:a", &[CH1], "MARK-C1 a part"),
        traced("part:b", &[CH2], "MARK-C2 a part"),
        traced("part:c", &[CH1, CH2], "MARK-C1 and another"),
    ];
    for name in ["observations.jsonl", "debates.jsonl"] {
        pc.home.write(&format!("runs/{run}/{name}"), lines.concat());
    }
    pc.set("2026-12-27T06:30:00Z");
    (pc, run)
}

#[test]
fn t41_a_cleaning_cut_at_each_step() {
    let (mut pc, run) = behind_everything();
    let chat = ChatId::parse(CH1).expect("a chat");
    let own = |all: &[&str]| all.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    let (memories, items) = (own(&[L1]), own(&["w0000004"]));
    let purge = pc.view(|view| view.ticked(&pc.store, &chat, (&memories, &items)));
    pc.delete_with(&chat, purge.expect("the ticks"));
    let mut whole = pc.twin("t41w");
    whole.open();
    whole.w().know_deleted(&whole.store).expect("the chats");
    whole.seam().take();
    whole.clean();
    let log = whole.seam().take();
    assert!(!whole.w().purge_waits());
    whole.restart();
    let runs = [run];
    let want = all_of(&whole, &runs);
    let dreams = whole.home.files().into_values().collect::<String>();
    assert!(!dreams.contains("MARK-C1"), "{dreams}");
    assert!(
        !whole
            .found("MARK-C1")
            .iter()
            .any(|name| name.contains("runs"))
    );
    let is_change = |line: &String| !line.starts_with("read ") && !line.starts_with("list ");
    let steps = (0..log.len()).filter(|n| is_change(&log[*n]));
    let steps: Vec<usize> = steps.collect();
    assert!(steps.len() > 8, "{log:#?}");
    for step in steps {
        for is_twice in [false, true] {
            let mut cut = pc.twin("t41x");
            cut.open();
            cut.w().know_deleted(&cut.store).expect("the chats");
            cut_after(cut.seam(), step);
            cut.clean();
            let row = format!("{is_twice}, cut after {} of {log:#?}", log[step]);
            if is_twice {
                cut.close();
                cut.open();
                let hidden = cut.w().hidden_memories();
                cut.w().know_deleted(&cut.store).expect("the chats");
                let is_hidden = cut.w().hidden_memories().contains(&crate::nodes::id(L1));
                let waits = cut.w().purge_waits();
                assert!(
                    is_hidden || !waits || !cut.has(&live(L1)),
                    "{row}: {hidden:?}"
                );
                cut_after(cut.seam(), 6);
                let _ = cut.w().recover();
                cut.clean();
            }
            cut.restart();
            assert!(!cut.w().purge_waits(), "{row}");
            same(&row, &all_of(&cut, &runs), &want);
        }
    }
}

#[test]
fn t36_all_of_it_is_one_commit() {
    let count = Arc::new(AtomicUsize::new(0));
    let pc = Pc::new("t36o");
    pc.night(3, Tonight::full);
    pc.set("2026-12-26T02:30:00Z");
    let own = Arc::clone(&count);
    pc.seam().on("memory RefMoved", move || {
        own.fetch_add(1, Ordering::SeqCst);
    });
    pc.undo().expect("the undo");
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

/// A yes that was cut is ended by the next start, and by a second one: one line, a record that isn't held, and the waiting note back with the agent (T-D10a-20).
#[test]
fn t20_an_accept_cut_at_each_step() {
    const ITEM_H: &str = "w0000009";
    let said = [hold_said()];
    let files = base().with(|t| {
        t.add(
            &bench(HOLD),
            memory("Push after the tests pass", Kind::Behavior, &said),
        );
    });
    let mut seed = base_seed();
    seed.extend(crate::rig::on_the_bench(
        HOLD,
        &files.node(&bench(HOLD)),
        &said,
    ));
    let claim = Claim::new(HOLD, "behavior", "push after the tests", &said).benched(true);
    seed.push(claim.with("item", ITEM_H.into()).put("PA"));
    let mut item = waiting(ITEM_H, "push after the tests", &said[0], Some(HOLD));
    if let Some(Change::Put { item, .. }) = item.last_mut() {
        item.insert("acts".to_owned(), true.into());
    }
    seed.extend(item);
    let mut pc = Pc::of("t20c", &files, seed);
    let yes = |pc: &Pc| {
        let base = pc.w().at().to_string();
        let params = DreamAcceptParams {
            id: HOLD.to_owned(),
            base,
        };
        pc.view(|view| view.accept(&params))
    };
    let hides = |pc: &Pc| pc.waits(ITEM_H).expect("the note").get("acts") == Some(&true.into());
    assert!(hides(&pc), "the control");
    let mut whole = pc.twin("t20w");
    whole.open();
    whole.seam().take();
    yes(&whole).expect("the yes");
    let log = whole.seam().take();
    assert!(log.len() > 2 && !hides(&whole));
    let want = all_of(&whole, &[]);
    let mut ended = 0;
    for (step, line) in log.iter().enumerate() {
        let mut cut = pc.twin("t20s");
        cut.open();
        cut_after(cut.seam(), step);
        let _ = yes(&cut);
        cut.restart();
        let row = format!("cut after {line}");
        if cut.state().ledger.nodes[&crate::nodes::id(HOLD)].accepted {
            same(&row, &all_of(&cut, &[]), &want);
            ended += 1;
        }
        yes(&cut).unwrap_or_else(|e| panic!("{row}: {e:?}"));
        same(&format!("{row}, again"), &all_of(&cut, &[]), &want);
    }
    assert!(ended > 0 && ended < log.len(), "{ended} of {}", log.len());
}
