//! Sources that belong to no task, and which of two sources with one key stays (T-D5-13).

use crate::rig::*;
use crate::say::*;

const W: &str = "w0000001";
const C1: &str = "c0000001";
const C2: &str = "c0000002";

#[tokio::test(start_paused = true)]
async fn t13_instructions() {
    let mut rig = Rig::new("d5t13");
    for (row, item, read, sources, enough) in [
        ("a", "TK1 d1 m7", "TK2 d1 typed", 2, true),
        ("b", "TK1 d1 m9 @18:00", "TK1 d1 typed", 1, false),
        ("c", "line d1 @10:00", "TK2 d1 typed", 2, true),
        ("d", "TK1 d1 m7; TK1 d1 m8 @15:00", "", 1, false),
        ("e", "TK1 d1 m7; TK2 d1 m7", "", 2, true),
        ("f", "c3 d1 m2", "TK2 d1 typed", 2, true),
        (
            "a line and a message",
            "line d1 @10:00; TK1 d1 m7",
            "",
            2,
            true,
        ),
    ] {
        rig.clear();
        let item = rig.waits(W, PNPM.claim, item, None);
        rig.put([item]);
        let read: Vec<_> = [read]
            .into_iter()
            .filter(|read| !read.is_empty())
            .map(|read| seen(&PNPM, read))
            .collect();
        rig.sc.answer([A::Same]);
        rig.night(1, &read).await;
        let one = rig.one(&PNPM);
        assert_eq!(one.proofs.len(), sources, "{row}: {}", line_of(&one));
        if row == "d" {
            assert!(brief(&one.proofs[0]).starts_with("TK1 m8 "), "the later");
        }
        assert_eq!(
            one.item.as_ref().map(ToString::to_string).as_deref(),
            Some(W)
        );
        assert!(rig.is_debated(&one, 1), "{row}: it is a waiting item");
        let counted = rig.verdict(&one, 1, "");
        assert_eq!((counted.enough, counted.stated), (enough, false), "{row}");
        assert_eq!(rig.item(W).expect("it waits")["candidate"], one.id.as_str());
    }
}

/// What the user said again with `/remember` is a new source of the item's candidate (D9 W5).
#[tokio::test(start_paused = true)]
async fn t13_said_again() {
    let mut rig = Rig::new("d5t13b");
    let item = rig.waits(W, PNPM.claim, "TK1 d1 m7", None);
    rig.put([item]);
    rig.sc.answer([A::Same]);
    rig.night(1, &[]).await;
    let id = rig.one(&PNPM).id;
    let before = rig.stored();
    rig.night(2, &[]).await;
    assert_eq!(rig.stored(), before);
    let item = rig.waits(W, PNPM.claim, "TK1 d1 m7; TK2 d3 m4", Some(id.as_str()));
    rig.put([item]);
    let out = rig.night(3, &[]).await;
    let one = rig.one(&PNPM);
    assert_eq!((out.calls(), &one.id, one.proofs.len()), (0, &id, 2));
    assert_eq!(
        out.sources(),
        ["TK2 m4 d3 typed +rule +everywhere +remembered"]
    );
}

/// Said again in the same task it is the same source, but the later words are kept, and they are news (SO1, SO5).
#[tokio::test(start_paused = true)]
async fn t13_said_again_in_one_task() {
    let mut rig = Rig::new("d5t13s");
    let first = "TK1 d1 typed m7 +rule +everywhere +remembered";
    let one = judged(cand(C1, &PNPM, first), "notYet", "not_shown_lasting", 1);
    let one = with(one, |one| one.item = Some(crate::lab::node_id(W)));
    let item = rig.waits(W, PNPM.claim, "TK1 d1 m7; TK1 d3 m9", Some(C1));
    rig.put([put(&one), item]);
    assert!(!rig.is_debated(&rig.one(&PNPM), 3));
    let out = rig.night(3, &[]).await;
    let wanted = "c0000001 open PNPM [TK1 m9 d3 typed +rule +everywhere +remembered] item w0000001";
    assert_eq!((out.calls(), rig.all()), (0, vec![wanted.to_owned()]));
    assert_eq!(out.sources(), [""; 0], "no new source");
    assert!(rig.is_debated(&rig.one(&PNPM), 3));
}

