//! A record that says `benched` while no file is on the bench, and what happens to its instruction (T-D5-72).

use serde_json::{Value, json};
use svapna_dream::grouping::{Candidate, Standing};
use svapna_dream::without_chat;
use svapna_memory::{DeleteReason, NodeId, StateName, WriteInputs};
use svapna_store::{ChatId, Clock as _, Purge};

use crate::build::{Files, full, opens};
use crate::cast::{SHIP, but, memory};
use crate::eve::*;
use crate::h::{From, NewCommit, far, put, put_file, real_git};
use crate::late_yes::whereis;
use crate::say::*;

const W1: &str = "w0000001";
const W2: &str = "w0000002";

/// Memory breaks, and the user starts it fresh: every file is set aside.
pub fn memory_starts_fresh(eve: &Eve) {
    let lab = &eve.rig.pc.nights.home.lab;
    let mem = &eve.rig.pc.nights.w.mem;
    let planted = lab.repo().join("commondir");
    put(&planted, "x");
    assert_eq!(mem.recheck(None).state, StateName::Unavailable);
    mem.start_fresh().expect("a fresh start");
    let status = mem.recheck(Some(real_git()));
    assert_eq!(status.state, StateName::Ok, "{status:?}");
    assert_eq!(eve.memory(), [""; 0]);
}

/// Another program's change, and the user's yes to it.
fn accepts(eve: &Eve, change: impl FnOnce(&mut Files)) {
    let old = eve.files();
    let new = old.with(change);
    let is_new = |(path, bytes): &(_, &Vec<u8>)| old.0.get(*path) != Some(*bytes);
    let put = new.0.iter().filter(is_new);
    let put = put.map(|(path, bytes)| put_file(path.as_str(), bytes.clone()));
    let gone = old.0.keys().filter(|path| !new.0.contains_key(*path));
    let gone = gone.map(|path| crate::h::Change::Remove(path.to_string()));
    let edits = put.chain(gone);
    let lab = &eve.rig.pc.nights.home.lab;
    let mem = &eve.rig.pc.nights.w.mem;
    let commit = NewCommit::new(From::At(eve.commit()), "outside", edits.collect());
    lab.set_live(lab.import(&[commit])[0]);
    let status = mem.recheck(Some(real_git()));
    let made = mem.acknowledge(status.live, status.last, &WriteInputs::default());
    made.expect("the acknowledge");
}

/// PNPM on the bench since NIGHT(0) from an instruction.
async fn benched(label: &str) -> (Eve, NodeId) {
    let mut eve = Eve::new(label);
    eve.mind.rules(&["PNPM"]);
    eve.remember(W1, PNPM.claim, "c5 d0 typed");
    assert_eq!(eve.night(0, &[]).await.asked(), "GASV");
    let id = eve.id("PA", "PNPM");
    assert_eq!(whereis(&eve, &id), "bench");
    (eve, id)
}

/// The records that say `benched`, and the claims, by their ids.
fn records(eve: &Eve) -> (Vec<String>, Vec<String>) {
    let state = eve.rig.state();
    let all = state.candidates.values().flatten();
    let all = all.filter_map(|(id, item)| Candidate::read(id, item));
    let (benched, claims): (Vec<_>, Vec<_>) = all.partition(|one| one.state == Standing::Benched);
    let ids = |all: Vec<Candidate>| all.into_iter().map(|one| one.id.to_string()).collect();
    (ids(benched), ids(claims))
}

fn owner(eve: &Eve, item: &str) -> Option<Value> {
    let state = eve.rig.state();
    let mut lists = state.pending.values();
    let item = lists.find_map(|items| items.get(&crate::lab::node_id(item)))?;
    item.get("candidate").cloned()
}

/// It is on the bench again under a new id within two nights, and goes live with its instruction.
async fn is_learned_again(eve: &mut Eve, old: &NodeId, from: usize, item: Option<&str>) {
    let (stuck, claims) = records(eve);
    assert_eq!(stuck, [""; 0], "the old record is gone");
    assert_eq!(claims.len(), 1, "one claim: {claims:?}");
    assert_ne!(claims[0], old.as_str(), "under a new id");
    let claim = eve.record(&claims[0]);
    for lost in ["bench", "waiting", "text", "debated"] {
        let value = claim.get(lost).cloned().unwrap_or_default();
        assert!(value.is_null(), "{lost}: {claim}");
    }
    if let Some(item) = item {
        assert_eq!(eve.item(item), "there", "it is on the list");
        assert_eq!(eve.left(item), [""; 0]);
    }
    let mut n = from;
    while eve.place("PA", "PNPM") == "-" {
        assert!(n < from + 2, "not learned: {:?}", eve.candidates());
        eve.night(n, &[]).await;
        n += 1;
    }
    assert_eq!(eve.place("PA", "PNPM"), "bench");
    let new = eve.id("PA", "PNPM");
    assert_ne!(new, *old);
    if let Some(item) = item {
        assert_eq!(owner(eve, item), Some(new.as_str().into()));
    }
    for _ in 0..5 {
        eve.quiet(n, n).await;
        n += 1;
    }
    assert_eq!(whereis(eve, &new), "live");
    assert_eq!(records(eve), (Vec::new(), Vec::new()));
    if let Some(item) = item {
        assert_eq!(eve.item(item), "gone");
        assert!(eve.left(item)[0].contains("promoted"));
    }
}

