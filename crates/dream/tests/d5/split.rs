//! At most 120 lines a call, and what comes of a bucket that needs several (T-D5-09).

use std::collections::BTreeSet;

use svapna_dream::reading::Observation;

use crate::nodes::PA;
use crate::rec::prj;
use crate::rig::*;
use crate::say::*;

const K: &str = "k3m9q2xa";

/// So many open candidates of PA, `Known 1.` first.
fn known(rig: &Rig, count: usize) {
    let one = |n: usize| {
        let one = cand(
            &format!("c{n:07}"),
            &SHORT,
            &format!("TK{} d0 typed", 1_000 + n),
        );
        put(&with(one, |one| one.claim = Some(format!("Known {n}."))))
    };
    rig.put((1..=count).map(one));
}

/// So many observations, `New 1.` of TK1 first.
fn new(count: usize) -> Vec<Observation> {
    let one = |n: usize| claims(&format!("New {n}."), &format!("TK{n} d1 typed"));
    (1..=count).map(one).collect()
}

fn sizes(out: &Out) -> Vec<usize> {
    let all = out.sent.iter();
    all.map(|sent| sent.text.lines().count()).collect()
}

#[tokio::test(start_paused = true)]
async fn t09_every_new_one_meets_every_known_one_once() {
    let mut rig = Rig::new("d5t09");
    for (row, old, fresh, wanted) in [
        ("a", 100, 20, vec![120]),
        ("b", 100, 21, vec![120, 22]),
        ("c", 0, 121, vec![120, 1]),
        ("d", 119, 3, vec![120, 5]),
        ("e", 130, 1, vec![120, 12]),
        ("f", 200, 100, vec![120, 120, 120, 80, 120, 120, 80]),
        ("all of a call", 0, 120, vec![120]),
        ("all of a call, one known", 1, 119, vec![120]),
    ] {
        rig.clear();
        known(&rig, old);
        rig.sc.answer(wanted.iter().map(|_| A::Apart));
        let out = rig.night(1, &new(fresh)).await;
        assert_eq!(sizes(&out), wanted, "{row}");
        let (mut met, mut shown) = (Vec::new(), BTreeSet::new());
        for sent in &out.sent {
            let (new, known): (Vec<_>, Vec<_>) = sent.lines().into_iter().partition(Line::is_new);
            for one in &new {
                shown.insert(one.what.clone());
                met.extend(known.iter().map(|old| (one.what.clone(), old.what.clone())));
            }
        }
        assert_eq!((shown.len(), met.len()), (fresh, fresh * old), "{row}");
        assert_eq!(
            met.iter().collect::<BTreeSet<_>>().len(),
            met.len(),
            "{row}"
        );
        assert_eq!(rig.all().len(), old + fresh, "{row}");
        let unseen = rig.all().into_iter();
        let unseen = unseen.filter(|line| line.ends_with(" unseen")).count();
        // In c and f the new ones took two rounds, so not all of them have met.
        let wanted = if ["c", "f"].contains(&row) { fresh } else { 0 };
        assert_eq!(unseen, wanted, "{row}");
    }
}

#[tokio::test(start_paused = true)]
async fn t09_g_and_h_half_a_bucket() {
    let mut rig = Rig::new("d5t09g");
    known(&rig, 100);
    let before = rig.all();
    let fresh = |failed: &str| -> Vec<String> {
        let mut all: Vec<String> = (1..=21)
            .map(|n| format!("new ungrouped New {n}. [TK{n} d1 typed]{failed}"))
            .collect();
        all.sort();
        all
    };
    let mut after = [before.clone(), fresh(" failed 1")].concat();
    after.sort();
    rig.sc.answer([A::Same, A::bad(), A::bad()]);
    let out = rig.night(1, &new(21)).await;
    assert_eq!((sizes(&out), rig.all()), (vec![120, 22, 22], after), "g");

    rig.clear();
    known(&rig, 100);
    let mut after = [before, fresh("")].concat();
    after.sort();
    rig.sc.answer([A::Same, A::NoBudget]);
    let out = rig.night(1, &new(21)).await;
    assert_eq!((sizes(&out), rig.all()), (vec![120], after), "h");
}

