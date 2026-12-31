//! The user says it again on the night that drops the memory (T-D5-73).

use serde_json::{Value, json};
use svapna_dream::grouping::{Candidate, Place, Standing};
use svapna_dream::{Change, Event};
use svapna_memory::{Action, DeleteReason, NodeId};

use crate::eve::*;
use crate::late_yes::whereis;
use crate::mind::b;
use crate::say::*;

const W1: &str = "w0000001";
const W2: &str = "w0000002";
const DUE: usize = 4;
const AGAIN: &str = "TK9 d4 typed @14:00";
const GONE: &str = "gone dropped";

/// PNPM is on the bench since NIGHT(0) from an instruction, and what the user said against it on day 2 is due tonight.
async fn doubted(label: &str) -> (Eve, NodeId) {
    let mut eve = Eve::new(label);
    eve.mind.rules(&["PNPM"]);
    eve.mind.against = vec![("NPM", "PNPM")];
    eve.remember(W1, PNPM.claim, "c5 d0 typed");
    assert_eq!(eve.night(0, &[]).await.asked(), "GASV");
    assert_eq!(eve.place("PA", "PNPM"), "bench");
    eve.quiet(1, 1).await;
    let done = eve.night(2, &[heard(&NPM, "TK3 d2 typed")]).await;
    assert_eq!(done.asked(), "G");
    eve.quiet(3, 3).await;
    let id = eve.id("PA", "PNPM");
    (eve, id)
}

fn item(eve: &Eve, id: &str) -> Value {
    let state = eve.rig.state();
    let mut lists = state.pending.values();
    let item = lists.find_map(|items| items.get(&crate::lab::node_id(id)));
    json!(item.unwrap_or_else(|| panic!("no {id}")))
}

/// The places of a claim's words, as `(chat, message)`.
fn sources(one: &Candidate) -> Vec<(String, u64)> {
    let all = one.proofs.iter();
    let all = all.map(|proof| match &proof.place {
        Place::Chat { chat, message, .. } => (chat.to_string(), *message),
        Place::Line { item } => panic!("a line of the box: {item}"),
    });
    all.collect()
}

/// The one claim that tonight's words became: these sources, and nothing decided about it.
#[track_caller]
fn is_a_claim(eve: &Eve, project: &str, old: &NodeId, said: &[(usize, u64)], row: &str) -> NodeId {
    let one = eve.candidate(project, "PNPM");
    assert_eq!(one.state, Standing::Open, "{row}");
    assert_ne!(one.id, *old, "{row}: under its own id");
    assert!(one.debated.is_none() && one.text.is_none(), "{row}");
    assert!(
        one.rejected_before.is_none(),
        "{row}: a drop is no rejection"
    );
    let said: Vec<_> = said
        .iter()
        .map(|(c, m)| (cht(*c).to_string(), *m))
        .collect();
    assert_eq!(sources(&one), said, "{row}");
    one.id
}

#[track_caller]
fn first_item_left(eve: &Eve, row: &str) {
    assert_eq!(eve.item(W1), "gone", "{row}");
    assert_eq!(eve.left(W1).len(), 1, "{row}");
    assert!(eve.left(W1)[0].contains("notPromoted"), "{row}");
}

#[tokio::test(start_paused = true)]
async fn t73_a_typed_again() {
    let (mut eve, id) = doubted("d5n73a").await;
    eve.rig.sc.on("B", [b("drop")]);
    let done = eve.night(DUE, &[heard(&PNPM, AGAIN)]).await;
    assert_eq!(done.asked(), "GB");
    assert_eq!(eve.place("PA", "PNPM"), GONE);
    first_item_left(&eve, "a");
    is_a_claim(&eve, "PA", &id, &[(9, 5)], "a");
    let again = [heard(&PNPM, "TK10 d5 typed +rule")];
    let done = eve.night(DUE + 1, &again).await;
    assert!(done.asked().ends_with("ASV"), "{}", done.asked());
    assert_eq!(eve.place("PA", "PNPM"), "bench, gone dropped");
}

#[tokio::test(start_paused = true)]
async fn t73_b_a_new_instruction() {
    let (mut eve, id) = doubted("d5n73b").await;
    eve.remember(W2, PNPM.claim, "c9 d4 typed @14:00");
    eve.rig.sc.on("B", [b("drop")]);
    let done = eve.night(DUE, &[]).await;
    assert_eq!(done.asked(), "GB");
    assert_eq!(eve.place("PA", "PNPM"), GONE);
    first_item_left(&eve, "b");
    let claim = is_a_claim(&eve, "PA", &id, &[(9, 5)], "b");
    assert_eq!(eve.item(W2), "there");
    assert_eq!(eve.left(W2), [""; 0]);
    assert_eq!(item(&eve, W2)["candidate"], claim.as_str());
    eve.restart();
    learns_it(&mut eve, DUE + 1, &id).await;
}

