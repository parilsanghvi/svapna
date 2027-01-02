//! A value that became a secret after its text was stored never leaves with a grouping call: T-434-01 to 03, 05 and 06 of i426-repairs-tests.md.

use svapna_dream::grouping::Candidate;
use svapna_dream::reading::{Kind, Observation};
use svapna_memory::Scope;

use crate::lab::node_id;
use crate::rig::*;
use crate::say::*;

const C1: &str = "c0000001";
const K: &str = "k3m9q2xa";

macro_rules! val {
    () => {
        "TESTONLY-key-WsLpQnAzXkEdCjRfVi"
    };
}
const VAL: &str = val!();

/// A thing whose every text holds VAL.
macro_rules! held {
    ($kind:ident, $what:literal) => {
        Fix {
            name: $what,
            kind: Kind::$kind,
            claim: concat!("For ", $what, " log in with ", val!(), " first."),
            path: None,
            when: concat!("When ", $what, " asks for ", val!(), "."),
            words: concat!($what, " takes ", val!()),
            title: concat!($what, " with ", val!()),
            summary: concat!("It takes ", val!(), " there."),
        }
    };
}

const LEFT: Fix = held!(Convention, "left");
const OPEN: Fix = held!(Preference, "open");
const REFUSED: Fix = held!(Preference, "refused");
const UNSEEN: Fix = held!(Preference, "unseen");
const TURNED: Fix = held!(Preference, "turned down");
const LIVE: Fix = held!(Preference, "live");
const BENCHED: Fix = held!(Convention, "benched");
const REJECTED: Fix = held!(Behavior, "rejected");
const OF_USER: Fix = held!(Preference, "the user's");
const BENCHED_OF_USER: Fix = held!(Preference, "the user's benched");
const REJECTED_OF_USER: Fix = held!(Preference, "the user's rejected");
const FAILURE: Fix = held!(AiFailure, "a failure");
const NEW: Fix = held!(Preference, "the new one");
const WAITS: &str = concat!("Always start with ", val!(), ".");

/// Whether this holds VAL or eight characters in a row of it.
fn has_part(text: &str) -> bool {
    let parts = VAL.as_bytes().windows(8);
    let mut parts = parts.map(|part| std::str::from_utf8(part).expect("ASCII"));
    parts.any(|part| text.contains(part))
}

#[track_caller]
fn is_clean(sent: &Sent) {
    let body = sent.body.to_string();
    assert!(!has_part(&body), "{body}");
}

/// The same request but for the marker in the place of VAL.
#[track_caller]
fn is_twin(hidden: &Sent, plain: &Sent) {
    is_clean(hidden);
    let want = plain.body.to_string().replace(VAL, HIDDEN);
    assert_eq!(hidden.body.to_string(), want);
}

/// The same rig twice; only the first one's calls hide VAL.
fn two(label: &str, fill: impl Fn(&mut Rig)) -> [Rig; 2] {
    [vec![VAL], Vec::new()].map(|hidden| {
        let mut rig = Rig::new(label);
        rig.hidden = hidden;
        fill(&mut rig);
        rig
    })
}

/// One of everything that a line can be about.
fn all_kinds(rig: &mut Rig) {
    let item = rig.waits("w0000001", WAITS, "TK7 d5 @10:00", None);
    let refused = cand("c0000002", &REFUSED, "TK2 d1 typed");
    rig.put([
        put(&cand(C1, &OPEN, "TK1 d1 typed")),
        put(&judged(refused, "reject", "failedCheck", 2)),
        put(&with(cand("c0000003", &UNSEEN, "TK3 d1 typed"), |one| {
            one.unseen = true;
        })),
        ungrouped("c0000004", &seen(&LEFT, "TK4 d4 typed")),
        turned_down(&cand("c0000005", &TURNED, "TK9 d0 typed"), 0),
        put(&cand("c0000006", &FAILURE, "TK10 d1 fact")),
        item,
    ]);
    rig.library.learned = vec![
        of_user(live("n0000001", &OF_USER)),
        live("n0000002", &LIVE),
        of_user(benched("n0000003", &BENCHED_OF_USER)),
        benched("n0000004", &BENCHED),
    ];
    let mut of_user = rejection("r0000001", &REJECTED_OF_USER, 1, "12:00");
    of_user.scope = Scope::User;
    rig.library.rejected = vec![of_user, rejection("r0000002", &REJECTED, 0, "12:00")];
}

