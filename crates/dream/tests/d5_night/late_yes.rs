//! A yes for a memory whose drop is already decided: while the night that drops it works, or on a later day (T-D10a-86 to 88 of d10a-note-and-undo-tests.md).

use serde_json::{Value, json};
use svapna_dream::view::Refused as No;
use svapna_dream::{Change, Dropped, ItemStore, Noted, kept};
use svapna_memory::{Action, NodeFile, NodeId, PathKind};
use svapna_protocol::DreamAcceptParams;

use crate::cast::SHIP;
use crate::eve::*;
use crate::mind::b;
use crate::note_and_undo::{DUE, asks, look};
use crate::say::*;

const W1: &str = "w0000001";
const OWN: &str = "t5v6w7y8";
/// The night whose note names its last week, and the one that drops what was held on NIGHT(0) and has no yes.
const WARNED: usize = 24;
const LAST: usize = 31;
const ONE: &str = "TK1 d0 typed +rule";

fn held_rules() -> Value {
    json!({ "standing_rule": true, "action_habit": true })
}

/// SHIP, held on NIGHT(0), came from an item of the waiting list.
async fn asked_for(label: &str) -> (Eve, NodeId) {
    let mut eve = Eve::new(label);
    eve.mind.judges("SHIP", "accept", held_rules());
    eve.remember(W1, SHIP.claim, "c5 d0 typed");
    assert_eq!(eve.night(0, &[]).await.asked(), "GASV");
    let id = eve.id("PA", "SHIP");
    assert_eq!(eve.record(id.as_str())["bench"]["held"], true);
    assert_eq!(eve.item(W1), "hidden");
    (eve, id)
}

/// The user's own memory with SHIP's title and other words.
fn same_title() -> NodeFile {
    NodeFile {
        summary: "Something else.".to_owned(),
        body: "Something else.\n".to_owned(),
        ..dreamt("PA", "SHIP")
    }
}

/// Where the one file of this memory is.
pub fn whereis(eve: &Eve, id: &NodeId) -> &'static str {
    let files = eve.files();
    let mut own = files.0.keys().filter(|path| path.id() == id);
    let place = match own.next().expect("its file").kind() {
        PathKind::Bench => "bench",
        PathKind::Tombstone => "gone",
        _ => "live",
    };
    assert_eq!(own.next(), None, "one file");
    place
}

fn waiting(eve: &Eve, id: &NodeId) -> Vec<Value> {
    let record = eve.record(id.as_str());
    let all = record.get("waiting").and_then(Value::as_array);
    all.cloned().unwrap_or_default()
}

/// It is where it was, with the user's yes and nothing that still wants to drop it.
#[track_caller]
fn stays(eve: &Eve, id: &NodeId, before: &NodeFile, row: &str) {
    assert_eq!(whereis(eve, id), "bench", "{row}");
    assert_eq!(eve.file("PA", "SHIP"), *before, "{row}");
    assert_eq!(eve.record(id.as_str())["bench"]["held"], false, "{row}");
    assert_eq!(waiting(eve, id), Vec::<Value>::new(), "{row}");
    assert_eq!(eve.keys("accepted:"), [format!("accepted:{id}")], "{row}");
}