#[tokio::test(start_paused = true)]
async fn t13_one_of_two_stays_whole() {
    let mut rig = Rig::new("d5t13c");
    for (row, x, y, stays) in [
        ("g", "reply", "typed", "TK1 m6 d0 typed"),
        ("h", "pasted", "reply", "TK1 m6 d0 reply"),
        ("i", "typed", "reply +rule +corrects", "TK1 d0 typed"),
        (
            "j",
            "typed +rule +everywhere",
            "typed +corrects",
            "TK1 m6 d0 typed +corrects",
        ),
        (
            "k",
            "typed +everywhere",
            "typed +rule",
            "TK1 m6 d0 typed +rule",
        ),
        (
            "l",
            "typed",
            "typed +everywhere",
            "TK1 m6 d0 typed +everywhere",
        ),
        ("m", "typed", "typed", "TK1 d0 typed"),
        ("n", "typed +rule", "typed +rule", "TK1 d0 typed +rule"),
    ] {
        let (x, y) = (
            format!("TK1 d0 {x} @10:00"),
            format!("TK1 d0 {y} m6 @16:00"),
        );
        for way in 0..6 {
            rig.clear();
            let (first, then) = if way % 2 == 0 { (&x, &y) } else { (&y, &x) };
            let what = format!("{row}, way {way}");
            match way / 2 {
                0 => {
                    rig.sc.answer([A::Same]);
                    rig.night(1, &[seen(&PNPM, first), seen(&PNPM, then)]).await;
                }
                1 => {
                    for (n, one) in [(1, first), (2, then)] {
                        rig.sc.answer([A::Same]);
                        rig.night(n, &[seen(&PNPM, one)]).await;
                    }
                }
                _ => {
                    rig.put([put(&cand(C1, &PNPM, first)), put(&cand(C2, &PNPM, then))]);
                    rig.sc.answer([A::Same]);
                    rig.night(1, &[seen(&PNPM, "TK9 d1 typed")]).await;
                }
            }
            let one = rig.one(&PNPM);
            let own: Vec<_> = one
                .proofs
                .iter()
                .filter(|proof| !brief(proof).starts_with("TK9"))
                .collect();
            assert_eq!(own.len(), 1, "{what}: {}", line_of(&one));
            assert_eq!(brief(own[0]), stays, "{what}");
            let is_later = stays.contains("m6");
            let (clock, message) = if is_later { ("16:00", 6) } else { ("10:00", 5) };
            assert_eq!(own[0].sent, Some(at(0, clock)), "{what}");
            let words = own[0].words.as_ref().expect("words");
            let words: String = words.snippet.texts().collect();
            assert_eq!(words, format!("{} (1, {message})", PNPM.words), "{what}");
        }
    }
}

/// For a behaviour a rule can count and a correction can't, so the rule stays (N4).
#[tokio::test(start_paused = true)]
async fn t13_p_a_rule_for_a_behaviour() {
    let mut rig = Rig::new("d5t13p");
    let (rule, corrects) = ("typed +rule @16:00 m6", "typed +corrects @10:00");
    for (first, then) in [(rule, corrects), (corrects, rule)] {
        rig.clear();
        rig.sc.answer([A::Same]);
        let read = [first, then].map(|one| seen(&PLAN, &format!("TK1 d0 {one}")));
        rig.night(1, &read).await;
        assert_eq!(rig.all(), ["new open PLAN [TK1 m6 d0 typed +rule]"]);
        assert!(rig.is_debated(&rig.one(&PLAN), 1));
    }
}