#[tokio::test(start_paused = true)]
async fn t434_01_every_kind_of_line() {
    let [hidden, plain] = two("d5t434a", all_kinds);
    let mut outs = Vec::new();
    for rig in [&hidden, &plain] {
        rig.sc.answer([A::Apart, A::Apart]);
        let read = [seen(&PNPM, "TK5 d5 typed"), seen(&BUILD, "TK6 d5 fact")];
        outs.push(rig.night(5, &read).await);
    }
    let [shown, told] = &outs[..] else {
        panic!("two nights");
    };
    assert_eq!((shown.sent.len(), told.sent.len()), (2, 2));
    for (one, other) in shown.sent.iter().zip(&told.sent) {
        is_twin(one, other);
    }
    // Every row is in the call, with VAL in each of its texts but for the two clean ones.
    let lines = told.sent.iter().flat_map(|sent| sent.text.lines());
    let (held, clean): (Vec<&str>, Vec<&str>) = lines.partition(|line| line.contains(VAL));
    assert_eq!(clean.len(), 2, "{clean:?}");
    let mut rows: Vec<(String, usize)> = held
        .iter()
        .map(|line| {
            let mark = line.split(" | ").nth(1).expect("a mark");
            (mark.to_owned(), line.matches(VAL).count())
        })
        .collect();
    rows.sort();
    let want = [
        ("benched", 3),
        ("candidate", 2),
        ("candidate", 2),
        ("live", 3),
        ("new", 1),
        ("new", 2),
        ("new", 2),
        ("refused", 2),
        ("rejected", 1),
        ("rejected", 2),
        ("user, benched", 3),
        ("user, live", 3),
        ("user, rejected", 2),
    ];
    let want = want.map(|(mark, times)| (mark.to_owned(), times));
    assert_eq!(rows, want, "{held:#?}");
    assert_eq!(hidden.stored(), plain.stored(), "only the calls differ");
}

#[tokio::test(start_paused = true)]
async fn t434_02_the_stored_texts_stay() {
    for row in ["a candidate", "a memory", "the new one"] {
        let [hidden, plain] = two("d5t434b", |rig| match row {
            "a candidate" => rig.put([put(&cand(C1, &OPEN, "TK1 d0 typed"))]),
            "a memory" => rig.library.learned = vec![live(K, &LIVE)],
            _ => {}
        });
        let fix = if row == "the new one" { &NEW } else { &PNPM };
        let answer = if row == "the new one" { "n1" } else { "n1 e1" };
        let mut kept = Vec::new();
        for rig in [&hidden, &plain] {
            rig.sc.answer([A::Ids(answer)]);
            let out = rig.night(1, &[seen(fix, "TK5 d1 typed")]).await;
            assert_eq!(out.calls(), 1, "{row}");
            assert_eq!(out.sent[0].text.contains(VAL), rig.hidden.is_empty());
            let told = format!("{:?}{:?}{:?}", out.changes, out.night, out.trace);
            assert!(!told.contains("[redacted:"), "{row}: {told}");
            kept.push((rig.stored(), rig.all(), out.evidence()));
        }
        assert_eq!(kept[0], kept[1], "{row}");
        let (stored, all, evidence) = &kept[0];
        assert!(!stored.to_string().contains("[redacted:"), "{row}");
        let none: [String; 0] = [];
        match row {
            "a candidate" => {
                let want = format!("{C1} open {} [TK1 d0 typed; TK5 d1 typed]", OPEN.claim);
                assert_eq!((&all[..], evidence.len()), (&[want][..], 0));
            }
            "a memory" => {
                let want = format!("{K} [TK5 d1 typed]");
                assert_eq!((&all[..], &evidence[..]), (&none[..], &[want][..]));
            }
            _ => {
                let want = format!("new open {} [TK5 d1 typed]", NEW.claim);
                assert_eq!((&all[..], evidence.len()), (&[want][..], 0));
                assert_eq!(hidden.one(&NEW).applies_when, NEW.when);
            }
        }
    }
}

