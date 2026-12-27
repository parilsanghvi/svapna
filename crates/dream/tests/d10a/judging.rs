//! The user's word on one thing: accept (AC1) and reject (RJ1 to RJ6).

use serde_json::{Value, json};
use svapna_dream::view::{Judged, Refused};
use svapna_dream::{Change, Trigger};
use svapna_memory::{Action, DeleteReason, Record, TreeView as _};
use svapna_protocol::{
    DreamAcceptParams, DreamDropRejectionParams, DreamRefusal, DreamRejectParams,
};

use crate::build::{full, opens as links};
use crate::cast::*;
use crate::home::{CH1, CH2, CH3};
use crate::rig::{Pc, Tonight, base_seed};
use crate::user::{edit, restore};

/// A candidate of the user's words, and the item it comes from.
const X: &str = "cand0001";
const ITEM_X: &str = "w0000005";

fn accept(pc: &Pc, node: &str) -> Result<bool, Refused> {
    let params = DreamAcceptParams {
        id: node.to_owned(),
        base: pc.w().at().to_string(),
    };
    pc.view(|view| view.accept(&params))
}

#[track_caller]
fn because<T: std::fmt::Debug>(got: Result<T, Refused>) -> DreamRefusal {
    match got {
        Err(Refused::Because(why)) => why,
        Err(Refused::NotWaiting) => DreamRefusal::NotWaiting,
        Err(Refused::UnknownLearning) => DreamRefusal::UnknownLearning,
        other => panic!("{other:?}"),
    }
}

fn count(pc: &Pc, key: &str) -> usize {
    pc.keys().iter().filter(|one| *one == key).count()
}

#[test]
fn t18_t20_accept() {
    let mut pc = Pc::new("t20");
    pc.night(3, Tonight::full);
    pc.set("2026-12-26T02:30:00Z");
    let files = pc.files();
    let texts = pc.home.files();
    for node in [WAIT, NEW, FADE, PTR, TESTS] {
        assert_eq!(
            because(accept(&pc, node)),
            DreamRefusal::NotWaiting,
            "{node}"
        );
    }
    let unknown = because(accept(&pc, "zzzz0001"));
    assert_eq!(unknown, DreamRefusal::UnknownLearning, "g");
    let wrong = accept(&pc, "no id");
    assert!(matches!(wrong, Err(Refused::InvalidParams)), "i: {wrong:?}");
    assert_eq!(pc.home.files(), texts, "only the first row changes a file");

    accept(&pc, HOLD).expect("the tap");
    accept(&pc, HOLD).expect("a second one");
    assert_eq!(count(&pc, "accepted:psh00001"), 1);
    let line = pc.home.text("ledger.jsonl");
    let line = line.lines().find(|line| line.contains("accepted:psh00001"));
    let line: Value = serde_json::from_str(line.expect("a line")).expect("json");
    assert_eq!(line["by"], "user");
    let record = pc.record("PA/psh00001").expect("its record");
    assert_eq!(record["bench"]["held"], false);
    assert!(pc.files() == files, "no memory commit");
    assert!(pc.notes().needs_you.is_empty(), "07: it leaves the list");
    pc.restart();
    accept(&pc, HOLD).expect("a third one");
    assert_eq!(count(&pc, "accepted:psh00001"), 1);
    pc.reject("PA/psh00001");
    assert_eq!(because(accept(&pc, HOLD)), DreamRefusal::NotWaiting, "f");
}

#[track_caller]
fn rejected_at(pc: &Pc, node: &str) -> svapna_memory::Tombstone {
    let files = pc.files();
    match files.view().record(&full(&stone(node))).expect("a file") {
        Some(Record::Tombstone(stone)) => stone,
        other => panic!("{node}: {other:?}"),
    }
}

