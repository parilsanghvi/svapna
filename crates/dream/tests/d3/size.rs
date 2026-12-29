//! How long a large night takes (T-D3-60).

use std::time::Instant;

use svapna_dream::{Given, Op, build};
use svapna_memory::NodeFile;

use crate::build::*;
use crate::lab::*;

fn large() -> Night {
    let mut mem = Mem::default();
    mem.files.grow("user", 'v', 200);
    mem.files.grow("PA", 'g', 420);
    let at = |k: usize| format!("PA/{}", nth('g', k));
    for k in (0..20).chain(100..420) {
        let path = inside(&at(k), "nodes");
        let links = mem.files.node(&path).links;
        let title = nth('g', k);
        let node = NodeFile {
            links,
            ..convention(&title)
        };
        mem.live(&at(k), node, 40_000);
    }
    for k in 0..60 {
        let id = nth('p', k);
        mem.benched(&format!("PA/{id}"), convention(&id));
    }
    let evidence = (20..100).map(|k| learn(&at(k), [typed(1)]));
    let promotions = (0..60).map(|k| promote(&format!("PA/{}", nth('p', k))));
    let deletes = (400..420).map(|k| fade(&at(k)));
    let demotes = (0..20).map(|k| demote(&at(k)));
    let new = (0..20).map(|k| {
        let id = nth('y', k);
        bench(&format!("PA/{id}"), convention(&id))
    });
    let ops: Vec<Op> = evidence
        .chain(promotions)
        .chain(deletes)
        .chain(demotes)
        .chain(new)
        .collect();
    mem.night(ops)
}

#[test]
fn t60_what_a_large_night_becomes() {
    let night = large();
    assert_eq!(night.list.len(), 200);
    let out = night.just_build();
    let evidence = |line: &&String| line.starts_with("AddEvidence");
    let applied = out.applied();
    assert_eq!(applied.iter().filter(evidence).count(), 80);
    assert!(applied.len() - 80 <= 50, "{}", applied.len());
}

#[test]
#[ignore = "heavy: it measures time"]
fn t60_under_two_seconds() {
    let night = large();
    let decisions = night.decisions();
    let view = night.mem.files.view();
    let given = Given {
        values: &night.values,
        refs: night.refs.as_ref(),
        refused: &night.refused,
        without_memory: false,
        earlier: night.earlier.clone(),
        before_fresh: &night.before_fresh,
        knows: &|_| false,
        around: None,
    };
    let once = || {
        let start = Instant::now();
        build(&night.mem.state, &view, &decisions, &given).expect("a night");
        start.elapsed()
    };
    once();
    let best = (0..3).map(|_| once()).min().expect("three");
    println!("T-D3-60: {} ms", best.as_millis());
    assert!(best.as_secs() < 2, "{best:?}");
}