#[tokio::test(start_paused = true)]
async fn t09_two_calls_give_one_two_partners() {
    let rig = Rig::new("d5t09p");
    known(&rig, 119);
    // The first call shows the known ones 1 to 117, the second the last two.
    rig.sc
        .answer([A::Ids("n1 e5, n2, n3"), A::Ids("n1 e1, n2, n3")]);
    let out = rig.night(1, &new(3)).await;
    assert_eq!(out.sent[1].brief()[0], "e1 candidate Known 118.");
    let all = rig.all();
    assert_eq!(all.len(), 118 + 2);
    let one = "new open Known 5. [TK1005 d0 typed; TK1118 d0 typed; TK1 d1 typed]";
    assert!(all.iter().any(|line| line.ends_with(&one[4..])), "{all:?}");
    assert!(!all.iter().any(|line| line.contains("Known 118.")));
}

/// How many of PA's candidates still have to be compared.
fn unseen(rig: &Rig) -> usize {
    let all = rig.all().into_iter();
    all.filter(|line| line.ends_with(" unseen")).count()
}

/// With more new ones than a round holds, each later night leaves fewer, until every two have met; no call is paid for twice (GR5, PAID).
#[tokio::test(start_paused = true)]
async fn t09_c_f_and_k_all_of_them_meet() {
    let full = || vec![120, 120, 120, 120];
    for (row, old, count, nights) in [
        (
            "c",
            0,
            121,
            vec![
                (vec![120, 1], 121),
                (vec![120, 61], 61),
                (vec![120, 61], 1),
                (vec![120, 2], 0),
            ],
        ),
        (
            "f",
            200,
            100,
            vec![
                (vec![120, 120, 120, 80, 120, 120, 80], 100),
                (full(), 40),
                (vec![120, 120, 120, 60], 0),
            ],
        ),
        (
            "k",
            60,
            61,
            vec![(vec![120, 61], 61), (vec![120, 61], 1), (vec![120, 2], 0)],
        ),
    ] {
        let rig = Rig::new("d5t09c");
        known(&rig, old);
        let (mut read, mut texts, mut met) = (new(count), Vec::new(), BTreeSet::new());
        let last = nights.len() + 1;
        for (n, (wanted, left)) in (1..).zip(nights) {
            rig.sc.maybe(A::Apart);
            let out = rig.night(n, &std::mem::take(&mut read)).await;
            assert_eq!(
                (sizes(&out), unseen(&rig)),
                (wanted, left),
                "{row}: night {n}"
            );
            for sent in out.sent {
                let lines = sent.lines();
                for one in lines.iter().filter(|line| line.is_new()) {
                    for other in lines.iter().filter(|other| other.id != one.id) {
                        let pair = BTreeSet::from([one.what.clone(), other.what.clone()]);
                        met.insert(pair);
                    }
                }
                texts.push(sent.text);
            }
        }
        assert_eq!(rig.night(last, &[]).await.calls(), 0, "{row}");
        let every = count * (count - 1) / 2 + count * old;
        assert_eq!(met.len(), every, "{row}: every two have met");
        let once: BTreeSet<&String> = texts.iter().collect();
        assert_eq!(texts.len(), once.len(), "{row}: the same call twice");
    }
}

#[tokio::test(start_paused = true)]
async fn t09_c_what_two_calls_kept_apart_comes_together() {
    let rig = Rig::new("d5t09t");
    let twin = "The same, said twice.";
    let mut read = new(121);
    read[0].claim = Some(twin.to_owned());
    read[120] = claims(twin, "TK121 d1 typed @15:00");
    rig.sc.answer([A::Same, A::Same]);
    rig.night(1, &read).await;
    let twins = |rig: &Rig| {
        let mut all = rig.all();
        all.retain(|line| line.contains(twin));
        all
    };
    let two = [
        format!("new open {twin} [TK1 d1 typed] unseen"),
        format!("new open {twin} [TK121 d1 typed] unseen"),
    ];
    assert_eq!(twins(&rig), two);
    for n in 2..5 {
        rig.sc.maybe(A::Same);
        rig.night(n, &[]).await;
    }
    let one = format!("new open {twin} [TK1 d1 typed; TK121 d1 typed]");
    assert_eq!(twins(&rig), [one]);
    assert_eq!((unseen(&rig), rig.all().len()), (0, 120));
    assert_eq!(rig.night(5, &[]).await.calls(), 0);
}