#[test]
fn t22_a_memory_on_the_bench_is_wrong() {
    let mut pc = Pc::new("t22");
    pc.night(3, Tonight::full);
    pc.set("2026-12-26T02:30:00Z");
    let judged = pc.reject_candidate(WAIT).expect("a memory");
    let Judged::Memory { items, .. } = judged else {
        panic!("WAIT is a memory");
    };
    assert!(
        items.iter().any(|item| item.1.as_str() == ITEM),
        "{items:?}"
    );
    accept(&pc, HOLD).expect("the tap");
    for node in [WAIT, HOLD, PTR] {
        assert!(pc.has(&bench(node)), "{node}");
        let file = pc.files().node(&bench(node));
        pc.reject(&format!("PA/{node}"));
        assert!(!pc.has(&bench(node)), "{node}");
        let stone = rejected_at(&pc, node);
        assert_eq!(stone.reason, [DeleteReason::UserRejected], "{node}");
        assert_eq!(stone.title, file.title, "{node}");
        assert_eq!(stone.told, Some((file.summary, file.kind)), "{node}");
        assert!(pc.record(&format!("PA/{node}")).is_none(), "{node}");
    }
    let check = |pc: &Pc| {
        assert!(pc.waits(ITEM).is_none(), "a");
        assert_eq!(count(pc, "pendingLeft:w0000002"), 1);
        let text = pc.home.text("ledger.jsonl");
        let left = text
            .lines()
            .find(|line| line.contains("pendingLeft:w0000002"));
        assert!(left.expect("a line").contains("userRejected"));
    };
    check(&pc);
    let texts = pc.home.files();
    for _ in 0..3 {
        pc.restart();
    }
    check(&pc);
    assert_eq!(pc.home.text("ledger.jsonl"), texts["ledger.jsonl"]);
    pc.night(8, |t| {
        let said = [typed(CH1, 7, "MARK-H2 pushed again")];
        t.events.extend(said.iter().map(|one| one.line(TESTS)));
    });
    for node in [WAIT, HOLD, PTR] {
        assert!(!pc.has(&live(node)) && !pc.has(&bench(node)), "{node}");
    }
}

/// Candidate X with a verdict and something against it, from a waiting item.
fn open_x() -> Vec<Change> {
    let said = [
        typed(CH1, 1, "MARK-X1 the first"),
        typed(CH2, 1, "MARK-X2 the second"),
    ];
    let against = typed(CH2, 2, "MARK-X3 against it");
    let claim = Claim::new(X, "preference", "MARK-XC a claim", &said)
        .with("against", json!([against.proof()]))
        .with("item", ITEM_X.into())
        .accepted("MARK-XV");
    let mut seed = waiting(ITEM_X, "MARK-X1 the first", &said[0], Some(X));
    seed.push(claim.put("PA"));
    seed
}

fn pc_with(label: &str, more: Vec<Change>) -> Pc {
    let mut seed = base_seed();
    seed.extend(more);
    let pc = Pc::of(label, &base(), seed);
    pc.set("2026-12-26T04:30:00Z");
    pc
}

fn rejection(kind: &str, claim: &str) -> Value {
    json!({
        "id": X, "chats": [], "kind": kind, "claim": claim, "day": "2026-12-26",
        "state": "rejectedByUser",
    })
}