#[tokio::test(start_paused = true)]
async fn t86_a_b_a_yes_while_the_night_drops_it() {
    for has_yes in [true, false] {
        let row = format!("a yes: {has_yes}");
        let (mut eve, id) = asked_for("d10n86a").await;
        let before = eve.file("PA", "SHIP");
        eve.quiet(WARNED, WARNED).await;
        let tonight = eve.ask(&at(LAST, "22:05"), LAST, &[]).await;
        if has_yes {
            eve.accept_at(&id, &at(LAST, "22:06"));
        }
        assert_eq!(eve.end(tonight).asked(), "", "{row}");
        if !has_yes {
            assert_eq!(eve.place("PA", "SHIP"), "gone dropped", "{row}");
            assert_eq!(eve.item(W1), "gone", "{row}");
            assert!(eve.left(W1)[0].contains("expired"), "{row}");
            continue;
        }
        stays(&eve, &id, &before, &row);
        assert_eq!(eve.item(W1), "there", "{row}");
        assert_eq!(eve.left(W1), [""; 0], "{row}");
        eve.quiet(LAST + 1, LAST + 1).await;
        assert_eq!(eve.place("PA", "SHIP"), "root", "{row}");
        assert!(eve.left(W1)[0].contains("promoted"), "{row}");
        let files = eve.files();
        eve.quiet(LAST + 2, LAST + 3).await;
        assert!(eve.files() == files, "once is enough");
        assert_eq!(eve.keys("scoreSet:"), [format!("scoreSet:{id}:first")]);
    }
}

#[tokio::test(start_paused = true)]
async fn t86_c_a_yes_for_another_one() {
    let (mut eve, id) = asked_for("d10n86c").await;
    eve.mind.judges("LOGS", "accept", held_rules());
    eve.night(20, &[heard(&LOGS, "TK2 d20 typed +rule")]).await;
    let other = eve.id("PA", "LOGS");
    assert_eq!(eve.record(other.as_str())["bench"]["held"], true);
    eve.quiet(WARNED, WARNED).await;
    let tonight = eve.ask(&at(LAST, "22:05"), LAST, &[]).await;
    eve.accept_at(&other, &at(LAST, "22:06"));
    eve.end(tonight);
    assert_eq!(whereis(&eve, &id), "gone");
    assert_ne!(whereis(&eve, &other), "gone");
    eve.quiet(LAST + 1, LAST + 1).await;
    assert_eq!(whereis(&eve, &other), "live");
}

#[tokio::test(start_paused = true)]
async fn t86_d_a_yes_and_another_act_of_the_users() {
    let mut eve = Eve::with("d10n86d", |files| {
        plant(files, &format!("PA/{OWN}"), dreamt("PA", "PNPM"));
    });
    eve.mind.judges("SHIP", "accept", held_rules());
    eve.night(0, &[heard(&SHIP, ONE)]).await;
    let (id, before) = (eve.id("PA", "SHIP"), eve.file("PA", "SHIP"));
    eve.quiet(WARNED, WARNED).await;
    let tonight = eve.ask(&at(LAST, "22:05"), LAST, &[]).await;
    eve.rig.at(&at(LAST, "22:06"));
    eve.user(Action::Pin, |files| {
        files.edit(&format!("PA/nodes/{OWN}"), |node| node.pinned = true);
    });
    eve.accept_at(&id, &at(LAST, "22:07"));
    eve.end(tonight);
    stays(&eve, &id, &before, "d");
    eve.quiet(LAST + 1, LAST + 1).await;
    assert_eq!(whereis(&eve, &id), "live");
}

#[tokio::test(start_paused = true)]
async fn t86_e_its_title_is_taken() {
    let (mut eve, id) = asked_for("d10n86e").await;
    eve.quiet(WARNED, WARNED).await;
    let tonight = eve.ask(&at(LAST, "22:05"), LAST, &[]).await;
    eve.rig.at(&at(LAST, "22:06"));
    eve.user(Action::Create, |files| {
        plant(files, &format!("PA/{OWN}"), same_title());
    });
    eve.accept_at(&id, &at(LAST, "22:07"));
    eve.end(tonight);
    assert_eq!(whereis(&eve, &id), "bench");
    let done = eve.night(LAST + 1, &[]).await;
    assert_eq!(waits_for(&done), ["title"]);
    eve.quiet(LAST + 2, LAST + 3).await;
    assert_eq!(whereis(&eve, &id), "bench");
    eve.rig.at(&at(LAST + 4, "09:00"));
    eve.user(Action::Delete, |files| {
        let when = stamp(LAST + 4, "09:00");
        let why = svapna_memory::DeleteReason::UserDeleted;
        take_out(files, &format!("PA/nodes/{OWN}"), why, &when);
    });
    eve.quiet(LAST + 4, LAST + 4).await;
    assert_eq!(whereis(&eve, &id), "live");
    assert_eq!(eve.keys("accepted:").len(), 1, "no second yes");
}

