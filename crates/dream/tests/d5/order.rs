//! Whom a night debates first, how many, and only what it can pay to the end (T-D5-23 and 28).

use svapna_dream::debate::{Debated, MOST, reserves};
use svapna_dream::grouping::Candidate;
use svapna_dream::{Over, Stop};

use crate::cast::*;
use crate::lab::node_id;
use crate::rig::*;
use crate::say::*;

/// A candidate of PNPM's text with a claim of its own.
fn named(id: &str, claim: &str, sources: &str) -> Candidate {
    with(cand(id, &PNPM, sources), |one| {
        one.claim = Some(claim.to_owned());
    })
}

/// The claims of the debates of a night, in order, each of three calls.
fn claims_in(out: &Out) -> Vec<String> {
    let roles = out.asked();
    assert_eq!(roles, "ASV".repeat(roles.len() / 3));
    let claim = |sent: &Sent| {
        let (_, after) = sent
            .text
            .split_once("[claim | preference]\n| ")
            .expect("a claim");
        after.lines().next().expect("a line").to_owned()
    };
    out.sent.iter().step_by(3).map(claim).collect()
}

#[tokio::test(start_paused = true)]
async fn t23_who_comes_first() {
    let mut rig = Rig::new("d5t23");
    let waits = |rig: &mut Rig, item: &str, id: &str, day: usize| {
        let text = format!("W on day {day}.");
        let source = format!("TK{} d{day} m7", 10 + day);
        let own = rig.waits(item, &text, &source, Some(id));
        let mark = "typed +rule +everywhere +remembered";
        let one = with(named(id, &text, &format!("{source} {mark}")), |one| {
            one.item = Some(node_id(item));
            let words = one.proofs[0].words.as_mut().expect("words");
            words.snippet = whole(&text);
        });
        rig.put([own, put(&one)]);
    };
    waits(&mut rig, "w0000001", "c0000001", 5);
    waits(&mut rig, "w0000002", "c0000002", 4);
    rig.put([
        put(&named("c0000003", "cA", "TK1 d1 typed; TK2 d1 typed")),
        put(&named(
            "c0000004",
            "cB",
            "TK3 d3 typed; TK4 d3 typed; TK5 d3 typed",
        )),
        put(&named("c0000005", "cC", "TK6 d0 typed; TK7 d2 typed")),
    ]);
    rig.sc.maybe(each(&memory(&PNPM), &val("accept")));
    let out = rig.debates(6, &[]).await;
    assert_eq!(
        claims_in(&out),
        ["W on day 4.", "W on day 5.", "cB", "cC", "cA"]
    );
}

#[tokio::test(start_paused = true)]
async fn t23_twenty_a_night() {
    assert_eq!(MOST, 20);
    let mut rig = Rig::new("d5t23b");
    rig.active = Some(vec![22, 23, 24]);
    let name = |n: usize| format!("Claim {n:02}");
    let all = (0..23).map(|n| {
        let sources = format!("TK{} d{n} typed; TK{} d{n} typed", 2 * n + 1, 2 * n + 2);
        put(&named(&format!("c{n:07}"), &name(n), &sources))
    });
    rig.put(all.collect::<Vec<_>>());
    let before = rig.state();
    rig.sc.maybe(each(&memory(&PNPM), &val("accept")));
    let out = rig.debates(22, &[]).await;
    assert_eq!(claims_in(&out), (0..20).map(name).collect::<Vec<_>>());
    let after = rig.state();
    let of = |state: &svapna_dream::State, n: usize| {
        state.candidates[&crate::lab::pa()][&node_id(&format!("c{n:07}"))].clone()
    };
    for n in 20..23 {
        assert_eq!(of(&after, n), of(&before, n), "{n}");
    }
    rig.sc.maybe(each(&memory(&PNPM), &val("accept")));
    let out = rig.debates(23, &[]).await;
    assert_eq!(claims_in(&out), (20..23).map(name).collect::<Vec<_>>());
    assert_eq!(rig.debates(24, &[]).await.calls(), 0);
}

fn read() -> [svapna_dream::reading::Observation; 2] {
    ["TK1 d0 typed", "TK2 d0 typed @15:00"].map(|one| seen(&PNPM, one))
}

/// What the three calls about the candidate of [`read`] set aside.
fn needs() -> [u64; 3] {
    let one = cand(C1, &PNPM, TWO);
    let own = reserves(&case_of(&one));
    // Each answer may have 8,000 tokens, and those before it are read again (DB4, DB5).
    assert!(own[0] > 8_000 && own[1] > own[0] + 7_000 && own[2] > own[1] + 7_000);
    own
}

fn debate() -> [A; 3] {
    three(&memory(&PNPM), &val("accept"))
}

/// What a grouping costs here: 1,000 tokens in and 100 out.
const GROUPED: u64 = 1_100;