#[test]
fn t23_a_candidate_is_wrong() {
    let said = [
        typed(CH1, 1, "MARK-X1 the first"),
        typed(CH3, 1, "MARK-X2 the second"),
    ];
    let claim = |kind| Claim::new(X, kind, "MARK-XC a claim", &said);
    let verdict = json!({
        "day": "2026-12-21", "verdict": "reject", "reason": "tooVague", "evidence": [],
    });
    let before = json!({ "id": "kepd0001", "at": "2026-12-01T06:30:00.000Z" });
    let rows = [
        ("open", "PA", "preference", open_x()),
        ("refused", "PA", "convention", {
            let claim = claim("convention").with("state", "refused".into());
            vec![claim.with("debated", verdict).put("PA")]
        }),
        ("rejectedBefore", "PA", "convention", {
            vec![claim("convention").with("rejectedBefore", before).put("PA")]
        }),
        (
            "of the user",
            "user",
            "preference",
            vec![claim("preference").put("user")],
        ),
    ];
    for (row, scope, kind, seed) in rows {
        let mut pc = pc_with("t23", seed);
        let at = pc.w().at();
        let judged = pc
            .reject_candidate(X)
            .unwrap_or_else(|e| panic!("{row}: {e:?}"));
        assert!(matches!(judged, Judged::Candidate(..)), "{row}");
        let own = format!("{scope}/{X}");
        let want = rejection(kind, "MARK-XC a claim");
        let check = |pc: &Pc| {
            assert_eq!(
                pc.record(&own).map(Value::Object),
                Some(want.clone()),
                "{row}"
            );
            for word in ["MARK-X1", "MARK-X2", "MARK-X3", "MARK-XV"] {
                let in_items = pc.found(word);
                let in_items = in_items.iter().any(|name| name.starts_with("candidates/"));
                assert!(!in_items, "{row}: {word}");
            }
        };
        check(&pc);
        assert_eq!(pc.w().at(), at, "{row}: no memory commit");
        assert!(pc.waits(ITEM_X).is_none(), "{row}");
        assert_eq!(
            count(&pc, "pendingLeft:w0000005"),
            usize::from(row == "open")
        );
        let texts = pc.home.files();
        let again = pc.reject_candidate(X).expect("again");
        assert!(matches!(again, Judged::Already(_)), "{row}");
        assert_eq!(
            pc.home.files(),
            texts,
            "{row}: a second one changes nothing"
        );
        pc.restart();
        pc.set("2028-01-26T17:10:00Z");
        check(&pc);
    }
}

#[test]
fn t24_what_cant_be_rejected() {
    let files = base().with(|t| {
        t.add(
            &live("ab0c0001"),
            convention("The user edited it", &[typed(CH1, 1, "x")]),
        );
        t.join(&live(IDX), links(["ab0c0001"]));
        t.add(
            "PB/nodes/ab0c0002",
            convention("Of another project", &[typed(CH3, 1, "x")]),
        );
        t.join("PB/root", links(["ab0c0002"]));
    });
    let pc = Pc::of("t24", &files, base_seed());
    pc.acts(Action::Edit, |t| edit(t, &live("ab0c0001")));
    let texts = pc.home.files();
    for node in [OWN, IDX, PIDX] {
        let got = because(pc.reject_candidate(node));
        assert_eq!(got, DreamRefusal::NotFromDream, "{node}");
    }
    for node in ["zzzz0001", "root"] {
        let got = because(pc.reject_candidate(node));
        assert_eq!(got, DreamRefusal::UnknownLearning, "{node}");
    }
    for node in ["ab0c0001", "ab0c0002"] {
        let got = pc.reject_candidate(node).expect(node);
        assert!(matches!(got, Judged::Memory { .. }), "{node}");
    }
    assert_eq!(pc.home.files(), texts);
    pc.reject("PA/ab0c0001");
    let got = pc.reject_candidate("ab0c0001").expect("a deleted one");
    assert!(matches!(got, Judged::Already(_)), "a deleted one");
}

