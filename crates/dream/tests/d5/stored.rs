//! What a stored candidate keeps (T-D5-18), and what the debate refused and the user says again (T-D5-19).

use std::collections::BTreeSet;

use serde_json::{Value, json};
use svapna_dream::Change;
use svapna_dream::grouping::{Accepted, Candidate, RejectedBefore, Standing, Texts};
use svapna_dream::reading::{Excerpt, Kind, Observation, Piece};

use crate::lab::node_id;
use crate::rig::*;
use crate::say::*;

const C1: &str = "c0000001";

#[tokio::test(start_paused = true)]
async fn t18_a_every_field_comes_back() {
    let mut rig = Rig::new("d5t18");
    let open = with(
        cand(
            C1,
            &PNPM,
            "TK3 d1 typed @18:00; TK2 d1 reply @09:00; TK1 d0 agent m2",
        ),
        |one| {
            let asked = one.proofs[1].words.as_mut().expect("words");
            asked.question = Some("Shall I use pnpm from now on?".to_owned());
            one.against = [said("TK4 d1 typed"), said("TK3 d0 typed m8")]
                .iter()
                .map(|one| one.proof(&NPM))
                .collect();
            one.nights = svapna_dream::Days([date(1), date(2)].into());
            one.again = true;
            let (id, at) = (node_id("r0000001"), stamp(0, "12:00"));
            one.rejected_before = Some(RejectedBefore { id, at });
        },
    );
    let refused = judged(
        cand("c0000002", &FOLDER, "TK5 d0 typed +rule +corrects"),
        "reject",
        "one_time_by_nature",
        1,
    );
    let benched = with(
        judged(
            cand("c0000003", &SHORT, "TK6 d0 typed +everywhere"),
            "accept",
            "none",
            1,
        ),
        |one| {
            one.state = Standing::Benched;
            one.item = Some(node_id("w0000001"));
            one.text = Some(Accepted {
                texts: Texts {
                    title: "Short commit messages".to_owned(),
                    summary: "Under 60 characters.".to_owned(),
                    open_when: "When committing.".to_owned(),
                    body: "Keep them short.\n\n- One line.".to_owned(),
                },
                kind: Kind::Convention,
                held: true,
            });
        },
    );
    let turned = turned_down(&cand("c0000004", &GUIDE, "TK7 d0 typed"), 1);
    let all = [
        (open, "open", vec![1, 2, 3, 4]),
        (refused, "refused", vec![5]),
        (benched, "benched", vec![6]),
    ];
    let puts = all.iter().map(|(one, ..)| put(one));
    rig.put(puts.chain([turned.clone()]));
    rig.restart();
    let state = rig.state();
    let items = &state.candidates[&crate::lab::pa()];
    assert_eq!(items.len(), all.len() + 1);
    let Change::Put { id, item, .. } = turned else {
        panic!("a put");
    };
    assert_eq!(items[&id], item, "rejectedByUser");
    for (one, word, chats) in all {
        let item = &items[&one.id];
        assert_eq!(item["state"], word);
        let chats: BTreeSet<String> = chats.into_iter().map(|n| cht(n).to_string()).collect();
        assert_eq!(item["chats"], json!(chats), "{word}");
        let mut wanted = serde_json::to_value(&one).expect("JSON");
        wanted["chats"] = json!(chats);
        if word == "open" {
            let mut proofs = one.proofs.clone();
            proofs.reverse();
            wanted["proofs"] = json!(proofs);
        }
        assert_eq!(Value::Object(item.clone()), wanted, "{word}");
    }
}

/// The sources that still have their words, by task.
fn with_words(one: &Candidate) -> Vec<String> {
    let all = one.proofs.iter().filter(|proof| proof.words.is_some());
    all.map(|proof| brief(proof).split(' ').next().expect("a task").to_owned())
        .collect()
}