/// The next night has all it needs and nothing new, and ends the debate.
async fn next_night(mut rig: Rig, row: &str, asked: &str) {
    rig.cap = 1_000_000;
    let mut answers = Vec::new();
    if asked.starts_with('G') {
        answers.push(A::Same);
    }
    answers.extend(debate());
    rig.sc.answer(answers);
    let out = rig.debates(1, &[]).await;
    assert_eq!(out.asked(), asked, "{row}");
    assert_eq!(ended(&out), "ready preference project", "{row}");
}

#[tokio::test(start_paused = true)]
async fn t28_only_what_can_be_paid_to_its_end() {
    let needs: u64 = needs().iter().sum();
    let rig = Rig::new("d5t28a");
    rig.sc.answer([A::NoBudget]);
    let out = rig.debates(0, &read()).await;
    assert_eq!((out.calls(), &out.debated), (0, &Debated::default()), "a");
    assert_eq!(rig.all().len(), 2, "a");
    assert!(
        rig.all()
            .iter()
            .all(|line| line.starts_with("new ungrouped"))
    );
    next_night(rig, "a", "GASV").await;

    for (row, left, asked) in [("b", needs - 1, "G"), ("c", needs, "GASV")] {
        let mut rig = Rig::new("d5t28b");
        rig.cap = GROUPED + left;
        let mut answers = vec![A::Same];
        if row == "c" {
            answers.extend(debate());
        }
        rig.sc.answer(answers);
        let out = rig.debates(0, &read()).await;
        assert_eq!(out.asked(), asked, "{row}");
        if row == "c" {
            assert_eq!(ended(&out), "ready preference project", "{row}");
            continue;
        }
        let one = rig.one(&PNPM);
        assert_eq!(stands(&one), "open", "{row}");
        assert_eq!(out.told("d:").len() + out.told("b:").len(), 0, "{row}");
        next_night(rig, row, "ASV").await;
    }
}

/// From here on each role costs all that was set aside for it.
fn costs_all(rig: &Rig) {
    let schemas = svapna_dream::debate::Speaker::ALL.map(svapna_dream::debate::form);
    for ((who, size), schema) in ["A", "S", "V"].into_iter().zip(needs()).zip(schemas) {
        let beside = 8_000 + u64::try_from(schema.len().div_ceil(2)).expect("small");
        rig.sc.asks(who, size - beside);
    }
    rig.sc.costs(8_000);
}

#[tokio::test(start_paused = true)]
async fn t28_what_ends_a_debate_early() {
    let needs: u64 = needs().iter().sum();
    // The grouping's answer has 8,000 tokens too here.
    let grouped = 9_000;
    let mut rig = Rig::new("d5t28d");
    costs_all(&rig);
    rig.cap = grouped + needs;
    let [adv, ske, _] = debate();
    rig.sc.answer([A::Same, A::bad(), adv, ske]);
    let out = rig.debates(0, &read()).await;
    assert_eq!(
        (&*out.asked(), out.stop),
        ("GAAS", Some(Stop::Over(Over::Budget))),
        "d"
    );
    assert_eq!(stands(&rig.one(&PNPM)), "open", "d");
    next_night(rig, "d", "ASV").await;

    let mut rig = Rig::new("d5t28e");
    costs_all(&rig);
    rig.cap = needs + 2_000;
    rig.put([
        put(&cand(C1, &PNPM, TWO)),
        put(&cand(
            C2,
            &SHORT,
            "TK3 d0 typed @16:00; TK4 d0 typed @17:00",
        )),
    ]);
    rig.sc.answer(debate());
    let out = rig.debates(0, &[]).await;
    assert_eq!((&*out.asked(), out.stop), ("ASV", None), "e");
    assert!(out.sent[0].text.contains(PNPM.claim), "e");
    assert_eq!(stands(&rig.one(&SHORT)), "open", "e");
    rig.sc.costs(100);
    rig.sc.answer(three(&memory(&SHORT), &val("accept")));
    let out = rig.debates(1, &[]).await;
    assert_eq!(out.asked(), "ASV", "e");
    assert!(out.sent[0].text.contains(SHORT.claim), "e");

    let rig = Rig::new("d5t28f");
    let [adv, ske, _] = debate();
    rig.sc.answer([A::Same, adv, ske, A::Quota]);
    let out = rig.debates(0, &read()).await;
    assert_eq!(
        (&*out.asked(), out.stop),
        ("GASV", Some(Stop::Over(Over::Quota))),
        "f"
    );
    assert_eq!(stands(&rig.one(&PNPM)), "open", "f");
    next_night(rig, "f", "ASV").await;
}

/// Grouping is paid from the reading share, debates from all that is left.
#[tokio::test(start_paused = true)]
async fn t28_the_reading_share() {
    let needs: u64 = needs().iter().sum();
    let mut rig = Rig::new("d5t28g");
    rig.cap = needs;
    rig.sc.asks("G", rig.cap * 2 / 3 - 8_000);
    rig.put([put(&cand(C1, &PNPM, TWO))]);
    rig.sc.answer(debate());
    let out = rig.debates(0, &[seen(&SHORT, "TK5 d0 typed")]).await;
    assert_eq!(out.asked(), "ASV");
    assert_eq!(ended(&out), "ready preference project");
}
