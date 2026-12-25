//! What a group becomes, and two known things in one group (T-D5-04 to 06).

use serde_json::json;
use svapna_dream::reading::Kind::{Behavior, Convention, Preference};

use crate::lab::node_id;
use crate::rig::*;
use crate::say::*;

const K: &str = "k3m9q2xa";
const P: &str = "p8d2r7wc";
const C1: &str = "c0000001";
const C2: &str = "c0000002";
const C3: &str = "c0000003";
const R1: &str = "r0000001";

fn two() -> [svapna_dream::reading::Observation; 2] {
    [
        seen(&PNPM, "TK5 d5 typed"),
        seen(&PNPM, "TK6 d5 typed @15:00"),
    ]
}

#[tokio::test(start_paused = true)]
async fn t04_a_and_b_candidates() {
    let mut rig = Rig::new("d5t04");
    rig.sc.answer([A::Same]);
    let out = rig.night(5, &two()).await;
    assert_eq!(out.calls(), 1);
    assert_eq!(rig.all(), ["new open PNPM [TK5 d5 typed; TK6 d5 typed]"]);
    let one = rig.one(&PNPM);
    assert!(rig.is_debated(&one, 5), "a");
    let made = (one.applies_when.as_str(), one.made.as_str());
    assert_eq!(made, (PNPM.when, &*at(5, "22:05")));
    assert_eq!(out.sources(), ["TK5 d5 typed", "TK6 d5 typed"]);
    let keys = [5, 6].map(|n| format!("source:{}:{}:5", one.id, cht(n)));
    assert_eq!(out.events(), keys);

    rig.clear();
    let old = Fix {
        claim: "Always use pnpm.",
        ..PNPM
    };
    rig.put([put(&cand(C1, &old, "TK1 d0 typed"))]);
    rig.sc.answer([A::Ids("n1 n2 e1")]);
    let out = rig.night(5, &two()).await;
    assert_eq!(out.calls(), 1);
    assert_eq!(
        rig.all(),
        ["c0000001 open Always use pnpm. [TK1 d0 typed; TK5 d5 typed; TK6 d5 typed]"]
    );
    assert!(rig.is_debated(&rig.one(&old), 5), "b");
    assert_eq!(out.sources(), ["TK5 d5 typed", "TK6 d5 typed"]);
}

/// GR8: a new candidate has the kind, claim and `applies_when` of its oldest observation with a typed quote.
#[tokio::test(start_paused = true)]
async fn t04_a_whose_claim() {
    let rig = Rig::new("d5t04a");
    let own = |claim, kind, when| Fix {
        kind,
        claim,
        when,
        ..PNPM
    };
    let read = [
        seen(&own("Newer.", Behavior, "Newer."), "TK3 d3 typed"),
        seen(&own("The agent's.", Convention, "Oldest."), "TK1 d0 agent"),
        seen(&own("Typed first.", Convention, "Then."), "TK2 d1 typed"),
        seen(&own("A reply.", Preference, "Before."), "TK4 d0 reply"),
    ];
    rig.sc.answer([A::Ids("n1 n2 n3 n4")]);
    rig.night(3, &read).await;
    let state = rig.state();
    let item = state.candidates.values().flatten().next().expect("one").1;
    let own = [&item["claim"], &item["kind"], &item["appliesWhen"]];
    assert_eq!(own, ["Typed first.", "convention", "Then."]);
}

#[tokio::test(start_paused = true)]
async fn t04_c_d_and_e_memories() {
    let mut rig = Rig::new("d5t04c");
    for (row, memory, wanted) in [
        ("c", live(K, &PNPM), "k3m9q2xa"),
        ("d", benched(K, &PNPM), "k3m9q2xa"),
        ("e", of_user(live(K, &PNPM)), "user k3m9q2xa"),
        ("e, benched", of_user(benched(K, &PNPM)), "user k3m9q2xa"),
    ] {
        rig.library.learned = vec![memory];
        rig.sc.answer([A::Same]);
        let out = rig.night(5, &two()).await;
        assert_eq!((out.calls(), rig.all().len()), (1, 0), "{row}");
        let wanted = format!("{wanted} [TK5 d5 typed; TK6 d5 typed]");
        assert_eq!(out.evidence(), [wanted], "{row}");
    }
}

