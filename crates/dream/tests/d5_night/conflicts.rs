//! What the user says against a live memory (T-D5-53, 54); its points are D7's.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use svapna_memory::{Action, NodeFile, Rel};

use crate::build::{Files, evidence};
use crate::cast::{but, cite, memory, says};
use crate::eve::*;
use crate::lab::node_id;
use crate::mind::b;
use crate::rec::tk;
use crate::rig::A;
use crate::say::*;

const LIVE: &str = "k3m9q2xa";

fn with_live(label: &str, scope: &'static str) -> Eve {
    let mut eve = Eve::with(label, move |files: &mut Files| {
        plant(files, &format!("{scope}/{LIVE}"), dreamt(scope, "PNPM"));
    });
    eve.mind.against = vec![("NPM", "PNPM")];
    eve
}

/// The file of the live memory as it is.
fn bytes(eve: &Eve, scope: &str) -> Vec<u8> {
    let path = crate::build::full(&format!("{scope}/nodes/{LIVE}"));
    eve.files().0.remove(&path).expect("the live memory")
}

fn tasks(all: &BTreeSet<String>) -> Vec<String> {
    all.iter().cloned().collect()
}

fn by_tasks(numbers: &[usize]) -> Vec<String> {
    numbers.iter().map(|n| format!("t:{}", tk(*n))).collect()
}

