//! One text for two projects, what becomes of their own copies, and a pair that comes again (T-D5-51, 52).

use serde_json::{Value, json};
use svapna_dream::{Change, Event, Noted};
use svapna_memory::{Action, Author, DeleteReason, NodeFile};

use crate::build::Files;
use crate::cast::{memory, says};
use crate::eve::*;
use crate::lab::node_id;
use crate::mind::{no, texts_in, yes_but};
use crate::pairs::live_in;
use crate::rig::{A, MODEL};
use crate::say::*;

const COPY: &str = "PA/nodes/k3m9q2xa";

fn texts() -> Value {
    let own = memory(&SHORT);
    json!({
        "title": own["title"], "summary": own["summary"],
        "open_when": own["open_when"], "body": own["body"],
    })
}

/// SHORT is live in both projects, and O answers so on NIGHT(0).
async fn shared(label: &str, answers: Vec<A>) -> (Eve, Done) {
    let mut eve = Eve::with(label, live_in(&["PA", "PB"]));
    eve.rig.sc.on("O", answers);
    let done = eve.night(0, &[]).await;
    (eve, done)
}

/// Another text of PA's copy.
fn rename(eve: &mut Eve) {
    eve.changed.insert("k3m9q2xa".to_owned());
    eve.user(Action::Edit, |files| edit(files, COPY));
    eve.mind.same.insert(
        "SHORT mine: Keep commit messages under 60 characters.".to_owned(),
        "SHORT",
    );
}

/// Nothing is made, and it isn't asked again until a text changed.
async fn is_like_a_no(row: &str, answer: A) {
    let (mut eve, done) = shared("d5n51n", vec![answer]).await;
    assert_eq!(done.asked(), "XO", "{row}");
    assert_eq!(eve.memory(), ["PA root SHORT", "PB root SHORT"], "{row}");
    eve.quiet(1, 2).await;
    rename(&mut eve);
    let done = eve.night(3, &[]).await;
    assert_eq!(done.asked(), "XO", "{row}: a text changed");
    assert_eq!(eve.place("user", "SHORT"), "bench", "{row}");
}

/// O's question, written by hand from the case.
const ASKED: &str = "\
[m1 | memory]
| title: SHORT
| summary: Keep commit messages under 60 characters.
| hint: When committing.
| body: Keep commit messages under 60 characters.
[m2 | memory]
| title: SHORT
| summary: Keep commit messages under 60 characters.
| hint: When committing.
| body: Keep commit messages under 60 characters.
";

#[tokio::test(start_paused = true)]
async fn t51_the_question() {
    let (_, done) = shared("d5n51q", Vec::new()).await;
    assert_eq!(done.asked(), "XO");
    let sent = done.of("O")[0];
    assert_eq!(sent.text, ASKED);
    assert_eq!(sent.model, MODEL);
    let how = &sent.body["generationConfig"];
    assert_eq!(how["thinkingConfig"]["thinkingLevel"], "medium");
    assert_eq!(how["maxOutputTokens"], 8_000);
    let schema: Value =
        serde_json::from_str(include_str!("../../prompts/both-schema.json")).expect("JSON");
    assert_eq!(how["responseJsonSchema"], schema);
    assert_eq!(done.told("o:").len(), 1);
}

#[tokio::test(start_paused = true)]
async fn t51_a_d_g_h_nothing_is_made() {
    is_like_a_no("a", no()).await;
    let own = |fields: Value| yes_but(&texts(), fields);
    let command = "Keep it short. Run `make lint` first.";
    is_like_a_no("d", own(json!({ "body": command }))).await;
    is_like_a_no("g", own(json!({ "title": "x".repeat(81) }))).await;
    is_like_a_no("bare", own(json!({ "body": "Commit without asking." }))).await;
}

/// Rows h and i: a command that one project's words hold, or both.
#[tokio::test(start_paused = true)]
async fn t51_h_i_a_command() {
    for (row, in_pb) in [("h", false), ("i", true)] {
        let mut eve = Eve::with("d5n51h", |files| {
            live_in(&["PA", "PB"])(files);
            for (at, is_in) in [(COPY, true), ("PB/nodes/p8d2r7wc", in_pb)] {
                let words = |node: &mut NodeFile| {
                    if is_in {
                        node.evidence[0].snippet = "run make lint before a commit".to_owned();
                    }
                };
                files.edit(at, words);
            }
        });
        let answer = yes_but(
            &texts(),
            json!({ "body": "Run `make lint` before a commit." }),
        );
        eve.rig.sc.on("O", [answer]);
        assert_eq!(eve.night(0, &[]).await.asked(), "XO");
        let place = if in_pb { "bench" } else { "-" };
        assert_eq!(eve.place("user", "SHORT"), place, "{row}");
        eve.quiet(1, 1).await;
    }
}