/// SO1 holds for a memory too: one source per task, and the better one stays.
#[tokio::test(start_paused = true)]
async fn t04_c_one_task_is_one_source() {
    let mut rig = Rig::new("d5t04d");
    rig.library.learned = vec![live(K, &PNPM)];
    rig.sc.answer([A::Same]);
    let read = [
        seen(&PNPM, "TK5 d5 agent m4"),
        seen(&PNPM, "TK5 d5 typed m6 @15:00"),
        seen(&PNPM, "TK5 d5 typed m7 @16:00"),
    ];
    let out = rig.night(5, &read).await;
    assert_eq!(out.evidence(), ["k3m9q2xa [TK5 m6 d5 typed]"]);
}

#[tokio::test(start_paused = true)]
async fn t04_f_and_g_rejected() {
    let mut rig = Rig::new("d5t04f");
    rig.library.rejected = vec![rejection(R1, &PNPM, 1, "12:00")];
    rig.sc.answer([A::Same]);
    let out = rig.night(5, &two()).await;
    let wanted = "new open PNPM [TK5 d5 typed; TK6 d5 typed] before";
    assert_eq!(out.calls(), 1, "f");
    assert_eq!(rig.all(), [format!("{wanted} {R1}")], "f");
    let one = rig.one(&PNPM);
    let before = one.rejected_before.as_ref().expect("before");
    assert_eq!(before.at, stamp(1, "12:00"));
    assert!(!rig.is_debated(&one, 5), "f");

    rig.clear();
    let turned = turned_down(cand(C1, &PNPM, "TK1 d0 typed"), &at(1, "12:00"));
    rig.put([put(&turned)]);
    let before = rig.stored()[0][C1].clone();
    rig.sc.answer([A::Same]);
    rig.night(5, &two()).await;
    assert_eq!(
        rig.all(),
        [
            "c0000001 rejectedByUser PNPM [TK1 d0 typed]".to_owned(),
            format!("{wanted} {C1}"),
        ],
        "g"
    );
    assert_eq!(rig.stored()[0][C1], before, "g: the rejection stays");
    let new = rig.of(&PNPM).into_iter().find(|one| one.id != node_id(C1));
    assert!(!rig.is_debated(&new.expect("a new one"), 5), "g");
}

#[tokio::test(start_paused = true)]
async fn t05_two_known_ones_in_a_group() {
    let mut rig = Rig::new("d5t05");
    let live_one = || live(K, &PNPM);
    let on_bench = || benched(P, &PNPM);
    let candidate = || Some(cand(C1, &PNPM, "TK1 d0 typed"));
    let no = || rejection(R1, &PNPM, 1, "12:00");
    let rows = [
        ("a", vec![live_one(), on_bench()], None, None, K),
        ("b", vec![on_bench()], candidate(), None, P),
        ("c", vec![], candidate(), Some(no()), C1),
        ("d", vec![live_one()], None, Some(no()), K),
        (
            "e",
            vec![live_one(), on_bench()],
            candidate(),
            Some(no()),
            K,
        ),
        ("f", vec![of_user(on_bench()), live_one()], None, None, K),
        (
            "f, live",
            vec![of_user(live(P, &PNPM)), live_one()],
            None,
            None,
            K,
        ),
        (
            "a user's live one before a benched one",
            vec![of_user(live(P, &PNPM)), benched(K, &PNPM)],
            None,
            None,
            P,
        ),
    ];
    for (row, learned, candidate, rejected, wins) in rows {
        rig.clear();
        rig.library.learned = learned;
        rig.library.rejected = rejected.into_iter().collect();
        let has_candidate = candidate.is_some();
        rig.put(candidate.iter().map(put));
        rig.sc.answer([A::Same]);
        let out = rig.night(5, &[seen(&PNPM, "TK9 d5 typed")]).await;
        assert_eq!(out.calls(), 1, "{row}");
        if wins == C1 {
            let wanted = format!("{C1} open PNPM [TK1 d0 typed; TK9 d5 typed] before {R1}");
            assert_eq!((rig.all(), out.evidence()), (vec![wanted], vec![]), "{row}");
            continue;
        }
        assert_eq!(rig.all(), [""; 0], "{row}");
        let evidence = out.evidence();
        let [evidence] = &evidence[..] else {
            panic!("{row}: {evidence:?}");
        };
        assert!(evidence.contains(wins), "{row}: {evidence}");
        assert_eq!(
            evidence.contains("TK1 d0"),
            has_candidate,
            "{row}: {evidence}"
        );
        assert!(evidence.contains("TK9 d5 typed"), "{row}: {evidence}");
    }
}