#[test]
fn t26_a_rejection_is_taken_back() {
    let mut pc = pc_with("t26", open_x());
    pc.reject_candidate(X).expect("the reject");
    let forget = |pc: &Pc, node: &str| {
        let params = DreamDropRejectionParams {
            id: node.to_owned(),
        };
        pc.view(|view| view.drop_rejection(&params))
    };
    assert!(forget(&pc, X).expect("c"));
    assert!(pc.record("PA/cand0001").is_none());
    let texts = pc.home.files();
    assert!(!forget(&pc, X).expect("d"));
    assert_eq!(
        because(forget(&pc, NEW)),
        DreamRefusal::UnknownLearning,
        "e"
    );
    assert_eq!(
        because(forget(&pc, TESTS)),
        DreamRefusal::UnknownLearning,
        "e"
    );
    assert_eq!(pc.home.files(), texts);
    assert!(pc.waits(ITEM_X).is_none(), "the item doesn't come back");
    pc.restart();
    assert!(pc.waits(ITEM_X).is_none());

    let pc = Pc::new("t26a");
    pc.night(3, Tonight::full);
    let old = pc.files().node(&live(NEW));
    let wait = pc.files().node(&bench(WAIT));
    pc.reject("PA/pnpm0001");
    pc.reject("PA/cmmt0001");
    for (node, file) in [(NEW, old), (WAIT, wait)] {
        pc.acts(Action::Restore, |t| restore(t, "PA", node, file));
        assert!(pc.has(&live(node)) && !pc.has(&stone(node)), "{node}");
        assert!(pc.files().node(&live(node)).protected, "{node}");
    }
    pc.night(4, |t| {
        let more = typed(CH1, 7, "MARK-N3 pnpm again");
        t.evidence("PA/pnpm0001", &[more]);
    });
    let known = &pc.state().ledger.nodes[&crate::nodes::id(NEW)];
    assert_eq!(known.score, Some(50_000), "a");
    assert_eq!(pc.files().node(&live(NEW)).evidence.len(), 3, "a");
    assert!(pc.has(&live(WAIT)) && !pc.has(&bench(WAIT)), "b");
    assert!(pc.waits(ITEM).is_none());
}

/// The items a task that opens now is shown.
fn slot(pc: &Pc) -> Vec<String> {
    let list = svapna_dream::PendingList::new(
        std::sync::Arc::clone(&pc.w().dreams),
        || Some(svapna_memory::RedactionValues::default()),
        |_| {},
    );
    let shown = list.for_task(&crate::build::project_id("PA"));
    let shown = shown.expect("the list").into_iter();
    shown.map(|item| item.id.to_string()).collect()
}

#[test]
fn t68_a_cut_in_the_middle_of_rejecting_a_candidate() {
    let cuts = [
        ("a", "append ledger.jsonl", false),
        ("b, half", "append ledger.jsonl", true),
        ("b", "appended ledger.jsonl", false),
        ("c", "placed pending/PA.json", false),
        ("d", "write pending/PA.json", false),
    ];
    for (row, at, is_half) in cuts {
        let mut pc = pc_with("t68", open_x());
        assert!(slot(&pc).contains(&ITEM_X.to_owned()), "the control");
        if is_half {
            pc.seam().keep(at, 40);
        } else {
            pc.ends_at(at);
        }
        let judged = pc.reject_candidate(X);
        assert!(judged.is_ok(), "{row}: X's own file decides: {judged:?}");
        assert_eq!(
            pc.record("PA/cand0001").expect("X")["state"],
            "rejectedByUser",
            "{row}"
        );
        assert!(
            !slot(&pc).contains(&ITEM_X.to_owned()),
            "{row}: hidden at once"
        );
        pc.close();
        pc.open();
        assert!(
            !slot(&pc).contains(&ITEM_X.to_owned()),
            "{row}: before the repair"
        );
        pc.w().recover().expect("the start");
        let check = |pc: &Pc| {
            assert!(pc.waits(ITEM_X).is_none(), "{row}");
            assert_eq!(count(pc, "pendingLeft:w0000005"), 1, "{row}");
            assert_eq!(
                pc.record("PA/cand0001").expect("X")["state"],
                "rejectedByUser"
            );
        };
        pc.reject_candidate(X).expect("the same again");
        check(&pc);
        let texts = (
            pc.home.text("ledger.jsonl"),
            pc.home.text("candidates/PA.json"),
        );
        for _ in 0..3 {
            pc.restart();
        }
        check(&pc);
        assert_eq!(
            (
                pc.home.text("ledger.jsonl"),
                pc.home.text("candidates/PA.json")
            ),
            texts
        );
    }

    let pc = pc_with("t68d", open_x());
    pc.seam().refuse("write pending/PA.json");
    pc.reject_candidate(X).expect("the reject");
    assert!(!slot(&pc).contains(&ITEM_X.to_owned()));
    pc.seam().calm();
    pc.reject_candidate(X).expect("the same again");
    assert!(pc.waits(ITEM_X).is_none(), "d: the same reject finishes it");
    assert_eq!(count(&pc, "pendingLeft:w0000005"), 1);

    let mut pc = pc_with("t68e", open_x());
    pc.seam().refuse("write candidates/PA.json");
    assert!(pc.reject_candidate(X).is_err(), "e");
    pc.seam().calm();
    for _ in 0..2 {
        assert_eq!(pc.record("PA/cand0001").expect("X")["state"], "open", "e");
        assert!(slot(&pc).contains(&ITEM_X.to_owned()), "e");
        assert_eq!(count(&pc, "pendingLeft:w0000005"), 0, "e");
        pc.restart();
    }
}

