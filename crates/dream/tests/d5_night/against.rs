//! What the user said against a memory while it waited (T-D5-46, 55).

use serde_json::json;
use svapna_dream::{Dropped, Noted};
use svapna_memory::{Action, NodeFile};

use crate::build::Files;
use crate::cast::{cite, says};
use crate::eve::*;
use crate::mind::b;
use crate::rig::A;
use crate::say::*;

/// PNPM is benched on NIGHT(0), and on day 2 the user types something against it.
async fn doubted(label: &str) -> Eve {
    let mut eve = Eve::new(label);
    eve.mind.against = vec![("NPM", "PNPM")];
    eve.two(0, &PNPM).await;
    eve.quiet(1, 1).await;
    let done = eve.night(2, &[heard(&NPM, "TK3 d2 typed")]).await;
    assert_eq!(done.asked(), "G");
    eve.quiet(3, 3).await;
    eve
}

/// An answer that no code may use.
fn unusable(answer: &str, citations: &serde_json::Value) -> A {
    A::BadRole(json!({ "answer": answer, "citations": citations }))
}

const EVIDENCE: &str = "npm breaks the lock file";

/// What each night answers, and where PNPM is after it.
type Night = (usize, Vec<A>, &'static str, &'static str);

async fn goes(row: &str, nights: Vec<Night>) {
    let mut eve = doubted("d5n46").await;
    let mut last = 3;
    for (n, answers, asked, place) in nights {
        eve.quiet(last + 1, n - 1).await;
        eve.rig.sc.on("B", answers);
        let done = eve.night(n, &[]).await;
        assert_eq!(done.asked(), asked, "{row} NIGHT({n})");
        assert_eq!(eve.place("PA", "PNPM"), place, "{row} NIGHT({n})");
        assert_eq!(eve.candidates(), ["PA open NPM"], "{row}");
        if place.starts_with("gone") {
            let why = Noted::Dropped(Dropped::Contradicted);
            assert!(done.noted.values().any(|noted| *noted == why), "{row}");
        }
        last = n;
    }
    let is_live = eve.place("PA", "PNPM") == "root";
    let done = eve
        .night(
            last + 1,
            &[heard(&PNPM, &format!("TK9 d{} typed", last + 1))],
        )
        .await;
    assert_eq!(done.asked(), "G", "{row}");
    if !is_live {
        let again = eve.candidate("PA", "PNPM");
        assert!(
            again.rejected_before.is_none(),
            "{row}: a drop is no rejection"
        );
    }
}

const GONE: &str = "gone dropped";

#[tokio::test(start_paused = true)]
async fn t46_each_answer() {
    goes("a", vec![(4, vec![b("keep")], "B", "root")]).await;
    goes("b", vec![(4, vec![b("drop")], "B", GONE)]).await;
    let unclear = || (4, vec![b("unclear")], "B", "bench");
    goes("c", vec![unclear(), (8, vec![b("keep")], "B", "root")]).await;
    goes("d", vec![unclear(), (8, vec![b("drop")], "B", GONE)]).await;
    goes("e", vec![unclear(), (8, vec![b("unclear")], "B", GONE)]).await;
}

#[tokio::test(start_paused = true)]
async fn t46_nights_without_an_answer() {
    let bad = |n| (n, bad_twice().to_vec(), "BB", "bench");
    let none = |n| (n, vec![A::NoBudget], "", "bench");
    let kept = |n| (n, vec![b("keep")], "B", "root");
    goes("f", vec![none(4), kept(5)]).await;
    goes("g", vec![bad(4), kept(5)]).await;
    let pasted = vec![
        unusable("drop", &cite("s1", EVIDENCE)),
        unusable("drop", &json!([])),
    ];
    goes("h", vec![(4, pasted, "BB", "bench"), kept(5)]).await;
    let lies = vec![
        unusable("drop", &cite("x1", "npm is gone")),
        unusable("drop", &cite("x2", "npm is fine here")),
    ];
    goes("h2", vec![(4, lies, "BB", "bench"), kept(5)]).await;
    goes("i", vec![bad(4), bad(5), bad(6), kept(10)]).await;
    let last = (12, bad_twice().to_vec(), "BB", GONE);
    goes("j", vec![bad(4), bad(5), bad(6), bad(10), bad(11), last]).await;
    goes("k", vec![bad(4), none(5), bad(6), kept(7)]).await;
}

