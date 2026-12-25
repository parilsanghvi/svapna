//! A bucket without a good answer, night after night (T-D5-08).

use svapna_dream::grouping::Candidate;
use svapna_dream::{Change, ItemStore, Stop};

use crate::lab::{node_id, pa};
use crate::nodes::PA;
use crate::rec::prj;
use crate::rig::*;
use crate::say::*;

const W: &str = "w0000001";
/// The same thing as PNPM in other words.
const ALWAYS: Fix = Fix {
    claim: "Always use pnpm.",
    ..PNPM
};
const TWO: [&str; 2] = [
    "new open Always use pnpm. [TK2 d0 typed] unseen",
    "new open PNPM [TK1 d0 typed] unseen",
];

fn bad() -> [A; 2] {
    [A::bad(), A::bad()]
}

fn two() -> Vec<svapna_dream::reading::Observation> {
    vec![
        seen(&PNPM, "TK1 d0 typed"),
        seen(&ALWAYS, "TK2 d0 typed @15:00"),
    ]
}

/// The two as they wait, with so many failed nights.
fn waiting(failed: &str) -> [String; 2] {
    [
        format!("new ungrouped Always use pnpm. [TK2 d0 typed]{failed}"),
        format!("new ungrouped PNPM [TK1 d0 typed]{failed}"),
    ]
}

/// PNPM and ALWAYS in one group.
fn together() -> A {
    A::Named(
        vec![vec!["PNPM".to_owned(), ALWAYS.claim.to_owned()]],
        Vec::new(),
    )
}

/// The one that the two became, whichever of them it is: they are of one age.
fn one_of_two(rig: &Rig) -> Candidate {
    let mut all = [rig.of(&PNPM), rig.of(&ALWAYS)].concat();
    assert_eq!(all.len(), 1, "{:?}", rig.all());
    let one = all.remove(0);
    assert_eq!(briefs(&one.proofs), "TK1 d0 typed; TK2 d0 typed");
    assert!(!one.unseen, "{}", line_of(&one));
    one
}

/// What each call asked about, sorted.
fn asked(out: &Out) -> Vec<Vec<String>> {
    let new = |sent: &Sent| -> Vec<String> {
        let all = sent.lines().into_iter().filter(Line::is_new);
        let mut all: Vec<String> = all.map(|line| line.what).collect();
        all.sort();
        all
    };
    let mut all: Vec<Vec<String>> = out.sent.iter().map(new).collect();
    all.sort();
    all
}

/// Nights 0 to 2, on which the two got no good answer.
async fn three_bad_nights(rig: &Rig) {
    for n in 0..3 {
        rig.sc.answer(bad());
        let read = if n == 0 { two() } else { Vec::new() };
        assert_eq!(rig.night(n, &read).await.calls(), 2);
    }
    assert_eq!(rig.all(), TWO);
}

