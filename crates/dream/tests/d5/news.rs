//! No debate for what can't be stored or has nothing new (T-D5-14); which calls a debate makes is for D5's next part.

use svapna_dream::grouping::{Candidate, Standing, is_debatable};
use svapna_dream::reading::{Kind, Observation};

use crate::lab::node_id;
use crate::rig::*;
use crate::say::*;

const C1: &str = "c0000001";
const RULE: &str = "TK1 d0 typed +rule";

fn not_yet(sources: &str) -> Candidate {
    judged(cand(C1, &PNPM, sources), "notYet", "not_shown_lasting", 4)
}

/// The rows t and v to y: what counts, and what is context only (N2, N5).
fn context() -> Vec<(&'static str, Candidate, Vec<Observation>, bool)> {
    const RULE_OF: Fix = Fix {
        kind: Kind::Convention,
        ..PNPM
    };
    let read = |fix: &Fix, sources: &str| vec![seen(fix, sources)];
    let convention = cand(C1, &RULE_OF, RULE);
    let convention = judged(convention, "notYet", "not_shown_lasting", 4);
    let refused = judged(cand(C1, &PNPM, RULE), "reject", "too_broad", 4);
    let both = not_yet("TK1 d0 reply; TK2 d0 typed");
    // The chat of the second one was deleted since.
    let without = with(not_yet("TK1 d0 typed +rule; TK2 d0 typed"), |one| {
        one.proofs.pop();
    });
    vec![
        ("t", without, vec![], false),
        ("v", both, read(&PNPM, "TK1 d5 typed m9"), true),
        (
            "w, pasted",
            not_yet(RULE),
            read(&PNPM, "TK2 d5 pasted"),
            false,
        ),
        (
            "w, agent",
            not_yet(RULE),
            read(&PNPM, "TK2 d5 agent"),
            false,
        ),
        ("x", convention, read(&RULE_OF, "TK2 d5 reply"), false),
        ("y", refused, read(&PNPM, "TK2 d5 pasted"), false),
    ]
}

