//! An observation that already names its memory (T-D5-03).

use serde_json::json;
use svapna_dream::reading::Relation::{Contradicts, Missed, Supports};

use crate::rig::*;
use crate::say::*;

const K: &str = "k3m9q2xa";

#[tokio::test(start_paused = true)]
async fn t03_supports() {
    let mut rig = Rig::new("d5t03");
    rig.library.learned = vec![live(K, &PNPM)];
    let out = rig
        .night(5, &[about(seen(&PNPM, "TK5 d5 typed"), K, Supports)])
        .await;
    assert_eq!((out.calls(), rig.all().len()), (0, 0), "a");
    assert_eq!(out.evidence(), ["k3m9q2xa [TK5 d5 typed]"], "a");

    let out = rig
        .night(5, &[about(seen(&PLAN, "TK6 d5 typed"), K, Supports)])
        .await;
    assert_eq!((out.calls(), rig.all().len()), (0, 0), "b");
    assert_eq!(out.evidence(), ["k3m9q2xa [TK6 d5 typed]"], "b");

    rig.sc.answer([A::Same]);
    let out = rig
        .night(5, &[about(seen(&BUILD, "TK7 d5 fact"), K, Supports)])
        .await;
    assert_eq!(out.sent[0].brief(), ["n1 new BUILD"], "c");
    assert_eq!(out.evidence(), [""; 0], "c");
    assert_eq!(rig.all(), ["new open BUILD [TK7 d5 fact]"], "c");

    rig.clear();
    rig.library.learned = vec![live(K, &PNPM)];
    rig.sc.answer([A::Apart]);
    let gone = about(seen(&PNPM, "TK8 d5 typed"), "p8d2r7wc", Supports);
    let out = rig.night(5, &[gone]).await;
    assert_eq!((out.calls(), out.evidence().len()), (1, 0), "d");
    assert_eq!(rig.all(), ["new open PNPM [TK8 d5 typed]"], "d");
}

#[tokio::test(start_paused = true)]
async fn t03_e_missed() {
    let mut rig = Rig::new("d5t03e");
    rig.library.learned = vec![live(K, &PNPM)];
    let missed = about(seen(&PNPM, "TK5 d5 typed"), K, Missed);
    rig.sc.answer([A::bad(), A::bad()]);
    let out = rig.night(5, std::slice::from_ref(&missed)).await;
    assert_eq!(out.calls(), 2);
    let kept = &rig.stored()[0];
    let kept = kept.as_object().expect("items").values().next();
    let kept = &kept.expect("one")["observation"]["memory"];
    assert_eq!(*kept, json!({ "id": K, "relation": "missed" }));
    rig.sc.answer([A::Same]);
    let out = rig.night(6, &[]).await;
    assert_eq!((out.calls(), rig.all().len()), (1, 0));
    assert_eq!(out.evidence(), ["k3m9q2xa [TK5 d5 typed]"]);
}

#[tokio::test(start_paused = true)]
async fn t03_f_contradicts() {
    for (row, answer) in [
        ("no pair", A::Apart),
        ("a pair", A::Against("NPM", "PNPM")),
        ("in one group with it", A::Ids("n1 e1")),
    ] {
        let mut rig = Rig::new("d5t03f");
        rig.library.learned = vec![live(K, &PNPM)];
        rig.sc.answer([answer]);
        let out = rig
            .night(5, &[about(seen(&NPM, "TK5 d5 typed"), K, Contradicts)])
            .await;
        assert_eq!(out.calls(), 1, "{row}");
        assert_eq!(out.evidence(), [""; 0], "{row}: it speaks against it");
        assert_eq!(out.conflicts(), ["k3m9q2xa [TK5 d5 typed]"], "{row}");
        assert_eq!(rig.all(), ["new open NPM [TK5 d5 typed]"], "{row}");
    }
}

/// What the reader said stays with the words, also when no grouping saw them for three nights.
#[tokio::test(start_paused = true)]
async fn t03_g_contradicts_after_three_bad_nights() {
    let mut rig = Rig::new("d5t03g");
    rig.library.learned = vec![live(K, &PNPM)];
    let mut read = vec![about(seen(&NPM, "TK5 d5 typed"), K, Contradicts)];
    let mut told = Vec::new();
    for n in 5..8 {
        rig.sc.answer([A::bad(), A::bad()]);
        told.extend(rig.night(n, &std::mem::take(&mut read)).await.conflicts());
    }
    assert_eq!(rig.all(), ["new open NPM [TK5 d5 typed] unseen"]);
    rig.sc.answer([A::Ids("n1 e1")]);
    let out = rig.night(8, &[]).await;
    assert_eq!(out.evidence(), [""; 0], "it speaks against it");
    told.extend(out.conflicts());
    assert_eq!(told, ["k3m9q2xa [TK5 d5 typed]"]);
}

/// What contradicts is cut from that alone (N10).
#[tokio::test(start_paused = true)]
async fn t03_h_to_j_one_group_with_what_it_contradicts() {
    let against = || about(seen(&NPM, "TK6 d5 typed @15:00"), K, Contradicts);
    let both = || {
        [
            about(seen(&PNPM, "TK5 d5 typed"), K, Contradicts),
            against(),
        ]
    };
    let one = "new open PNPM [TK5 d5 typed; TK6 d5 typed]";
    let (npm, pnpm) = (
        "new open NPM [TK6 d5 typed]",
        "new open PNPM [TK5 d5 typed]",
    );
    for (row, read, answer, evidence, all) in [
        (
            "h",
            [seen(&PNPM, "TK5 d5 typed"), against()],
            "n1 n2 e1",
            vec!["k3m9q2xa [TK5 d5 typed]"],
            vec![npm],
        ),
        ("i", both(), "n1 n2 e1", vec![], vec![one]),
        ("j", both(), "n1 n2 e1 | n1 n2", vec![], vec![npm, pnpm]),
    ] {
        let mut rig = Rig::new("d5t03h");
        rig.library.learned = vec![live(K, &PNPM)];
        rig.sc.answer([A::Ids(answer)]);
        let out = rig.night(5, &read).await;
        assert_eq!(out.evidence(), evidence, "{row}");
        let mut now = rig.all();
        for line in &mut now {
            let end = line.find(" against").unwrap_or(line.len());
            line.truncate(end);
        }
        assert_eq!(now, all, "{row}");
        let told = out.conflicts().join(" ");
        assert!(told.contains("TK6 d5 typed"), "{row}: {told}");
    }
}
