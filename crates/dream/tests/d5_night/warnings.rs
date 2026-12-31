//! A memory that waits goes only a full week after a note named its last week, however long no dream ran (T-D5-70, 71).

use serde_json::json;
use svapna_dream::{Change, ItemStore, Noted};
use svapna_memory::{Action, DeleteReason, NodeFile, NodeId};

use crate::cast::SHIP;
use crate::eve::*;
use crate::late_yes::whereis;
use crate::say::*;

const W1: &str = "w0000001";
const OWN: &str = "t5v6w7y8";
const OWN_AT: &str = "PA/nodes/t5v6w7y8";

/// SHIP is held since NIGHT(0), from a `/remember`.
async fn held(label: &str) -> (Eve, NodeId) {
    let mut eve = Eve::new(label);
    let flags = json!({ "standing_rule": true, "action_habit": true });
    eve.mind.judges("SHIP", "accept", flags);
    eve.remember(W1, SHIP.claim, "c5 d0 typed");
    assert_eq!(eve.night(0, &[]).await.asked(), "GASV");
    let id = eve.id("PA", "SHIP");
    assert_eq!(eve.record(id.as_str())["bench"]["held"], true);
    (eve, id)
}

/// The first night that named its last week, and the one it went on.
#[derive(Debug, Default, PartialEq, Eq)]
struct Told {
    named: Option<usize>,
    gone: Option<usize>,
}

/// Runs these nights and no other.
async fn runs(eve: &mut Eve, id: &NodeId, nights: impl IntoIterator<Item = usize>) -> Told {
    let mut told = Told::default();
    for n in nights {
        let done = eve.night(n, &[]).await;
        assert_eq!(done.asked(), "", "NIGHT({n})");
        let noted = done.noted.get(id.as_str());
        if noted == Some(&Noted::LastWeek) {
            told.named.get_or_insert(n);
        }
        let is_gone = whereis(eve, id) == "gone";
        assert_eq!(noted == Some(&Noted::Expired), is_gone, "NIGHT({n})");
        if is_gone {
            told.gone = Some(n);
            return told;
        }
    }
    told
}