/// T-D5-53: whatever the verdict on the new claim, the live memory stays as it is.
#[tokio::test(start_paused = true)]
async fn t53_a_new_claim_against_a_live_memory() {
    let it = || json!({ "contradicts": ["m1"] });
    let narrower = but(
        &memory(&NPM),
        json!({ "body": "npm is fine here for now." }),
    );
    let wide = but(&memory(&NPM), json!({ "scope": "user" }));
    let rewritten = |memory: &Value| json!({ "contradicts": ["m1"], "memory": memory });
    let extra = json!({ "contradicts": ["m1"], "live_memory": "Use npm." });
    let rows: [(&str, Value, &str, bool); 8] = [
        ("a", says("accept", it()), "bench", true),
        (
            "b",
            says("accept_with_rewrite", rewritten(&narrower)),
            "bench",
            true,
        ),
        (
            "c",
            says("not_yet", it()),
            "open(notYet not_shown_lasting)",
            true,
        ),
        (
            "d",
            says("reject", it()),
            "refused(reject one_time_by_nature)",
            true,
        ),
        (
            "e",
            says("accept", it()),
            "refused(failedCheck failedCheck)",
            true,
        ),
        ("f", says("accept", json!({})), "bench", false),
        ("h", says("accept", extra), "bench", true),
        (
            "i",
            says("accept_with_rewrite", rewritten(&wide)),
            "bench",
            true,
        ),
    ];
    for scope in ["PA", "user"] {
        for (row, verdict, ends, is_told) in &rows {
            let mut eve = with_live("d5n53", scope);
            eve.mind.verdicts.insert("NPM", verdict.clone());
            if *row == "e" {
                let bad = but(&memory(&NPM), json!({ "body": "Use npm without asking." }));
                eve.mind.texts.insert("NPM", bad);
            }
            let before = bytes(&eve, scope);
            let seen = heard(&NPM, "TK5 d6 typed; TK6 d6 typed @15:00");
            let done = eve.night(6, &[seen]).await;
            assert_eq!(done.asked(), "GASV", "{scope} {row}");
            assert_eq!(bytes(&eve, scope), before, "{scope} {row}");
            let known = eve.node(&node_id(LIVE));
            let told = if *is_told { by_tasks(&[6]) } else { Vec::new() };
            assert_eq!(tasks(&known.contradicted), told, "{scope} {row}");
            assert_eq!(tasks(&known.checked), by_tasks(&[5, 6]), "{scope} {row}");
            if *ends != "bench" {
                let all = eve.candidates();
                assert_eq!(all, [format!("PA {ends} NPM")], "{scope} {row}");
                continue;
            }
            assert_eq!(eve.place("PA", "NPM"), "bench", "{scope} {row}");
            assert_eq!(eve.file("PA", "NPM").links, [], "{scope} {row}: not yet");
            eve.quiet(7, 10).await;
            let node = eve.file("PA", "NPM");
            assert_eq!(eve.place("PA", "NPM"), "root", "{scope} {row}");
            let links: Vec<_> = node
                .links
                .iter()
                .map(|link| (link.to.as_str(), link.rel))
                .collect();
            let link = [(LIVE, Rel::Conflicts)];
            assert_eq!(links, &link[..usize::from(*is_told)], "{scope} {row}");
            assert_eq!(bytes(&eve, scope), before, "{scope} {row}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t53_g_an_id_that_was_not_shown() {
    let mut eve = with_live("d5n53g", "PA");
    let lie = A::BadRole(says("accept", json!({ "contradicts": ["m2"] })));
    eve.rig.sc.on("V", [lie.clone(), lie]);
    let seen = heard(&NPM, "TK5 d6 typed; TK6 d6 typed @15:00");
    let done = eve.night(6, &[seen]).await;
    assert_eq!(done.asked(), "GASVV");
    let known = eve.node(&node_id(LIVE));
    assert!(known.contradicted.is_empty() && known.checked.is_empty());
    assert_eq!(eve.candidates(), ["PA open failed 1 NPM"]);
}

#[tokio::test(start_paused = true)]
async fn t53_said_again_later() {
    for (cited, told) in [("s1", vec![6, 7]), ("s2", vec![6])] {
        let mut eve = with_live("d5n53c", "PA");
        let first = says("not_yet", json!({ "contradicts": ["m1"] }));
        eve.mind.verdicts.insert("NPM", first);
        let seen = heard(&NPM, "TK5 d6 typed; TK6 d6 typed @15:00");
        eve.night(6, &[seen]).await;
        let words = json!({ "contradicts": ["m1"], "citations": cite(cited, "npm is fine here") });
        eve.mind.verdicts.insert("NPM", says("not_yet", words));
        let done = eve.night(8, &[heard(&NPM, "TK7 d8 typed")]).await;
        assert_eq!(done.asked(), "GASV");
        let known = eve.node(&node_id(LIVE));
        assert_eq!(tasks(&known.contradicted), by_tasks(&told), "{cited}");
    }
}

// T-D5-54: said once

const ONCE: &str = "TK5 d5 typed";

/// What that night asked, with these answers to B.
async fn said(eve: &mut Eve, n: usize, source: &str, answers: Vec<A>) -> Done {
    eve.rig.sc.on("B", answers);
    let seen: Vec<_> = (!source.is_empty())
        .then(|| heard(&NPM, source))
        .into_iter()
        .collect();
    eve.night(n, &seen).await
}

#[tokio::test(start_paused = true)]
async fn t54_each_answer() {
    for scope in ["PA", "user"] {
        for (answer, told) in [("drop", vec![5]), ("keep", vec![]), ("unclear", vec![])] {
            let mut eve = with_live("d5n54", scope);
            let before = bytes(&eve, scope);
            let done = said(&mut eve, 5, ONCE, vec![b(answer)]).await;
            assert_eq!(done.asked(), "GB", "{scope} {answer}");
            let known = eve.node(&node_id(LIVE));
            assert_eq!(
                tasks(&known.contradicted),
                by_tasks(&told),
                "{scope} {answer}"
            );
            assert_eq!(tasks(&known.checked), by_tasks(&[5]), "{scope} {answer}");
            assert_eq!(bytes(&eve, scope), before, "{scope} {answer}");
            assert_eq!(eve.candidates(), ["PA open NPM"], "{scope} {answer}");
            eve.quiet(6, 7).await;
        }
    }
}

/// The question, written by hand from the case.
const ASKED: &str = "\
[m1 | memory]
| title: Use pnpm, not npm
| summary: The user wants pnpm for packages.
| hint: Installing, adding or updating packages.
| body: Use pnpm, not npm. npm breaks the lock file.
[s1 | typed by the user | 2026-12-17]
| No, use pnpm here. npm breaks the lock file. (19, 1)
[x1 | contradicts | typed by the user | 2026-12-27]
| npm is fine here (5, 5)
";

#[tokio::test(start_paused = true)]
async fn t54_the_question_and_a_later_debate() {
    let mut eve = with_live("d5n54q", "PA");
    let done = said(&mut eve, 5, ONCE, vec![b("drop")]).await;
    assert_eq!(done.of("B")[0].text, ASKED);
    // s1 is TK6, which came last, and s2 is TK5.
    let words = json!({ "contradicts": ["m1"], "citations": cite("s2", "npm is fine here") });
    eve.mind.verdicts.insert("NPM", says("not_yet", words));
    let done = eve.night(7, &[heard(&NPM, "TK6 d7 typed")]).await;
    assert_eq!(done.asked(), "GASV");
    let known = eve.node(&node_id(LIVE));
    assert_eq!(tasks(&known.contradicted), by_tasks(&[5]));
    assert_eq!(tasks(&known.checked), by_tasks(&[5, 6]));
}

#[tokio::test(start_paused = true)]
async fn t54_d_e_nights_without_an_answer() {
    let mut eve = with_live("d5n54d", "PA");
    let done = said(&mut eve, 5, ONCE, bad_twice().to_vec()).await;
    assert_eq!(done.asked(), "GBB");
    for n in [6, 7] {
        let done = said(&mut eve, n, "", bad_twice().to_vec()).await;
        assert_eq!(done.asked(), "BB", "NIGHT({n})");
    }
    eve.quiet(8, 9).await;
    assert!(eve.node(&node_id(LIVE)).checked.is_empty());
    eve.changed.insert(LIVE.to_owned());
    eve.user(Action::Edit, |files| {
        edit(files, &format!("PA/nodes/{LIVE}"));
    });
    let done = said(&mut eve, 10, "", vec![b("drop")]).await;
    assert_eq!(done.asked(), "B", "its text changed");
    assert_eq!(
        tasks(&eve.node(&node_id(LIVE)).contradicted),
        by_tasks(&[5])
    );

    let mut eve = with_live("d5n54e", "PA");
    let done = said(&mut eve, 5, ONCE, vec![A::NoBudget]).await;
    assert_eq!(done.asked(), "G");
    let done = said(&mut eve, 6, "", vec![b("drop")]).await;
    assert_eq!(done.asked(), "B");
    assert_eq!(
        tasks(&eve.node(&node_id(LIVE)).contradicted),
        by_tasks(&[5])
    );
}

/// Rows f, g, j and p: a debate of its own decides, and a reply says nothing against it.
#[tokio::test(start_paused = true)]
async fn t54_no_question_beside_a_debate() {
    for (source, asked, is_named) in [
        ("TK5 d5 typed +rule", "GASV", true),
        ("TK5 d5 typed +rule", "GASV", false),
        ("TK5 d5 typed +corrects", "GASV", true),
        ("TK5 d5 reply", "G", false),
    ] {
        let mut eve = with_live("d5n54f", "PA");
        let named = if is_named { json!(["m1"]) } else { json!([]) };
        let verdict = says("not_yet", json!({ "contradicts": named }));
        eve.mind.verdicts.insert("NPM", verdict);
        let done = eve.night(5, &[heard(&NPM, source)]).await;
        assert_eq!(done.asked(), asked, "{source}");
        eve.quiet(6, 7).await;
        let known = eve.node(&node_id(LIVE));
        let told = if is_named { by_tasks(&[5]) } else { Vec::new() };
        assert_eq!(tasks(&known.contradicted), told, "{source}");
    }
}

/// Row k: a habit needs four tasks for a debate, and two of them speak against it.
#[tokio::test(start_paused = true)]
async fn t54_k_two_tasks() {
    let mut eve = with_live("d5n54k", "PA");
    eve.mind.against = vec![("PLAN", "PNPM")];
    eve.rig.sc.on("B", [b("drop"), b("keep")]);
    let done = eve
        .night(5, &[heard(&PLAN, "TK5 d5 typed; TK6 d5 typed @15:00")])
        .await;
    assert_eq!(done.asked(), "GBB");
    let is_in = |at: usize, task: usize| done.of("B")[at].text.contains(&format!("({task}, 5)"));
    for at in [0, 1] {
        assert_ne!(is_in(at, 5), is_in(at, 6), "one task in each");
    }
    let known = eve.node(&node_id(LIVE));
    let first = if is_in(0, 5) { 5 } else { 6 };
    assert_eq!(tasks(&known.contradicted), by_tasks(&[first]));
    assert_eq!(tasks(&known.checked), by_tasks(&[5, 6]));
    eve.quiet(6, 6).await;
}

/// Row l: the words went to another live memory.
#[tokio::test(start_paused = true)]
async fn t54_l_words_that_are_evidence_too() {
    let mut eve = Eve::with("d5n54l", |files| {
        plant(files, &format!("PA/{LIVE}"), dreamt("PA", "PNPM"));
        plant(files, "PA/t5v6w7y8", dreamt("PA", "NPM"));
    });
    eve.mind.against = vec![("NPM", "PNPM")];
    let done = said(&mut eve, 5, ONCE, vec![b("drop")]).await;
    assert_eq!(done.asked(), "GB");
    assert_eq!(eve.file("PA", "NPM").evidence.len(), 2);
    let known = eve.node(&node_id(LIVE));
    assert_eq!(tasks(&known.contradicted), by_tasks(&[5]));
    eve.quiet(6, 6).await;
}

/// Rows m and q: an instruction speaks against it, and then the user takes it back.
#[tokio::test(start_paused = true)]
async fn t54_m_q_a_waiting_item() {
    for is_dropped in [false, true] {
        let mut eve = with_live("d5n54m", "PA");
        let verdict = json!({ "standing_rule": true, "contradicts": ["m1"] });
        eve.mind.judges("NPM", "accept", verdict);
        eve.remember("w0000001", "npm is fine here.", "c5 d5 typed");
        let tonight = eve.ask(&at(5, "22:05"), 5, &[]).await;
        if is_dropped {
            eve.forget("w0000001");
        }
        let done = eve.end(tonight);
        assert_eq!(done.asked(), "GASV");
        let lines = eve.keys(&format!("contradicted:{LIVE}:"));
        if is_dropped {
            assert!(lines.is_empty(), "{lines:?}");
            assert_eq!(eve.place("PA", "NPM"), "-");
        } else {
            assert_eq!(lines.len(), 1);
            assert!(!lines[0].contains(":t:"), "{lines:?}");
            assert_eq!(eve.place("PA", "NPM"), "bench");
        }
    }
}

/// Rows n and o: the user's own memory, with evidence of two projects.
#[tokio::test(start_paused = true)]
async fn t54_n_o_the_users_own() {
    for sources in [&["TK22 d5 typed"][..], &["TK5 d5 typed", "TK22 d5 typed"]] {
        let mut eve = Eve::with("d5n54n", |files| {
            let mut node: NodeFile = dreamt("user", "PNPM");
            let words = format!("{} (29, 1)", PNPM.words);
            node.evidence.push(evidence("PB", &words));
            plant(files, &format!("user/{LIVE}"), node);
        });
        eve.mind.against = vec![("NPM", "PNPM")];
        eve.mind.finds_none = true;
        eve.rig.sc.on("B", sources.iter().map(|_| b("drop")));
        let seen: Vec<_> = sources.iter().map(|one| heard(&NPM, one)).collect();
        let done = eve.night(5, &seen).await;
        assert_eq!(done.of("B").len(), sources.len());
        let is_pb = |sent: &&crate::rig::Sent| sent.text.contains("(22, 5)");
        let all = done.of("B");
        let own = all.iter().find(|sent| is_pb(sent)).expect("PB's");
        assert!(own.text.contains("(29, 1)"), "{}", own.text);
        assert_eq!(eve.node(&node_id(LIVE)).contradicted.len(), sources.len());
    }
}