/// The night's own new ones go first, and the unseen ones fill their round up to 60 (GR5).
#[tokio::test(start_paused = true)]
async fn t09_new_ones_beside_unseen_ones() {
    let rig = Rig::new("d5t09n");
    rig.sc.answer([A::Apart, A::Apart]);
    rig.night(1, &new(121)).await;
    let own = |n: usize| claims(&format!("Own {n}."), &format!("TK{} d2 typed", 500 + n));
    let own: Vec<Observation> = (1..=10).map(own).collect();
    rig.sc.answer([A::Apart, A::Apart]);
    let out = rig.night(2, &own).await;
    assert_eq!(sizes(&out), [120, 131 - 60]);
    for sent in &out.sent {
        let new = sent.lines().into_iter().filter(Line::is_new);
        let new: Vec<String> = new.map(|line| line.what).collect();
        assert_eq!(new.len(), 60);
        let first = new.iter().take_while(|what| what.starts_with("Own "));
        assert_eq!(first.count(), 10, "{new:?}");
    }
    assert_eq!(unseen(&rig), 121 - 50);
    assert!(
        !rig.all()
            .iter()
            .any(|l| l.contains("Own ") && l.ends_with(" unseen"))
    );
}

/// A bucket begins only when all its calls fit in what reading has left, unless no night could hold them (N17).
#[tokio::test(start_paused = true)]
async fn t09_i_and_j_room_for_the_whole_bucket() {
    let built = "new open BUILD [TK900 d1 fact]";
    // Two thirds of the cap are for reading; the two calls may take about 19,300, and in i an earlier one has cost 5,000.
    for (row, cap, answer, calls) in [("i", 33_000, 4_000, 0), ("j", 24_000, 100, 2)] {
        let mut rig = Rig::new("d5t09i");
        known(&rig, 100);
        rig.cap = cap;
        rig.sc.costs(answer);
        rig.sc.answer([A::Same]);
        rig.night(1, &[seen(&BUILD, "TK900 d1 fact")]).await;
        rig.sc.answer((0..calls).map(|_| A::Apart));
        let out = rig.night(1, &new(21)).await;
        assert_eq!((out.calls(), out.stop), (calls, None), "{row}");
        let all = rig.all();
        assert_eq!(all.len(), 100 + 1 + 21, "{row}");
        assert!(all.iter().any(|line| line == built), "{row}");
        let waiting = all.iter().filter(|line| line.contains(" ungrouped "));
        let waiting: Vec<&String> = waiting.collect();
        assert_eq!(waiting.len(), if calls == 0 { 21 } else { 0 }, "{row}");
        let has_failed = waiting.iter().any(|line| line.contains(" failed "));
        assert!(!has_failed, "{row}: {waiting:?}");
        let is_unfinished = out.night.unfinished.contains(&prj(PA));
        assert_eq!(is_unfinished, calls == 0, "{row}");
        if calls == 0 {
            rig.sc.answer([A::Apart, A::Apart]);
            assert_eq!(rig.night(2, &[]).await.calls(), 2, "a new night");
            assert!(!rig.all().iter().any(|line| line.contains(" ungrouped ")));
        }
    }
}

/// What one call says speaks against a memory never counts for it, whatever the other calls put together.
#[tokio::test(start_paused = true)]
async fn t09_a_contradiction_in_another_call() {
    let mut rig = Rig::new("d5t09k");
    known(&rig, 59);
    rig.library.learned = vec![live(K, &PNPM)];
    let mut read = new(61);
    read[0].claim = Some(NPM.claim.to_owned());
    let alone: Vec<String> = (2..=60).map(|n| format!("n{n}")).collect();
    let first = format!("n1 e1, {} | n1 e60", alone.join(", "));
    rig.sc.answer([A::Made(first), A::Ids("n1 e1 e60")]);
    let out = rig.night(1, &read).await;
    assert_eq!(sizes(&out), [120, 61]);
    assert_eq!(out.sent[0].brief()[59], "e60 live PNPM");
    let evidence = out.evidence().join(" ");
    assert!(evidence.contains("TK61 d1 typed"), "{evidence}");
    assert!(!evidence.contains("TK1 d1 typed"), "{evidence}");
    let told = out.conflicts().join(" ");
    assert!(told.contains("TK1 d1 typed"), "{told}");
}