#[tokio::test(start_paused = true)]
async fn t72_a_memory_was_started_fresh() {
    let (mut eve, id) = benched("d5n72a").await;
    eve.quiet(1, 1).await;
    memory_starts_fresh(&eve);
    eve.night(2, &[]).await;
    is_learned_again(&mut eve, &id, 3, Some(W1)).await;
}

/// The models write it in other words this time, so what the ledger knows of the old text may not count.
#[tokio::test(start_paused = true)]
async fn t72_a_in_other_words() {
    let (mut eve, _) = benched("d5n72o").await;
    memory_starts_fresh(&eve);
    let body = json!({ "body": "Use pnpm for every package, never npm." });
    let own = but(&memory(&PNPM), body);
    eve.mind.texts.insert("PNPM", own);
    for n in 1..=8 {
        eve.night(n, &[]).await;
    }
    assert_ne!(eve.place("PA", "PNPM"), "bench");
    let node = eve.file("PA", "PNPM");
    assert!(node.body.starts_with("Use pnpm for every package"));
    assert_eq!(whereis(&eve, &node.id), "live");
}

/// The user's yes was for the text that is gone: what is learned again asks anew.
#[tokio::test(start_paused = true)]
async fn t72_a_an_old_yes_does_not_count() {
    let mut eve = Eve::new("d5n72y");
    let flags = json!({ "standing_rule": true, "action_habit": true });
    eve.mind.judges("SHIP", "accept", flags);
    eve.remember(W1, SHIP.claim, "c5 d0 typed");
    assert_eq!(eve.night(0, &[]).await.asked(), "GASV");
    let id = eve.id("PA", "SHIP");
    eve.accept_at(&id, &at(1, "12:00"));
    memory_starts_fresh(&eve);
    for n in 1..=9 {
        eve.night(n, &[]).await;
    }
    assert_eq!(eve.place("PA", "SHIP"), "bench", "it waits for a yes");
    let new = eve.id("PA", "SHIP");
    eve.accept_at(&new, &at(10, "12:00"));
    eve.quiet(10, 11).await;
    assert_eq!(whereis(&eve, &new), "live");
}

/// Deletes a chat that was read long ago, with all that rests on it.
fn delete_chat(eve: &Eve, chat: &ChatId) {
    let w = &eve.rig.pc.nights.w;
    w.mark_deleted(chat, &Purge::default());
    let cleaning = w.clean(chat, None).expect("the cleaning");
    let behind = cleaning.behind(&w.reader, w.at(), far()).expect("the rest");
    let tree = w.reader.tree_view(w.at(), far()).expect("the tree");
    let now = eve.rig.pc.clock.now();
    let changes = without_chat(
        &tree,
        &behind,
        Vec::new(),
        &WriteInputs::default().values,
        now,
    )
    .expect("the changes");
    let made = w
        .mem
        .write_chat_deleted(&changes, w.at(), &WriteInputs::default(), chat);
    let tree = w.reader.tree_view(made.expect("a commit"), far());
    cleaning.settle(&tree.expect("the tree")).expect("the end");
    drop(cleaning);
    w.unmark(chat);
}

/// The same for an instruction that was said in two chats, once the first of them is deleted.
#[tokio::test(start_paused = true)]
async fn t72_h_an_old_yes_after_a_deleted_chat() {
    let mut eve = Eve::new("d5n72x");
    let flags = json!({ "standing_rule": true, "action_habit": true });
    eve.mind.judges("SHIP", "accept", flags);
    eve.remember(W1, SHIP.claim, "c5 d0 typed");
    assert_eq!(eve.night(0, &[]).await.asked(), "GASV");
    let id = eve.id("PA", "SHIP");
    let twice = "c5 d0 typed; c6 d1 typed";
    let change = eve.rig.waits(W1, SHIP.claim, twice, Some(id.as_str()));
    eve.rig.put([change]);
    eve.accept_at(&id, &at(1, "12:00"));
    delete_chat(&eve, &cht(list(twice)[0].chat));
    assert_eq!(whereis(&eve, &id), "gone");
    assert_eq!(eve.item(W1), "there", "the other chat still has it");
    assert_eq!(owner(&eve, W1), None, "and it is free");
    for n in 1..=9 {
        eve.night(n, &[]).await;
    }
    let new = eve.id("PA", "SHIP");
    assert_eq!(whereis(&eve, &new), "bench", "it waits for a yes");
    assert_ne!(new, id);
    eve.accept_at(&new, &at(10, "12:00"));
    eve.quiet(10, 11).await;
    assert_eq!(whereis(&eve, &new), "live");
}

