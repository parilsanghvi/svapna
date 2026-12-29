//! Ways in which a night could lose a memory on the bench: a drop that a yes stops and what the note says of it, and the record that a memory without one gets (T-D10a-86, 87, 89 and 90).

use serde_json::{Value, json};
use svapna_dream::view::Refused;
use svapna_dream::{BenchState, Dropped, Item, LedgerState, Noted};
use svapna_memory::{DeleteReason, Kind};
use svapna_protocol::DreamAcceptParams;

use crate::build::{Files, scope_of};
use crate::cast::*;
use crate::home::CH2;
use crate::nodes::id;
use crate::rig::{Pc, Tonight, base_seed, on_the_bench};

/// The waiting item HOLD comes from.
const ITEM_H: &str = "w0000005";

pub fn accept(pc: &Pc, node: &str) -> Result<bool, Refused> {
    let params = DreamAcceptParams {
        id: node.to_owned(),
        base: pc.w().at().to_string(),
    };
    pc.view(|view| view.accept(&params))
}

/// HOLD on the bench, asking for the user's yes.
fn holding(label: &str) -> Pc {
    let said = [hold_said()];
    let node = memory("Push after the tests pass", Kind::Behavior, &said);
    let files = base().with(|t| t.add(&bench(HOLD), node));
    let mut seed = base_seed();
    seed.extend(on_the_bench(HOLD, &files.node(&bench(HOLD)), &said));
    let claim = Claim::new(HOLD, "behavior", "push after the tests", &said);
    let claim = claim.with("item", ITEM_H.into()).benched(true);
    seed.push(claim.put("PA"));
    seed.extend(waiting(
        ITEM_H,
        "push after the tests",
        &said[0],
        Some(HOLD),
    ));
    Pc::of(label, &files, seed)
}

/// The night's drop of HOLD, and what the note could say of it.
fn drops(t: &mut Tonight, why: Noted) {
    t.delete("PA/psh00001", DeleteReason::Dropped);
    let own = t.list.last_mut().expect("the drop");
    own.ties.for_want_of_yes = why == Noted::Expired;
    t.noted.insert(id(HOLD), why);
}

fn gone_of(note: Option<&Value>) -> Value {
    note.map_or(Value::Null, |note| note["gone"].clone())
}

/// The night has read its state when the yes comes.
#[test]
fn t86_what_the_note_says_of_a_drop_that_a_yes_stopped() {
    let words = Noted::Dropped(Dropped::Contradicted);
    let rows = [
        ("a", Noted::Expired, true, None),
        ("b", Noted::Expired, false, Some("expired")),
        ("f", words.clone(), true, Some("contradicted")),
        ("f, no yes", words, false, Some("contradicted")),
    ];
    for (row, why, has_yes, told) in rows {
        let pc = holding("d10a86");
        let before = pc.files();
        let run = pc.night(34, |t| {
            drops(t, why);
            t.evidence("PA/tests001", &[typed(CH2, 9, "MARK-T3 snapshots")]);
            if has_yes {
                accept(&pc, HOLD).unwrap_or_else(|e| panic!("{row}: {e:?}"));
            }
        });
        let gone = gone_of(pc.note(&run).as_ref());
        let tests = pc.files().node(&live(TESTS));
        assert_eq!(tests.evidence.len(), 2, "{row}: the rest of the night");
        if let Some(told) = told {
            assert!(pc.has(&stone(HOLD)) && !pc.has(&bench(HOLD)), "{row}");
            assert_eq!(gone, json!([{ "id": HOLD, "why": told }]), "{row}");
            assert!(pc.record("PA/psh00001").is_none(), "{row}");
            continue;
        }
        assert_eq!(gone, Value::Null, "{row}");
        assert!(!pc.has(&stone(HOLD)), "{row}");
        let after = pc.files();
        assert_eq!(after.node(&bench(HOLD)), before.node(&bench(HOLD)), "{row}");
        let record = pc.record("PA/psh00001").expect("its record");
        assert_eq!(record["bench"]["held"], false, "{row}");
        assert_eq!(record.get("waiting"), None, "{row}");
        let item = pc.waits(ITEM_H).expect("its item");
        assert_eq!(item.get("candidate"), Some(&json!(HOLD)), "{row}");
        assert!(pc.state().ledger.nodes[&id(HOLD)].accepted, "{row}");
    }
}