/// The next night puts it on the bench again, and later it goes live with its instruction.
async fn learns_it(eve: &mut Eve, n: usize, old: &NodeId) {
    let done = eve.night(n, &[]).await;
    assert!(done.asked().ends_with("ASV"), "{}", done.asked());
    assert_eq!(eve.place("PA", "PNPM"), "bench, gone dropped");
    let new = item(eve, W2)["candidate"].clone();
    assert_ne!(new, old.as_str());
    assert_eq!(eve.item(W2), "there");
    eve.quiet(n + 1, n + 4).await;
    assert_eq!(eve.place("PA", "PNPM"), "gone dropped, root");
    assert_eq!(eve.item(W2), "gone");
    assert_eq!(eve.left(W2).len(), 1);
    assert!(eve.left(W2)[0].contains("promoted"));
}

/// The same line again, which svapna adds to the item that is there.
#[tokio::test(start_paused = true)]
async fn t73_b2_the_same_instruction_again() {
    let (mut eve, id) = doubted("d5n73s").await;
    let twice = "c5 d0 typed; c9 d4 typed @14:00";
    let change = eve.rig.waits(W1, PNPM.claim, twice, Some(id.as_str()));
    eve.rig.put([change]);
    eve.rig.sc.on("B", [b("drop")]);
    let done = eve.night(DUE, &[]).await;
    assert_eq!(done.asked(), "B");
    assert_eq!(eve.place("PA", "PNPM"), GONE);
    let claim = is_a_claim(&eve, "PA", &id, &[(9, 5)], "b2");
    assert_eq!(eve.item(W1), "there", "it was said tonight too");
    assert_eq!(item(&eve, W1)["candidate"], claim.as_str());
}

#[tokio::test(start_paused = true)]
async fn t73_c_nothing_new() {
    let (mut eve, _) = doubted("d5n73c").await;
    eve.rig.sc.on("B", [b("drop")]);
    assert_eq!(eve.night(DUE, &[]).await.asked(), "B");
    assert_eq!(eve.place("PA", "PNPM"), GONE);
    first_item_left(&eve, "c");
    assert_eq!(eve.candidates(), ["PA open NPM"]);
}

#[tokio::test(start_paused = true)]
async fn t73_d_it_is_kept() {
    let (mut eve, _) = doubted("d5n73d").await;
    eve.remember(W2, PNPM.claim, "c9 d4 typed @14:00");
    eve.rig.sc.on("B", [b("keep")]);
    assert_eq!(eve.night(DUE, &[]).await.asked(), "GB");
    assert_eq!(eve.place("PA", "PNPM"), "root");
    assert_eq!(eve.candidates(), ["PA open NPM"]);
    assert_eq!(eve.file("PA", "PNPM").evidence.len(), 2);
    for id in [W1, W2] {
        assert_eq!(eve.item(id), "gone");
        assert!(eve.left(id)[0].contains("promoted"), "{id}");
    }
}

/// The user rejects it while the night works, or it is taken away by hand.
#[tokio::test(start_paused = true)]
async fn t73_e_the_user_took_it_away_meanwhile() {
    for why in [
        DeleteReason::UserRejected,
        DeleteReason::Undone,
        DeleteReason::UserDeleted,
    ] {
        let (mut eve, id) = doubted("d5n73e").await;
        eve.remember(W2, PNPM.claim, "c9 d4 typed @14:00");
        eve.rig.sc.on("B", [b("drop")]);
        let tonight = eve.ask(&at(DUE, "22:05"), DUE, &[]).await;
        eve.rig.at(&at(DUE, "22:06"));
        let path = eve.path("PA", "PNPM");
        eve.user(Action::Delete, |files| {
            take_out(files, &path, why, &stamp(DUE, "22:06"));
        });
        eve.end(tonight);
        let is_back = |eve: &Eve| {
            let mut all = eve.candidates().into_iter();
            all.any(|line| line.ends_with("PNPM"))
        };
        assert!(!is_back(&eve), "{why:?}: {:?}", eve.candidates());
        assert!(eve.place("PA", "PNPM").starts_with("gone "), "{why:?}");
        assert_eq!(whereis(&eve, &id), "gone", "{why:?}");
        for n in DUE + 1..DUE + 3 {
            eve.night(n, &[]).await;
            assert!(!is_back(&eve), "{why:?}: NIGHT({n})");
            assert!(eve.place("PA", "PNPM").starts_with("gone "), "{why:?}");
        }
    }
}