#[tokio::test(start_paused = true)]
async fn t08_three_bad_nights() {
    let rig = Rig::new("d5t08");
    let built = "new open BUILD [TK3 d0 fact]";
    let with = |others: [String; 2], last: &[&str]| -> Vec<String> {
        let last = last.iter().map(|line| (*line).to_owned());
        let mut all: Vec<String> = others.into_iter().chain(last).collect();
        all.push(built.to_owned());
        all.sort();
        all
    };
    let mut read = two();
    read.push(seen(&BUILD, "TK3 d0 fact"));
    rig.sc.answer(bad().into_iter().chain([A::Same]));
    let out = rig.night(0, &read).await;
    assert_eq!(out.calls(), 3);
    assert_eq!(rig.all(), with(waiting(" failed 1"), &[]), "night 0");
    assert!(
        out.night.unfinished.contains(&prj(PA)),
        "nothing is promoted"
    );

    let before = rig.stored();
    rig.sc.answer([A::NoBudget]);
    let out = rig.night(1, &[]).await;
    assert_eq!(
        (out.calls(), rig.stored()),
        (0, before.clone()),
        "no budget"
    );
    assert!(out.night.unfinished.contains(&prj(PA)));
    rig.sc.answer([A::Down]);
    let out = rig.night(1, &[]).await;
    assert_eq!((out.calls(), out.stop), (0, Some(Stop::Retry)));
    assert_eq!(rig.stored(), before, "the provider is down");

    rig.sc.answer(bad());
    let out = rig.night(2, &[seen(&SHORT, "TK4 d2 typed")]).await;
    let short = "new ungrouped SHORT [TK4 d2 typed] failed 1";
    assert_eq!(out.calls(), 2);
    assert_eq!(rig.all(), with(waiting(" failed 2"), &[short]), "night 2");

    rig.sc.answer(bad());
    let out = rig.night(3, &[]).await;
    let short = "new ungrouped SHORT [TK4 d2 typed] failed 2";
    assert_eq!(out.calls(), 2);
    assert_eq!(rig.all(), with(TWO.map(str::to_owned), &[short]), "night 3");
    for one in rig.of(&PNPM).into_iter().chain(rig.of(&ALWAYS)) {
        assert_eq!(one.made, at(3, "22:05"));
        assert!(!rig.is_debated(&one, 3), "nobody has seen it (N7)");
    }
    assert!(out.night.unfinished.contains(&prj(PA)));

    // The two that failed are asked about one by one, after what is new; the others see them as known ones (N18, GR5).
    rig.sc.answer([A::Apart, together(), together()]);
    let out = rig.night(4, &[]).await;
    assert_eq!(asked(&out), [[ALWAYS.claim], ["PNPM"], ["SHORT"]]);
    let shown = |sent: &Sent| {
        let mut all: Vec<(String, String)> = sent
            .lines()
            .into_iter()
            .map(|line| (line.mark, line.what))
            .collect();
        all.sort();
        all
    };
    let line = |mark: &str, what: &str| (mark.to_owned(), what.to_owned());
    let (pnpm, always) = (line("candidate", "PNPM"), line("candidate", ALWAYS.claim));
    assert_eq!(
        shown(&out.sent[0]),
        [always.clone(), pnpm.clone(), line("new", "SHORT")]
    );
    for sent in &out.sent[1..] {
        let mine = shown(sent);
        assert!(
            mine == [always.clone(), line("new", "PNPM")]
                || mine == [pnpm.clone(), line("new", ALWAYS.claim)],
            "{mine:?}"
        );
    }
    assert!(rig.is_debated(&one_of_two(&rig), 4));
    let left = rig.all();
    assert_eq!(left.len(), 3, "{left:?}");
    assert!(left.contains(&"new open SHORT [TK4 d2 typed]".to_owned()));
    assert!(out.night.unfinished.is_empty());

    assert_eq!(rig.night(5, &[]).await.calls(), 0);
    rig.sc.answer([A::Same]);
    let out = rig.night(7, &[seen(&PNPM, "TK5 d7 typed")]).await;
    let known = out.sent[0].brief();
    let is_there = |line: &String| {
        line.ends_with("candidate PNPM") || line.ends_with("candidate Always use pnpm.")
    };
    assert!(known.iter().any(is_there), "{known:?}");
}

#[tokio::test(start_paused = true)]
async fn t08_a_two_runs_of_one_night() {
    let rig = Rig::new("d5t08a");
    rig.sc.answer(bad());
    rig.night(0, &two()).await;
    rig.sc.answer(bad());
    let out = rig.night_at(&at(1, "00:30"), 0, &[]).await;
    assert_eq!(
        (out.calls(), &out.day),
        (2, &date(0)),
        "it began before midnight"
    );
    assert_eq!(rig.all(), waiting(" failed 1"));
    rig.sc.answer(bad());
    rig.night(1, &[]).await;
    assert_eq!(rig.all(), waiting(" failed 2"));
}

#[tokio::test(start_paused = true)]
async fn t08_b_an_instruction_that_waits() {
    let mut rig = Rig::new("d5t08b");
    let item = rig.waits(W, PNPM.claim, "TK1 d0 @10:00", None);
    rig.put([item]);
    let source = "TK1 d0 typed +rule +everywhere +remembered";
    let mut names = Vec::new();
    for (n, wanted) in [
        (0, format!("new ungrouped item {W} failed 1")),
        (1, format!("new ungrouped item {W} failed 2")),
        (2, format!("new open PNPM [{source}] unseen item {W}")),
    ] {
        rig.sc.answer(bad());
        let out = rig.night(n, &[]).await;
        assert_eq!(out.calls(), 2, "night {n}");
        assert_eq!(out.sent[0].brief(), ["n1 new PNPM"], "night {n}: once");
        assert_eq!(rig.all(), [wanted], "night {n}");
        let item = rig.item(W).expect("it waits");
        names.push(
            item["candidate"]
                .as_str()
                .expect("its candidate")
                .to_owned(),
        );
    }
    assert_eq!(rig.one(&PNPM).id.as_str(), names[0]);
    assert!(names.iter().all(|name| *name == names[0]), "{names:?}");
    rig.sc.answer([A::Apart]);
    rig.night(3, &[]).await;
    assert_eq!(rig.all(), [format!("new open PNPM [{source}] item {W}")]);
}

/// What the user dropped from the list isn't grouped any more (D9 E1).
#[tokio::test(start_paused = true)]
async fn t08_b_an_instruction_that_was_dropped() {
    let mut rig = Rig::new("d5t08g");
    let item = rig.waits(W, PNPM.claim, "TK1 d0 @10:00", None);
    rig.put([item]);
    rig.sc.answer(bad());
    rig.night(0, &[]).await;
    rig.put([Change::Remove {
        store: ItemStore::Pending,
        scope: pa(),
        id: node_id(W),
    }]);
    let out = rig.night(1, &[]).await;
    assert_eq!((out.calls(), rig.all().len()), (0, 0));
}

