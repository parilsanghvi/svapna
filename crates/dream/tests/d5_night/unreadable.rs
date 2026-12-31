//! A stored decision that this svapna can't read, through whole nights (T-D3-87 c, d and f of d3-memory-changes-tests.md).

use serde_json::{Value, json};
use svapna_dream::{Change, ItemStore, kept};
use svapna_memory::NodeId;

use crate::cast::SHIP;
use crate::eve::*;
use crate::late_yes::whereis;
use crate::mind::b;
use crate::say::*;

const DUE: usize = 4;

/// What a later svapna could have stored.
fn odd() -> Value {
    json!({ "op": "split", "id": "k3m9q2xa", "share": 0.25, "why": "a word \u{8A9E}" })
}

/// Changes what waits in the record.
fn with_waiting(eve: &Eve, id: &NodeId, change: impl FnOnce(&mut Vec<Value>)) {
    let state = eve.rig.state();
    let mut all = state.candidates.iter();
    let found = all.find_map(|(scope, items)| Some((scope, items.get(id)?)));
    let (scope, item) = found.expect("its record");
    let mut item = item.clone();
    let mut waiting = waiting(eve, id);
    change(&mut waiting);
    item.insert("waiting".to_owned(), waiting.into());
    eve.rig.put([Change::Put {
        store: ItemStore::Candidates,
        scope: scope.clone(),
        id: id.clone(),
        item,
    }]);
}

fn waiting(eve: &Eve, id: &NodeId) -> Vec<Value> {
    let record = eve.record(id.as_str());
    let all = record.get("waiting").and_then(Value::as_array);
    all.cloned().unwrap_or_default()
}

/// What tonight's words change in the record is kept beside the odd entry, what speaks against it above all.
#[tokio::test(start_paused = true)]
async fn t87_c_d_the_record_goes_on() {
    let mut first: Option<Value> = None;
    for has_odd in [false, true] {
        let mut eve = Eve::new("d3n87c");
        eve.mind.against = vec![("NPM", "PNPM")];
        eve.two(0, &PNPM).await;
        let id = eve.id("PA", "PNPM");
        if has_odd {
            with_waiting(&eve, &id, |all| all.push(odd()));
        }
        let want = if has_odd { vec![odd()] } else { Vec::new() };
        let seen = [heard(&NPM, "TK3 d1 typed"), heard(&PNPM, "TK4 d1 typed")];
        assert_eq!(eve.night(1, &seen).await.asked(), "G");
        eve.restart();
        assert_eq!(waiting(&eve, &id), want);
        let mut record = eve.record(id.as_str());
        record.as_object_mut().expect("a record").remove("waiting");
        let against = record["bench"]["against"].as_array().map(Vec::len);
        assert_eq!(against, Some(1), "{has_odd}: {record}");
        assert_eq!(*first.get_or_insert(record.clone()), record);
        assert_eq!(eve.file("PA", "PNPM").evidence.len(), 3);
        eve.quiet(2, 3).await;
        assert_eq!(waiting(&eve, &id), want);
        eve.rig.sc.on("B", [b("drop")]);
        assert_eq!(eve.night(DUE, &[]).await.asked(), "B", "{has_odd}");
        assert_eq!(whereis(&eve, &id), "gone", "{has_odd}");
        assert_eq!(eve.record_of(&id), None, "g: it goes with the memory");
    }
}

/// The last week is noted beside it too, and the memory ends on its night.
#[tokio::test(start_paused = true)]
async fn t87_c_a_memory_that_is_held() {
    let mut eve = Eve::new("d3n87w");
    let flags = json!({ "standing_rule": true, "action_habit": true });
    eve.mind.judges("SHIP", "accept", flags);
    eve.night(0, &[heard(&SHIP, "TK1 d0 typed +rule")]).await;
    let id = eve.id("PA", "SHIP");
    with_waiting(&eve, &id, |all| all.push(odd()));
    eve.quiet(20, 30).await;
    assert_eq!(whereis(&eve, &id), "bench");
    assert_eq!(waiting(&eve, &id), [odd()]);
    eve.quiet(31, 31).await;
    assert_eq!(whereis(&eve, &id), "gone");
}

/// An accepted text couldn't be written, and after an update nobody can read it.
#[tokio::test(start_paused = true)]
async fn t87_f_a_text_that_was_accepted() {
    let mut eve = Eve::new("d3n87f");
    eve.refuse(&[Refused::Of("PA", "PNPM")]);
    let done = eve.night(0, &[heard(&PNPM, &two(0))]).await;
    assert_eq!(done.asked(), "GASV");
    let id = eve.candidate("PA", "PNPM").id;
    with_waiting(&eve, &id, |all| {
        assert_eq!(all.len(), 1);
        all[0]["later"] = json!(1);
    });
    let stored = waiting(&eve, &id);
    assert_eq!(kept(&eve.rig.state()).1, 1);
    eve.refuse(&[]);
    let mut asked = String::new();
    for n in 1..=2 {
        asked.push_str(&eve.night(n, &[]).await.asked());
        if eve.place("PA", "PNPM") == "-" {
            assert_eq!(waiting(&eve, &id), stored, "NIGHT({n}): as it was");
        }
    }
    assert_eq!(asked, "ASV", "it is debated once");
    assert_eq!(eve.place("PA", "PNPM"), "bench");
    eve.quiet(3, 6).await;
    assert_eq!(eve.place("PA", "PNPM"), "root");
}

/// The same claim is refused by the checker again: it is debated once, not every night.
#[tokio::test(start_paused = true)]
async fn t87_f_only_once() {
    let mut eve = Eve::new("d3n87o");
    eve.refuse(&[Refused::Of("PA", "PNPM")]);
    eve.night(0, &[heard(&PNPM, &two(0))]).await;
    let id = eve.candidate("PA", "PNPM").id;
    with_waiting(&eve, &id, |all| all[0]["later"] = json!(1));
    let mut asked = String::new();
    for n in 1..=4 {
        asked.push_str(&eve.night(n, &[]).await.asked());
    }
    assert_eq!(asked, "ASV");
    let odd = waiting(&eve, &id).into_iter();
    let odd = odd.filter(|one| one.get("later").is_some());
    assert_eq!(odd.count(), 1);
}