/// Rows l and m: what was answered isn't asked again, and something new is.
#[tokio::test(start_paused = true)]
async fn t46_l_m_kept_and_still_waiting() {
    for is_new in [true, false] {
        let mut eve = doubted("d5n46l").await;
        let namesake = |files: &mut Files| {
            let node = NodeFile {
                summary: "Something else.".to_owned(),
                body: "Something else.\n".to_owned(),
                ..dreamt("PA", "PNPM")
            };
            plant(files, "PA/t5v6w7y8", node);
        };
        eve.user(Action::Create, namesake);
        eve.rig.sc.on("B", [b("keep")]);
        assert_eq!(eve.night(4, &[]).await.asked(), "B");
        assert_eq!(eve.place("PA", "PNPM"), "bench, root");
        if is_new {
            eve.rig.sc.on("B", [b("keep")]);
            eve.mind.says("NPM", "reject");
            let done = eve.night(5, &[heard(&NPM, "TK4 d5 typed")]).await;
            assert_eq!(done.asked(), "GBASV");
            let text = &done.of("B")[0].text;
            assert!(text.contains("(3, 5)") && text.contains("(4, 5)"), "{text}");
        } else {
            eve.quiet(5, 5).await;
        }
        eve.changed.insert("t5v6w7y8".to_owned());
        let rename = |files: &mut Files| {
            files.edit("PA/nodes/t5v6w7y8", |node| {
                node.title = "Another".to_owned();
            });
        };
        eve.user(Action::Edit, rename);
        eve.quiet(6, 6).await;
        assert_eq!(eve.place("PA", "PNPM"), "root");
    }
}

/// The question, written by hand from the case.
const ASKED: &str = "\
[m1 | memory]
| title: Use pnpm, not npm
| summary: The user wants pnpm for packages.
| hint: Installing, adding or updating packages.
| body: Use pnpm, not npm. npm breaks the lock file.
[s1 | typed by the user | 2026-12-22]
| No, use pnpm here. npm breaks the lock file. (1, 5)
[s2 | typed by the user | 2026-12-22]
| No, use pnpm here. npm breaks the lock file. (2, 5)
[x1 | contradicts | typed by the user | 2026-12-24]
| npm is fine here (3, 5)
";

#[tokio::test(start_paused = true)]
async fn t46_the_question() {
    let mut eve = doubted("d5n46q").await;
    eve.rig.sc.on("B", [b("keep")]);
    let done = eve.night(4, &[]).await;
    let sent = done.of("B")[0];
    assert_eq!(sent.text, ASKED);
    assert_eq!(sent.model, crate::rig::MODEL);
    let how = &sent.body["generationConfig"];
    assert_eq!(how["thinkingConfig"]["thinkingLevel"], "medium");
    assert_eq!(how["maxOutputTokens"], 8_000);
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../prompts/check-schema.json")).expect("JSON");
    assert_eq!(how["responseJsonSchema"], schema);
    let node = eve.id("PA", "PNPM");
    assert_eq!(done.told(&format!("c:{node}:")).len(), 1);
}

