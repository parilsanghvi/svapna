//! What the user asked svapna to remember, and every way off the list (T-D5-64).

use serde_json::json;
use svapna_dream::Noted;

use crate::build::Files;
use crate::cast::SHIP;
use crate::eve::*;
use crate::mind::b;
use crate::say::*;

const W1: &str = "w0000001";
const W2: &str = "w0000002";
const FIRST: &str = "c5 d0 typed";

/// The item is on the list, and NIGHT(0) looked at it.
async fn asked_for(label: &str, verdict: &str, rule: bool) -> Eve {
    let mut eve = Eve::new(label);
    eve.mind
        .judges("PNPM", verdict, json!({ "standing_rule": rule }));
    eve.remember(W1, PNPM.claim, FIRST);
    let done = eve.night(0, &[]).await;
    assert_eq!(done.asked(), "GASV");
    eve
}

/// It left once, for this reason.
#[track_caller]
fn has_left(eve: &Eve, id: &str, why: &str) {
    assert_eq!(eve.item(id), "gone");
    let lines = eve.left(id);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains(&format!("\"why\":\"{why}\"")),
        "{lines:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn t64_a_accepted() {
    let mut eve = asked_for("d5n64a", "accept", true).await;
    for n in 1..=3 {
        assert_eq!(
            (eve.place("PA", "PNPM"), eve.item(W1)),
            ("bench".to_owned(), "there")
        );
        eve.quiet(n, n).await;
    }
    eve.quiet(4, 4).await;
    assert_eq!(eve.place("PA", "PNPM"), "root");
    assert!(eve.file("PA", "PNPM").stated);
    has_left(&eve, W1, "promoted");
    eve.quiet(5, 5).await;
}

#[tokio::test(start_paused = true)]
async fn t64_b_c_not_enough_yet() {
    let mut eve = asked_for("d5n64b", "accept", false).await;
    assert_eq!(eve.candidates(), ["PA open(accept) PNPM"]);
    assert_eq!(eve.item(W1), "there");
    eve.quiet(1, 1).await;
    let done = eve.night(2, &[heard(&PNPM, "TK2 d2 typed")]).await;
    assert_eq!(done.asked(), "GASV");
    assert_eq!(
        (eve.place("PA", "PNPM"), eve.item(W1)),
        ("bench".to_owned(), "there")
    );

    let mut eve = asked_for("d5n64c", "not_yet", false).await;
    eve.quiet(1, 1).await;
    assert_eq!(eve.candidates(), ["PA open(notYet not_shown_lasting) PNPM"]);
    assert_eq!(eve.item(W1), "there");
    // g: the last day of something new was day 0.
    eve.quiet(2, 20).await;
    assert_eq!(eve.item(W1), "there");
    eve.quiet(21, 21).await;
    assert_eq!(eve.candidates(), [""; 0]);
    has_left(&eve, W1, "expired");
}

#[tokio::test(start_paused = true)]
async fn t64_d_rejected() {
    let mut eve = asked_for("d5n64d", "reject", false).await;
    has_left(&eve, W1, "debateRejected");
    eve.quiet(1, 1).await;
    assert_eq!(eve.memory(), [""; 0]);
}

#[tokio::test(start_paused = true)]
async fn t64_e_f_it_is_known_already() {
    let live = |files: &mut Files| plant(files, "PA/k3m9q2xa", dreamt("PA", "PNPM"));
    let mut eve = Eve::with("d5n64e", live);
    eve.remember(W1, PNPM.claim, FIRST);
    assert_eq!(eve.night(0, &[]).await.asked(), "G");
    has_left(&eve, W1, "merged");
    assert_eq!(eve.file("PA", "PNPM").evidence.len(), 2);

    let mut eve = Eve::new("d5n64f");
    eve.two(0, &PNPM).await;
    eve.remember(W1, PNPM.claim, "c5 d1 typed");
    assert_eq!(eve.night(1, &[]).await.asked(), "G");
    assert_eq!(eve.item(W1), "there");
    eve.quiet(2, 3).await;
    assert_eq!(eve.item(W1), "there");
    eve.quiet(4, 4).await;
    assert_eq!(eve.place("PA", "PNPM"), "root");
    has_left(&eve, W1, "promoted");
}

#[tokio::test(start_paused = true)]
async fn t64_h_an_action_habit() {
    let mut eve = Eve::new("d5n64h");
    let flags = json!({ "standing_rule": true, "action_habit": true });
    eve.mind.judges("SHIP", "accept", flags);
    eve.remember(W1, SHIP.claim, FIRST);
    assert_eq!(eve.night(0, &[]).await.asked(), "GASV");
    assert_eq!(
        (eve.place("PA", "SHIP"), eve.item(W1)),
        ("bench".to_owned(), "hidden")
    );
    eve.quiet(1, 4).await;
    assert_eq!(
        (eve.place("PA", "SHIP"), eve.item(W1)),
        ("bench".to_owned(), "hidden")
    );
}

#[tokio::test(start_paused = true)]
async fn t64_i_for_every_project() {
    let mut eve = Eve::new("d5n64i");
    let text = "In every project use pnpm.";
    eve.mind.same.insert(text.to_owned(), "PNPM");
    crate::days::for_all(&mut eve, "PNPM");
    eve.remember(W1, text, FIRST);
    assert_eq!(eve.night(0, &[]).await.asked(), "GASV");
    assert_eq!(eve.place("user", "PNPM"), "bench");
    assert!(eve.file("user", "PNPM").stated);
}