/// A memory of the user's with evidence of two projects; what is said again in one stays there.
#[tokio::test(start_paused = true)]
async fn t73_f_of_two_projects() {
    for (sources, said_in) in [
        (vec!["TK23 d4 typed"], vec![("PB", 23)]),
        (
            vec!["TK23 d4 typed", "TK4 d4 typed"],
            vec![("PB", 23), ("PA", 4)],
        ),
    ] {
        let mut eve = Eve::new("d5n73f");
        eve.mind.against = vec![("NPM", "PNPM")];
        let seen = [heard(&PNPM, "TK1 d0 typed"), heard(&PNPM, "TK21 d0 typed")];
        assert_eq!(eve.night(0, &seen).await.asked(), "GGXASVASVO");
        eve.mind.finds_none = true;
        let old = eve.id("user", "PNPM");
        eve.quiet(1, 1).await;
        eve.night(2, &[heard(&NPM, "TK2 d2 typed")]).await;
        eve.quiet(3, 3).await;
        let before = eve.candidates();
        eve.rig.sc.on("B", [b("drop")]);
        let seen: Vec<_> = sources.iter().map(|one| heard(&PNPM, one)).collect();
        eve.night(DUE, &seen).await;
        assert_eq!(eve.place("user", "PNPM"), GONE);
        let words = said_words(&eve);
        for (project, chat) in &said_in {
            let own: Vec<_> = words.iter().filter(|(_, of)| of == chat).collect();
            assert_eq!(own.len(), 1, "{project}: {:?}", eve.candidates());
            assert_eq!(own[0].0, *project);
        }
        assert_ne!(eve.candidates(), before);
        assert_eq!(whereis(&eve, &old), "gone");
    }
}

/// Every word that a claim rests on: its project and the number of its chat.
fn said_words(eve: &Eve) -> Vec<(&'static str, usize)> {
    let state = eve.rig.state();
    let all = state.candidates.values().flatten();
    let claims = all.filter_map(|(id, item)| Candidate::read(id, item));
    let words = claims.flat_map(|one| {
        let project = short_of(&one.project);
        sources(&one).into_iter().map(move |(chat, _)| {
            let number = (1..40).find(|n| cht(*n).to_string() == chat);
            let number = number.expect("a chat");
            (project, number)
        })
    });
    words.collect()
}

/// NIGHT(DUE) decided to drop it and couldn't; the words come on the night that can.
#[tokio::test(start_paused = true)]
async fn t73_g_a_drop_that_waited() {
    let (mut eve, id) = doubted("d5n73g").await;
    let stone: &'static str = format!("PA/tombstones/{id}").leak();
    eve.refuse(&[Refused::File(stone)]);
    eve.rig.sc.on("B", [b("drop")]);
    assert_eq!(eve.night(DUE, &[]).await.asked(), "B");
    assert_eq!(whereis(&eve, &id), "bench");
    assert_eq!(eve.item(W1), "there");
    eve.refuse(&[]);
    eve.remember(W2, PNPM.claim, "c9 d5 typed @14:00");
    eve.rig.sc.on("B", [b("drop")]);
    eve.night(DUE + 1, &[]).await;
    eve.rig.sc.take();
    assert_eq!(eve.place("PA", "PNPM"), GONE);
    first_item_left(&eve, "g");
    let claim = is_a_claim(&eve, "PA", &id, &[(9, 5)], "g");
    assert_eq!(eve.item(W2), "there");
    assert_eq!(item(&eve, W2)["candidate"], claim.as_str());
    learns_it(&mut eve, DUE + 2, &id).await;
}

/// The words came on the night whose drop couldn't be written: they are a claim at once, and stay one when the next night writes it.
#[tokio::test(start_paused = true)]
async fn t73_h_the_words_of_the_night_that_could_not() {
    let (mut eve, id) = doubted("d5n73h").await;
    let stone: &'static str = format!("PA/tombstones/{id}").leak();
    eve.refuse(&[Refused::File(stone)]);
    eve.remember(W2, PNPM.claim, "c9 d4 typed @14:00");
    eve.rig.sc.on("B", [b("drop")]);
    assert_eq!(eve.night(DUE, &[]).await.asked(), "GB");
    assert_eq!(whereis(&eve, &id), "bench");
    assert_eq!((eve.item(W1), eve.item(W2)), ("there", "there"));
    assert_eq!(
        eve.file("PA", "PNPM").evidence.len(),
        1,
        "not in the memory"
    );
    let claim = item(&eve, W2)["candidate"].clone();
    assert_ne!(claim, id.as_str());
    assert_eq!(eve.record(claim.as_str().expect("an id"))["state"], "open");
    eve.refuse(&[]);
    eve.restart();
    eve.rig.sc.on("B", [b("drop")]);
    eve.night(DUE + 1, &[]).await;
    eve.rig.sc.take();
    assert_eq!(whereis(&eve, &id), "gone");
    first_item_left(&eve, "h");
    assert_eq!(eve.item(W2), "there", "it lives on");
    assert_eq!(eve.left(W2), [""; 0]);
    let mut n = DUE + 2;
    while !eve.place("PA", "PNPM").contains("root") {
        assert!(n < DUE + 9, "{:?} {:?}", eve.memory(), eve.candidates());
        eve.night(n, &[]).await;
        n += 1;
    }
    assert_eq!(eve.item(W2), "gone");
    assert!(eve.left(W2)[0].contains("promoted"));
}