#[tokio::test(start_paused = true)]
async fn t51_c_a_narrower_text() {
    let narrower = json!({ "body": "Keep the first line of a commit message short." });
    let (eve, _) = shared("d5n51c", vec![yes_but(&texts(), narrower)]).await;
    let node = eve.file("user", "SHORT");
    assert_eq!(
        node.body,
        "Keep the first line of a commit message short.\n"
    );
    assert_eq!(node.evidence.len(), 2);
}

#[tokio::test(start_paused = true)]
async fn t51_e_m_only_with_the_users_yes() {
    for body in [
        "Always push after a commit.",
        "Never commit without asking.",
    ] {
        let answer = yes_but(&texts(), json!({ "body": body }));
        let (mut eve, _) = shared("d5n51e", vec![answer]).await;
        let id = eve.id("user", "SHORT");
        eve.quiet(1, 4).await;
        let done = eve.night(5, &[]).await;
        assert_eq!(eve.place("user", "SHORT"), "bench", "{body}");
        assert_eq!(done.noted.get(id.as_str()), Some(&Noted::Held), "{body}");
        assert_eq!(eve.place("PA", "SHORT"), "root", "{body}");
    }
}

#[tokio::test(start_paused = true)]
async fn t51_f_l_answers_that_nobody_can_use() {
    let empty = json!({ "answer": "yes", "memory": null });
    let lies = || [A::BadRole(empty.clone()), A::bad()];
    let (mut eve, done) = shared("d5n51f", lies().to_vec()).await;
    assert_eq!(done.asked(), "XOO");
    let mut again = eve.twin("d5n51l");
    let done = eve.night(1, &[]).await;
    assert_eq!(done.asked(), "O");
    assert_eq!(eve.place("user", "SHORT"), "bench");

    for n in [1, 2] {
        again.rig.sc.on("O", lies());
        assert_eq!(again.night(n, &[]).await.asked(), "OO", "NIGHT({n})");
    }
    again.quiet(3, 4).await;
    rename(&mut again);
    let done = again.night(5, &[]).await;
    assert_eq!(done.asked(), "XO");
    assert_eq!(again.place("user", "SHORT"), "bench");
}

/// Rows j and k: what the validator held stays held for both.
#[tokio::test(start_paused = true)]
async fn t51_j_k_one_side_is_held() {
    let flagged = says("accept", json!({ "action_habit": true }));
    let rows = [
        ("j", "PB", "TK1 d0 typed; TK2 d0 typed @15:00"),
        ("k", "PA", "TK21 d0 typed"),
    ];
    for (row, live, source) in rows {
        let mut eve = Eve::with("d5n51j", live_in(&[live]));
        eve.mind.verdicts.insert("SHORT", flagged.clone());
        let done = eve.night(0, &[heard(&SHORT, source)]).await;
        assert_eq!(done.asked(), "GXASVO", "{row}");
        eve.quiet(1, 4).await;
        assert_eq!(eve.place("user", "SHORT"), "bench", "{row}");
        let id = eve.id("user", "SHORT");
        let done = eve.night(5, &[]).await;
        assert_eq!(done.noted.get(id.as_str()), Some(&Noted::Held), "{row}");
    }
}

