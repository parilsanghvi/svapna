//! What waits too long, and what comes back after the user or the bench sent it away (T-D5-48, 61, 62).

use serde_json::json;
use svapna_dream::Noted;
use svapna_memory::{Action, DeleteReason};

use crate::build::{Files, fields};
use crate::cast::SHIP;
use crate::eve::*;
use crate::say::*;

/// The nights from `from` to `to` without a call, and what the note could say of this memory on each.
async fn watch(eve: &mut Eve, id: &str, from: usize, to: usize) -> Vec<(usize, Noted)> {
    let mut told = Vec::new();
    for n in from..=to {
        let done = eve.night(n, &[]).await;
        assert_eq!(done.asked(), "", "NIGHT({n})");
        told.extend(done.noted.get(id).map(|noted| (n, noted.clone())));
    }
    told
}

/// It is on the bench on NIGHT(last), and has expired on the next; the note says so in the last week and at the end.
async fn expires(eve: &mut Eve, name: &str, from: usize, last: usize) {
    let id = eve.id("PA", name).to_string();
    let mut told = watch(eve, &id, from, last).await;
    assert_eq!(eve.place("PA", name), "bench", "NIGHT({last})");
    told.extend(watch(eve, &id, last + 1, last + 1).await);
    assert_eq!(eve.place("PA", name), "gone dropped");
    assert_eq!(told.last(), Some(&(last + 1, Noted::Expired)), "{told:?}");
    let first = told.iter().find(|(_, noted)| *noted == Noted::LastWeek);
    let first = first.expect("its last week").0;
    assert!((last - 7..last).contains(&first), "{told:?}");
}

#[tokio::test(start_paused = true)]
async fn t48_a_t62_c_d_nobody_tapped() {
    for is_flagged in [true, false] {
        let mut eve = Eve::new("d5n48a");
        let flags = json!({ "standing_rule": true, "action_habit": is_flagged });
        eve.mind.judges("SHIP", "accept", flags);
        let done = eve.night(0, &[heard(&SHIP, "TK1 d0 typed +rule")]).await;
        assert_eq!(done.asked(), "GASV");
        expires(&mut eve, "SHIP", 1, 30).await;
        eve.quiet(32, 32).await;
        let done = eve.night(33, &[heard(&SHIP, "TK2 d33 typed +rule")]).await;
        assert_eq!(done.asked(), "GASV");
        assert!(!done.of("S")[0].text.contains("rejected"));
        assert_eq!(eve.place("PA", "SHIP"), "bench, gone dropped");
    }
}

#[tokio::test(start_paused = true)]
async fn t48_e_no_run_for_two_weeks() {
    let mut eve = Eve::new("d5n48e");
    eve.mind.rules(&["SHIP"]);
    eve.night(0, &[heard(&SHIP, "TK1 d0 typed +rule")]).await;
    eve.quiet(1, 20).await;
    assert_eq!(eve.place("PA", "SHIP"), "bench");
    eve.quiet(35, 35).await;
    assert_eq!(eve.place("PA", "SHIP"), "bench", "its warning came tonight");
    eve.quiet(42, 42).await;
    assert_eq!(eve.place("PA", "SHIP"), "gone dropped");
}

fn takes_the_title(eve: &Eve) {
    let node = svapna_memory::NodeFile {
        summary: "Something else.".to_owned(),
        body: "Something else.\n".to_owned(),
        ..dreamt("PA", "PNPM")
    };
    eve.user(Action::Create, |files| plant(files, "PA/t5v6w7y8", node));
}

/// Its place, whatever else has its title.
#[track_caller]
fn stands(eve: &Eve, place: &str) {
    let all: Vec<_> = eve.memory();
    let own = all
        .iter()
        .filter(|line| line.ends_with(" PNPM") || line.contains(" PNPM "));
    let own: Vec<_> = own.filter(|line| !line.contains("root")).collect();
    assert_eq!(own, [&format!("PA {place}")]);
}

#[tokio::test(start_paused = true)]
async fn t48_b_b4_a_title_that_stays_taken() {
    for unread in [false, true] {
        let mut eve = Eve::new("d5n48b");
        eve.two(0, &PNPM).await;
        let last = if unread { 50 } else { 34 };
        let mut from = 1;
        if unread {
            eve.unread("PA", 3);
            eve.quiet(1, 19).await;
            eve.unheard.clear();
            from = 20;
        }
        takes_the_title(&eve);
        eve.quiet(from, last).await;
        stands(&eve, "bench PNPM");
        eve.quiet(last + 1, last + 1).await;
        stands(&eve, "gone PNPM dropped");
    }
}

/// Every place of the root and below it is taken by the user.
#[tokio::test(start_paused = true)]
async fn t48_b2_no_place() {
    let mut eve = Eve::with("d5n48c", |files: &mut Files| {
        let ids: Vec<String> = (0..20).map(|k| crate::build::nth('g', k)).collect();
        for id in &ids {
            let node = fields(id, "s", "w");
            files.add(&format!("PA/nodes/{id}"), node);
        }
        files.root("PA", ids.iter().map(String::as_str));
    });
    eve.mind.missed.push("LOGS");
    eve.two(0, &LOGS).await;
    eve.quiet(1, 3).await;
    let done = eve.night(4, &[]).await;
    assert_eq!(waits_for(&done), ["full"]);
    expires(&mut eve, "LOGS", 5, 34).await;
}

