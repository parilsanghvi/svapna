//! The same thing in two projects, and the one call that finds it (T-D5-49, 50).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use svapna_dream::Noted;
use svapna_memory::{Author, DeleteReason, Format, NodeFile};

use crate::build::Files;
use crate::cast::{but, says, val};
use crate::eve::*;
use crate::mind::{compared, no, written};
use crate::nodes::PB;
use crate::rec::prj;
use crate::rig::{A, MODEL, Sent};
use crate::say::*;

const NEW_A: &str = "TK1 d0 typed";
const NEW_B: &str = "TK21 d0 typed";
const COPY_A: &str = "PA/k3m9q2xa";
const COPY_B: &str = "PB/p8d2r7wc";

pub fn live_in(scopes: &[&'static str]) -> impl FnOnce(&mut Files) + use<> {
    let places = scopes.iter().map(|scope| match *scope {
        "PA" => (COPY_A, "PA"),
        "PB" => (COPY_B, "PB"),
        _ => ("PC/t5v6w7y8", "PC"),
    });
    let places: Vec<_> = places.collect();
    move |files| {
        for (at, scope) in places {
            plant(files, at, dreamt(scope, "SHORT"));
        }
    }
}

/// The validator says one thing of PA's claim and another of the rest.
pub fn by_project(of_pa: Value, others: Value) -> A {
    A::Does(crate::rig::Does(std::sync::Arc::new(move |sent: &Sent| {
        let is_pa = projects_in(&sent.text).contains(crate::nodes::PA);
        let own = if is_pa { &of_pa } else { &others };
        crate::rig::filled(&sent.text, own).to_string()
    })))
}

#[track_caller]
fn has_users(eve: &Eve, row: &str, is_there: bool) {
    let place = if is_there { "bench" } else { "-" };
    assert_eq!(eve.place("user", "SHORT"), place, "{row}");
}

async fn first(eve: &mut Eve, row: &str, seen: &[&str], asked: &str) -> Done {
    let seen: Vec<_> = seen.iter().map(|one| heard(&SHORT, one)).collect();
    let done = eve.night(0, &seen).await;
    assert_eq!(done.asked(), asked, "{row}");
    done
}

/// Each project's evidence, once.
#[track_caller]
fn one_of_each(eve: &Eve, name: &str) {
    let node = eve.file("user", name);
    let own: BTreeSet<_> = node
        .evidence
        .iter()
        .map(|item| short_of(&item.project))
        .collect();
    assert_eq!(
        (own.len(), node.evidence.len()),
        (2, 2),
        "{:?}",
        node.evidence
    );
}

#[tokio::test(start_paused = true)]
async fn t49_a_b_c_o_two_that_say_the_same() {
    let mut eve = Eve::with("d5n49a", live_in(&["PA", "PB"]));
    first(&mut eve, "a", &[], "XO").await;
    has_users(&eve, "a", true);
    one_of_each(&eve, "SHORT");
    eve.quiet(1, 2).await;

    let mut eve = Eve::with("d5n49b", live_in(&["PA"]));
    first(&mut eve, "b", &[NEW_B], "GXASVO").await;
    has_users(&eve, "b", true);
    assert_eq!(eve.candidates(), ["PB open(accept) SHORT"]);

    let mut eve = Eve::new("d5n49c");
    first(&mut eve, "c", &[NEW_A, NEW_B], "GGXASVASVO").await;
    has_users(&eve, "c", true);
    one_of_each(&eve, "SHORT");
    let both = ["PA open(accept) SHORT", "PB open(accept) SHORT"];
    assert_eq!(eve.candidates(), both);
    eve.quiet(1, 1).await;

    let mut eve = Eve::new("d5n49o");
    let seen = [heard(&PLAN, NEW_A), heard(&PLAN, NEW_B)];
    let done = eve.night(0, &seen).await;
    assert_eq!(done.asked(), "GGXASVASVO");
    let id = eve.id("user", "PLAN");
    assert_eq!(done.noted.get(id.as_str()), Some(&Noted::Benched(5)));
}

#[tokio::test(start_paused = true)]
async fn t49_c_without_a_pair() {
    let mut eve = Eve::new("d5n49cc");
    eve.mind.finds_none = true;
    first(&mut eve, "c", &[NEW_A, NEW_B], "GGX").await;
    assert_eq!(eve.candidates(), ["PA open SHORT", "PB open SHORT"]);
    eve.quiet(1, 1).await;
}

#[tokio::test(start_paused = true)]
async fn t49_d_one_that_was_accepted_before() {
    let mut eve = Eve::new("d5n49d");
    first(&mut eve, "d", &["TK1 d0 typed +rule"], "GASV").await;
    assert_eq!(eve.candidates(), ["PA open(accept) SHORT"]);
    let done = eve.night(1, &[heard(&SHORT, "TK21 d1 typed")]).await;
    assert_eq!(done.asked(), "GXASVO");
    has_users(&eve, "d", true);
}

#[tokio::test(start_paused = true)]
async fn t49_e_f_another_verdict_in_one_project() {
    for (verdict, ends) in [
        ("not_yet", "PB open(notYet not_shown_lasting) SHORT"),
        ("reject", "PB refused(reject one_time_by_nature) SHORT"),
    ] {
        let mut eve = Eve::new("d5n49e");
        let answer = || by_project(val("accept"), val(verdict));
        eve.rig.sc.on("V", [answer(), answer()]);
        first(&mut eve, verdict, &[NEW_A, NEW_B], "GGXASVASV").await;
        has_users(&eve, verdict, false);
        assert_eq!(eve.candidates(), ["PA open(accept) SHORT", ends]);
        eve.quiet(1, 1).await;
        if verdict == "not_yet" {
            let done = eve.night(2, &[heard(&SHORT, "TK22 d2 typed")]).await;
            assert_eq!(done.asked().replace('X', ""), "GASVO");
            has_users(&eve, verdict, true);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t49_g_what_the_user_rejected() {
    let mut eve = Eve::with("d5n49g", |files| {
        plant(files, COPY_B, dreamt("PB", "SHORT"));
        let when = "2026-12-22T08:00:00Z";
        take_out(files, "PB/nodes/p8d2r7wc", DeleteReason::UserRejected, when);
    });
    let early = "TK21 d0 typed @09:00";
    first(&mut eve, "g", &[NEW_A, early], "GGXASV").await;
    has_users(&eve, "g", false);
    let of_pb = eve.candidate("PB", "SHORT");
    assert!(of_pb.rejected_before.is_some() && of_pb.debated.is_none());
}

/// Rows h to n: nothing to compare, or nothing new.
#[tokio::test(start_paused = true)]
async fn t49_h_to_n_nothing_to_ask() {
    let mut eve = Eve::new("d5n49h");
    first(&mut eve, "h", &[NEW_A, "TK21 d0 reply"], "GG").await;

    for verdict in ["reject", "not_yet"] {
        let mut eve = Eve::new("d5n49i");
        let reason = if verdict == "reject" {
            "one_time_by_nature"
        } else {
            "not_shown_lasting"
        };
        let verdict = if verdict == "reject" {
            verdict
        } else {
            "notYet"
        };
        let one = with(cand("c0000001", &SHORT, NEW_B), |one| one.project = prj(PB));
        eve.rig.put([put(&judged(one, verdict, reason, 0))]);
        let done = eve.night(1, &[heard(&SHORT, "TK1 d1 typed")]).await;
        assert_eq!(done.asked(), "G", "{verdict}");
    }

    let mut eve = Eve::with("d5n49j", |files| {
        let node = NodeFile {
            format: Format::One,
            author: Author::User,
            evidence: Vec::new(),
            ..dreamt("PA", "SHORT")
        };
        plant(files, COPY_A, node);
    });
    let two = "TK21 d0 typed; TK22 d0 typed @15:00";
    first(&mut eve, "j", &[two], "GASV").await;
    has_users(&eve, "j", false);

    let mut eve = Eve::with("d5n49k", |files| plant(files, COPY_A, dreamt("PA", "LOGS")));
    assert_eq!(eve.night(0, &[heard(&LOGS, NEW_B)]).await.asked(), "G");

    let mut eve = Eve::with("d5n49l", live_in(&["PA"]));
    first(&mut eve, "l", &[], "").await;

    let mut eve = Eve::with("d5n49m", live_in(&["PA", "PB"]));
    eve.mind.finds_none = true;
    first(&mut eve, "m", &[], "X").await;
    eve.quiet(1, 2).await;

    let mut eve = Eve::with("d5n49n", |files| {
        plant(files, COPY_A, dreamt("PA", "SHORT"));
        let node = NodeFile {
            title: "Again".to_owned(),
            ..dreamt("PA", "SHORT")
        };
        plant(files, "PA/t5v6w7y8", node);
    });
    first(&mut eve, "n", &[], "").await;
}

#[tokio::test(start_paused = true)]
async fn t49_three_projects() {
    let mut eve = Eve::with("d5n49t", live_in(&["PA", "PB", "PC"]));
    first(&mut eve, "three", &[], "XO").await;
    has_users(&eve, "three", true);
    one_of_each(&eve, "SHORT");
    eve.quiet(1, 2).await;
}

#[tokio::test(start_paused = true)]
async fn t49_both_ways_in_one_night() {
    let mut eve = Eve::new("d5n49w");
    let wide = but(&written(&SHORT), json!({ "scope": "user" }));
    eve.mind.texts.insert("SHORT", wide);
    let all = says(
        "accept",
        json!({ "standing_rule": true, "everywhere": true }),
    );
    let answer = || by_project(all.clone(), val("accept"));
    eve.rig.sc.on("V", [answer(), answer()]);
    let seen = ["TK1 d0 typed +rule +everywhere", NEW_B];
    first(&mut eve, "both", &seen, "GGXASVASV").await;
    has_users(&eve, "both", true);
    assert_eq!(eve.memory(), ["user bench SHORT"]);
    eve.quiet(1, 1).await;
}

#[tokio::test(start_paused = true)]
async fn t49_a_pair_waits_for_its_debates() {
    let mut eve = Eve::new("d5n49x");
    eve.rig.sc.on("A", [A::NoBudget]);
    first(&mut eve, "waits", &[NEW_A, NEW_B], "GGX").await;
    let done = eve.night(1, &[]).await;
    assert_eq!(done.asked(), "ASVASVO");
    has_users(&eve, "waits", true);
}

/// A `no` holds, also once the two are files on the bench.
#[tokio::test(start_paused = true)]
async fn t49_a_pair_is_asked_once() {
    let mut eve = Eve::new("d5n49y");
    eve.rig.sc.on("O", [no()]);
    let two = [
        "TK1 d0 typed; TK2 d0 typed @15:00",
        "TK21 d0 typed; TK22 d0 typed @15:00",
    ];
    first(&mut eve, "once", &two, "GGXASVASVO").await;
    assert_eq!(eve.memory(), ["PA bench SHORT", "PB bench SHORT"]);
    eve.quiet(1, 5).await;
    assert_eq!(eve.memory(), ["PA root SHORT", "PB root SHORT"]);
}

// T-D5-50

fn made_at(scope: &str, name: &str, hour: usize) -> NodeFile {
    let when = format!("2026-12-20T{hour:02}:00:00Z");
    NodeFile {
        created: crate::nodes::stamp(&when),
        updated: crate::nodes::stamp(&when),
        ..dreamt(scope, name)
    }
}

/// Three projects with 4 preferences and 3 behaviours, and what isn't compared.
fn three_projects(files: &mut Files) {
    let all = [
        ("PA/a0000001", "PNPM", 14),
        ("PA/a0000002", "PLAN", 13),
        ("PB/b0000001", "TABS", 12),
        ("PB/b0000002", "PLAN", 11),
        ("PC/d0000001", "SHORT", 10),
        ("PA/a0000003", "LOGS", 9),
        ("PB/b0000003", "BUILD", 8),
    ];
    for (at, name, hour) in all {
        plant(files, at, made_at(&at[..2], name, hour));
    }
}

const SHOWN: &str = "\
u1 | p1 | behavior | Before a change in several files, the user asks for a plan.
u2 | p2 | preference | Put test folders next to the code.
u3 | p2 | preference | Use pnpm, not npm: The user wants pnpm for packages.
u4 | p2 | behavior | The user asks for a plan: Before a change in several files the user asks for a plan.
u5 | p3 | preference | TABS: Indent with tabs.
u6 | p3 | behavior | The user asks for a plan: Before a change in several files the user asks for a plan.
u7 | p1 | preference | SHORT: Keep commit messages under 60 characters.
";

/// The projects by the order they come in.
fn in_order(text: &str) -> String {
    let mut names: BTreeMap<String, usize> = BTreeMap::new();
    let lines = text.lines().map(|line| {
        let parts: Vec<&str> = line.splitn(3, " | ").collect();
        let next = names.len() + 1;
        let number = names.entry(parts[1].to_owned()).or_insert(next);
        format!("{} | p{number} | {}\n", parts[0], parts[2])
    });
    lines.collect()
}

async fn compares(label: &str, answers: Vec<A>) -> (Eve, Done) {
    let mut eve = Eve::with(label, three_projects);
    eve.mind.finds_none = true;
    eve.rig
        .put([put(&cand("c0000001", &FOLDER, "TK1 d0 typed"))]);
    eve.rig.sc.on("X", answers);
    let done = eve.night(1, &[heard(&PLAN, "TK31 d1 typed")]).await;
    (eve, done)
}

#[tokio::test(start_paused = true)]
async fn t50_the_question() {
    let (_, done) = compares("d5n50", Vec::new()).await;
    assert_eq!(done.asked(), "GX");
    let sent = done.of("X")[0];
    assert_eq!(in_order(&sent.text), SHOWN);
    let names: BTreeSet<_> = compared(&sent.text)
        .into_iter()
        .map(|line| line[1].clone())
        .collect();
    assert_eq!(names, ["p1", "p2", "p3"].map(str::to_owned).into());
    assert_eq!(sent.model, MODEL);
    let how = &sent.body["generationConfig"];
    assert_eq!(how["thinkingConfig"]["thinkingLevel"], "low");
    assert_eq!(how["maxOutputTokens"], 8_000);
    let schema: Value =
        serde_json::from_str(include_str!("../../prompts/compare-schema.json")).expect("JSON");
    assert_eq!(how["responseJsonSchema"], schema);
    let whole = sent.body.to_string();
    for word in ["the-pa", PB, "src/", "docs/"] {
        assert!(!whole.contains(word), "{word}");
    }
    assert_eq!(done.told("x:").len(), 1);
}

#[tokio::test(start_paused = true)]
async fn t50_answers_that_lie() {
    let pairs = |one: &str, other: &str| json!({ "pairs": [[one, other]] });
    let rows = [
        ("an unknown id", pairs("u1", "u8")),
        ("no such id", pairs("u0", "u4")),
        ("another form", pairs("u01", "u4")),
        ("one project", pairs("u2", "u3")),
        ("itself", pairs("u1", "u1")),
        ("two kinds", pairs("u1", "u2")),
        ("no field", json!({ "groups": [] })),
        ("three", json!({ "pairs": [["u1", "u4", "u6"]] })),
        (
            "one lie among two",
            json!({ "pairs": [["u1", "u4"], ["u2", "u3"]] }),
        ),
    ];
    for (row, lie) in rows {
        let good = A::Role(json!({ "pairs": [] }));
        let (mut eve, done) = compares("d5n50l", vec![A::BadRole(lie), good]).await;
        assert_eq!(done.asked(), "GXX", "{row}");
        assert_eq!(done.of("X")[0].body, done.of("X")[1].body, "{row}");
        eve.quiet(2, 2).await;
    }
    let (_, done) = compares("d5n50t", vec![A::bad(), A::Role(json!({ "pairs": [] }))]).await;
    assert_eq!(done.asked(), "GXX");
}

#[tokio::test(start_paused = true)]
async fn t50_three_nights_without_an_answer() {
    let (mut eve, done) = compares("d5n50n", bad_twice().to_vec()).await;
    assert_eq!(done.asked(), "GXX");
    for n in [2, 3] {
        eve.rig.sc.on("X", bad_twice());
        assert_eq!(eve.night(n, &[]).await.asked(), "XX", "NIGHT({n})");
    }
    eve.quiet(4, 5).await;
    let done = eve.night(6, &[heard(&TABS, "TK2 d6 typed")]).await;
    assert_eq!(done.asked(), "GX");
}

/// A hundred and twenty lines at most, and the oldest is the one that is left out.
#[tokio::test(start_paused = true)]
async fn t50_the_most_lines() {
    for count in [120, 121] {
        let mut eve = Eve::new("d5n50m");
        eve.mind.finds_none = true;
        let all = (0..count).map(|n| {
            let is_pb = n % 2 == 1;
            let source = if is_pb { NEW_B } else { NEW_A };
            let one = with(cand(&format!("c{n:07}"), &SHORT, source), |one| {
                one.claim = Some(format!("Claim number {n}."));
                one.made = at(0, &format!("{:02}:{:02}", 10 + n / 60, n % 60));
                if is_pb {
                    one.project = prj(PB);
                }
            });
            put(&one)
        });
        eve.rig.put(all.collect::<Vec<_>>());
        let done = eve.night(1, &[]).await;
        assert_eq!(done.asked(), "X");
        let lines = compared(&done.sent[0].text);
        assert_eq!(lines.len(), 120);
        assert_eq!(lines[0][3], format!("Claim number {}.", count - 1));
        assert_eq!(lines[119][3], format!("Claim number {}.", count - 120));
        eve.quiet(2, 2).await;
    }
}

#[tokio::test(start_paused = true)]
async fn t50_one_project_alone() {
    let mut eve = Eve::with("d5n50o", |files| {
        plant(files, "PA/a0000001", dreamt("PA", "PNPM"));
        plant(files, "PA/a0000002", dreamt("PA", "PLAN"));
    });
    assert_eq!(eve.night(0, &[heard(&SHORT, NEW_A)]).await.asked(), "G");
}
