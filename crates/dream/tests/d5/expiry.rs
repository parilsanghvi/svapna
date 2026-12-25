//! What gets nothing new for too long is dropped (T-D5-16).

use svapna_dream::grouping::Candidate;
use svapna_dream::reading::{Kind, Observation};

use crate::lab::{node_id, pb};
use crate::nodes::{PA, PB};
use crate::rec::prj;
use crate::rig::*;
use crate::say::*;

const C1: &str = "c0000001";
const W: &str = "w0000001";
const ONE: &str = "TK1 d0 typed";

fn has(rig: &Rig) -> bool {
    let state = rig.state();
    let id = node_id(C1);
    state
        .candidates
        .values()
        .any(|items| items.contains_key(&id))
}

/// It is there after `kept` and gone after `gone`, with its reason and no call.
async fn ends(rig: &Rig, row: &str, (kept, gone): (usize, usize)) -> Out {
    let out = rig.night(kept, &[]).await;
    assert_eq!((out.calls(), has(rig)), (0, true), "{row}: night {kept}");
    let out = rig.night(gone, &[]).await;
    assert_eq!((out.calls(), has(rig)), (0, false), "{row}: night {gone}");
    let why = out.told(&format!("e:{C1}"));
    assert_eq!(why.len(), 1, "{row}");
    assert_eq!(why[0]["reason"], "expired", "{row}");
    assert!(why[0]["into"].is_null(), "{row}");
    out
}

#[tokio::test(start_paused = true)]
async fn t16_the_days() {
    let mut rig = Rig::new("d5t16");
    let open = || cand(C1, &PNPM, ONE);
    let rows: Vec<(&str, Candidate, Option<Vec<usize>>, (usize, usize))> = vec![
        ("a", open(), None, (20, 21)),
        ("b", judged(open(), "accept", "none", 0), None, (20, 21)),
        ("c", open(), Some(vec![0]), (60, 61)),
        ("d, at 61", open(), Some(vec![0, 30]), (61, 91)),
        ("d, at 90", open(), Some(vec![0, 30]), (90, 91)),
        (
            "h",
            judged(open(), "reject", "too_broad", 0),
            None,
            (20, 21),
        ),
    ];
    for (row, one, active, nights) in rows {
        rig.clear();
        rig.active = active;
        rig.put([put(&one)]);
        ends(&rig, row, nights).await;
    }
}

/// The same words after the end are a new candidate, and nobody rejected it.
#[tokio::test(start_paused = true)]
async fn t16_said_again_after_the_end() {
    let rig = Rig::new("d5t16z");
    rig.put([put(&judged(cand(C1, &PNPM, ONE), "reject", "too_broad", 0))]);
    ends(&rig, "h", (20, 21)).await;
    rig.sc.answer([A::Same]);
    let out = rig.night(22, &[seen(&PNPM, "TK2 d22 typed")]).await;
    assert_eq!(out.sent[0].brief(), ["n1 new PNPM"]);
    assert_eq!(rig.all(), ["new open PNPM [TK2 d22 typed]"]);
}

#[tokio::test(start_paused = true)]
async fn t16_e_f_and_j_what_is_new() {
    let mut rig = Rig::new("d5t16e");
    let convention = Fix {
        kind: Kind::Convention,
        ..PNPM
    };
    for (row, fix, source, on, nights) in [
        ("e", PNPM, "TK2 d19 typed", 19, (39, 40)),
        ("f", PNPM, "TK1 d19 typed m9", 19, (20, 21)),
        (
            "f, a better quote",
            PNPM,
            "TK1 d19 typed +rule m9",
            19,
            (20, 21),
        ),
        ("j", PNPM, "TK2 d21 typed", 21, (41, 42)),
        ("n, a paste", PNPM, "TK2 d19 pasted", 19, (20, 21)),
        ("n, the agent", PNPM, "TK2 d19 agent", 19, (20, 21)),
        ("n, a reply", convention, "TK2 d19 reply", 19, (20, 21)),
    ] {
        rig.clear();
        rig.put([put(&cand(C1, &fix, ONE))]);
        rig.sc.answer([A::Same]);
        rig.night(on, &[seen(&fix, source)]).await;
        ends(&rig, row, nights).await;
    }
}

#[tokio::test(start_paused = true)]
async fn t16_g_an_instruction() {
    let mut rig = Rig::new("d5t16g");
    let item = rig.waits(W, PNPM.claim, "TK1 d0 @10:00", Some(C1));
    let one = cand(
        C1,
        &PNPM,
        "TK1 d0 typed @10:00 +rule +everywhere +remembered",
    );
    let one = with(one, |one| one.item = Some(node_id(W)));
    rig.put([item, put(&one)]);
    let out = ends(&rig, "g", (20, 21)).await;
    assert_eq!(rig.item(W), None);
    let left = out.changes.iter().filter_map(|change| match change {
        svapna_dream::Change::Event { event, .. } => serde_json::to_value(event).ok(),
        _ => None,
    });
    let left: Vec<_> = left.filter(|event| event.to_string().contains(W)).collect();
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(left[0].to_string().contains("\"expired\""), "{left:?}");
}

