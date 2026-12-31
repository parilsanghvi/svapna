//! The undo of a real night that dropped a memory from the bench: it comes back with a record, asks for the user's yes, and can go live again (T-D10a-89 and 90 of d10a-note-and-undo-tests.md).

use std::collections::BTreeSet;

use serde_json::{Value, json};
use svapna_dream::Noted;
use svapna_dream::grouping::{Candidate, Standing};
use svapna_memory::{NodeFile, NodeId, PathKind};
use svapna_protocol::ChatKind;

use crate::cast::SHIP;
use crate::eve::*;
use crate::late_yes::whereis;
use crate::mind::b;
use crate::note_and_undo::{DUE, asks};
use crate::pages::undo;
use crate::say::*;

/// The night whose note names its last week, the one that drops what was held on NIGHT(0) and has no yes, and the day after it.
const WARNED: usize = 24;
const LAST: usize = 31;
const NEXT: usize = LAST + 1;

/// The only memory on the bench.
fn benched(eve: &Eve) -> NodeFile {
    let files = eve.files();
    let mut own = files.0.iter();
    let own = own.find(|(path, _)| path.kind() == PathKind::Bench);
    let (path, bytes) = own.expect("a memory on the bench");
    NodeFile::parse(path, bytes).expect("a node")
}

/// The chats a memory rests on are in the store; the words of one that isn't there don't come back (UD4).
fn keep_its_chats(eve: &Eve, id: &NodeId) {
    let store = eve.rig.pc.reopened();
    let sources = eve.node(id).sources.into_iter();
    let chats: BTreeSet<_> = sources.map(|source| source.chat).collect();
    assert!(!chats.is_empty(), "the memory has sources");
    let project = crate::rec::prj(crate::nodes::PA);
    for chat in &chats {
        let made = store.create_chat_as(chat, &project, "C:\\work", ChatKind::Chat);
        made.expect("the chat");
    }
}

/// NIGHT(n) drops the memory with its record, and the user undoes it the next morning.
async fn dropped_and_back(eve: &mut Eve, n: usize, asked: &str) -> (NodeId, NodeFile) {
    eve.tell_scores();
    eve.rig.at(&at(n, "22:00"));
    eve.restart_on_time();
    let before = benched(eve);
    let id = before.id.clone();
    keep_its_chats(eve, &id);
    assert_eq!(eve.night(n, &[]).await.asked(), asked);
    assert_eq!(whereis(eve, &id), "gone", "the night dropped it");
    assert!(!has_record(eve, &id), "its record went with it");
    eve.rig.at(&at(n + 1, "08:00"));
    let shown = undo(eve);
    let back: Vec<_> = shown.back.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(back, [id.as_str()], "{shown:?}");
    (id, before)
}

fn has_record(eve: &Eve, id: &NodeId) -> bool {
    let state = eve.rig.state();
    state
        .candidates
        .values()
        .any(|items| items.contains_key(id))
}

/// It is on the bench as it was, from today on, with a record that says what the file can tell.
#[track_caller]
fn is_back(eve: &Eve, id: &NodeId, before: &NodeFile, held: bool) {
    assert_eq!(whereis(eve, id), "bench");
    assert_eq!(benched(eve), *before, "the file");
    assert!(is_on_probation(&eve.node(id)), "{:?}", eve.node(id));
    let record = eve.record(id.as_str());
    let state = eve.rig.state();
    let mut all = state.candidates.values();
    let item = all.find_map(|items| items.get(id)).expect("its record");
    let one = Candidate::read(id, item).expect("a record the dream can read");
    assert_eq!(one.state, Standing::Benched, "{record}");
    assert_eq!(record["bench"]["held"], held, "{record}");
    assert!(one.proofs.is_empty(), "{record}");
    let text = one.text.expect("its text");
    let texts = [&text.texts.title, &text.texts.summary];
    assert_eq!(texts, [&before.title, &before.summary], "{record}");
    assert_eq!(record.get("waiting"), None, "{record}");
}

/// What the note of a quiet night could say of it.
async fn noted(eve: &mut Eve, id: &NodeId, n: usize) -> Option<Noted> {
    let done = eve.night(n, &[]).await;
    assert_eq!(done.asked(), "", "NIGHT({n})");
    done.noted.get(id.as_str()).cloned()
}

/// The first three active days after the undo are 33, 34 and 35.
async fn goes_live_after_its_days(eve: &mut Eve, id: &NodeId) {
    eve.quiet(NEXT + 1, NEXT + 2).await;
    assert_eq!(whereis(eve, id), "bench", "its days aren't over");
    eve.quiet(NEXT + 3, NEXT + 5).await;
    assert_eq!(whereis(eve, id), "live");
    assert_eq!(eve.node(id).bench, None);
    assert!(!has_record(eve, id));
}

#[tokio::test(start_paused = true)]
async fn t89_a_b_g_it_asks_and_goes_live_after_the_yes() {
    let (mut eve, _) = asks("d10n89a").await;
    eve.quiet(WARNED, WARNED).await;
    let (id, before) = dropped_and_back(&mut eve, LAST, "").await;
    is_back(&eve, &id, &before, true);
    let record = eve.record(id.as_str());
    eve.restart_on_time();
    is_back(&eve, &id, &before, true);
    assert_eq!(noted(&mut eve, &id, NEXT).await, Some(Noted::Held));
    assert_eq!(noted(&mut eve, &id, NEXT + 1).await, Some(Noted::Held));
    assert_eq!(eve.record(id.as_str()), record, "it is made once");
    eve.accept_at(&id, &at(NEXT + 2, "12:00"));
    eve.quiet(NEXT + 2, NEXT + 2).await;
    assert_eq!(whereis(&eve, &id), "bench", "its days aren't over");
    eve.quiet(NEXT + 3, NEXT + 5).await;
    assert_eq!(whereis(&eve, &id), "live");
    assert_eq!(eve.keys("accepted:"), [format!("accepted:{id}")]);
}

