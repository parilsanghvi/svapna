//! The numbers, at each limit and one below (T-D5-12), and after the user's rejection (T-D5-15).

use svapna_dream::grouping::Candidate;
use svapna_dream::reading::{Kind, Observation};

use crate::rig::*;
use crate::say::*;

const RULE: Fix = Fix {
    kind: Kind::Convention,
    ..PNPM
};
const R1: &str = "r0000001";
const W: &str = "w0000001";

/// The observations of a row, with a `/` between them.
fn read(fix: &Fix, row: &str) -> Vec<Observation> {
    let all = row.split('/').map(str::trim);
    all.filter(|one| !one.is_empty())
        .map(|one| seen(fix, one))
        .collect()
}

/// The one candidate that a night makes of them.
async fn made(rig: &Rig, fix: &Fix, row: &str, n: usize) -> Candidate {
    if fix.path.is_none() {
        rig.sc.answer([A::Same]);
    }
    rig.night(n, &read(fix, row)).await;
    rig.one(fix)
}

#[tokio::test(start_paused = true)]
async fn t12_the_numbers() {
    const EVERY: &[usize] = &[0, 1, 2, 3, 4, 5, 6];
    let mut rig = Rig::new("d5t12");
    let four = "TK1 d0 typed / TK2 d1 typed / TK3 d2 typed / TK4 d4 typed";
    let three_and_one = "TK1 d0 typed / TK2 d0 typed / TK3 d0 typed / TK4 d4 typed";
    let (rule, reply) = ("standing_rule", "reply_supported");
    for (row, fix, sources, verdict, active, debated, enough) in [
        ("a", PNPM, "TK1 d0 typed +rule", rule, EVERY, true, true),
        ("b", PNPM, "TK1 d0 typed", "", EVERY, false, false),
        (
            "c",
            PNPM,
            "TK1 d0 typed / TK2 d2 typed",
            "",
            EVERY,
            true,
            true,
        ),
        (
            "d",
            PNPM,
            "TK1 d0 typed / TK1 d0 typed m6",
            "",
            EVERY,
            false,
            false,
        ),
        (
            "e",
            PNPM,
            "TK1 d0 typed; TK1 d0 typed",
            "",
            EVERY,
            false,
            false,
        ),
        (
            "f",
            PNPM,
            "TK1 d0 typed / TK2 d0 typed",
            "",
            EVERY,
            true,
            true,
        ),
        (
            "g",
            PNPM,
            "TK1 d0 reply / TK2 d0 reply",
            reply,
            EVERY,
            false,
            false,
        ),
        (
            "h",
            PNPM,
            "TK1 d0 reply / TK2 d0 typed",
            reply,
            EVERY,
            true,
            true,
        ),
        (
            "i",
            PNPM,
            "TK1 d0 reply / TK2 d0 typed",
            "",
            EVERY,
            true,
            false,
        ),
        (
            "j",
            PNPM,
            "TK1 d0 reply / TK1 d0 typed m6",
            reply,
            EVERY,
            false,
            false,
        ),
        (
            "k",
            PNPM,
            "TK1 d0 reply / TK2 d0 reply / TK3 d0 typed",
            reply,
            EVERY,
            true,
            true,
        ),
        (
            "k, unsupported",
            PNPM,
            "TK1 d0 reply / TK2 d0 reply / TK3 d0 typed",
            "",
            EVERY,
            true,
            false,
        ),
        ("l", RULE, "TK1 d0 typed", "", EVERY, false, false),
        (
            "m",
            RULE,
            "TK1 d0 typed / TK2 d0 typed",
            "",
            EVERY,
            true,
            true,
        ),
        (
            "m, a reply",
            RULE,
            "TK1 d0 reply / TK2 d0 typed",
            reply,
            EVERY,
            false,
            false,
        ),
        ("n", RULE, "TK1 d0 typed +rule", rule, EVERY, true, true),
        ("o", BUILD, "TK1 d0 fact", "", EVERY, false, false),
        (
            "p",
            BUILD,
            "TK1 d0 fact / TK2 d0 fact",
            "",
            EVERY,
            true,
            true,
        ),
        ("q", BUILD, "TK1 d0 typed +rule", rule, EVERY, false, false),
        ("r", GUIDE, "TK1 d0 typed", "", EVERY, false, false),
        (
            "r, two",
            GUIDE,
            "TK1 d0 typed / TK2 d0 typed",
            "",
            EVERY,
            true,
            true,
        ),
        (
            "r, a paste",
            GUIDE,
            "TK1 d0 typed / TK2 d0 pasted",
            "",
            EVERY,
            true,
            true,
        ),
        (
            "r, the agent",
            GUIDE,
            "TK1 d0 typed / TK2 d0 agent",
            "",
            EVERY,
            false,
            false,
        ),
        (
            "r, a reply",
            GUIDE,
            "TK1 d0 typed / TK2 d0 reply",
            "",
            EVERY,
            false,
            false,
        ),
        (
            "s",
            PLAN,
            "TK1 d0 typed / TK2 d1 typed / TK3 d2 typed",
            "",
            EVERY,
            false,
            false,
        ),
        (
            "s, five days",
            PLAN,
            "TK1 d0 typed / TK2 d1 typed / TK3 d5 typed",
            "",
            EVERY,
            false,
            false,
        ),
        (
            "t",
            PLAN,
            "TK1 d0 typed / TK2 d1 typed / TK3 d2 typed / TK4 d3 typed",
            "",
            EVERY,
            false,
            false,
        ),
        ("u", PLAN, four, "", EVERY, true, true),
        ("v", PLAN, four, "", &[0, 1, 2, 4], false, false),
        ("w", PLAN, three_and_one, "", EVERY, true, true),
        ("x", PLAN, three_and_one, "", &[0, 4], false, false),
        ("y", PNPM, "TK1 d0 typed +corrects", "", EVERY, true, true),
        ("z", RULE, "TK1 d0 typed +corrects", "", EVERY, true, true),
        (
            "aa",
            PLAN,
            "TK1 d0 typed +corrects",
            "",
            EVERY,
            false,
            false,
        ),
        (
            "ab",
            BUILD,
            "TK1 d0 typed +corrects",
            "",
            EVERY,
            false,
            false,
        ),
        (
            "ac",
            PNPM,
            "TK1 d0 reply +corrects",
            "",
            EVERY,
            false,
            false,
        ),
        (
            "a behaviour as a rule",
            PLAN,
            "TK1 d0 typed +rule",
            rule,
            EVERY,
            true,
            true,
        ),
        (
            "a rule in a reply",
            PNPM,
            "TK1 d0 reply +rule",
            rule,
            EVERY,
            false,
            false,
        ),
        (
            "a rule read once",
            PNPM,
            "TK1 d0 typed",
            rule,
            EVERY,
            false,
            false,
        ),
        (
            "a rule read by the reader alone",
            PNPM,
            "TK1 d0 typed +rule",
            "",
            EVERY,
            true,
            false,
        ),
    ] {
        let others = " / TK28 d6 pasted +rule +corrects / TK29 d0 agent +rule";
        let is_pointer = fix.path.is_some();
        for sources in [sources.to_owned(), sources.to_owned() + others] {
            if is_pointer && sources.ends_with(others) {
                continue;
            }
            rig.clear();
            rig.active = Some(active.to_vec());
            let one = made(&rig, &fix, &sources, 6).await;
            let counted = rig.verdict(&one, 6, verdict);
            assert_eq!(rig.is_debated(&one, 6), debated, "{row}: {sources}");
            assert_eq!(counted.enough, enough, "{row}: {sources}");
            let is_stated = enough && verdict == rule;
            assert_eq!(counted.stated, is_stated, "{row}: {sources}");
        }
    }
}