/// What can count for the kind goes first, then whose words they are, whatever is older or has a hint (SO1).
#[tokio::test(start_paused = true)]
async fn t13_o_the_order_of_origins() {
    let mut rig = Rig::new("d5t13o");
    for (fix, order) in [
        (PNPM, ["typed", "reply", "fact", "pasted", "agent"]),
        (BUILD, ["typed", "fact", "reply", "pasted", "agent"]),
        (GUIDE, ["typed", "fact", "pasted", "reply", "agent"]),
    ] {
        for pair in order.windows(2) {
            let better = format!("TK1 d0 {} @16:00 m6", pair[0]);
            let other = format!("TK1 d0 {} @10:00 +corrects", pair[1]);
            for read in [[&better, &other], [&other, &better]] {
                rig.clear();
                rig.sc.maybe(A::Same);
                rig.night(1, &read.map(|one| seen(&fix, one))).await;
                let wanted = format!("new open {} [TK1 m6 d0 {}]", fix.name, pair[0]);
                assert_eq!(rig.all(), [wanted]);
            }
        }
    }
}

/// A reply beside a fact or a paste doesn't take a task's proof away where only the other can count (SO1, SO5).
#[tokio::test(start_paused = true)]
async fn t13_q_a_task_keeps_what_counts() {
    let mut rig = Rig::new("d5t13k");
    for (row, fix, first, then, stays) in [
        ("an AI failure", BUILD, "fact", "reply", "TK1 d0 fact"),
        ("a pointer", GUIDE, "pasted", "reply", "TK1 d0 pasted"),
        ("a preference", PNPM, "pasted", "reply", "TK1 m6 d0 reply"),
    ] {
        rig.clear();
        rig.sc.maybe(A::Same);
        let read = [
            seen(
                &fix,
                &format!("TK1 d0 {first} @10:00; TK1 d0 {then} @16:00 m6"),
            ),
            seen(&fix, "TK2 d1 typed"),
        ];
        rig.night(1, &read).await;
        let one = rig.one(&fix);
        assert_eq!(
            briefs(&one.proofs),
            format!("{stays}; TK2 d1 typed"),
            "{row}"
        );
        assert!(rig.is_debated(&one, 1), "{row}: two tasks count");
        assert!(rig.verdict(&one, 1, "reply_supported").enough, "{row}");
    }
}

/// A message without its task, the same with it, and another one of that task are one source, whatever comes first (SO1).
#[tokio::test(start_paused = true)]
async fn t13_a_message_ties_two_sources() {
    let mut rig = Rig::new("d5t13t");
    let all = [
        "c3 m7 d0 typed",
        "TK1 c3 m7 d0 typed",
        "TK1 c3 m8 d0 typed @15:00",
    ];
    let mut counted = Vec::new();
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        rig.clear();
        for (n, one) in (1..).zip(order) {
            rig.sc.answer([A::Same]);
            rig.night(n, &[seen(&PNPM, all[one])]).await;
        }
        counted.push((order, rig.one(&PNPM).proofs.len()));
    }
    let twice: Vec<_> = counted.iter().filter(|(_, count)| *count != 1).collect();
    assert!(twice.is_empty(), "counted more than once: {twice:?}");
}

/// One message is one source, whether or not its task is known (N1).
#[tokio::test(start_paused = true)]
async fn t13_one_message_with_and_without_its_task() {
    let mut rig = Rig::new("d5t13q");
    let (with_task, without) = ("TK1 c3 m7 d0 typed", "c3 m7 d0 typed");
    for (first, then) in [(with_task, without), (without, with_task)] {
        for at_once in [true, false] {
            rig.clear();
            if at_once {
                rig.sc.answer([A::Same]);
                rig.night(1, &[seen(&PNPM, first), seen(&PNPM, then)]).await;
            } else {
                rig.put([put(&cand(C1, &PNPM, first))]);
                rig.sc.answer([A::Same]);
                rig.night(1, &[seen(&PNPM, then)]).await;
            }
            let one = rig.one(&PNPM);
            assert_eq!(one.proofs.len(), 1, "{}", line_of(&one));
            assert!(!rig.is_debated(&one, 1), "{}", line_of(&one));
        }
    }
}