#[tokio::test(start_paused = true)]
async fn t08_c_a_fourth_bad_night() {
    let rig = Rig::new("d5t08c");
    three_bad_nights(&rig).await;
    rig.sc.answer(bad().into_iter().chain(bad()));
    let out = rig.night(3, &[]).await;
    assert_eq!((out.calls(), rig.all()), (4, TWO.map(str::to_owned).into()));
    let out = rig.night(4, &[]).await;
    assert_eq!((out.calls(), rig.all()), (0, TWO.map(str::to_owned).into()));

    rig.sc.answer([A::Apart]);
    let out = rig.night(5, &[seen(&SHORT, "TK4 d5 typed")]).await;
    assert_eq!(asked(&out), [["SHORT"]], "their own texts are as they were");
    // The new candidate is a known line in them now.
    rig.sc.answer([together(), together()]);
    let out = rig.night(6, &[]).await;
    assert_eq!(asked(&out), [[ALWAYS.claim], ["PNPM"]]);
    for sent in &out.sent {
        assert_eq!(sent.brief()[0], "e1 candidate SHORT");
        assert!(
            sent.brief()[1].starts_with("e2 candidate "),
            "{}",
            sent.text
        );
    }
    one_of_two(&rig);
    assert_eq!(rig.all().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn t08_d_seen_and_left_apart() {
    let rig = Rig::new("d5t08d");
    three_bad_nights(&rig).await;
    rig.sc.answer([A::Apart, A::Apart]);
    rig.night(3, &[]).await;
    assert_eq!(rig.all(), TWO.map(|line| line.trim_end_matches(" unseen")));
    assert_eq!(rig.night(4, &[]).await.calls(), 0);
    rig.sc.answer([A::Apart]);
    let out = rig.night(6, &[seen(&SHORT, "TK4 d6 typed")]).await;
    let mut lines = out.sent[0].brief();
    for line in &mut lines {
        line.drain(..3);
    }
    lines.sort();
    let wanted = ["candidate Always use pnpm.", "candidate PNPM", "new SHORT"];
    assert_eq!(lines, wanted);
}

#[tokio::test(start_paused = true)]
async fn t08_e_the_budget_ends_between_the_tries() {
    let rig = Rig::new("d5t08e");
    rig.sc.answer([A::bad(), A::NoBudget]);
    let out = rig.night(0, &two()).await;
    assert_eq!(out.calls(), 1);
    assert_eq!(rig.all(), waiting(""));
    rig.sc.answer(bad());
    rig.night(1, &[]).await;
    let before = rig.stored();
    rig.sc.answer([A::bad(), A::NoBudget]);
    rig.night(2, &[]).await;
    assert_eq!(rig.all(), waiting(" failed 1"));
    assert_eq!(rig.stored(), before);
}

/// GR7 holds for a candidate that no grouping has seen as for any other.
#[tokio::test(start_paused = true)]
async fn t08_f_unseen_ones_and_a_memory() {
    let mut rig = Rig::new("d5t08f");
    three_bad_nights(&rig).await;
    rig.library.learned = vec![live("k3m9q2xa", &PNPM)];
    rig.sc.answer([A::Ids("n1 e1"), A::Ids("n1 e1")]);
    let out = rig.night(3, &[]).await;
    assert_eq!(rig.all(), [""; 0]);
    let [evidence] = &out.evidence()[..] else {
        panic!("{:?}", out.evidence());
    };
    for source in ["TK1 d0 typed", "TK2 d0 typed"] {
        assert_eq!(evidence.matches(source).count(), 1, "{evidence}");
    }
}

/// What nobody has seen can't hold back what is new (N18).
#[tokio::test(start_paused = true)]
async fn t08_h_unseen_ones_block_nobody() {
    let rig = Rig::new("d5t08h");
    three_bad_nights(&rig).await;
    let good = [A::Ids("n1")];
    rig.sc.answer(good.into_iter().chain(bad()).chain(bad()));
    let read = [seen(&SHORT, "TK4 d3 typed +rule")];
    let out = rig.night(3, &read).await;
    assert_eq!(asked(&out)[4], ["SHORT"], "asked once");
    assert_eq!(out.sent[0].brief()[2], "n1 new SHORT", "and first");
    assert_eq!(
        rig.all(),
        [TWO[0], TWO[1], "new open SHORT [TK4 d3 typed +rule]"]
    );
    assert!(rig.is_debated(&rig.one(&SHORT), 3));
}

/// And it goes with its age as any other, from the night that made it a candidate (N18, SO7).
#[tokio::test(start_paused = true)]
async fn t08_i_unseen_ones_expire() {
    let rig = Rig::new("d5t08i");
    three_bad_nights(&rig).await;
    rig.sc.answer(bad().into_iter().chain(bad()));
    rig.night(3, &[]).await;
    rig.night(22, &[]).await;
    assert_eq!(rig.all(), TWO, "NIGHT(22)");
    let out = rig.night(23, &[]).await;
    assert_eq!((out.calls(), rig.all().len()), (0, 0), "NIGHT(23)");
}
