//! Whole stories, night by night (T-D5-56 to 60, 63, 69).

use std::collections::BTreeMap;

use serde_json::json;
use svapna_dream::NightEnd;
use svapna_dream::reading::Observation;
use svapna_memory::Source;

use crate::eve::*;
use crate::mind::b;
use crate::rec::tk;
use crate::say::*;

fn commits(eve: &Eve) -> usize {
    let lab = &eve.rig.pc.nights.home.lab;
    let all = lab.hg(&["rev-list", "--count", "refs/heads/live"]);
    all.trim().parse().expect("a number")
}

#[tokio::test(start_paused = true)]
async fn t56_an_instruction_said_once() {
    let mut eve = Eve::new("d5n56");
    eve.mind.rules(&["PNPM"]);
    let mut made = commits(&eve);
    for n in 0..=6 {
        let (seen, asked) = match n {
            0 => (vec![heard(&PNPM, "TK1 d0 typed +rule")], "GASV"),
            5 => (vec![heard(&PNPM, "TK2 d5 typed")], "G"),
            _ => (Vec::new(), ""),
        };
        let done = eve.night(n, &seen).await;
        assert_eq!(done.asked(), asked, "NIGHT({n})");
        let place = if n < 4 { "bench" } else { "root" };
        assert_eq!(eve.place("PA", "PNPM"), place, "NIGHT({n})");
        let node = eve.file("PA", "PNPM");
        assert!(node.stated);
        assert_eq!(node.evidence.len(), if n < 5 { 1 } else { 2 }, "NIGHT({n})");
        let score = eve.node(&node.id).score.is_some();
        assert_eq!(score, n >= 4, "NIGHT({n})");
        let now = commits(&eve);
        assert_eq!(
            now - made,
            usize::from([0, 4, 5].contains(&n)),
            "NIGHT({n})"
        );
        assert_eq!(
            matches!(done.end, Some(NightEnd::Applied)),
            now > made,
            "NIGHT({n})"
        );
        made = now;
    }
}

#[tokio::test(start_paused = true)]
async fn t57_a_preference_said_twice() {
    let mut eve = Eve::new("d5n57");
    let done = eve.night(0, &[heard(&TABS, "TK1 d0 typed")]).await;
    assert_eq!(done.asked(), "G");
    assert_eq!(eve.candidates(), ["PA open TABS"]);
    let mut again = eve.twin("d5n57b");
    eve.quiet(1, 1).await;
    let done = eve.night(2, &[heard(&TABS, "TK2 d2 typed")]).await;
    assert_eq!(done.asked(), "GASV");
    assert!(!eve.file("PA", "TABS").stated);
    eve.quiet(3, 5).await;
    assert_eq!(eve.place("PA", "TABS"), "bench");
    eve.quiet(6, 6).await;
    assert_eq!(eve.place("PA", "TABS"), "root");

    again.quiet(1, 1).await;
    let done = again.night(2, &[heard(&TABS, "TK1 m7 d2 typed")]).await;
    assert_eq!(done.asked(), "G");
    again.quiet(3, 20).await;
    assert_eq!(again.candidates(), ["PA open TABS"]);
    again.quiet(21, 21).await;
    assert!(again.candidates().is_empty() && again.memory().is_empty());
}

const QUESTION: &str = "Should I keep commit messages under 60 characters from now on?";

fn yes_to_it(source: &str) -> Observation {
    let mut one = heard(&SHORT, source);
    one.citations[0].question = Some(QUESTION.to_owned());
    one
}

#[tokio::test(start_paused = true)]
async fn t58_two_yeses_then_typed_words() {
    for is_supported in [true, false] {
        let mut eve = Eve::new("d5n58");
        let flags = json!({ "reply_supported": is_supported, "standing_rule": true });
        eve.mind.judges("SHORT", "accept", flags);
        for (n, source) in [(0, "TK1 d0 reply"), (1, "TK2 d1 reply")] {
            let done = eve.night(n, &[yes_to_it(source)]).await;
            assert_eq!(done.asked(), "G", "NIGHT({n})");
        }
        assert_eq!(eve.candidates(), ["PA open SHORT"]);
        let done = eve.night(2, &[heard(&SHORT, "TK3 d2 typed")]).await;
        assert_eq!(done.asked(), "GASV");
        let case = &done.of("A")[0].text;
        let place = |words: &str| {
            case.find(words)
                .unwrap_or_else(|| panic!("{words}: {case}"))
        };
        assert!(place("(3, 5)") < place("(2, 5)") && place("(3, 5)") < place("(1, 5)"));
        assert_eq!(case.matches(QUESTION).count(), 2);
        if !is_supported {
            assert_eq!(eve.candidates(), ["PA open(accept) SHORT"]);
        }
        let done = eve.night(3, &[heard(&SHORT, "TK4 d3 typed")]).await;
        assert_eq!(done.asked(), if is_supported { "G" } else { "GASV" });
        assert_eq!(eve.place("PA", "SHORT"), "bench");
        let node = eve.file("PA", "SHORT");
        let count = |source: Source| {
            node.evidence
                .iter()
                .filter(|one| one.source == source)
                .count()
        };
        assert!(count(Source::UserReply) <= 1 && count(Source::UserTyped) >= 1);
        assert!(!node.stated);
    }
}