/// What dream state keeps of the claims of a scope.
fn claims(pc: &Pc, scope: &str) -> Vec<(String, Item)> {
    let state = pc.state();
    let all = state.candidates.get(&scope_of(scope)).into_iter().flatten();
    all.map(|(id, item)| (id.to_string(), item.clone()))
        .collect()
}

fn names(all: &[(String, Item)]) -> Vec<&str> {
    all.iter().map(|(id, _)| id.as_str()).collect()
}

const LOST: &str = "mssx0001";
const KEPT: &str = "kptx0001";
const HIDDEN: &str = "hddn0001";
const REMOVED: &str = "rmvd0001";
const FOREIGN: &str = "frgn0001";

/// One memory on probation has lost its record; beside it is everything that must not get one.
fn one_without(label: &str) -> Pc {
    let said = |n: u64| vec![typed(CH2, n, "MARK-LS words")];
    let on_it = [(LOST, 5), (KEPT, 6), (HIDDEN, 7), (FOREIGN, 8)];
    let files: Files = base().with(|t| {
        for (node, n) in on_it {
            t.add(&bench(node), convention(&format!("On it {n}"), &said(n)));
        }
    });
    let mut seed = base_seed();
    for (node, n) in [(LOST, 5), (KEPT, 6)] {
        seed.extend(on_the_bench(node, &files.node(&bench(node)), &said(n)));
    }
    let gone = convention("Gone meanwhile", &said(9));
    seed.extend(on_the_bench(REMOVED, &gone, &said(9)));
    seed.push(bench_line(HIDDEN, BenchState::Stale, "2026-12-20"));
    let claim = Claim::new(KEPT, "convention", "MARK-KP a claim", &said(6));
    seed.push(claim.benched(false).put("PA"));
    Pc::of(label, &files, seed)
}

#[test]
fn t90_which_file_gets_a_record() {
    let mut pc = one_without("d10a90");
    let ledger = pc.home.text("ledger.jsonl");
    let before = claims(&pc, "PA");
    pc.restart();
    let after = claims(&pc, "PA");
    let mut want = names(&before);
    want.push(LOST);
    want.sort_unstable();
    want.dedup();
    assert_eq!(names(&after), want);
    for one in before.iter().filter(|(id, _)| id != LOST) {
        assert!(after.contains(one), "it is as it was: {one:?}");
    }
    assert!(claims(&pc, "user").is_empty() && claims(&pc, "PB").is_empty());
    assert_eq!(pc.home.text("ledger.jsonl"), ledger, "no line for it");
    let record = pc.record("PA/mssx0001").expect("its record");
    assert_eq!(record["state"], "benched");
    assert_eq!(record["bench"]["held"], true);
    assert_eq!(record["bench"]["reach"], "project");
    assert_eq!(record["kind"], "convention");
    assert_eq!(record["proofs"], json!([]));
    let texts = pc.home.files();
    pc.restart();
    assert_eq!(pc.home.files(), texts, "a second start changes nothing");
}

/// The claims file of the project is gone, and its ledger is there.
#[test]
fn t90_every_memory_of_a_lost_claims_file() {
    let mut pc = one_without("d10a90l");
    pc.close();
    let claims_file = pc.home.file("candidates/PA.json");
    std::fs::remove_file(claims_file).expect("the claims");
    pc.open();
    pc.restart();
    let mut want = [LOST, KEPT, NEW];
    want.sort_unstable();
    assert_eq!(names(&claims(&pc, "PA")), want);
}

/// After a fresh start nothing says that a file on the bench is on probation.
#[test]
fn t90_g_after_a_fresh_start() {
    let mut pc = one_without("d10a90g");
    pc.fresh();
    pc.restart();
    let state = pc.state();
    assert!(state.candidates.is_empty(), "{:?}", state.candidates);
    assert_ne!(state.ledger, LedgerState::default(), "the control");
    assert!(pc.has(&bench(LOST)));
}