#[tokio::test(start_paused = true)]
async fn t05_h_nothing_new_in_the_group() {
    let mut rig = Rig::new("d5t05h");
    rig.library.learned = vec![benched(P, &PNPM)];
    rig.put([
        put(&cand(C1, &PNPM, "TK1 d0 typed")),
        put(&cand(C2, &PNPM, "TK2 d1 typed")),
    ]);
    let before = rig.stored()[0].clone();
    rig.sc.answer([A::Ids("n1, e1 e2 e3")]);
    let out = rig.night(5, &[seen(&TABS, "TK9 d5 typed")]).await;
    assert_eq!((out.calls(), out.evidence().len()), (1, 0));
    let after = rig.stored()[0].clone();
    assert_eq!([&after[C1], &after[C2]], [&before[C1], &before[C2]]);
    assert_eq!(rig.all().len(), 3);
}

/// What one row of T-D5-06 leaves, once `n1 e1 e2` is answered.
async fn merged(rig: &mut Rig, ids: &'static str) -> Out {
    rig.sc.answer([A::Ids(ids)]);
    let out = rig.night(5, &[seen(&PNPM, "TK9 d5 typed")]).await;
    assert_eq!(out.calls(), 1);
    out
}

#[tokio::test(start_paused = true)]
async fn t06_two_candidates_become_one() {
    let mut rig = Rig::new("d5t06");
    let other = Fix {
        claim: "Never use npm.",
        kind: Convention,
        ..PNPM
    };
    let one = || put(&cand(C1, &PNPM, "TK1 d0 typed"));
    let two = || cand(C2, &other, "TK2 d1 typed");
    rig.put([one(), put(&two())]);
    let out = merged(&mut rig, "n1 e1 e2").await;
    let three = "c0000001 open PNPM [TK1 d0 typed; TK2 d1 typed; TK9 d5 typed]";
    assert_eq!(rig.all(), [three], "a");
    assert_eq!(out.sources(), ["TK2 d1 typed", "TK9 d5 typed"], "a");
    let left = rig.one(&PNPM);
    assert_eq!((left.kind, &left.fresh), (PNPM.kind, &date(5)), "a");
    assert!(rig.is_debated(&left, 5), "a");
    let why = out.told("e:c0000002");
    assert_eq!(
        (&why[0]["reason"], &why[0]["into"]),
        (&json!("merged"), &json!(C1))
    );

    rig.clear();
    rig.put([one(), put(&cand(C2, &PNPM, "TK1 d1 typed m9"))]);
    merged(&mut rig, "n1 e1 e2").await;
    let wanted = "c0000001 open PNPM [TK1 d0 typed; TK9 d5 typed]";
    assert_eq!(rig.all(), [wanted], "b");

    rig.clear();
    let refused = judged(cand(C1, &PNPM, "TK1 d0 typed"), "reject", "too_broad", 1);
    rig.put([put(&refused), put(&two())]);
    // The refused one's line comes after the open one's.
    merged(&mut rig, "n1 e1 e2").await;
    assert_eq!(rig.all(), [three], "c");
    assert!(rig.is_debated(&rig.one(&PNPM), 5), "c");
}

#[tokio::test(start_paused = true)]
async fn t06_d_and_e_an_item_and_a_rejection() {
    let mut rig = Rig::new("d5t06d");
    let one = || put(&cand(C1, &PNPM, "TK1 d0 typed"));
    let item = rig.waits("w0000001", "Use pnpm, not npm.", "TK2 d4 m7", None);
    rig.put([one(), item]);
    let out = merged(&mut rig, "n1 n2 e1").await;
    assert_eq!(
        rig.all(),
        [
            "c0000001 open PNPM [TK1 d0 typed; TK2 m7 d4 typed +rule +everywhere +remembered; TK9 d5 typed] item w0000001"
        ],
        "d"
    );
    assert_eq!(
        rig.item("w0000001").expect("it waits")["candidate"],
        C1,
        "d"
    );
    assert_eq!(out.sources().len(), 2, "d");
    assert!(rig.is_debated(&rig.one(&PNPM), 5), "d");

    rig.clear();
    let before = with(cand(C2, &PNPM, "TK2 d1 typed"), |one| {
        let (id, at) = (node_id(R1), stamp(4, "12:00"));
        one.rejected_before = Some(svapna_dream::grouping::RejectedBefore { id, at });
    });
    rig.put([one(), put(&before)]);
    merged(&mut rig, "n1 e1 e2").await;
    let left = rig.one(&PNPM);
    assert_eq!(left.rejected_before, before.rejected_before, "e");
    assert_eq!((left.id.as_str(), left.proofs.len()), (C1, 3), "e");
    assert!(!rig.is_debated(&left, 5), "e: only TK9 is after it");
}