#[tokio::test(start_paused = true)]
async fn t89_c_a_yes_when_its_days_are_over() {
    let (mut eve, _) = asks("d10n89c").await;
    eve.quiet(WARNED, WARNED).await;
    let (id, _) = dropped_and_back(&mut eve, LAST, "").await;
    eve.quiet(NEXT, NEXT + 6).await;
    assert_eq!(whereis(&eve, &id), "bench", "nothing but a yes");
    eve.accept_at(&id, &at(NEXT + 7, "12:00"));
    eve.quiet(NEXT + 7, NEXT + 7).await;
    assert_eq!(whereis(&eve, &id), "live");
}

#[tokio::test(start_paused = true)]
async fn t89_d_nobody_answers_the_second_time_either() {
    let (mut eve, _) = asks("d10n89d").await;
    eve.quiet(WARNED, WARNED).await;
    let (id, _) = dropped_and_back(&mut eve, LAST, "").await;
    assert_eq!(noted(&mut eve, &id, NEXT + 10).await, Some(Noted::Held));
    let last_week = noted(&mut eve, &id, NEXT + WARNED).await;
    assert_eq!(last_week, Some(Noted::LastWeek));
    assert_eq!(noted(&mut eve, &id, NEXT + 31).await, Some(Noted::Expired));
    assert_eq!(eve.place("PA", "SHIP"), "gone dropped");
    assert!(!has_record(&eve, &id));
}

/// The drop was for the user's words; one memory had needed no yes, the other had it already.
#[tokio::test(start_paused = true)]
async fn t89_f_with_a_yes_and_with_none() {
    for has_yes in [true, false] {
        let mut eve = if has_yes {
            let (eve, id) = asks("d10n89f").await;
            eve.accept_at(&id, &at(1, "12:00"));
            eve
        } else {
            let mut eve = Eve::new("d10n89f");
            eve.mind.against = vec![("NPM", "PNPM")];
            eve.two(0, &PNPM).await;
            eve
        };
        eve.quiet(1, 1).await;
        let done = eve.night(2, &[heard(&NPM, "TK3 d2 typed")]).await;
        assert_eq!(done.asked(), "G");
        eve.quiet(3, DUE - 1).await;
        eve.rig.sc.on("B", [b("drop")]);
        let (id, before) = dropped_and_back(&mut eve, DUE, "B").await;
        is_back(&eve, &id, &before, !has_yes);
        let said = noted(&mut eve, &id, DUE + 1).await;
        assert_eq!(said, (!has_yes).then_some(Noted::Held), "{has_yes}");
        assert_eq!(whereis(&eve, &id), "bench", "{has_yes}");
        assert_eq!(eve.keys("accepted:").len(), usize::from(has_yes));
    }
}

/// Nobody found its code for 30 days.
#[tokio::test(start_paused = true)]
async fn t90_b_a_pointer() {
    let mut eve = Eve::new("d10n90b");
    let done = eve.night(0, &[heard(&GUIDE, &two(0))]).await;
    assert_eq!(done.asked(), "ASV");
    eve.no_code = true;
    eve.quiet(1, DUE).await;
    eve.quiet(DUE + WARNED, DUE + WARNED).await;
    let (id, before) = dropped_and_back(&mut eve, DUE + 31, "").await;
    eve.no_code = false;
    is_back(&eve, &id, &before, true);
    let place = &before.code_refs[0].path;
    assert_eq!(eve.record(id.as_str())["path"], json!(place));
    let day = DUE + 32;
    eve.accept_at(&id, &at(day, "12:00"));
    eve.quiet(day, day + 5).await;
    assert_eq!(whereis(&eve, &id), "live");
    let files = eve.files();
    let own = files.node(&format!("PA/nodes/{id}"));
    assert_eq!(&own.code_refs[0].path, place);
}

#[tokio::test(start_paused = true)]
async fn t90_c_a_memory_for_every_project() {
    let mut eve = Eve::new("d10n90c");
    crate::days::for_all(&mut eve, "SHIP");
    let all = json!({ "standing_rule": true, "everywhere": true, "action_habit": true });
    eve.mind.judges("SHIP", "accept", all);
    let sources = "TK1 d0 typed +rule +everywhere";
    let done = eve.night(0, &[heard(&SHIP, sources)]).await;
    assert_eq!(done.asked(), "GASV");
    assert_eq!(eve.place("user", "SHIP"), "bench");
    eve.quiet(WARNED, WARNED).await;
    let (id, before) = dropped_and_back(&mut eve, LAST, "").await;
    is_back(&eve, &id, &before, true);
    let record: Value = eve.record(id.as_str());
    assert_eq!(record["bench"]["reach"], "user", "{record}");
    assert_eq!(record["project"], crate::nodes::PA, "{record}");
    eve.accept_at(&id, &at(NEXT, "12:00"));
    eve.quiet(NEXT, NEXT).await;
    goes_live_after_its_days(&mut eve, &id).await;
    assert_eq!(eve.place("user", "SHIP"), "root");
}