#[tokio::test(start_paused = true)]
async fn t59_a_habit_over_five_days() {
    let mut eve = Eve::new("d5n59");
    eve.active("PA", (0..20).filter(|day| *day != 4));
    for n in 0..=5 {
        let seen = [heard(
            &PLAN,
            &format!("TK{} d{n} typed", if n == 5 { 5 } else { n + 1 }),
        )];
        let seen = if n == 4 { &[] } else { &seen[..] };
        let done = eve.night(n, seen).await;
        let asked = match n {
            4 => "",
            5 => "GASV",
            _ => "G",
        };
        assert_eq!(done.asked(), asked, "NIGHT({n})");
    }
    eve.quiet(6, 10).await;
    assert_eq!(eve.place("PA", "PLAN"), "bench");
    eve.quiet(11, 11).await;
    assert!(["root", "below"].contains(&&*eve.place("PA", "PLAN")));
    assert_eq!(eve.file("PA", "PLAN").evidence.len(), 5);
}

#[tokio::test(start_paused = true)]
async fn t60_one_preference_in_two_projects() {
    for is_rule in [false, true] {
        let mut eve = Eve::new("d5n60");
        let rule = if is_rule { " +rule" } else { "" };
        let done = eve
            .night(0, &[heard(&SHORT, &format!("TK1 d0 typed{rule}"))])
            .await;
        assert_eq!(done.asked(), if is_rule { "GASV" } else { "G" });
        let done = eve
            .night(1, &[heard(&SHORT, &format!("TK21 d1 typed{rule}"))])
            .await;
        assert_eq!(done.asked(), if is_rule { "GXASVO" } else { "GXASVASVO" });
        assert_eq!(eve.memory(), ["user bench SHORT"]);
        let both = ["PA open(accept) SHORT", "PB open(accept) SHORT"];
        assert_eq!(eve.candidates(), both);
        let node = eve.file("user", "SHORT");
        let own: BTreeMap<_, _> = node
            .evidence
            .iter()
            .map(|one| (short_of(&one.project), one.source))
            .collect();
        assert_eq!(node.evidence.len(), 2);
        let wanted = [("PA", Source::UserTyped), ("PB", Source::UserTyped)];
        assert_eq!(own, wanted.into());
        eve.quiet(2, 4).await;
        assert_eq!(eve.place("user", "SHORT"), "bench");
        eve.unread("PC", 4);
        eve.quiet(5, 5).await;
        assert_eq!(eve.place("user", "SHORT"), "bench", "PC isn't read");
        eve.unheard.clear();
        eve.quiet(6, 6).await;
        assert_eq!(eve.place("user", "SHORT"), "root");
        assert_eq!(eve.candidates(), both);
        eve.quiet(7, 22).await;
        assert!(eve.candidates().is_empty(), "{:?}", eve.candidates());
        assert_eq!(eve.memory(), ["user root SHORT"]);
    }
}

#[tokio::test(start_paused = true)]
async fn t63_a_contradiction_on_the_bench() {
    let mut eve = Eve::new("d5n63");
    eve.mind.against = vec![("NPM", "PNPM")];
    eve.mind.rules(&["PNPM"]);
    let nights = [
        (0, Some((&PNPM, "TK1 d0 typed +rule")), "GASV", vec![]),
        (2, Some((&NPM, "TK2 d2 typed")), "G", vec![]),
        (4, None, "B", vec![b("unclear")]),
        (6, Some((&NPM, "TK3 d6 typed")), "GASV", vec![]),
        (8, None, "B", vec![b("drop")]),
        (10, None, "", vec![]),
    ];
    let mut last = 0;
    for (n, words, asked, answers) in nights {
        eve.quiet(last + 1, n.max(1) - 1).await;
        eve.rig.sc.on("B", answers);
        let seen: Vec<_> = words
            .map(|(fix, source)| heard(fix, source))
            .into_iter()
            .collect();
        let done = eve.night(n, &seen).await;
        assert_eq!(done.asked(), asked, "NIGHT({n})");
        let place = if n < 8 { "bench" } else { "gone dropped" };
        assert_eq!(eve.place("PA", "PNPM"), place, "NIGHT({n})");
        if n == 8 {
            let text = &done.of("B")[0].text;
            assert!(text.contains("(2, 5)") && text.contains("(3, 5)"), "{text}");
        }
        last = n;
    }
    assert_eq!(eve.place("PA", "NPM"), "root");
    assert_eq!(eve.file("PA", "NPM").links, []);
    assert!(
        eve.keys("contradicted:").is_empty(),
        "nothing live was contradicted"
    );
}

#[tokio::test(start_paused = true)]
async fn t69_a_correction_said_once() {
    let mut eve = Eve::new("d5n69");
    let done = eve
        .night(0, &[heard(&FOLDER, "TK1 d0 typed +corrects")])
        .await;
    assert_eq!(done.asked(), "GASV");
    eve.quiet(1, 3).await;
    assert_eq!(eve.place("PA", "FOLDER"), "bench");
    eve.quiet(4, 4).await;
    assert_eq!(eve.place("PA", "FOLDER"), "root");
    let node = eve.file("PA", "FOLDER");
    assert!(!node.stated);
    assert!(eve.node(&node.id).score.is_some());
    eve.rig.corrected.insert(tk(2));
    eve.rig.had.insert((tk(2), node.id.to_string()));
    let done = eve.night(5, &[heard(&FOLDER, "TK2 d5 typed")]).await;
    assert_eq!(done.asked(), "G");
    assert_eq!(eve.file("PA", "FOLDER"), node, "no evidence, same text");
    assert!(eve.node(&node.id).not_working.contains(&tk(2)));

    let mut eve = Eve::new("d5n69b");
    let done = eve.night(0, &[heard(&FOLDER, "TK1 d0 typed")]).await;
    assert_eq!(done.asked(), "G");
    eve.quiet(1, 5).await;
    assert_eq!(eve.candidates(), ["PA open FOLDER"]);
    assert_eq!(eve.memory(), [""; 0]);
}