/// While it is held nobody asks about what the user said against it; once it isn't, that decides.
#[tokio::test(start_paused = true)]
async fn t86_f_the_user_had_said_otherwise() {
    let (mut eve, id) = asks("d10n86f").await;
    eve.quiet(1, 1).await;
    let done = eve.night(2, &[heard(&NPM, "TK3 d2 typed")]).await;
    assert_eq!(done.asked(), "G");
    eve.quiet(WARNED, WARNED).await;
    let tonight = eve.ask(&at(LAST, "22:05"), LAST, &[]).await;
    eve.accept_at(&id, &at(LAST, "22:06"));
    eve.end(tonight);
    assert_eq!(whereis(&eve, &id), "bench");
    eve.rig.sc.on("B", [b("drop")]);
    let done = eve.night(LAST + 1, &[]).await;
    assert_eq!(done.asked(), "B");
    assert_eq!(eve.place("PA", "SHIP"), "gone dropped");
    let why = Noted::Dropped(Dropped::Contradicted);
    assert_eq!(done.noted.get(id.as_str()), Some(&why));
}

#[tokio::test(start_paused = true)]
async fn t86_g_a_yes_after_the_commit() {
    let (mut eve, id) = asked_for("d10n86g").await;
    eve.quiet(WARNED, WARNED).await;
    eve.quiet(LAST, LAST).await;
    eve.rig.at(&at(LAST, "22:30"));
    let params = DreamAcceptParams {
        id: id.to_string(),
        base: eve.commit().to_string(),
    };
    let got = look(eve.world(), |view| view.accept(&params));
    assert!(matches!(got, Err(No::NotWaiting)), "{got:?}");
    assert_eq!(eve.place("PA", "SHIP"), "gone dropped");
    assert_eq!(eve.keys("accepted:"), [""; 0]);
}

/// A yes is no shield against what waits too long for something else.
#[tokio::test(start_paused = true)]
async fn t86_h_a_yes_and_a_title_that_stays_taken() {
    let (mut eve, id) = asked_for("d10n86h").await;
    eve.accept_at(&id, &at(1, "12:00"));
    eve.user(Action::Create, |files| {
        plant(files, &format!("PA/{OWN}"), same_title());
    });
    eve.quiet(DUE, DUE).await;
    eve.quiet(DUE + WARNED, DUE + WARNED).await;
    eve.quiet(DUE + 30, DUE + 30).await;
    assert_eq!(whereis(&eve, &id), "bench");
    eve.quiet(DUE + 31, DUE + 31).await;
    assert_eq!(whereis(&eve, &id), "gone");
}

/// NIGHT(LAST) decided to drop SHIP, and memory refused its tombstone.
async fn refused(label: &str) -> (Eve, NodeId, NodeFile) {
    let (mut eve, id) = asked_for(label).await;
    let before = eve.file("PA", "SHIP");
    eve.quiet(WARNED, WARNED).await;
    refuse_its_tombstone(&eve, &id);
    eve.quiet(LAST, LAST).await;
    assert_eq!(whereis(&eve, &id), "bench");
    let waiting = waiting(&eve, &id);
    assert_eq!(waiting.len(), 1, "{waiting:?}");
    assert_eq!(waiting[0]["op"], "delete");
    assert_eq!(waiting[0]["forWantOfYes"], true);
    eve.refuse(&[]);
    (eve, id, before)
}

fn refuse_its_tombstone(eve: &Eve, id: &NodeId) {
    let stone: &'static str = format!("PA/tombstones/{id}").leak();
    eve.refuse(&[Refused::File(stone)]);
}