#[tokio::test(start_paused = true)]
async fn t06_f_g_and_h() {
    let mut rig = Rig::new("d5t06f");
    let all = || {
        [
            put(&cand(C1, &PNPM, "TK1 d0 typed")),
            put(&cand(C2, &PNPM, "TK2 d1 typed")),
            put(&cand(C3, &PNPM, "TK3 d2 typed")),
        ]
    };
    rig.put(all());
    merged(&mut rig, "n1 e3 e2 e1").await;
    assert_eq!(
        rig.all(),
        ["c0000001 open PNPM [TK1 d0 typed; TK2 d1 typed; TK3 d2 typed; TK9 d5 typed]"],
        "f"
    );

    rig.clear();
    rig.library.learned = vec![live(K, &PNPM)];
    rig.put(all().into_iter().take(2));
    let out = merged(&mut rig, "n1 e1 e2 e3").await;
    assert_eq!(rig.all(), [""; 0], "g");
    let [evidence] = &out.evidence()[..] else {
        panic!("g");
    };
    for source in ["TK1 d0 typed", "TK2 d1 typed", "TK9 d5 typed"] {
        assert_eq!(evidence.matches(source).count(), 1, "g: {evidence}");
    }
    for id in [C1, C2] {
        let why = out.told(&format!("e:{id}"));
        assert_eq!(
            (&why[0]["reason"], &why[0]["into"]),
            (&json!("merged"), &json!(K))
        );
    }

    rig.clear();
    rig.put(all().into_iter().take(2));
    let before = rig.stored()[0].clone();
    merged(&mut rig, "n1, e1 e2").await;
    let after = rig.stored()[0].clone();
    assert_eq!([&after[C1], &after[C2]], [&before[C1], &before[C2]], "h");
}

/// An instruction's candidate that goes into a live memory takes the item off the list; on the bench it only names it (D9 E2, E4).
#[tokio::test(start_paused = true)]
async fn t06_g_the_item_of_a_candidate_that_is_gone() {
    let mut rig = Rig::new("d5t06g");
    for (is_live, row) in [(false, "benched"), (true, "live")] {
        rig.clear();
        let memory = live(K, &PNPM);
        rig.library.learned = vec![svapna_dream::grouping::Learned {
            benched: !is_live,
            ..memory
        }];
        let item = rig.waits("w0000001", "Use pnpm, not npm.", "TK2 d1 m7", Some(C1));
        let owner = with(
            cand(C1, &PNPM, "TK2 d1 typed m7 +rule +everywhere +remembered"),
            |one| one.item = Some(node_id("w0000001")),
        );
        rig.put([item, put(&owner)]);
        let out = merged(&mut rig, "n1 e1 e2").await;
        assert_eq!(rig.all(), [""; 0], "{row}");
        let has_left = out.events().contains(&"pendingLeft:w0000001".to_owned());
        assert_eq!(has_left, is_live, "{row}: {:?}", out.events());
        let item = rig.item("w0000001");
        let names = item.map(|item| item["candidate"].clone());
        assert_eq!(names, (!is_live).then(|| json!(K)), "{row}");
    }
}

/// The candidate that is left stands for the instruction from then on, and what the user takes off the list still goes (D9 E2).
#[tokio::test(start_paused = true)]
async fn t06_the_item_goes_to_the_candidate_that_is_left() {
    let mut rig = Rig::new("d5t06k");
    let item = rig.waits("w0000001", PNPM.claim, "TK2 d1 m7", Some(C2));
    let asked = cand(C2, &PNPM, "TK2 d1 typed m7 +rule +everywhere +remembered");
    let asked = with(asked, |one| one.item = Some(node_id("w0000001")));
    rig.put([item, put(&cand(C1, &PNPM, "TK1 d0 typed")), put(&asked)]);
    merged(&mut rig, "n1 e1 e2").await;
    let one = rig.one(&PNPM);
    let own = one.item.as_ref().map(ToString::to_string);
    assert_eq!((one.id.as_str(), own.as_deref()), (C1, Some("w0000001")));
    let item = rig.item("w0000001").expect("it waits");
    assert_eq!(item["candidate"], C1);
    rig.put([svapna_dream::Change::Remove {
        store: svapna_dream::ItemStore::Pending,
        scope: crate::lab::pa(),
        id: node_id("w0000001"),
    }]);
    rig.night(6, &[]).await;
    assert_eq!(
        rig.all(),
        ["c0000001 open PNPM [TK1 d0 typed; TK9 d5 typed]"]
    );
}