/// Two typed sources are enough for a debate, but not after the user's rejection (D5 SO6).
#[tokio::test(start_paused = true)]
async fn t434_03_a_rejected_claim_stays_rejected() {
    for (row, rejected, answer) in [
        ("a claim", Some(C1), "n1 n2 e1"),
        ("a memory", Some("r0000001"), "n1 n2 e1"),
        ("nothing", None, "n1 n2"),
    ] {
        let mut rig = Rig::new("d5t434c");
        rig.hidden = vec![VAL];
        match row {
            "a claim" => rig.put([turned_down(&cand(C1, &OPEN, "TK1 d0 typed"), 1)]),
            "a memory" => rig.library.rejected = vec![rejection("r0000001", &OPEN, 1, "12:00")],
            _ => {}
        }
        rig.sc.answer([A::Ids(answer)]);
        let read = ["TK2 d2 typed", "TK3 d2 typed @15:00"].map(|one| seen(&OPEN, one));
        let out = rig.night(2, &read).await;
        is_clean(&out.sent[0]);
        let one: Candidate = rig.one(&OPEN);
        let before = one.rejected_before.as_ref().map(|before| &before.id);
        assert_eq!(before, rejected.map(node_id).as_ref(), "{row}");
        assert_eq!(rig.is_debated(&one, 2), rejected.is_none(), "{row}");
    }
}

/// So many observations with VAL in each.
fn many(count: usize) -> Vec<Observation> {
    let one = |n: usize| claims(&format!("New {n} with {VAL}."), &format!("TK{n} d1 typed"));
    (1..=count).map(one).collect()
}

#[tokio::test(start_paused = true)]
async fn t434_05_every_request() {
    let mut rig = Rig::new("d5t434d");
    rig.hidden = vec![VAL];
    rig.put([put(&cand(C1, &OPEN, "TK1 d0 typed"))]);
    rig.sc.answer([A::bad(), A::Apart]);
    let out = rig.night(1, &[seen(&NEW, "TK2 d1 typed")]).await;
    assert_eq!(out.calls(), 2, "the repeat");
    assert_eq!(out.sent[0].body, out.sent[1].body);
    out.sent.iter().for_each(is_clean);

    rig.clear();
    rig.sc.answer([A::Apart, A::Apart]);
    let out = rig.night(2, &many(121)).await;
    let sizes = out.sent.iter().map(|sent| sent.text.lines().count());
    assert_eq!(sizes.collect::<Vec<_>>(), [120, 1]);
    for sent in &out.sent {
        is_clean(sent);
        let lines = sent.text.lines().count();
        assert_eq!(sent.text.matches(HIDDEN).count(), lines);
    }

    rig.clear();
    let alone = with(cand("c0000003", &UNSEEN, "TK3 d1 typed"), |one| {
        one.unseen = true;
        one.failed = Some(String::new());
    });
    rig.put([put(&alone)]);
    rig.sc.answer([A::Apart, A::Apart]);
    let out = rig.night(3, &[seen(&PNPM, "TK4 d3 typed")]).await;
    assert_eq!(out.calls(), 2, "one is asked about alone");
    for sent in &out.sent {
        is_clean(sent);
        assert_eq!(sent.text.matches(HIDDEN).count(), 2, "{}", sent.text);
    }
}

#[tokio::test(start_paused = true)]
async fn t434_06_only_the_texts() {
    const WORDS: &str = "The preference for c0000001 is a candidate.";
    for (row, secret, want) in [
        (
            "a kind",
            "preference",
            format!("The {HIDDEN} for c0000001 is a candidate."),
        ),
        (
            "an id",
            C1,
            format!("The preference for {HIDDEN} is a candidate."),
        ),
        (
            "a mark",
            "candidate",
            format!("The preference for c0000001 is a {HIDDEN}."),
        ),
        ("none of it", VAL, WORDS.to_owned()),
    ] {
        let mut rig = Rig::new("d5t434e");
        rig.hidden = vec![secret];
        let odd = Fix {
            claim: WORDS,
            when: "",
            ..SHORT
        };
        rig.put([put(&cand(C1, &odd, "TK1 d0 typed"))]);
        rig.sc.answer([A::Ids("n1 e1")]);
        let out = rig.night(1, &[seen(&SHORT, "TK2 d1 typed")]).await;
        let lines = format!(
            "e1 | candidate | preference | {want} | -\nn1 | new | preference | {} | {}\n",
            SHORT.claim, SHORT.when
        );
        assert_eq!(out.sent[0].text, lines, "{row}");
        let all = [format!("{C1} open {WORDS} [TK1 d0 typed; TK2 d1 typed]")];
        assert_eq!(rig.all(), all, "{row}");
    }
}