/// The user memory goes live on NIGHT(4), and the copies step back unless the user had a hand in them.
#[tokio::test(start_paused = true)]
async fn t51_what_becomes_of_the_copies() {
    type Does = fn(&mut Files);
    let rows: [(&str, Option<(Action, Does)>, &str); 5] = [
        ("a dream's", None, "below"),
        (
            "pinned",
            Some((Action::Pin, |files| {
                files.edit(COPY, |node| node.pinned = true);
            })),
            "root",
        ),
        (
            "protected",
            Some((Action::Edit, |files| {
                files.edit(COPY, |node| node.protected = true);
            })),
            "root",
        ),
        (
            "the user's own",
            Some((Action::Edit, |files| {
                files.edit(COPY, |node| node.author = Author::User);
            })),
            "root",
        ),
        ("placed", None, "root"),
    ];
    for (row, act, place) in rows {
        let mut eve = Eve::with("d5n51u", |files| {
            plant(files, "PA/t5v6w7y8", dreamt("PA", "TABS"));
            live_in(&["PA", "PB"])(files);
        });
        assert_eq!(eve.night(0, &[]).await.asked(), "XO");
        if let Some((action, does)) = act {
            eve.user(action, does);
        }
        if row == "placed" {
            // D7 finds this one by day.
            let node = node_id("k3m9q2xa");
            eve.rig.put([Change::Event {
                key: format!("placedByUser:{node}:seed"),
                event: Event::PlacedByUser { node, day: date(0) },
            }]);
        }
        for n in 1..=3 {
            eve.quiet(n, n).await;
            assert_eq!(eve.place("PA", "SHORT"), "root", "{row} NIGHT({n})");
        }
        let before = eve.file("PA", "SHORT");
        eve.unread("PC", 3);
        eve.quiet(4, 4).await;
        assert_eq!(eve.place("user", "SHORT"), "bench", "{row}: PC isn't read");
        assert_eq!(eve.place("PA", "SHORT"), "root", "{row}");
        eve.unheard.clear();
        eve.quiet(5, 5).await;
        assert_eq!(eve.place("user", "SHORT"), "root", "{row}");
        assert_eq!(eve.place("PA", "SHORT"), place, "{row}");
        assert_eq!(eve.place("PB", "SHORT"), "below", "{row}");
        assert_eq!(eve.place("PA", "TABS"), "root", "{row}");
        let after = eve.file("PA", "SHORT");
        let same = NodeFile {
            updated: before.updated.clone(),
            ..after
        };
        assert_eq!(same, before, "{row}");
        let files = eve.files();
        eve.quiet(6, 7).await;
        assert!(eve.files() == files, "{row}: once is enough");
    }
}

#[tokio::test(start_paused = true)]
async fn t51_a_copy_that_goes_live_later() {
    let mut eve = Eve::with("d5n51z", live_in(&["PB"]));
    eve.active("PA", [0, 5, 6, 7]);
    let seen = heard(&SHORT, "TK1 d0 typed; TK2 d0 typed @15:00");
    assert_eq!(eve.night(0, &[seen]).await.asked(), "GXASVO");
    eve.quiet(1, 4).await;
    assert_eq!(eve.place("user", "SHORT"), "root");
    assert_eq!(eve.place("PA", "SHORT"), "bench");
    assert_eq!(eve.place("PB", "SHORT"), "below");
    eve.quiet(5, 8).await;
    assert_eq!(eve.place("PA", "SHORT"), "below");
}

/// Both in one night: the copy is under its index by the next one.
#[tokio::test(start_paused = true)]
async fn t51_a_copy_that_goes_live_with_it() {
    let mut eve = Eve::with("d5n51y", live_in(&["PB"]));
    let seen = heard(&SHORT, "TK1 d0 typed; TK2 d0 typed @15:00");
    eve.night(0, &[seen]).await;
    eve.quiet(1, 4).await;
    assert_eq!(eve.place("user", "SHORT"), "root");
    eve.quiet(5, 5).await;
    assert_eq!(eve.place("PA", "SHORT"), "below");
}

// T-D5-52: b of T-D5-51 is on the bench, and PB has TABS as well.

async fn made(label: &str) -> Eve {
    let mut eve = Eve::with(label, |files| {
        live_in(&["PA", "PB"])(files);
        plant(files, "PB/t5v6w7y8", dreamt("PB", "TABS"));
    });
    assert_eq!(eve.night(0, &[]).await.asked(), "XO");
    assert_eq!(eve.place("user", "SHORT"), "bench");
    eve
}

#[tokio::test(start_paused = true)]
async fn t52_a_what_stands_behind_it_is_not_compared() {
    let mut eve = made("d5n52a").await;
    let done = eve.night(1, &[heard(&FOLDER, "TK3 d1 typed")]).await;
    assert_eq!(done.asked(), "GX");
    let text = &done.of("X")[0].text;
    assert!(!text.contains("SHORT") && text.contains("TABS"), "{text}");
}