/// The same with a restart, and nights without one in between.
#[tokio::test(start_paused = true)]
async fn t72_a_after_a_restart_and_a_pause() {
    let (mut eve, id) = benched("d5n72r").await;
    memory_starts_fresh(&eve);
    eve.restart();
    eve.night(9, &[]).await;
    eve.restart();
    is_learned_again(&mut eve, &id, 12, Some(W1)).await;
}

/// The user said it again before the night: one item, and one claim with both sources.
#[tokio::test(start_paused = true)]
async fn t72_d_said_again_before_the_night() {
    let (mut eve, id) = benched("d5n72d").await;
    memory_starts_fresh(&eve);
    let twice = "c5 d0 typed; c6 d1 typed";
    let change = eve.rig.waits(W1, PNPM.claim, twice, Some(id.as_str()));
    eve.rig.put([change]);
    eve.night(1, &[]).await;
    is_learned_again(&mut eve, &id, 2, Some(W1)).await;
}

#[tokio::test(start_paused = true)]
async fn t72_e_without_an_instruction() {
    let mut eve = Eve::new("d5n72e");
    eve.two(0, &PNPM).await;
    let id = eve.id("PA", "PNPM");
    memory_starts_fresh(&eve);
    eve.night(1, &[]).await;
    is_learned_again(&mut eve, &id, 2, None).await;
}

/// A decision still waited in the record when its file went.
#[tokio::test(start_paused = true)]
async fn t72_g_with_a_decision_that_waits() {
    let (mut eve, id) = benched("d5n72g").await;
    eve.remember(W2, PNPM.claim, "c6 d1 typed");
    eve.refuse(&[Refused::Of("PA", "PNPM")]);
    eve.night(1, &[]).await;
    assert!(!eve.record(id.as_str())["waiting"].is_null());
    eve.refuse(&[]);
    memory_starts_fresh(&eve);
    eve.night(2, &[]).await;
    is_learned_again(&mut eve, &id, 3, Some(W1)).await;
    assert_eq!(eve.item(W2), "gone", "it goes with the same memory");
}

#[tokio::test(start_paused = true)]
async fn t72_b_an_outside_change_made_it_live() {
    let (mut eve, id) = benched("d5n72b").await;
    accepts(&eve, |files| {
        let (from, to) = (format!("PA/bench/{id}"), format!("PA/nodes/{id}"));
        let bytes = files.0.remove(&full(&from)).expect("the file");
        files.0.insert(full(&to), bytes);
        files.join("PA/root", opens([id.as_str()]));
    });
    let before = eve.files();
    is_let_go(&mut eve, &id, "promoted").await;
    assert_eq!(whereis(&eve, &id), "live");
    let path = full(&format!("PA/nodes/{id}"));
    assert!(
        eve.files().0[&path] == before.0[&path],
        "as the user left it"
    );
}

#[tokio::test(start_paused = true)]
async fn t72_c_an_outside_change_buried_it() {
    for why in [
        DeleteReason::UserDeleted,
        DeleteReason::UserRejected,
        DeleteReason::Dropped,
    ] {
        let (mut eve, id) = benched("d5n72c").await;
        accepts(&eve, |files| {
            take_out(files, &format!("PA/bench/{id}"), why, &stamp(1, "10:00"));
        });
        is_let_go(&mut eve, &id, "").await;
        assert_eq!(whereis(&eve, &id), "gone", "{why:?}");
        assert_eq!(eve.memory().len(), 1, "{why:?}: {:?}", eve.memory());
    }
}

/// The record and the instruction are gone after one night, and the nights after it learn nothing.
async fn is_let_go(eve: &mut Eve, id: &NodeId, why: &str) {
    eve.quiet(1, 1).await;
    assert_eq!(records(eve), (Vec::new(), Vec::new()), "{id}");
    assert_eq!(eve.item(W1), "gone");
    let left = eve.left(W1);
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(left[0].contains(why), "{left:?}");
    eve.quiet(2, 6).await;
    assert_eq!(records(eve), (Vec::new(), Vec::new()), "{id}");
    assert_eq!(eve.left(W1), left);
}

/// Another memory on the bench keeps its record to the byte, and what is there isn't touched.
#[tokio::test(start_paused = true)]
async fn t72_f_the_others_stay() {
    let mut eve = Eve::new("d5n72f");
    eve.mind.rules(&["PNPM", "TABS"]);
    eve.night(
        0,
        &[
            heard(&PNPM, "TK1 d0 typed +rule"),
            heard(&TABS, "TK2 d0 typed +rule"),
        ],
    )
    .await;
    let (one, other) = (eve.id("PA", "PNPM"), eve.id("PA", "TABS"));
    let record = eve.record(other.as_str());
    eve.quiet(1, 1).await;
    assert_eq!(eve.record(other.as_str()), record);
    accepts(&eve, |files| {
        let at = format!("PA/bench/{one}");
        take_out(files, &at, DeleteReason::UserDeleted, &stamp(1, "10:00"));
    });
    eve.quiet(2, 2).await;
    assert_eq!(eve.record(other.as_str()), record);
    assert_eq!(records(&eve).0, [other.to_string()]);
    eve.quiet(3, 5).await;
    assert_eq!(whereis(&eve, &other), "live");
}