#[tokio::test(start_paused = true)]
async fn t64_j_n_dropped_before_the_commit() {
    for others in ["", "TK1 d0 typed"] {
        let mut eve = Eve::new("d5n64j");
        eve.mind.rules(&["PNPM"]);
        eve.remember(W1, PNPM.claim, FIRST);
        let seen: Vec<_> = (!others.is_empty())
            .then(|| heard(&PNPM, others))
            .into_iter()
            .collect();
        let tonight = eve.ask(&at(0, "22:05"), 0, &seen).await;
        eve.forget(W1);
        let done = eve.end(tonight);
        assert_eq!(done.asked(), "GASV", "{others}");
        assert_eq!(eve.memory(), Vec::<String>::new(), "{others}");
        assert_eq!(eve.item(W1), "gone");
        let next = eve.night(1, &[]).await;
        assert!(!next.asked().contains('G'), "{others}: {}", next.asked());
        assert_eq!(eve.memory(), Vec::<String>::new(), "{others}");
        if others.is_empty() {
            assert!(eve.candidates().is_empty(), "{:?}", eve.candidates());
        } else {
            let one = eve.candidate("PA", "PNPM");
            assert_eq!(one.proofs.len(), 1);
        }
    }
}

/// The user says it again while the night works: the list keeps that, and the night only adds to it.
#[tokio::test(start_paused = true)]
async fn t64_said_again_before_the_commit() {
    for is_flagged in [false, true] {
        let mut eve = Eve::new("d5n64r");
        let flags = json!({ "standing_rule": true, "action_habit": is_flagged });
        eve.mind.judges("SHIP", "accept", flags);
        eve.remember(W1, SHIP.claim, FIRST);
        let tonight = eve.ask(&at(0, "22:05"), 0, &[]).await;
        eve.remember(W1, SHIP.claim, "c5 d0 typed; c6 d0 typed @22:06");
        eve.end(tonight);
        let state = eve.rig.state();
        let mut lists = state.pending.values();
        let item = lists.find_map(|items| items.get(&crate::lab::node_id(W1)));
        let item = item.expect("the item");
        assert_eq!(item["source"].as_array().map(Vec::len), Some(2), "{item:?}");
        assert_eq!(item["at"], at(0, "22:06"));
        assert!(item.contains_key("candidate"), "{item:?}");
        assert_eq!(eve.item(W1), if is_flagged { "hidden" } else { "there" });
    }
}

#[tokio::test(start_paused = true)]
async fn t64_k_l_dropped_on_the_bench() {
    for others in ["", "TK1 d0 typed"] {
        let mut eve = Eve::new("d5n64k");
        eve.mind.rules(&["PNPM"]);
        eve.remember(W1, PNPM.claim, FIRST);
        let seen: Vec<_> = (!others.is_empty())
            .then(|| heard(&PNPM, others))
            .into_iter()
            .collect();
        assert_eq!(eve.night(0, &seen).await.asked(), "GASV");
        assert_eq!(eve.place("PA", "PNPM"), "bench");
        eve.quiet(1, 1).await;
        eve.forget(W1);
        eve.quiet(2, 4).await;
        assert_eq!(eve.place("PA", "PNPM"), "root", "{others}");
        assert_eq!(eve.item(W1), "gone");
    }
}

#[tokio::test(start_paused = true)]
async fn t64_m_two_items_of_one_memory() {
    for is_dropped in [false, true] {
        let mut eve = Eve::new("d5n64m");
        eve.mind.rules(&["PNPM"]);
        eve.mind.against = vec![("NPM", "PNPM")];
        eve.remember(W1, PNPM.claim, FIRST);
        assert_eq!(eve.night(0, &[]).await.asked(), "GASV");
        eve.remember(W2, PNPM.claim, "c6 d1 typed");
        assert_eq!(eve.night(1, &[]).await.asked(), "G");
        assert_eq!((eve.item(W1), eve.item(W2)), ("there", "there"));
        if is_dropped {
            let done = eve.night(2, &[heard(&NPM, "TK3 d2 typed")]).await;
            assert_eq!(done.asked(), "G");
        } else {
            eve.quiet(2, 2).await;
        }
        eve.quiet(3, 3).await;
        assert_eq!((eve.item(W1), eve.item(W2)), ("there", "there"));
        if is_dropped {
            eve.rig.sc.on("B", [b("drop")]);
        }
        let done = eve.night(4, &[]).await;
        assert_eq!(done.asked(), if is_dropped { "B" } else { "" });
        let why = if is_dropped {
            "notPromoted"
        } else {
            "promoted"
        };
        let place = if is_dropped { "gone dropped" } else { "root" };
        assert_eq!(eve.place("PA", "PNPM"), place);
        has_left(&eve, W1, why);
        has_left(&eve, W2, why);
    }
}

/// T-D5-62 c with an item: it ends with the memory.
#[tokio::test(start_paused = true)]
async fn t48_an_item_of_a_held_memory() {
    let mut eve = Eve::new("d5n48w");
    let flags = json!({ "standing_rule": true, "action_habit": true });
    eve.mind.judges("SHIP", "accept", flags);
    eve.remember(W1, SHIP.claim, FIRST);
    eve.night(0, &[]).await;
    let id = eve.id("PA", "SHIP");
    eve.quiet(1, 30).await;
    assert_eq!(
        (eve.place("PA", "SHIP"), eve.item(W1)),
        ("bench".to_owned(), "hidden")
    );
    let done = eve.night(31, &[]).await;
    assert_eq!(done.noted.get(id.as_str()), Some(&Noted::Expired));
    assert_eq!(eve.place("PA", "SHIP"), "gone dropped");
    assert_eq!(eve.item(W1), "gone");
    assert_eq!(eve.left(W1).len(), 1);
}