#[tokio::test(start_paused = true)]
async fn t46_the_newest_five() {
    let mut eve = Eve::new("d5n46five");
    eve.mind.against = vec![("NPM", "PNPM")];
    eve.mind.says("NPM", "reject");
    eve.two(0, &PNPM).await;
    let seven = (3..10).map(|task| heard(&NPM, &format!("TK{task} d1 typed @1{task}:00")));
    let seven = seven.map(|mut one| {
        let task = one.citations[0].chat.to_string();
        let hour = task
            .trim_start_matches("0b7e1c52-4a3d-4f0e-9b61-")
            .parse::<usize>();
        let hour = hour.expect("a chat");
        one.citations[0].sent = Some(at(1, &format!("{:02}:00", hour + 8)));
        one
    });
    let done = eve.night(1, &seven.collect::<Vec<_>>()).await;
    assert_eq!(done.asked(), "GASV");
    eve.quiet(2, 3).await;
    eve.rig.sc.on("B", [b("drop")]);
    let done = eve.night(4, &[]).await;
    assert_eq!(done.asked(), "B");
    let text = &done.of("B")[0].text;
    let shown = (3..10).filter(|task| text.contains(&format!("fine here ({task}, 5)")));
    assert_eq!(shown.collect::<Vec<_>>(), [5, 6, 7, 8, 9]);
    assert_eq!(eve.place("PA", "PNPM"), GONE);
}

// A memory of the user's, with evidence of PA and of PB

async fn of_two(label: &str, against: &[&str]) -> Eve {
    let mut eve = Eve::new(label);
    eve.mind.against = vec![("NPM", "PNPM")];
    let seen = [heard(&PNPM, "TK1 d0 typed"), heard(&PNPM, "TK21 d0 typed")];
    let done = eve.night(0, &seen).await;
    assert_eq!(done.asked(), "GGXASVASVO");
    assert_eq!(eve.place("user", "PNPM"), "bench");
    eve.mind.finds_none = true;
    eve.quiet(1, 1).await;
    let seen: Vec<_> = against.iter().map(|one| heard(&NPM, one)).collect();
    let done = eve.night(2, &seen).await;
    assert!(!done.asked().contains(['A', 'B', 'O']), "{}", done.asked());
    eve.quiet(3, 3).await;
    eve
}

#[tokio::test(start_paused = true)]
async fn t46_the_users_own_contradicted_in_one_project() {
    // The project it is from, and whether it has evidence there.
    for (source, own) in [("TK22 d2 typed", Some("(21, 5)")), ("TK31 d2 typed", None)] {
        let mut eve = of_two("d5n46u", &[source]).await;
        eve.rig.sc.on("B", [b("keep")]);
        let done = eve.night(4, &[]).await;
        assert_eq!(done.asked(), "B");
        let text = &done.of("B")[0].text;
        match own {
            Some(own) => assert!(text.contains(own), "{text}"),
            None => assert!(!text.contains("[s1"), "{text}"),
        }
        assert_eq!(eve.place("user", "PNPM"), "root");
    }
}

const BOTH: [&str; 2] = ["TK2 d2 typed", "TK22 d2 typed"];