#[tokio::test(start_paused = true)]
async fn t18_b_the_oldest_loses_its_words() {
    let mut rig = Rig::new("d5t18b");
    let first = (1..=20).map(|n| {
        let day = if n == 1 { 0 } else { 4 };
        seen(&PLAN, &format!("TK{n} d{day} typed"))
    });
    let first: Vec<Observation> = first.collect();
    rig.sc.answer([A::Same]);
    let out = rig.night(4, &first).await;
    let mut told = out.sources();
    assert_eq!(with_words(&rig.one(&PLAN)).len(), 20);
    rig.sc.answer([A::Same]);
    let out = rig.night(5, &[seen(&PLAN, "TK21 d5 typed")]).await;
    told.extend(out.sources());
    rig.restart();
    let one = rig.one(&PLAN);
    assert_eq!((one.proofs.len(), told.len()), (21, 21));
    let wanted: Vec<String> = (2..=21).map(|n| format!("TK{n}")).collect();
    let words: BTreeSet<String> = with_words(&one).into_iter().collect();
    assert_eq!(words, wanted.into_iter().collect());
    assert_eq!(brief(&one.proofs[0]), "TK1 d0 typed");
    // Without the first one, the sources would span two days.
    assert!(rig.verdict(&one, 5, "").enough, "it still counts");
}

#[tokio::test(start_paused = true)]
async fn t18_c_the_longest_words() {
    let rig = Rig::new("d5t18c");
    let long = "\u{1f600}".repeat(1_000);
    let read = (1..=21).map(|n| {
        let mut one = seen(&PNPM, &format!("TK{n} d{n} reply"));
        one.citations[0].snippet = Excerpt(vec![Piece::Text(long.clone())]);
        one.citations[0].question = Some(long.clone());
        one
    });
    let read: Vec<Observation> = read.collect();
    rig.sc.answer([A::Same]);
    rig.night(21, &read).await;
    let one = rig.one(&PNPM);
    assert_eq!(one.proofs.len(), 21);
    assert_eq!(one.proofs[0].words, None);
    for proof in &one.proofs[1..] {
        let words = proof.words.as_ref().expect("words");
        assert_eq!(words.question.as_ref(), Some(&long));
        assert_eq!(words.snippet, Excerpt(vec![Piece::Text(long.clone())]));
    }
    let size = rig.stored().to_string().len();
    assert!(size < 8 * 1_024 * 1_024, "{size}");
}

#[tokio::test(start_paused = true)]
async fn t19_refused_then_said_again() {
    let rig = Rig::new("d5t19");
    let refused = "c0000001 refused PNPM [TK1 d0 typed +rule]";
    let one = cand(C1, &PNPM, "TK1 d0 typed +rule");
    rig.put([put(&judged(one, "reject", "one_time_by_nature", 0))]);
    let before = rig.stored();
    assert_eq!(rig.night(1, &[]).await.calls(), 0);
    rig.sc.answer([A::Same]);
    let out = rig.night(2, &[seen(&PNPM, "TK1 d2 typed m9")]).await;
    assert_eq!(out.sent[0].brief(), ["e1 refused PNPM", "n1 new PNPM"]);
    assert_eq!(
        (rig.all(), rig.stored()),
        (vec![refused.to_owned()], before)
    );
    assert!(!rig.is_debated(&rig.one(&PNPM), 2));
    rig.sc.answer([A::Same]);
    rig.night(3, &[seen(&PNPM, "TK2 d3 typed")]).await;
    assert_eq!(
        rig.all(),
        ["c0000001 open PNPM [TK1 d0 typed +rule; TK2 d3 typed]"]
    );
    let one = rig.one(&PNPM);
    assert!(rig.is_debated(&one, 3));
    assert_eq!(one.rejected_before, None, "the user didn't reject it");
}

/// What can't count goes before the oldest that can (N6).
#[tokio::test(start_paused = true)]
async fn t18_b_context_loses_its_words_first() {
    let rig = Rig::new("d5t18n");
    let read = (1..=21).map(|n| {
        let origin = if n == 15 { "agent" } else { "typed" };
        seen(&PNPM, &format!("TK{n} d{n} {origin}"))
    });
    let read: Vec<Observation> = read.collect();
    rig.sc.answer([A::Same]);
    rig.night(21, &read).await;
    let one = rig.one(&PNPM);
    let gone = one.proofs.iter().filter(|proof| proof.words.is_none());
    let gone: Vec<String> = gone.map(brief).collect();
    assert_eq!(
        (one.proofs.len(), gone),
        (21, vec!["TK15 d15 agent".to_owned()])
    );
}