#[tokio::test(start_paused = true)]
async fn t14_worth_a_debate() {
    let mut rig = Rig::new("d5t14");
    let accepted = judged(cand(C1, &PNPM, RULE), "accept", "none", 4);
    let refused = judged(cand(C1, &PNPM, RULE), "reject", "too_broad", 4);
    let before = with(cand(C1, &PNPM, RULE), |one| {
        let (id, at) = (node_id("r0000001"), stamp(0, "10:00"));
        one.rejected_before = Some(svapna_dream::grouping::RejectedBefore { id, at });
    });
    let read = |sources: &str| vec![seen(&PNPM, sources)];
    let rows: Vec<(&str, Candidate, Vec<Observation>, bool)> = vec![
        ("a", cand(C1, &PNPM, "TK1 d0 typed"), vec![], false),
        ("b", cand(C1, &PNPM, RULE), vec![], true),
        ("d", cand(C1, &PLAN, RULE), vec![], true),
        ("e", not_yet(RULE), vec![], false),
        ("f", not_yet(RULE), read("TK1 d5 typed m9"), false),
        ("g", not_yet(RULE), read("TK2 d5 typed"), true),
        ("h", not_yet(RULE), read("TK2 d5 reply"), true),
        ("j", accepted, vec![], false),
        ("k", refused, read("TK2 d5 typed"), true),
        ("n", before, vec![], false),
        ("p", cand(C1, &PNPM, "TK1 d0 typed +corrects"), vec![], true),
        (
            "q",
            cand(C1, &PLAN, "TK1 d0 typed +corrects"),
            vec![],
            false,
        ),
        ("r", not_yet("TK1 d0 typed +corrects"), vec![], false),
        (
            "s",
            not_yet("TK1 d0 typed +corrects"),
            read("TK2 d5 typed"),
            true,
        ),
    ];
    let rows = rows.into_iter().chain(context());
    for (row, one, read, debated) in rows {
        rig.clear();
        rig.put([put(&one)]);
        let before = rig.stored();
        if !read.is_empty() {
            rig.sc.answer([A::Same]);
        }
        rig.night(5, &read).await;
        let all = rig.state();
        let (id, item) = all.candidates.values().flatten().next().expect("one");
        let after = Candidate::read(id, item).expect("a candidate");
        assert_eq!(
            rig.is_debated(&after, 5),
            debated,
            "{row}: {}",
            line_of(&after)
        );
        let is_context = ["w", "x", "y"].iter().any(|own| row.starts_with(own));
        if !debated && !is_context {
            assert_eq!(rig.stored(), before, "{row}: nothing has changed");
        }
        if is_context {
            assert_eq!(after.state, one.state, "{row}");
            assert_eq!(after.fresh, one.fresh, "{row}");
            assert_eq!(after.proofs.len(), 2, "{row}: it is kept as context");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t14_c_an_instruction_alone() {
    let mut rig = Rig::new("d5t14c");
    let item = rig.waits("w0000001", PNPM.claim, "TK1 d5 @10:00", None);
    rig.put([item]);
    rig.sc.answer([A::Same]);
    rig.night(5, &[]).await;
    assert!(rig.is_debated(&rig.one(&PNPM), 5));
}

#[tokio::test(start_paused = true)]
async fn t14_i_ten_quiet_nights() {
    let rig = Rig::new("d5t14i");
    rig.put([put(&not_yet("TK1 d3 typed; TK2 d4 typed"))]);
    let before = rig.stored();
    for n in 5..15 {
        assert_eq!(rig.night(n, &[]).await.calls(), 0);
        assert!(!rig.is_debated(&rig.one(&PNPM), n), "night {n}");
    }
    assert_eq!(rig.stored(), before);
}

#[tokio::test(start_paused = true)]
async fn t14_l_a_contradiction_is_no_source() {
    let rig = Rig::new("d5t14l");
    rig.put([put(&not_yet(RULE))]);
    rig.sc.answer([A::Against("NPM", "PNPM")]);
    rig.night(5, &[seen(&NPM, "TK2 d5 typed")]).await;
    assert_eq!(
        rig.all(),
        [
            "c0000001 open PNPM [TK1 d0 typed +rule] against [TK2 d5 typed]",
            "new open NPM [TK2 d5 typed]",
        ]
    );
    assert!(!rig.is_debated(&rig.one(&PNPM), 5));
}

/// A debate without a verdict stores nothing, so what was new stays new.
#[tokio::test(start_paused = true)]
async fn t14_m_a_debate_without_a_verdict() {
    let rig = Rig::new("d5t14m");
    rig.sc.answer([A::Same]);
    rig.night(4, &[seen(&PNPM, "TK1 d4 typed +rule")]).await;
    rig.night(5, &[]).await;
    assert!(rig.is_debated(&rig.one(&PNPM), 5));
}

#[tokio::test(start_paused = true)]
async fn t14_o_another_project_says_the_same() {
    let rig = Rig::new("d5t14o");
    let days = rig.days(5);
    let one = cand(C1, &PNPM, "TK1 d0 typed");
    assert!(!is_debatable(&one, &days, false));
    assert!(is_debatable(&one, &days, true));
    let before = with(one.clone(), |one| {
        let (id, at) = (node_id("r0000001"), stamp(0, "10:00"));
        one.rejected_before = Some(svapna_dream::grouping::RejectedBefore { id, at });
    });
    assert!(
        !is_debatable(&before, &days, true),
        "only SO6's numbers count"
    );
    assert!(
        !is_debatable(&not_yet("TK1 d0 typed"), &days, true),
        "no news"
    );
    for state in [
        Standing::Benched,
        Standing::Refused,
        Standing::RejectedByUser,
    ] {
        let other = with(cand(C1, &PNPM, RULE), |one| one.state = state);
        assert!(!is_debatable(&other, &days, true), "{state:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn t14_u_a_better_quote_isnt_news() {
    let rig = Rig::new("d5t14u");
    rig.put([put(&not_yet("TK1 d0 typed"))]);
    rig.sc.answer([A::Same]);
    let out = rig.night(5, &[seen(&PNPM, "TK1 d5 typed +rule m9")]).await;
    let one = rig.one(&PNPM);
    assert_eq!(rig.all(), ["c0000001 open PNPM [TK1 m9 d5 typed +rule]"]);
    assert_eq!(out.sources(), [""; 0]);
    assert!(!rig.is_debated(&one, 5));
    assert_eq!(one.kind, Kind::Preference);
}