#[tokio::test(start_paused = true)]
async fn t46_the_users_own_contradicted_in_two_projects() {
    for (answers, place) in [
        (["keep", "keep"], "root"),
        (["drop", "keep"], GONE),
        (["keep", "drop"], GONE),
        (["unclear", "drop"], GONE),
    ] {
        let mut eve = of_two("d5n46v", &BOTH).await;
        // What one of them says is enough, so the other needn't be asked.
        let count = if answers[0] == "drop" { 1 } else { 2 };
        eve.rig
            .sc
            .on("B", answers[..count].iter().map(|answer| b(answer)));
        let done = eve.night(4, &[]).await;
        assert_eq!(done.asked().len(), count, "{answers:?}");
        for sent in done.of("B") {
            assert_eq!(projects_in(&sent.text).len(), 1, "{}", sent.text);
        }
        assert_eq!(eve.place("user", "PNPM"), place, "{answers:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn t46_the_users_own_unclear_in_one_project() {
    let mut eve = of_two("d5n46w", &BOTH).await;
    eve.rig.sc.on("B", [b("keep"), b("unclear")]);
    assert_eq!(eve.night(4, &[]).await.asked(), "BB");
    assert_eq!(eve.place("user", "PNPM"), "bench");
    eve.quiet(5, 7).await;
    // Only the unclear one is asked again.
    eve.rig.sc.on("B", [b("keep")]);
    let done = eve.night(8, &[]).await;
    assert_eq!(done.asked(), "B");
    assert_eq!(eve.place("user", "PNPM"), "root");
}

/// PA's `keep` holds, however PB's question ended that night.
#[tokio::test(start_paused = true)]
async fn t46_the_users_own_without_an_answer_in_one_project() {
    for (row, others) in [
        ("bad", bad_twice().to_vec()),
        ("no budget", vec![A::NoBudget]),
    ] {
        let mut eve = of_two("d5n46x", &BOTH).await;
        let count = others.len();
        eve.rig.sc.on("B", [b("keep")].into_iter().chain(others));
        let done = eve.night(4, &[]).await;
        assert_eq!(
            done.asked().len(),
            if row == "bad" { 1 + count } else { 1 },
            "{row}"
        );
        let kept = projects_in(&done.of("B")[0].text);
        assert_eq!(eve.place("user", "PNPM"), "bench", "{row}");
        eve.rig.sc.on("B", [b("keep")]);
        let done = eve.night(5, &[]).await;
        assert_eq!(done.asked(), "B", "{row}");
        assert_ne!(projects_in(&done.of("B")[0].text), kept, "{row}");
        assert_eq!(eve.place("user", "PNPM"), "root", "{row}");
    }
}

/// Something new against it in the project that got `keep` is asked about.
#[tokio::test(start_paused = true)]
async fn t46_the_users_own_contradicted_again() {
    let mut eve = of_two("d5n46y", &BOTH).await;
    eve.rig.sc.on("B", [b("keep"), b("unclear")]);
    let done = eve.night(4, &[]).await;
    let kept = projects_in(&done.of("B")[0].text);
    let first = *kept.first().expect("a project");
    let source = if first == crate::nodes::PA {
        "TK4 d5 typed"
    } else {
        "TK24 d5 typed"
    };
    eve.mind.says("NPM", "reject");
    let done = eve.night(5, &[heard(&NPM, source)]).await;
    assert!(!done.asked().contains('O'));
    eve.quiet(6, 7).await;
    eve.rig.sc.on("B", [b("keep"), b("keep")]);
    assert_eq!(eve.night(8, &[]).await.asked(), "BB");
    assert_eq!(eve.place("user", "PNPM"), "root");
}

/// T-D5-55: only what the user typed speaks against a memory.
#[tokio::test(start_paused = true)]
async fn t55_who_can_contradict() {
    let live = |files: &mut Files| plant(files, "PA/k3m9q2xa", dreamt("PA", "PNPM"));
    for (source, is_one) in [
        ("TK5 d1 typed", true),
        ("TK5 d1 reply", false),
        ("TK5 d1 pasted", false),
        ("TK5 d1 fact", false),
    ] {
        let mut eve = Eve::with("d5n55", live);
        eve.two(0, &TABS).await;
        eve.mind.against = vec![("NPM", "PNPM"), ("NPM", "TABS")];
        eve.mind
            .verdicts
            .insert("NPM", says("accept", json!({ "contradicts": ["m1"] })));
        if is_one {
            eve.rig.sc.on("B", [b("keep")]);
        }
        let done = eve.night(1, &[heard(&NPM, source)]).await;
        assert_eq!(done.asked(), if is_one { "GB" } else { "G" }, "{source}");
        eve.quiet(2, 3).await;
        if is_one {
            eve.rig.sc.on("B", [b("keep")]);
        }
        let done = eve.night(4, &[]).await;
        assert_eq!(done.asked(), if is_one { "B" } else { "" }, "{source}");
        assert_eq!(eve.place("PA", "TABS"), "root", "{source}");
        let known = eve.node(&crate::lab::node_id("k3m9q2xa"));
        assert!(known.contradicted.is_empty(), "{source}");
        assert_eq!(known.checked.len(), usize::from(is_one), "{source}");
    }
}
