//! Many callers at once, and a dream's commit in the way (T-D9-12).

use std::sync::Barrier;
use std::thread;
use std::time::{Duration, Instant};

use svapna_dream::{By, Left, ListError, MAX_ITEMS, Refusal, Trigger};

use crate::lab::*;
use crate::nodes::PA;
use crate::x::*;

/// Runs both at the same moment.
fn both<A: Send, B: Send>(a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B + Send) -> (A, B) {
    let start = Barrier::new(2);
    thread::scope(|s| {
        let one = s.spawn(|| {
            start.wait();
            a()
        });
        start.wait();
        let two = b();
        (one.join().expect("the other thread"), two)
    })
}

#[test]
fn t12_two_windows() {
    let l = L::new("t12");
    for n in 0..60 {
        let text = format!("Rule {n}");
        let (a, b) = both(|| l.add(CH1, &text), || l.add(CH2, &text));
        assert_eq!(a.0, b.0, "a: one item");
        assert!(a.1 != b.1, "a: added once");
        assert_eq!(l.sources(&a.0).len(), 2, "a: both sources");

        let ((), again) = both(|| l.drop_item(&a.0), || l.add(CH1, &text));
        let here = l.items();
        assert_eq!(here.len(), usize::from(again.0 != a.0), "c: {here:?}");
        l.check("c");
        for item in l.listed(PA) {
            l.drop_item(&item.id.to_string());
        }

        let (saved, said) = both(|| l.save(&[&text]).expect("save"), || l.add(CH1, &text));
        assert_eq!(l.items().len(), 1, "d: one item");
        assert!(saved.added.len() == usize::from(!said.1), "d: added once");
        let mut sources = l.sources(&said.0);
        sources.sort();
        assert_eq!(sources.len(), 2, "d: {sources:?}");
        l.save_spans(Vec::new()).expect("clear");
        l.drop_item(&said.0);
        l.check("d");
    }
}

#[test]
fn t12_the_last_place() {
    let l = L::new("t12-b");
    for n in 1..MAX_ITEMS {
        l.add(CH1, &format!("Rule {n}"));
    }
    for n in 0..20 {
        let (a, b) = both(
            || l.rem(CH1, &format!("One {n}")),
            || l.rem(CH2, &format!("Two {n}")),
        );
        let (won, lost) = if a.is_ok() { (a, b) } else { (b, a) };
        assert_eq!(refusal("b", lost), Refusal::ListFull);
        assert_eq!(l.listed(PA).len(), MAX_ITEMS);
        l.drop_item(&won.expect("one of them").id.to_string());
    }
}

/// The steps of a commit from after its `build` to the end of its apply.
const GATES: [&str; 7] = [
    "built",
    "checked",
    "placed runs/R/result.json",
    "appended ledger.jsonl",
    "delete pending/PA.json",
    "placed runs/R/applied",
    "published",
];

#[test]
fn t12_a_dreams_commit_is_held() {
    for is_same in [false, true] {
        for at in GATES {
            let what = format!("{at}, {is_same}");
            let mut l = L::dreaming("t12-e");
            l.add(CH1, "Use tabs.");
            let text = if is_same { "use tabs." } else { PNPM };
            let run = l.w().begin(Trigger::Schedule).expect("begin");
            let gate = l.w().seam.gate(at);
            let base = l.w().at();
            thread::scope(|s| {
                let night = only(leaving(W1, Left::Promoted));
                let commit = s.spawn(|| run.commit(base, |_| Ok(night)));
                gate.wait();
                let adding = s.spawn(|| l.add(CH2, text));
                thread::sleep(Duration::from_millis(20));
                let asked = Instant::now();
                let listed = l.items();
                assert!(
                    asked.elapsed() < Duration::from_secs(5),
                    "{what}: it waited"
                );
                assert!(listed.len() <= 2, "{what}: {listed:?}");
                gate.open();
                commit.join().expect("commit").expect(&what);
                let (id, is_new) = adding.join().expect("add");
                assert!(is_new && id == W2, "{what}: {id}");
            });
            drop(run);
            assert_eq!(l.items(), want(&[(W2, text)]), "{what}");
            assert_eq!(l.sources(W2), ["CH2 12"], "{what}");
            l.restart();
            assert_eq!(l.items(), want(&[(W2, text)]), "{what}: after a restart");
            l.check(&what);
        }
    }
}

#[test]
fn t11_a_run_in_doubt_that_cannot_be_settled() {
    let mut l = L::new("t11-d");
    l.add(CH1, PNPM);
    l.stop();
    let run = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e01";
    let id = svapna_store::RunId::parse(run).expect("a run id");
    let files = [
        ("meta.json", meta_text(&id, "schedule", T0)),
        ("note.json", note_text(&id)),
        (
            "result.json",
            result_of(&id, l.home.lab.mem.commit, true, T0, &[]),
        ),
    ];
    for (name, text) in files {
        l.home.write(&format!("runs/{run}/{name}"), text);
    }
    l.open();
    l.list().compare(l.records()).expect("compare");
    let waits = l.w().recover().expect("recover");
    assert!(
        matches!(waits, svapna_dream::Recovery::Waiting { .. }),
        "{waits:?}"
    );
    let (before, said) = (l.files(), l.said());
    l.told();
    assert_unapplied("finish", l.list().finish(), Some(&id));
    for (what, got) in [
        ("add", l.rem(CH1, "Use tabs.").map(|_| ())),
        ("drop", l.try_drop(W1)),
        ("save", l.save(&["Use tabs."]).map(|_| ())),
    ] {
        let Err(ListError::Dream(error)) = got else {
            panic!("{what}: {got:?}");
        };
        assert_unapplied::<()>(what, Err(error), Some(&id));
    }
    assert_eq!((l.files(), l.said()), (before, said));
    assert_eq!(l.items(), want(&[(W1, PNPM)]), "the last whole state");
    assert!(!l.box_file().exists() && l.told().is_empty());
    let change = l.w().change(By::User, |_| Vec::new());
    assert_unapplied("change", change, Some(&id));
    std::fs::remove_dir_all(l.home.d().join("runs").join(run)).expect("the run");
    l.restart();
    l.add(CH1, "Use tabs.");
    l.settled("t11-d");
}