/// The user's own rejection is never merged: it marks the one that is left.
#[tokio::test(start_paused = true)]
async fn t06_a_rejected_candidate_marks_the_other() {
    let mut rig = Rig::new("d5t06i");
    let turned = turned_down(cand(C1, &PNPM, "TK1 d0 typed"), &at(1, "12:00"));
    rig.put([put(&turned), put(&cand(C2, &PNPM, "TK2 d1 typed"))]);
    merged(&mut rig, "n1 e1 e2").await;
    assert_eq!(
        rig.all(),
        [
            "c0000001 rejectedByUser PNPM [TK1 d0 typed]",
            "c0000002 open PNPM [TK2 d1 typed; TK9 d5 typed] before c0000001",
        ]
    );
}

/// What can't count for the memory's kind is on the ledger, not in its file (N2).
#[tokio::test(start_paused = true)]
async fn t04_c_what_cant_count_is_no_evidence() {
    let mut rig = Rig::new("d5t04n");
    rig.library.learned = vec![live(K, &PNPM)];
    rig.sc.answer([A::Same]);
    let read = [seen(&PNPM, "TK5 d5 agent"), seen(&PNPM, "TK6 d5 pasted")];
    let out = rig.night(5, &read).await;
    assert_eq!((out.evidence().len(), rig.all().len()), (0, 0));
    let mut events = out.events();
    events.sort();
    assert_eq!(events, [5, 6].map(|n| format!("source:{K}:{}:5", cht(n))));
}

/// A rejection that came after a benched memory speaks louder than the bench (N16).
#[tokio::test(start_paused = true)]
async fn t05_i_and_j_a_benched_memory_and_a_rejection() {
    let mut rig = Rig::new("d5t05i");
    let read = || [seen(&PNPM, "TK9 d5 typed")];
    let mut memory = benched(P, &PNPM);
    memory.created = stamp(1, "12:00");
    rig.library.learned = vec![memory];
    rig.library.rejected = vec![rejection(R1, &PNPM, 2, "12:00")];
    rig.sc.answer([A::Same]);
    let out = rig.night(5, &read()).await;
    let marked = format!("new open PNPM [TK9 d5 typed] before {R1}");
    assert_eq!((rig.all(), out.evidence().len()), (vec![marked], 0), "i");
    let handed_on = |out: &Out| -> Vec<String> {
        let all = out.night.grouped.rejected.iter();
        all.map(|((_, id), before)| format!("{id} {}", before.id))
            .collect()
    };
    assert_eq!(handed_on(&out), [format!("{P} {R1}")], "i");

    rig.clear();
    let mut memory = benched(P, &PNPM);
    memory.created = stamp(3, "12:00");
    rig.library.learned = vec![memory];
    rig.library.rejected = vec![rejection(R1, &PNPM, 2, "12:00")];
    rig.sc.answer([A::Same]);
    let out = rig.night(5, &read()).await;
    assert_eq!(out.evidence(), ["p8d2r7wc [TK9 d5 typed]"], "j");
    assert_eq!(rig.all(), [""; 0], "j");
    assert_eq!(handed_on(&out), [""; 0], "j");
}

/// The newer of two debates stays, or the only one (N13).
#[tokio::test(start_paused = true)]
async fn t06_the_last_debate_after_a_merge() {
    let mut rig = Rig::new("d5t06n");
    let one = || cand(C1, &PNPM, "TK1 d0 typed");
    let two = || cand(C2, &PNPM, "TK2 d1 typed");
    let said = |one, reason, day| judged(one, "notYet", reason, day);
    for (row, first, second, reason) in [
        (
            "the second's",
            said(one(), "too_broad", 2),
            said(two(), "not_shown_lasting", 3),
            "not_shown_lasting",
        ),
        (
            "the first's",
            said(one(), "too_broad", 3),
            said(two(), "not_shown_lasting", 2),
            "too_broad",
        ),
        (
            "only the second",
            one(),
            said(two(), "too_broad", 2),
            "too_broad",
        ),
        (
            "only the first",
            said(one(), "too_broad", 2),
            two(),
            "too_broad",
        ),
    ] {
        rig.clear();
        rig.put([put(&first), put(&second)]);
        merged(&mut rig, "n1 e1 e2").await;
        let left = rig.one(&PNPM);
        let debated = left.debated.as_ref().expect("a debate");
        assert_eq!((left.id.as_str(), &*debated.reason), (C1, reason), "{row}");
        assert!(rig.is_debated(&left, 5), "{row}: TK9 is news");
    }
}