/// Memory was started fresh while the night worked: the file is gone, and nothing says why.
#[tokio::test(start_paused = true)]
async fn t73_i_its_file_is_gone() {
    let (mut eve, id) = doubted("d5n73i").await;
    eve.remember(W2, PNPM.claim, "c9 d4 typed @14:00");
    eve.rig.sc.on("B", [b("keep")]);
    let tonight = eve.ask(&at(DUE, "22:05"), DUE, &[]).await;
    crate::stuck::memory_starts_fresh(&eve);
    eve.end(tonight);
    assert_eq!(eve.memory(), [""; 0]);
    let state = eve.rig.state();
    let all = state.candidates.values().flatten();
    let own = all.filter_map(|(id, item)| Candidate::read(id, item));
    let own: Vec<_> = own.filter(|one| one.state == Standing::Open).collect();
    let has_words = own.iter().any(|one| {
        let mut said = sources(one).into_iter();
        said.any(|(chat, _)| chat == cht(9).to_string())
    });
    assert!(has_words, "tonight's words are a claim: {own:?}");
    assert_eq!(eve.item(W2), "there");
    assert_eq!(eve.left(W2), [""; 0]);
    let owner = item(&eve, W2)["candidate"].clone();
    assert_ne!(owner, id.as_str(), "not behind what is gone");
}

/// The drop that waits had the item leave, and then the user types that same line again.
#[tokio::test(start_paused = true)]
async fn t73_j_the_same_line_before_a_drop_that_waited() {
    let (mut eve, id) = doubted("d5n73j").await;
    let stone: &'static str = format!("PA/tombstones/{id}").leak();
    eve.refuse(&[Refused::File(stone)]);
    eve.rig.sc.on("B", [b("drop")]);
    eve.night(DUE, &[]).await;
    assert_eq!(whereis(&eve, &id), "bench");
    eve.refuse(&[]);
    let twice = "c5 d0 typed; c9 d5 typed @14:00";
    let change = eve.rig.waits(W1, PNPM.claim, twice, Some(id.as_str()));
    eve.rig.put([change]);
    eve.rig.sc.on("B", [b("drop")]);
    eve.night(DUE + 1, &[]).await;
    eve.rig.sc.take();
    assert_eq!(eve.place("PA", "PNPM"), GONE);
    let claim = is_a_claim(&eve, "PA", &id, &[(9, 5)], "j");
    assert_eq!(eve.item(W1), "there");
    assert_eq!(eve.left(W1), [""; 0]);
    assert_eq!(item(&eve, W1)["candidate"], claim.as_str());
}

/// The ledger knows the id that the claim would get, so it gets another one.
#[tokio::test(start_paused = true)]
async fn t73_a_an_id_the_ledger_knows() {
    let mut first = None;
    for _ in 0..2 {
        let (mut eve, id) = doubted("d5n73k").await;
        if let Some(known) = &first {
            eve.rig.put([ledger_knows(known)]);
        }
        eve.rig.sc.on("B", [b("drop")]);
        eve.night(DUE, &[heard(&PNPM, AGAIN)]).await;
        let claim = is_a_claim(&eve, "PA", &id, &[(9, 5)], "a");
        assert_ne!(first.replace(claim.clone()), Some(claim));
    }
}

/// The same for a memory of every project that two claims become.
#[tokio::test(start_paused = true)]
async fn t73_f_an_id_the_ledger_knows() {
    let mut first = None;
    for _ in 0..2 {
        let mut eve = Eve::new("d5n73l");
        if let Some(known) = &first {
            eve.rig.put([ledger_knows(known)]);
        }
        let seen = [heard(&PNPM, "TK1 d0 typed"), heard(&PNPM, "TK21 d0 typed")];
        assert_eq!(eve.night(0, &seen).await.asked(), "GGXASVASVO");
        let id = eve.id("user", "PNPM");
        assert_ne!(first.replace(id.clone()), Some(id));
    }
}

fn ledger_knows(id: &NodeId) -> Change {
    let hash = crate::h::hash_of(&"1".repeat(64));
    Change::Event {
        key: format!("approved:{id}"),
        event: Event::Approved {
            node: id.clone(),
            hash,
        },
    }
}
