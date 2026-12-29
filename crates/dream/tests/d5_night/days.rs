//! When a memory's days on the bench are over (T-D5-44), and what doesn't move them (T-D5-47).

use serde_json::json;
use svapna_dream::Noted;
use svapna_dream::approved_hash;
use svapna_memory::Source;

use crate::cast::RULED;
use crate::eve::*;
use crate::say::*;

/// Benched on NIGHT(0) and there until NIGHT(last); live on the night after.
async fn waits(eve: &mut Eve, (scope, name): (&str, &str), last: usize) {
    for n in 1..=last {
        let done = eve.night(n, &[]).await;
        assert_eq!(done.asked(), "", "NIGHT({n})");
        assert_eq!(eve.place(scope, name), "bench", "NIGHT({n})");
    }
}

async fn goes_live(eve: &mut Eve, (scope, name): (&str, &str), n: usize) {
    let before = eve.file(scope, name);
    let done = eve.night(n, &[]).await;
    assert_eq!(done.asked(), "");
    let id = before.id.clone();
    assert_eq!(done.noted.get(id.as_str()), Some(&Noted::Promoted));
    assert_eq!(eve.place(scope, name), "root", "NIGHT({n})");
    let after = eve.file(scope, name);
    assert_eq!(approved_hash(&after), approved_hash(&before));
    let known = eve.node(&id);
    assert_eq!(known.score, Some(50_000));
    assert_eq!(known.bench, None);
}

#[tokio::test(start_paused = true)]
async fn t44_a_every_day() {
    let mut eve = Eve::new("d5n44a");
    eve.two(0, &PNPM).await;
    waits(&mut eve, ("PA", "PNPM"), 3).await;
    goes_live(&mut eve, ("PA", "PNPM"), 4).await;
}

#[tokio::test(start_paused = true)]
async fn t44_b_active_on_some_days() {
    let mut eve = Eve::new("d5n44b");
    eve.active("PA", [0, 1, 4, 9]);
    eve.two(0, &PNPM).await;
    waits(&mut eve, ("PA", "PNPM"), 9).await;
    goes_live(&mut eve, ("PA", "PNPM"), 10).await;
}

#[tokio::test(start_paused = true)]
async fn t44_c_a_behaviour() {
    let mut eve = Eve::new("d5n44c");
    eve.mind.rules(&["PLAN"]);
    let done = eve.night(0, &[heard(&PLAN, RULED)]).await;
    let id = eve.id("PA", "PLAN");
    assert_eq!(done.noted.get(id.as_str()), Some(&Noted::Benched(5)));
    waits(&mut eve, ("PA", "PLAN"), 5).await;
    goes_live(&mut eve, ("PA", "PLAN"), 6).await;
}

#[tokio::test(start_paused = true)]
async fn t44_d_a_long_break() {
    let mut eve = Eve::new("d5n44d");
    eve.active("PA", [0, 26, 27, 28]);
    eve.two(0, &PNPM).await;
    waits(&mut eve, ("PA", "PNPM"), 28).await;
    goes_live(&mut eve, ("PA", "PNPM"), 29).await;
}

#[tokio::test(start_paused = true)]
async fn t44_e_another_projects_days() {
    let mut eve = Eve::new("d5n44e");
    eve.active("PA", [0]);
    eve.active("PB", [1, 2, 3]);
    eve.two(0, &PNPM).await;
    waits(&mut eve, ("PA", "PNPM"), 20).await;
}

#[tokio::test(start_paused = true)]
async fn t44_f_the_users_own_in_three_projects() {
    let mut eve = Eve::new("d5n44f");
    eve.active("PA", [0, 1]);
    eve.active("PB", [2]);
    eve.active("PC", [3]);
    for_all(&mut eve, "PNPM");
    let done = eve
        .night(0, &[heard(&PNPM, "TK1 d0 typed +rule +everywhere")])
        .await;
    assert_eq!(done.asked(), "GASV");
    waits(&mut eve, ("user", "PNPM"), 3).await;
    goes_live(&mut eve, ("user", "PNPM"), 4).await;
}

#[tokio::test(start_paused = true)]
async fn t44_g_a_run_after_midnight() {
    let mut eve = Eve::new("d5n44g");
    eve.two(0, &PNPM).await;
    waits(&mut eve, ("PA", "PNPM"), 2).await;
    let done = eve.night_at(&at(4, "00:30"), 3, &[]).await;
    assert_eq!(done.asked(), "");
    assert_eq!(eve.place("PA", "PNPM"), "root");
    assert_eq!(eve.node(&eve.id("PA", "PNPM")).score, Some(50_000));
}

#[tokio::test(start_paused = true)]
async fn t44_h_nights_without_a_run() {
    let mut eve = Eve::new("d5n44h");
    eve.two(0, &PNPM).await;
    waits(&mut eve, ("PA", "PNPM"), 3).await;
    goes_live(&mut eve, ("PA", "PNPM"), 8).await;
}

/// T-D5-47: the day stays, and the file keeps five items.
#[tokio::test(start_paused = true)]
async fn t47_more_proof_while_it_waits() {
    let mut eve = Eve::new("d5n47");
    eve.two(0, &PNPM).await;
    let before = eve.file("PA", "PNPM");
    let more = [
        vec!["TK3 d1 typed +rule"],
        vec!["TK4 d2 typed"],
        vec!["TK5 d3 typed", "TK6 d3 reply"],
    ];
    for (n, sources) in (1..).zip(more) {
        let seen: Vec<_> = sources.iter().map(|one| heard(&PNPM, one)).collect();
        let done = eve.night(n, &seen).await;
        assert_eq!(done.asked(), "G", "NIGHT({n})");
        assert_eq!(eve.place("PA", "PNPM"), "bench");
    }
    goes_live(&mut eve, ("PA", "PNPM"), 4).await;
    let after = eve.file("PA", "PNPM");
    assert_eq!(approved_hash(&after), approved_hash(&before));
    assert!(!after.stated);
    assert_eq!(after.evidence.len(), 5);
    let of = |source| {
        after
            .evidence
            .iter()
            .filter(move |one| one.source == source)
    };
    assert!(of(Source::UserReply).count() <= 1);
    let typed = of(Source::UserTyped)
        .map(|one| &*one.snippet)
        .collect::<Vec<_>>();
    assert!(typed.iter().any(|one| one.ends_with("(5, 5)")), "{typed:?}");
    assert_eq!(eve.node(&after.id).sources.len(), 6);
}

/// The validator takes it for a rule in every project.
pub fn for_all(eve: &mut Eve, name: &'static str) {
    let own = crate::cast::memory(&crate::mind::fix_of(name));
    let own = crate::cast::but(&own, json!({ "scope": "user" }));
    eve.mind.texts.insert(name, own);
    let says = json!({ "standing_rule": true, "everywhere": true });
    eve.mind.judges(name, "accept", says);
}