/// SHIP with its item: there until it goes, and gone with it.
async fn has_its_week(row: &str, nights: Vec<usize>, named: usize, gone: Option<usize>) {
    let (mut eve, id) = held("d5n70").await;
    let last = *nights.last().expect("a night");
    for n in nights {
        let told = runs(&mut eve, &id, [n]).await;
        assert!(told.named.is_none_or(|_| n >= named), "{row}: NIGHT({n})");
        assert_eq!(told.gone.is_some(), Some(n) == gone, "{row}: NIGHT({n})");
        let is_told = eve.record_of(&id).is_some_and(|record| {
            let day = record["bench"]["warned"].as_str();
            day == Some(date(named).as_str())
        });
        assert_eq!(is_told, n >= named && Some(n) != gone, "{row}: NIGHT({n})");
        if Some(n) == gone {
            assert_eq!(eve.place("PA", "SHIP"), "gone dropped", "{row}");
            assert_eq!(eve.item(W1), "gone", "{row}");
            assert_eq!(eve.left(W1).len(), 1, "{row}");
            assert!(eve.left(W1)[0].contains("expired"), "{row}");
            assert_eq!(n, last, "{row}");
        } else {
            assert_eq!(eve.item(W1), "hidden", "{row}: NIGHT({n})");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t70_a_to_f_which_night_it_goes() {
    has_its_week("a", (1..=31).collect(), 24, Some(31)).await;
    has_its_week("b", (36..=43).collect(), 36, Some(43)).await;
    has_its_week("c", vec![36, 39, 50], 36, Some(50)).await;
    has_its_week("d", vec![36, 42], 36, None).await;
    has_its_week("e", vec![24, 40], 24, Some(40)).await;
    has_its_week("f", vec![28, 31, 34, 35], 28, Some(35)).await;
}

#[tokio::test(start_paused = true)]
async fn t70_g_a_yes_in_the_week() {
    let (mut eve, id) = held("d5n70g").await;
    let told = runs(&mut eve, &id, 36..=39).await;
    assert_eq!((told.named, told.gone), (Some(36), None));
    eve.accept_at(&id, &at(40, "12:00"));
    eve.quiet(40, 41).await;
    assert_eq!(eve.place("PA", "SHIP"), "root");
    assert!(eve.left(W1)[0].contains("promoted"));
    eve.quiet(42, 45).await;
    assert_eq!(eve.place("PA", "SHIP"), "root");
}

#[tokio::test(start_paused = true)]
async fn t70_h_a_restart_after_each_night() {
    let (mut eve, id) = held("d5n70h").await;
    for n in 36..=43 {
        assert_eq!(whereis(&eve, &id), "bench", "before NIGHT({n})");
        eve.quiet(n, n).await;
        eve.restart();
    }
    assert_eq!(whereis(&eve, &id), "gone");
}

/// The clock is five weeks ahead for one night.
#[tokio::test(start_paused = true)]
async fn t70_i_one_night_with_the_clock_ahead() {
    let (mut eve, id) = held("d5n70i").await;
    let told = runs(&mut eve, &id, [36]).await;
    assert_eq!((told.named, told.gone), (Some(36), None));
    let told = runs(&mut eve, &id, 1..=30).await;
    assert_eq!(told.gone, None);
    let told = runs(&mut eve, &id, 31..=50).await;
    assert!(told.gone.is_some(), "it ends all the same");
}

/// The user's memory with this fixture's title and other words.
fn takes_the_title(eve: &Eve, name: &str) {
    let node = NodeFile {
        summary: "Something else.".to_owned(),
        body: "Something else.\n".to_owned(),
        ..dreamt("PA", name)
    };
    eve.user(Action::Create, |files| {
        plant(files, &format!("PA/{OWN}"), node);
    });
}

fn frees_the_title(eve: &Eve, day: usize) {
    eve.rig.at(&at(day, "09:00"));
    eve.user(Action::Delete, |files| {
        let when = stamp(day, "09:00");
        take_out(files, OWN_AT, DeleteReason::UserDeleted, &when);
    });
}

/// It waits for the title since NIGHT(4).
#[tokio::test(start_paused = true)]
async fn t70_b_c_a_title_that_stays_taken() {
    let rows = [
        ("b", (40..=47).collect::<Vec<_>>(), Some(47)),
        ("c", vec![40, 43, 54], Some(54)),
        ("d", vec![40, 46], None),
    ];
    for (row, nights, gone) in rows {
        let mut eve = Eve::new("d5n70t");
        eve.two(0, &PNPM).await;
        let id = eve.id("PA", "PNPM");
        takes_the_title(&eve, "PNPM");
        eve.quiet(1, 4).await;
        let told = runs(&mut eve, &id, nights).await;
        assert_eq!((told.named, told.gone), (Some(40), gone), "{row}");
    }
}

/// The yes came after the last week was named, and from then on it waits for its title.
async fn waits_anew(label: &str) -> (Eve, NodeId) {
    let (mut eve, id) = held(label).await;
    let told = runs(&mut eve, &id, [20, 24]).await;
    assert_eq!((told.named, told.gone), (Some(24), None));
    takes_the_title(&eve, "SHIP");
    eve.accept_at(&id, &at(25, "12:00"));
    let done = eve.night(25, &[]).await;
    assert_eq!(waits_for(&done), ["title"]);
    (eve, id)
}

#[tokio::test(start_paused = true)]
async fn t71_a_the_old_warning_ends_no_new_wait() {
    let (mut eve, id) = waits_anew("d5n71a").await;
    let told = runs(&mut eve, &id, 26..=56).await;
    assert_eq!((told.named, told.gone), (Some(49), Some(56)));

    let (mut eve, id) = waits_anew("d5n71p").await;
    let told = runs(&mut eve, &id, 60..=67).await;
    assert_eq!((told.named, told.gone), (Some(60), Some(67)), "a pause");
}

#[tokio::test(start_paused = true)]
async fn t71_b_the_title_is_free_again() {
    let (mut eve, id) = waits_anew("d5n71b").await;
    let told = runs(&mut eve, &id, 26..=39).await;
    assert_eq!(told, Told::default());
    frees_the_title(&eve, 40);
    eve.quiet(40, 40).await;
    assert_eq!(whereis(&eve, &id), "live");
}

/// One whose record another svapna wrote can't keep the day of its warning, and goes after the 30 days as before.
#[tokio::test(start_paused = true)]
async fn t70_j_without_a_record_to_read() {
    let (mut eve, id) = held("d5n70j").await;
    let state = eve.rig.state();
    let mut all = state.candidates.iter();
    let (scope, items) = all
        .find(|(_, items)| items.contains_key(&id))
        .expect("its record");
    let mut item = items[&id].clone();
    item.insert("state".to_owned(), json!("later"));
    eve.rig.put([Change::Put {
        store: ItemStore::Candidates,
        scope: scope.clone(),
        id: id.clone(),
        item,
    }]);
    let told = runs(&mut eve, &id, [24, 30, 31]).await;
    assert_eq!((told.named, told.gone), (Some(24), Some(31)));
}