#[tokio::test(start_paused = true)]
async fn t16_i_and_m_what_never_ends() {
    let rig = Rig::new("d5t16i");
    let turned = turned_down(cand(C1, &PNPM, ONE), &at(1, "12:00"));
    rig.put([put(&turned)]);
    for n in [21, 61, 200] {
        rig.night(n, &[]).await;
        assert!(has(&rig), "i: night {n}");
    }
    rig.put([ungrouped("c0000002", &seen(&SHORT, ONE))]);
    for n in [201, 262, 400] {
        rig.sc.answer([A::NoBudget]);
        rig.night(n, &[]).await;
        assert_eq!(rig.all().len(), 2, "m: night {n}");
    }
}

#[tokio::test(start_paused = true)]
async fn t16_k_and_l_something_still_waits() {
    let mut rig = Rig::new("d5t16k");
    rig.put([put(&cand(C1, &PNPM, ONE))]);
    let mut read: Vec<Observation> = vec![seen(&SHORT, "TK2 d21 typed")];
    for n in [21, 22] {
        rig.sc.answer([A::bad(), A::bad()]);
        rig.night(n, &std::mem::take(&mut read)).await;
        assert!(has(&rig), "k: night {n}");
    }
    rig.sc.answer([A::Apart]);
    let out = rig.night(23, &[]).await;
    assert!(!has(&rig), "k: nothing waits any more");
    assert_eq!(out.told(&format!("e:{C1}"))[0]["reason"], "expired");
    assert_eq!(rig.all(), ["new open SHORT [TK2 d21 typed]"]);

    rig.clear();
    rig.put([put(&cand(C1, &PNPM, ONE))]);
    let mut other = seen(&SHORT, "TK2 d20 typed");
    other.project = prj(PB);
    rig.sc.answer([A::NoBudget]);
    rig.night(20, &[other]).await;
    assert!(has(&rig), "l");
    rig.sc.answer([A::NoBudget]);
    let out = rig.night(21, &[]).await;
    assert_eq!((out.calls(), has(&rig)), (0, false), "l");
    assert_eq!(rig.state().candidates[&pb()].len(), 1, "l: it still waits");
}

/// The days run from the night that grouped the words, not from the day they were said (SO7).
#[tokio::test(start_paused = true)]
async fn t16_q_words_that_are_read_late() {
    let rig = Rig::new("d5t16q");
    rig.put([put(&cand(C1, &PNPM, ONE))]);
    rig.sc.answer([A::Same]);
    rig.night(25, &[seen(&PNPM, "TK2 d3 typed")]).await;
    let wanted = "c0000001 open PNPM [TK1 d0 typed; TK2 d3 typed]";
    assert_eq!(rig.all(), [wanted], "a new source came tonight");
    ends(&rig, "q", (45, 46)).await;

    let read = [seen(&PNPM, ONE), seen(&PNPM, "TK2 d3 typed")];
    rig.sc.answer([A::Same]);
    rig.night(50, &read).await;
    for (n, left) in [(70, 1), (71, 0)] {
        rig.night(n, &[]).await;
        assert_eq!(rig.all().len(), left, "made on NIGHT(50): night {n}");
    }
}

/// Words that can't count start no clock, so a task's first typed ones do (SO5, SO7).
#[tokio::test(start_paused = true)]
async fn t16_r_the_first_words_that_count() {
    let rig = Rig::new("d5t16r");
    rig.put([put(&cand(C1, &PNPM, "TK1 d0 agent"))]);
    rig.sc.answer([A::Same]);
    rig.night(19, &[seen(&PNPM, "TK1 d19 typed m9")]).await;
    ends(&rig, "r", (39, 40)).await;
}

/// While a chat isn't read to its end, it may hold a new source (N11).
#[tokio::test(start_paused = true)]
async fn t16_o_and_p_a_chat_that_isnt_read_to_its_end() {
    let mut rig = Rig::new("d5t16o");
    rig.put([put(&cand(C1, &PNPM, ONE))]);
    rig.unread.insert(prj(PA));
    for n in [21, 22] {
        rig.night(n, &[]).await;
        assert!(has(&rig), "o: night {n}");
    }
    rig.unread.clear();
    rig.night(23, &[]).await;
    assert!(!has(&rig), "o");

    rig.put([put(&cand(C1, &PNPM, ONE))]);
    rig.unread.insert(prj(PB));
    rig.night(21, &[]).await;
    assert!(!has(&rig), "p");
}