#[tokio::test(start_paused = true)]
async fn t87_a_b_c_e_a_drop_that_waits() {
    let next = LAST + 1;
    for row in ["a", "b", "c", "e"] {
        let (mut eve, id, before) = refused("d10n87").await;
        if matches!(row, "a" | "e") {
            eve.accept_at(&id, &at(next, "12:00"));
        }
        if row == "e" {
            eve.restart();
        }
        let tonight = eve.ask(&at(next, "22:05"), next, &[]).await;
        if row == "b" {
            eve.accept_at(&id, &at(next, "22:06"));
        }
        assert_eq!(eve.end(tonight).asked(), "", "{row}");
        if row == "c" {
            assert_eq!(eve.place("PA", "SHIP"), "gone dropped", "{row}");
            assert_eq!(eve.item(W1), "gone", "{row}");
            continue;
        }
        if whereis(&eve, &id) == "bench" {
            stays(&eve, &id, &before, row);
            eve.quiet(next + 1, next + 1).await;
        }
        assert_eq!(eve.place("PA", "SHIP"), "root", "{row}");
        assert!(eve.left(W1)[0].contains("promoted"), "{row}");
        eve.quiet(next + 2, next + 4).await;
        assert_eq!(eve.place("PA", "SHIP"), "root", "{row}: it stays");
    }
}

/// The drop that waits is for the user's words, so the yes that was there all the time doesn't stop it.
#[tokio::test(start_paused = true)]
async fn t87_d_t88_c_a_drop_for_the_users_words() {
    let (mut eve, id) = asks("d10n87d").await;
    eve.accept_at(&id, &at(1, "12:00"));
    eve.quiet(1, 1).await;
    eve.night(2, &[heard(&NPM, "TK3 d2 typed")]).await;
    eve.quiet(3, DUE - 1).await;
    refuse_its_tombstone(&eve, &id);
    eve.rig.sc.on("B", [b("drop")]);
    eve.night(DUE, &[]).await;
    assert_eq!(whereis(&eve, &id), "bench");
    let stored = waiting(&eve, &id);
    assert_eq!(stored.len(), 1, "{stored:?}");
    assert_eq!(stored[0]["op"], "delete");
    assert_eq!(stored[0].get("forWantOfYes"), None, "only the new kind");
    eve.restart();
    assert_eq!(waiting(&eve, &id), stored);
    eve.refuse(&[]);
    eve.rig.sc.on("B", [b("drop")]);
    eve.night(DUE + 1, &[]).await;
    assert_eq!(eve.place("PA", "SHIP"), "gone dropped");
}

#[tokio::test(start_paused = true)]
async fn t88_a_b_as_it_is_stored() {
    for is_older in [true, false] {
        let (mut eve, id, _) = refused("d10n88").await;
        let before = waiting(&eve, &id);
        if is_older {
            let state = eve.rig.state();
            let mut all = state.candidates.iter();
            let found = all.find_map(|(scope, items)| Some((scope, items.get(&id)?)));
            let (scope, item) = found.expect("its record");
            let mut item = item.clone();
            let decision = item["waiting"][0].as_object_mut().expect("a decision");
            assert_eq!(decision.remove("forWantOfYes"), Some(json!(true)));
            eve.rig.put([Change::Put {
                store: ItemStore::Candidates,
                scope: scope.clone(),
                id: id.clone(),
                item,
            }]);
        }
        eve.restart();
        let (list, bad) = kept(&eve.rig.state());
        assert_eq!((list.len(), bad), (1, 0), "older: {is_older}");
        assert_eq!(list[0].ties.for_want_of_yes, !is_older);
        assert_eq!(waiting(&eve, &id) == before, !is_older);
        eve.quiet(LAST + 1, LAST + 1).await;
        assert_eq!(eve.place("PA", "SHIP"), "gone dropped", "{is_older}");
    }
}