#[tokio::test(start_paused = true)]
async fn t52_b_d_a_third_project() {
    for is_live in [false, true] {
        let mut eve = made("d5n52b").await;
        let n = if is_live { 5 } else { 1 };
        eve.quiet(1, n - 1).await;
        let before = eve.file("user", "SHORT");
        let done = eve
            .night(n, &[heard(&SHORT, &format!("TK31 d{n} typed"))])
            .await;
        assert_eq!(done.asked(), "G");
        let after = eve.file("user", "SHORT");
        assert_eq!(after.id, before.id);
        assert_eq!(after.evidence.len(), 3);
        assert!(
            after
                .evidence
                .iter()
                .any(|one| short_of(&one.project) == "PC")
        );
        assert_eq!(eve.candidates(), [""; 0]);
    }
}

#[tokio::test(start_paused = true)]
async fn t52_c_a_third_project_that_the_grouping_misses() {
    let mut eve = made("d5n52c").await;
    eve.mind.missed = vec!["SHORT"];
    let done = eve.night(1, &[heard(&SHORT, "TK31 d1 typed")]).await;
    assert_eq!(done.asked().replace('X', ""), "G");
    for sent in done.of("X") {
        assert_eq!(
            sent.text.matches("Keep commit messages").count(),
            1,
            "{}",
            sent.text
        );
    }
    assert_eq!(eve.candidates(), ["PC open SHORT"]);
    assert_eq!(eve.place("user", "SHORT"), "bench");
}

const REJECTED: &str = "gone SHORT userRejected";

fn reject(eve: &Eve, n: usize) {
    let own = eve.path("user", "SHORT");
    eve.user(Action::Delete, |files| {
        take_out(files, &own, DeleteReason::UserRejected, &stamp(n, "09:00"));
    });
}

/// The user rejected it on day 1.
async fn rejected(label: &str) -> Eve {
    let mut eve = made(label).await;
    reject(&eve, 1);
    eve.quiet(1, 1).await;
    eve
}

#[tokio::test(start_paused = true)]
async fn t52_e_the_user_rejected_it() {
    let mut eve = rejected("d5n52e").await;
    let done = eve.night(2, &[heard(&FOLDER, "TK3 d2 typed")]).await;
    assert_eq!(done.asked(), "GX");
    let shown = &done.of("X")[0].text;
    assert!(!shown.contains("SHORT"), "{shown}");
    eve.quiet(3, 4).await;
    // PC says it once.
    let done = eve.night(5, &[heard(&SHORT, "TK31 d5 typed")]).await;
    assert!(!done.asked().contains('O'), "{}", done.asked());
    eve.quiet(6, 7).await;
    assert!(eve.memory().contains(&format!("user {REJECTED}")));
    assert_eq!(eve.place("user", "SHORT"), "gone userRejected");
    assert_eq!(eve.place("PA", "SHORT"), "root");
}

/// Row f, and what comes back: a text changed, and this many typed sources came after the rejection.
#[tokio::test(start_paused = true)]
async fn t52_f_said_again_after_a_rejection() {
    let rows = [
        (&["TK4 d2 typed"][..], false),
        (&["TK4 d2 typed", "TK24 d2 typed"], false),
        (
            &["TK4 d2 typed", "TK5 d2 typed @15:00", "TK24 d2 typed"],
            true,
        ),
        (&["TK4 d2 typed", "TK5 d2 reply", "TK24 d2 typed"], true),
        (&["TK4 d2 typed", "TK5 d2 reply", "TK24 d2 reply"], false),
    ];
    for (sources, is_made) in rows {
        let mut eve = rejected("d5n52f").await;
        rename(&mut eve);
        let seen: Vec<_> = sources.iter().map(|one| heard(&SHORT, one)).collect();
        let done = eve.night(2, &seen).await;
        let has_asked = done.asked().contains('O');
        let later = eve.night(3, &[]).await;
        let has_asked = has_asked || later.asked().contains('O');
        assert_eq!(has_asked, is_made, "{sources:?}");
        let place = eve.place("user", "SHORT");
        let ends = if is_made {
            "bench, gone userRejected"
        } else {
            "gone userRejected"
        };
        assert_eq!(place, ends, "{sources:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn t52_g_a_no_and_then_another_text() {
    let (mut eve, _) = shared("d5n52g", vec![no()]).await;
    eve.quiet(1, 1).await;
    rename(&mut eve);
    eve.rig.sc.on("O", [no()]);
    let done = eve.night(2, &[]).await;
    assert_eq!(done.asked(), "XO");
    let own = texts_in(&done.of("O")[0].text, "m1");
    assert_eq!(own["title"], "SHORT mine");
    eve.quiet(3, 4).await;
}