#[tokio::test(start_paused = true)]
async fn t48_b3_nobody_finds_the_code() {
    let mut eve = Eve::new("d5n48d");
    let done = eve.night(0, &[heard(&GUIDE, &two(0))]).await;
    assert_eq!(done.asked(), "ASV");
    let own = eve.memory();
    assert_eq!(own.len(), 1, "{own:?}");
    let is_there = |eve: &Eve, word: &str| eve.memory().iter().any(|line| line.contains(word));
    eve.no_code = true;
    eve.quiet(1, 34).await;
    assert!(is_there(&eve, " bench "), "{:?}", eve.memory());
    eve.quiet(35, 35).await;
    assert!(
        is_there(&eve, " gone ") && is_there(&eve, " dropped"),
        "{:?}",
        eve.memory()
    );
}

#[tokio::test(start_paused = true)]
async fn t48_d_an_idle_project() {
    let mut eve = Eve::new("d5n48i");
    eve.active("PA", [0, 5, 30]);
    eve.two(0, &PNPM).await;
    eve.quiet(1, 40).await;
    assert_eq!(eve.place("PA", "PNPM"), "bench");
}

const OLD: &str = "PA/nodes/t5v6w7y8";

/// TABS was live, and on day 3 at noon the user said that it is wrong.
async fn turned_away(label: &str) -> Eve {
    let mut eve = Eve::with(label, |files| {
        plant(files, "PA/t5v6w7y8", dreamt("PA", "TABS"));
    });
    eve.quiet(0, 2).await;
    eve.user(Action::Delete, |files| {
        take_out(files, OLD, DeleteReason::UserRejected, &stamp(3, "12:00"));
    });
    let done = eve.night(3, &[heard(&TABS, "TK5 d3 typed @09:00")]).await;
    assert_eq!(done.asked(), "G");
    assert!(eve.candidate("PA", "TABS").rejected_before.is_some());
    eve
}

#[tokio::test(start_paused = true)]
async fn t61_the_user_rejects_it_and_it_comes_back() {
    let mut eve = turned_away("d5n61").await;
    eve.mind
        .judges("TABS", "accept", json!({ "reply_supported": true }));
    for (n, source) in [(4, "TK6 d4 typed +rule"), (5, "TK7 d5 reply")] {
        let done = eve.night(n, &[heard(&TABS, source)]).await;
        assert_eq!(done.asked(), "G", "NIGHT({n})");
    }
    let done = eve.night(6, &[heard(&TABS, "TK8 d6 typed")]).await;
    assert_eq!(done.asked(), "GASV");
    let told = &done.of("S")[0].text;
    assert!(
        told.contains("rejected") && told.contains("2026-12-25"),
        "{told}"
    );
    assert_eq!(eve.place("PA", "TABS"), "bench, gone userRejected");
    eve.quiet(7, 9).await;
    assert_eq!(eve.place("PA", "TABS"), "bench, gone userRejected");
    eve.quiet(10, 10).await;
    assert_eq!(eve.place("PA", "TABS"), "gone userRejected, root");
    let live = eve.memory().len();
    assert_eq!(live, 2, "under a new id");
    assert!(
        eve.files()
            .0
            .contains_key(&crate::build::full("PA/tombstones/t5v6w7y8"))
    );
}

#[tokio::test(start_paused = true)]
async fn t61_without_the_support_of_the_reply() {
    let mut eve = turned_away("d5n61s").await;
    for (n, source) in [(4, "TK6 d4 typed +rule"), (5, "TK7 d5 reply")] {
        eve.night(n, &[heard(&TABS, source)]).await;
    }
    let done = eve.night(6, &[heard(&TABS, "TK8 d6 typed")]).await;
    assert_eq!(done.asked(), "GASV");
    assert_eq!(eve.candidates(), ["PA open(accept) TABS"]);
    assert_eq!(eve.place("PA", "TABS"), "gone userRejected");
}

#[tokio::test(start_paused = true)]
async fn t61_the_user_asks_for_it_again() {
    let mut eve = turned_away("d5n61r").await;
    eve.mind.rules(&["TABS"]);
    eve.remember("w0000001", "Indent with tabs.", "c6 d4 typed");
    assert_eq!(eve.night(4, &[]).await.asked(), "GASV");
    assert_eq!(eve.place("PA", "TABS"), "bench, gone userRejected");
    eve.quiet(5, 7).await;
    assert_eq!(eve.item("w0000001"), "there");
    eve.quiet(8, 8).await;
    assert_eq!(eve.place("PA", "TABS"), "gone userRejected, root");
    assert_eq!(eve.item("w0000001"), "gone");
}