/// An instruction that the user dropped takes its words along (N12).
#[tokio::test(start_paused = true)]
async fn t18_an_instruction_that_was_dropped() {
    let mut rig = Rig::new("d5t18d");
    let item = |one: &mut Candidate| one.item = Some(node_id("w0000001"));
    let said = "TK1 d0 typed m7 +rule +everywhere +remembered";
    let both = with(cand(C1, &PNPM, &format!("{said}; TK2 d1 typed")), item);
    rig.put([put(&both)]);
    let out = rig.night(2, &[]).await;
    assert_eq!(
        (out.calls(), rig.all()),
        (0, vec!["c0000001 open PNPM [TK2 d1 typed]".to_owned()])
    );
    assert!(!rig.is_debated(&rig.one(&PNPM), 2));

    rig.clear();
    rig.put([put(&with(cand(C1, &PNPM, said), item))]);
    let out = rig.night(2, &[]).await;
    assert_eq!(
        (out.calls(), rig.all().len()),
        (0, 0),
        "nothing is left of it"
    );
    assert_eq!(out.told("e:c0000001")[0]["reason"], "dropped");

    rig.clear();
    let waits = rig.waits("w0000001", PNPM.claim, "TK1 d0 m7", Some(C1));
    // The words of an instruction are those of its item.
    let both = with(both, |one| {
        let words = one.proofs[0].words.as_mut().expect("words");
        words.snippet = Excerpt(vec![Piece::Text(PNPM.claim.to_owned())]);
    });
    rig.put([waits, put(&both)]);
    let before = rig.stored();
    rig.night(2, &[]).await;
    assert_eq!(rig.stored(), before, "it still waits");
}

/// What the user rejects later is held against what was open by then, once (N15).
#[tokio::test(start_paused = true)]
async fn t18_a_rejection_that_came_later() {
    let mut rig = Rig::new("d5t18r");
    let no = |fix: &Fix, day: usize| vec![rejection("r0000001", fix, day, "12:00")];
    let line = "c0000001 open PNPM [TK1 d0 typed]";
    for (row, answer, after) in [
        ("one group", A::Same, format!("{line} before r0000001")),
        ("two", A::Apart, line.to_owned()),
    ] {
        rig.clear();
        rig.put([put(&cand(C1, &PNPM, "TK1 d0 typed"))]);
        rig.library.rejected = no(&PNPM, 1);
        rig.sc.answer([answer]);
        let out = rig.night(1, &[]).await;
        assert_eq!(
            out.sent[0].brief(),
            ["e1 rejected PNPM", "n1 new PNPM"],
            "{row}"
        );
        assert_eq!(rig.all(), [after], "{row}");
        let before = rig.stored();
        let out = rig.night(2, &[]).await;
        assert_eq!((out.calls(), rig.stored()), (0, before), "{row}: once");
    }
    // Of a rejected candidate only the day is known, so it counts from that day's end: the next night looks once more.
    for answer in [A::Same, A::Apart] {
        rig.clear();
        rig.library.rejected = Vec::new();
        let turned = turned_down(&cand("c0000002", &PNPM, "TK2 d0 typed"), 1);
        rig.put([put(&cand(C1, &PNPM, "TK1 d0 typed")), turned]);
        let mut calls = Vec::new();
        for (n, answers) in [(1, vec![answer.clone()]), (2, vec![answer]), (3, vec![])] {
            rig.sc.answer(answers);
            calls.push(rig.night(n, &[]).await.calls());
        }
        assert_eq!(calls, [1, 1, 0]);
    }
    for (row, fix, day) in [("the other bucket", BUILD, 1), ("older", PNPM, 0)] {
        rig.clear();
        rig.put([put(&cand(C1, &PNPM, "TK1 d0 typed"))]);
        rig.library.rejected = no(&fix, day);
        assert_eq!(rig.night(1, &[]).await.calls(), 0, "{row}");
        assert_eq!(rig.all(), [line], "{row}");
    }
}