/// SO2 holds for the kind the validator settles on.
#[tokio::test(start_paused = true)]
async fn t12_the_final_kind() {
    let rig = Rig::new("d5t12k");
    let one = made(&rig, &PNPM, "TK1 d0 typed / TK2 d2 typed", 6).await;
    for (kind, enough) in [
        (Kind::Preference, true),
        (Kind::Convention, true),
        (Kind::Pointer, true),
        (Kind::AiFailure, true),
        (Kind::Behavior, false),
    ] {
        let counted = rig.verdict_as(&one, kind, 6, "");
        assert_eq!(counted.enough, enough, "{kind:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn t15_after_a_rejection() {
    let mut rig = Rig::new("d5t15");
    let rule = "standing_rule";
    let habit = "TK1 d4 typed / TK2 d5 typed / TK3 d6 typed";
    let habits = "TK1 d4 typed / TK2 d5 typed / TK3 d6 typed / TK4 d8 typed";
    for (row, fix, sources, item, says, debated, enough) in [
        (
            "a",
            PNPM,
            "TK1 d4 typed / TK2 d5 typed",
            "",
            "",
            false,
            false,
        ),
        (
            "b",
            PNPM,
            "TK1 d4 typed / TK2 d5 typed / TK3 d6 typed",
            "",
            "",
            true,
            true,
        ),
        (
            "c",
            PNPM,
            "TK1 d4 typed / TK2 d5 typed / TK3 d3 typed @09:00",
            "",
            "",
            false,
            false,
        ),
        (
            "c, an hour later",
            PNPM,
            "TK1 d4 typed / TK2 d5 typed / TK3 d3 typed @13:00",
            "",
            "",
            true,
            true,
        ),
        (
            "d",
            PNPM,
            "TK1 d4 typed / TK2 d5 typed / TK3 d6 reply",
            "",
            "",
            true,
            true,
        ),
        (
            "e",
            PNPM,
            "TK1 d4 typed / TK2 d5 reply / TK3 d6 reply",
            "",
            "",
            false,
            false,
        ),
        (
            "f",
            PNPM,
            "TK1 d4 typed / TK1 d5 typed m6 / TK2 d6 typed",
            "",
            "",
            false,
            false,
        ),
        ("g", PNPM, "TK1 d4 typed +rule", "", rule, false, false),
        ("h", PNPM, "", "TK1 d4 m7", rule, true, true),
        ("i", PNPM, "", "TK1 d4 m7", "", true, false),
        ("j", PNPM, "", "TK1 d2 m7", rule, false, false),
        ("k", PLAN, habit, "", "", false, false),
        ("l", PLAN, habits, "", "", true, true),
        ("m", PNPM, "TK1 d4 typed +corrects", "", "", false, false),
        (
            "n",
            PNPM,
            "TK1 d4 typed / TK2 d5 typed / TK3 d6 typed ?",
            "",
            "",
            false,
            false,
        ),
        ("o", PNPM, "", "line d4 @10:00", rule, true, true),
        ("p", PNPM, "", "line d2 @10:00", rule, false, false),
        (
            "q",
            PNPM,
            "TK1 d4 typed / TK2 d5 typed / TK5 d3 typed @09:00 / TK5 d4 typed m6",
            "",
            "",
            false,
            false,
        ),
    ] {
        rig.clear();
        rig.library.rejected = vec![rejection(R1, &fix, 3, "12:00")];
        if !item.is_empty() {
            let item = rig.waits(W, PNPM.claim, item, None);
            rig.put([item]);
        }
        let one = made(&rig, &fix, sources, 9).await;
        let before = one
            .rejected_before
            .as_ref()
            .map(|before| before.id.as_str());
        assert_eq!(before, Some(R1), "{row}");
        assert_eq!(rig.is_debated(&one, 9), debated, "{row}: {}", line_of(&one));
        let says = format!("reply_supported {says}");
        assert_eq!(rig.verdict(&one, 9, &says).enough, enough, "{row}");
    }
}

/// SO6 goes by when a task first said it in typed words, and a `/remember` by its own time (N9).
#[tokio::test(start_paused = true)]
async fn t15_when_a_task_first_said_it() {
    let mut rig = Rig::new("d5t15n");
    let two = "TK1 d4 typed / TK2 d5 typed";
    let (before, later) = ("TK5 d3 typed @09:00", "TK5 d4 typed m6");
    for (row, first, then, debated) in [
        ("s", before, later, false),
        ("s, the other way round", later, before, false),
        ("r, a reply", "TK5 d3 reply @09:00", later, true),
        ("r, a paste", "TK5 d3 pasted @09:00", later, true),
        ("r, the agent", "TK5 d3 agent @09:00", later, true),
        ("r, the other way round", later, "TK5 d3 reply @09:00", true),
    ] {
        rig.clear();
        rig.library.rejected = vec![rejection(R1, &PNPM, 3, "12:00")];
        rig.sc.answer([A::Same]);
        rig.night(8, &read(&PNPM, &format!("{two} / {first}")))
            .await;
        let one = made(&rig, &PNPM, then, 9).await;
        assert_eq!(rig.is_debated(&one, 9), debated, "{row}: {}", line_of(&one));
        assert_eq!(rig.verdict(&one, 9, "").enough, debated, "{row}");
    }
    for (row, typed) in [("t", "TK1 d2 typed"), ("u", "TK1 d2 typed +corrects")] {
        for order in [true, false] {
            rig.clear();
            rig.library.rejected = vec![rejection(R1, &PNPM, 3, "12:00")];
            if order {
                rig.sc.answer([A::Same]);
                rig.night(8, &read(&PNPM, typed)).await;
            }
            let item = rig.waits(W, PNPM.claim, "TK1 d4 m7", None);
            rig.put([item]);
            let sources = if order { "" } else { typed };
            let one = made(&rig, &PNPM, sources, 9).await;
            assert!(rig.is_debated(&one, 9), "{row}: {}", line_of(&one));
            assert!(rig.verdict(&one, 9, "standing_rule").enough, "{row}");
        }
    }
}