#[test]
fn t27_a_fault_after_the_commit_of_a_reject() {
    let cuts = [
        "append ledger.jsonl",
        "appended ledger.jsonl",
        "write candidates/PA.json",
        "placed candidates/PA.json",
        "write pending/PA.json",
    ];
    for at in cuts {
        for ends in ["a restart", "a task", "a dream"] {
            let mut pc = Pc::new("t27");
            pc.night(3, Tonight::bench_wait);
            pc.set("2026-12-26T02:30:00Z");
            assert!(slot(&pc).contains(&ITEM.to_owned()), "the control");
            pc.ends_at(at);
            pc.takes_out("PA/cmmt0001", DeleteReason::UserRejected)
                .unwrap_or_else(|e| panic!("{at}: the commit is made: {e}"));
            assert!(!pc.has(&bench(WAIT)));
            assert!(
                !slot(&pc).contains(&ITEM.to_owned()),
                "{at}: hidden at once"
            );
            if ends == "a restart" {
                pc.close();
                pc.open();
                assert!(
                    !slot(&pc).contains(&ITEM.to_owned()),
                    "{at}: before the repair"
                );
                pc.w().recover().expect("the start");
            } else {
                pc.seam().calm();
                if ends == "a task" {
                    slot(&pc);
                } else {
                    pc.w().begin(Trigger::Schedule).expect("a dream");
                }
            }
            let what = format!("{at}, {ends}");
            assert!(pc.waits(ITEM).is_none(), "{what}");
            assert!(pc.record("PA/cmmt0001").is_none(), "{what}");
            assert_eq!(count(&pc, "pendingLeft:w0000002"), 1, "{what}");
            let ledger = pc.home.text("ledger.jsonl");
            for _ in 0..3 {
                pc.restart();
            }
            assert_eq!(pc.home.text("ledger.jsonl"), ledger, "{what}");
        }
    }
}

#[test]
fn t56_the_text_that_was_read() {
    let pc = Pc::new("t56");
    pc.night(3, Tonight::full);
    let old = pc.w().at().to_string();
    let with = |base: &str| {
        let params = DreamRejectParams {
            id: TESTS.to_owned(),
            base: base.to_owned(),
            orphans: None,
        };
        pc.view(|view| view.reject(&params))
    };
    pc.night(4, |t| {
        t.evidence("PA/tests001", &[typed(CH2, 9, "MARK-T3 snapshots")]);
    });
    assert!(with(&old).is_ok(), "new evidence is no new text");
    pc.acts(Action::Edit, |t| edit(t, &live(TESTS)));
    let got = with(&old);
    let at = pc.w().at();
    let is_stale = matches!(got, Err(Refused::StaleBase(now)) if now == at);
    assert!(is_stale, "{got:?}");
    assert!(with(&at.to_string()).is_ok());
}
