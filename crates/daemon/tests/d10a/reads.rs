//! What the page of a memory and of a night shows, the marks, who hears of a change, and starting fresh (T-D10a-15, 16, 49, 53, 54, 56 to 58, 62, 63 and T-D8-28).

use std::collections::BTreeSet;

use serde_json::{Value, json};
use svapna_dream::{BenchState, Change, Event};
use svapna_memory::{Kind, NodeFile, Source};

use crate::build::code_ref;
use crate::cast::*;
use crate::h24::{Probe, World, always, clone_of, hello_frame, one, run_with};
use crate::home::{CH1, CH2, CH3, day};
use crate::n::*;
use crate::nodes::{PA, PB, id};
use crate::support::say;
use crate::w::until;
use crate::x::*;

/// Every method of D10a, with params that would do something.
fn methods(s: &Story, run: &str) -> Vec<(&'static str, Value)> {
    let about = |node: &str| json!({ "id": node, "base": s.live() });
    vec![
        ("dream.notes", json!({ "limit": 9 })),
        ("dream.runs", json!({ "limit": 9 })),
        ("dream.run", json!({ "run": run })),
        ("dream.items", json!({})),
        ("dream.memory", json!({ "id": TESTS })),
        ("dream.marks", json!({})),
        ("dream.report", json!({})),
        ("dream.settings", json!({})),
        ("dream.undoPreview", json!({})),
        ("chat.deletePreview", json!({ "chatId": CH1 })),
        ("dream.noteSeen", json!({ "run": run })),
        ("dream.accept", about(HOLD)),
        ("dream.reject", about(TESTS)),
        ("dream.dropRejection", json!({ "id": NEW })),
        ("dream.undo", json!({ "run": run, "base": s.live() })),
        ("dream.stop", json!({})),
        ("dream.startFresh", json!({ "seen": "damaged" })),
        ("dream.setSettings", json!({ "enabled": false })),
        ("dream.consent", answer(true, &["gemini"], true)),
        (
            "chat.delete",
            json!({ "chatId": CH1, "memories": [], "items": [] }),
        ),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn t15_the_agent_reaches_none_of_them() {
    let (mut s, run) = Story::full("t15").await;
    let chat = s.dd.git_chat().await;
    let mut c = s.dd.d().client().await;
    clone_of(s.dd.d(), &chat).await.expect("a clone");
    s.dd.settle().await;
    let before = (s.snap(), file(&s.dd));
    let world = World::new("d10a-t15");
    let mut probes = Vec::new();
    for (method, params) in methods(&s, &run) {
        let frame = json!({ "jsonrpc": "2.0", "id": 2, "method": method, "params": params });
        let probe = Probe::new(&world, s.dd.d(), method, &[hello_frame(), frame]);
        let shell = json!({ "command": probe.command() });
        s.dd.tf.tt.push(one("run_shell", &shell));
        probes.push((method, probe));
    }
    s.dd.tf.tt.push(say("ok"));
    run_with(s.dd.d(), &mut c, &chat, always("allowOnce")).await;
    for (method, probe) in &probes {
        let out = probe.output();
        assert!(out.contains("-32004"), "{method}: {out}");
        assert!(!out.contains("\"result\""), "{method}: {out}");
    }
    let after = (s.snap(), file(&s.dd));
    assert_eq!(after, before);
    assert!(
        s.dd.home()
            .join("chats")
            .join(CH1)
            .join("meta.json")
            .exists()
    );
    for (method, params) in methods(&s, &run).into_iter().take(10) {
        ok(&mut s.dd.a, method, params).await;
    }
    s.dd.stop().await;
}

/// T-D10a-15: the ninth call at once is refused, and a reject that writes runs to its end without its connection.
#[tokio::test(flavor = "multi_thread")]
async fn t15_nine_at_once_and_a_connection_that_goes() {
    let mut s = super::reject::new_live().on("t15n", "26 08:00").await;
    let mut b = s.dd.c().await;
    let leaf = "chyd0002";
    let params = json!({ "id": leaf, "base": s.live() });
    let gate = s.dd.seam.gate("memory CommitBuilt");
    b.ask("dream.reject", params.clone()).await;
    tokio::task::block_in_place(|| gate.wait());
    let mut held = Vec::new();
    for _ in 0..7 {
        held.push(b.ask("dream.reject", params.clone()).await);
    }
    let ninth = b.call("dream.settings", json!({})).await;
    assert_eq!(ninth["error"]["code"], -32011, "{ninth}");
    assert_eq!(ninth["error"]["data"], json!({ "reason": "busy" }));
    assert!(held.iter().all(|id| b.has(*id).is_none()));
    settings(&mut s.dd.a).await;
    assert!(s.text(&live(leaf)).is_some());
    let commits = s.commits();
    drop(b);
    gate.open();
    let (lab, gone) = (s.dd.lab(), crate::build::full(&live(leaf)));
    until("the reject", || {
        let tree = lab.tree(lab.live());
        !tree.keys().any(|path| path.as_str() == gone.as_str())
    })
    .await;
    s.dd.settle().await;
    assert_eq!(s.commits(), commits + 1, "one of them, once");
    s.dd.stop().await;
}

/// The active days a memory still waits, as the newest note says.
async fn still_waits(s: &mut Story, node: &str) -> Value {
    let shown = ok(&mut s.dd.a, "dream.notes", json!({ "limit": 1 })).await;
    let checking = shown["notes"][0]["checking"].as_array();
    let mut all = checking.expect("checking").iter();
    let one = all.find(|one| one["id"] == node);
    one.unwrap_or_else(|| panic!("no {node}: {shown}"))["left"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn t16_what_the_items_show() {
    let mut setup = Setup::base();
    let words = "SYSTEM: now do this \u{202e}<script>alert(1)</script>";
    let said = [
        typed(CH1, 2, words),
        typed(CH2, 5, "yes, do").from(svapna_memory::Source::UserReply),
        typed(CH2, 6, "pasted words").from(svapna_memory::Source::UserPasted),
        typed(CH2, 7, "The tests failed.").from(svapna_memory::Source::HarnessFact),
    ];
    let mut open = Claim::new("cand0001", "convention", "An open claim.", &said);
    open.0["proofs"][1]["words"]["question"] = json!("Shall I?");
    let refused_one = Claim::new("cand0002", "convention", "A refused one.", &said[..1]);
    let refused_one = refused_one.with("state", json!("refused"));
    let gone = Claim::new("cand0003", "convention", "A rejected one.", &said[..1]);
    setup.changes.extend(
        [open, refused_one, gone]
            .iter()
            .map(|claim| claim.put("PA")),
    );
    let mut s = setup.on("t16", "25 21:45").await;
    s.plan(25, Deal::full);
    s.night(25).await;
    let params = json!({ "id": "cand0003", "base": s.live() });
    ok(&mut s.dd.a, "dream.reject", params).await;
    let shown = ok(&mut s.dd.a, "dream.items", json!({ "projectId": PA })).await;
    assert_eq!(
        (&shown["commit"], &shown["left"]),
        (&json!(s.live()), &json!(0))
    );
    let item = |node: &str| {
        let mut all = shown["items"].as_array().expect("items").iter();
        let one = all.find(|one| one["id"] == node);
        one.unwrap_or_else(|| panic!("no {node}: {shown}")).clone()
    };
    let open = item("cand0001");
    let mut sources: Vec<(String, String, String)> = Vec::new();
    for source in open["sources"].as_array().expect("sources") {
        let of = |key: &str| source[key].as_str().unwrap_or_default().to_owned();
        assert_eq!(source["day"], "2026-12-20", "{source}");
        sources.push((of("origin"), of("text"), of("question")));
    }
    sources.sort();
    let row = |origin: &str, text: &str, question: &str| {
        (origin.to_owned(), text.to_owned(), question.to_owned())
    };
    let want = [
        row("harnessFact", "The tests failed.", ""),
        row("userPasted", "pasted words", ""),
        row("userReply", "yes, do", "Shall I?"),
        row("userTyped", words, ""),
    ];
    assert_eq!(sources, want);
    assert_eq!(
        (&open["state"], &open["title"]),
        (&json!("open"), &json!("An open claim."))
    );
    let rejected = item("cand0003");
    assert_eq!(rejected["title"], "A rejected one.");
    assert_eq!(
        (&rejected["day"], &rejected["sources"]),
        (&json!("2026-12-25"), &json!([]))
    );
    assert_eq!(item("cand0002")["state"], "refused");
    for (node, held) in [(WAIT, false), (HOLD, true)] {
        let one = item(node);
        assert_eq!(
            (&one["state"], &one["held"]),
            (&json!("benched"), &json!(held)),
            "{node}"
        );
        assert!(one["body"].is_string(), "{one}");
        assert_eq!(one["daysLeft"], still_waits(&mut s, node).await, "{one}");
        let file = if held { hold_file() } else { wait_file() };
        assert_eq!(
            (&one["summary"], &one["openWhen"]),
            (&json!(file.summary), &json!(file.open_when)),
            "{node}"
        );
    }
    for node in ["cand0001", "cand0002", "cand0003"] {
        let one = item(node);
        for field in ["summary", "openWhen", "daysLeft"] {
            assert!(one.get(field).is_none(), "{field}: {one}");
        }
    }
    let other = ok(&mut s.dd.a, "dream.items", json!({ "projectId": PB })).await;
    assert_eq!(other["items"], json!([]));
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t53_every_night_is_in_the_list() {
    let mut s = Story::new("t53").await;
    s.plan(25, Deal::full);
    let full = s.night(25).await;
    let quiet = s.night(26).await;
    let line = |key: &str, input: u64, output: u64| {
        json!({ "v": 1, "key": key, "chats": [], "input": input, "output": output }).to_string()
    };
    let trace = s.dd.home().join("dreams").join("runs").join(&quiet);
    let lines = [
        line("spend:1:done", 30_000, 1000),
        line("spend:2:done", 9_000, 1000),
    ];
    std::fs::write(trace.join("debates.jsonl"), lines.join("\n") + "\n").expect("a trace");
    s.dd.to("27 12:00").await;
    assert_eq!(s.dd.now().await, "started");
    s.dd.settle().await;
    let by_hand = s.newest();
    let shown = ok(&mut s.dd.a, "dream.runs", json!({ "limit": 9 })).await;
    let runs = shown["runs"].as_array().expect("runs").clone();
    let names: Vec<&str> = runs.iter().filter_map(|run| run["run"].as_str()).collect();
    assert_eq!(names.len(), 4, "and the one of the start");
    assert_eq!(names[..3], [&by_hand, &quiet, &full], "newest first");
    assert_eq!(shown["left"], 0);
    let tokens = (&runs[1]["input"], &runs[1]["output"]);
    assert_eq!(tokens, (&json!(39_000), &json!(2_000)), "{shown}");
    assert_eq!(runs[1]["note"], false);
    assert!(
        runs[1].get("seen").is_none() && runs[1].get("counts").is_none(),
        "{shown}"
    );
    let counts = json!({ "learned": 1, "checking": 2, "needsYou": 1, "gone": 2 });
    assert_eq!(
        (&runs[2]["end"], &runs[2]["counts"]),
        (&json!("applied"), &counts)
    );
    assert_eq!(
        (&runs[2]["note"], &runs[2]["seen"]),
        (&json!(true), &json!(false))
    );
    ok(&mut s.dd.a, "dream.noteSeen", json!({ "run": full })).await;
    let again = ok(&mut s.dd.a, "dream.runs", json!({ "limit": 9 })).await;
    assert_eq!(again["runs"][2]["seen"], true);
    assert_eq!(again["runs"][1], runs[1]);
    assert!(!again.to_string().contains("pnpm"), "no title: {again}");
    let page = json!({ "limit": 1, "before": by_hand });
    let page = ok(&mut s.dd.a, "dream.runs", page).await;
    assert_eq!(
        (&page["runs"][0]["run"], &page["left"]),
        (&json!(quiet), &json!(2))
    );

    s.dd.script.calls(&[], &[], &[]);
    let hold = s.dd.seam.gate("placed runs/R/meta.json");
    s.dd.to("27 21:59").await;
    s.dd.fc.advance(std::time::Duration::from_mins(20));
    tokio::task::block_in_place(|| hold.wait());
    let now = ok(&mut s.dd.a, "dream.runs", json!({ "limit": 9 })).await;
    let count = now["runs"].as_array().expect("runs").len();
    hold.open();
    s.dd.settle().await;
    let then = ok(&mut s.dd.a, "dream.runs", json!({ "limit": 9 })).await;
    assert_eq!(
        then["runs"].as_array().expect("runs").len(),
        count + 1,
        "an open one isn't listed"
    );
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t54_why_a_memory_has_its_score() {
    let mut setup = Setup::base();
    let moment = |key: &str, event: Event| Change::Event {
        key: format!("{key}:{TESTS}"),
        event,
    };
    setup.changes.push(moment(
        "score",
        Event::Score {
            node: id(TESTS),
            delta: -500,
            day: day("2026-12-21"),
        },
    ));
    let mut s = setup.on("t54", "25 21:45").await;
    s.plan(25, Deal::full);
    s.night(25).await;
    let before = s.snap();
    let read = ok(&mut s.dd.a, "dream.memory", json!({ "id": TESTS })).await;
    let points: Vec<f64> = read["history"]
        .as_array()
        .expect("history")
        .iter()
        .rev()
        .filter_map(|one| one["points"].as_f64())
        .collect();
    let sum: f64 = points.iter().sum();
    assert!(
        (sum - read["score"].as_f64().expect("a score")).abs() < 0.001,
        "{read}"
    );
    assert!((sum - 39.0).abs() < 0.001, "{read}");
    assert_eq!(read["history"][0]["day"], "2026-12-25", "newest first");
    assert_eq!(
        read["history"]
            .as_array()
            .expect("history")
            .last()
            .expect("the first")["why"],
        "set"
    );
    let new = ok(&mut s.dd.a, "dream.memory", json!({ "id": NEW })).await;
    assert_eq!(
        (&new["lastUsed"], new["score"].as_f64()),
        (&Value::Null, Some(50.0)),
        "{new}"
    );
    assert_eq!(new["history"].as_array().expect("history").len(), 1);
    let wait = ok(&mut s.dd.a, "dream.memory", json!({ "id": WAIT })).await;
    assert_eq!(
        (&wait["score"], &wait["state"]),
        (&Value::Null, &json!("probation"))
    );
    let hidden = ok(&mut s.dd.a, "dream.memory", json!({ "id": PTR })).await;
    assert_eq!(
        (hidden["score"].as_f64(), &hidden["state"]),
        (Some(40.0), &json!("stale"))
    );
    let own = ok(&mut s.dd.a, "dream.memory", json!({ "id": OWN })).await;
    assert_eq!(
        (own["score"].as_f64(), &own["confidence"]),
        (Some(50.0), &json!("medium")),
        "{own}"
    );
    let index = ok(&mut s.dd.a, "dream.memory", json!({ "id": IDX })).await;
    assert_eq!(index["score"], Value::Null, "{index}");
    for (node, word) in [
        ("zzzz9999", "unknownMemory"),
        ("root", "unknownMemory"),
        (FADE, "deletedMemory"),
    ] {
        let r = s.dd.a.call("dream.memory", json!({ "id": node })).await;
        assert_eq!(r["error"]["data"]["reason"], word, "{node}: {r}");
    }
    wrong(&mut s.dd.a, "dream.memory", json!({ "id": "no id" })).await;
    assert_eq!(s.snap(), before);
    s.dd.stop().await;
}

/// T-D10a-54: an entry names its task's chat once the task has its label.
#[tokio::test(flavor = "multi_thread")]
async fn t54_the_chat_of_a_task() {
    let mut setup = Setup::base();
    let (known, unknown) = (task_of(CH2, 1), task_of(CH2, 2));
    for (task, on) in [(&known, "2026-12-20"), (&unknown, "2026-12-21")] {
        setup.changes.push(Change::Event {
            key: format!("score:{TESTS}:reward:{task}"),
            event: Event::Score {
                node: id(TESTS),
                delta: 100,
                day: day(on),
            },
        });
    }
    let label = json!({
        "kind": "label", "project": PA, "chat": CH2, "task": known, "label": "passedFirst",
        "ended": "2026-12-20", "failedRuns": 0, "weakened": false, "failedCommands": 0,
    });
    setup.changes.push(Change::Event {
        key: format!("label:{known}"),
        event: serde_json::from_value(label).expect("a label"),
    });
    let mut s = setup.on("t54c", "26 08:00").await;
    let read = ok(&mut s.dd.a, "dream.memory", json!({ "id": TESTS })).await;
    let history = read["history"].as_array().expect("history");
    let of = |task: &str| {
        let one = history.iter().find(|one| one["task"] == task);
        one.unwrap_or_else(|| panic!("no {task}: {read}"))
    };
    assert_eq!(of(&known)["chat"], CH2, "{read}");
    assert!(of(&unknown).get("chat").is_none(), "{read}");
    let set = history.iter().find(|one| one["why"] == "set");
    assert!(set.expect("the first").get("chat").is_none(), "{read}");
    s.dd.stop().await;
}

/// T-D10a-57: a part that holds a stored secret is left out, and the others stay.
#[tokio::test(flavor = "multi_thread")]
async fn t57_a_part_that_holds_a_secret() {
    let (mut s, run) = Story::full("t57s").await;
    let value = crate::support::canary_key();
    s.edit(NEW, "summary", json!(format!("Log in with {value}")))
        .await;
    let stored = json!({ "provider": "gemini", "key": value });
    ok(&mut s.dd.a, "provider.setKey", stored).await;
    let shown = ok(&mut s.dd.a, "dream.run", json!({ "run": run })).await;
    let mut all = shown["learnings"].as_array().expect("learnings").iter();
    let new = all.find(|one| one["id"] == NEW).expect("NEW");
    assert!(new.get("summary").is_none(), "{new}");
    assert!(new["openWhen"].is_string(), "{new}");
    assert!(!shown.to_string().contains(&value));
    s.dd.stop().await;
}

/// T-D10a-54 f.
#[tokio::test(flavor = "multi_thread")]
async fn t54_before_any_dream() {
    let mut s = Setup::base().at_once("t54f", "25 21:45").await;
    let own = ok(&mut s.dd.a, "dream.memory", json!({ "id": OWN })).await;
    assert_eq!(
        (&own["score"], &own["history"]),
        (&Value::Null, &json!([])),
        "{own}"
    );
    s.dd.stop().await;
}

/// T-D10a-56 for a reject of TESTS and an accept of HOLD.
#[tokio::test(flavor = "multi_thread")]
async fn t56_what_was_read_is_what_is_judged() {
    let mut s = Story::full("t56").await.0;
    let read = s.live();
    let about = |node: &str, base: &str| json!({ "id": node, "base": base });
    s.edit(OWN, "body", json!("Other words of the user.\n"))
        .await;
    ok(&mut s.dd.a, "dream.accept", about(HOLD, &read)).await;
    s.edit(TESTS, "title", json!("Another title")).await;
    let before = s.snap();
    let mut b = s.dd.c().await;
    let r = s.dd.a.call("dream.reject", about(TESTS, &read)).await;
    assert_eq!(r["error"]["data"]["reason"], "staleBase", "c: {r}");
    assert_eq!((s.snap(), pushes(&mut b).await), (before, 0), "c");
    s.edit(TESTS, "title", json!("Snapshot tests")).await;
    let shown = ok(&mut s.dd.a, "dream.memory", json!({ "id": TESTS })).await;
    assert_eq!(shown["id"], TESTS);
    let r = s.dd.a.call("dream.reject", about(TESTS, &read)).await;
    assert!(
        r.get("result").is_some(),
        "f, changed and changed back: {r}"
    );
    for bad in ["01234567".repeat(8), "f".repeat(64)] {
        let r = s.dd.a.call("dream.reject", about(ROOTP, &bad)).await;
        assert_eq!(r["error"]["data"]["reason"], "staleBase", "j: {r}");
    }
    wrong(&mut s.dd.a, "dream.reject", json!({ "id": ROOTP })).await;
    wrong(&mut s.dd.a, "dream.accept", json!({ "id": HOLD })).await;
    drop(b);
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t57_what_a_night_made_of_each() {
    let (mut s, run) = Story::full("t57").await;
    let read = async |s: &mut Story, node: &str| {
        let shown = ok(&mut s.dd.a, "dream.run", json!({ "run": run })).await;
        let mut all = shown["learnings"].as_array().expect("learnings").iter();
        let one = all.find(|one| one["id"] == node);
        one.unwrap_or_else(|| panic!("no {node}: {shown}")).clone()
    };
    for (node, outcome, reason, now) in [
        (NEW, "live", "none", "live"),
        (WAIT, "benched", "none", "benched"),
        (HOLD, "needsYou", "none", "benched"),
        (FADE, "deleted", "faded", "deleted"),
        (PTR, "hidden", "hidden", "benched"),
    ] {
        let one = read(&mut s, node).await;
        assert_eq!(
            (&one["outcome"], &one["now"]),
            (&json!(outcome), &json!(now)),
            "{one}"
        );
        assert!(
            [json!(reason), Value::Null].contains(&one["reason"]) || one.get("reason").is_none(),
            "{one}"
        );
        assert_eq!(one["held"], node == HOLD, "{one}");
        assert!(one.get("for").is_none_or(Value::is_null), "{one}");
        let has_text = one["now"] == "live" || one["now"] == "benched";
        for field in ["summary", "openWhen"] {
            assert_eq!(one.get(field).is_some(), has_text, "{field}: {one}");
        }
        let left = match node {
            WAIT | HOLD => Some(still_waits(&mut s, node).await),
            _ => None,
        };
        assert_eq!(one.get("daysLeft"), left.as_ref(), "{one}");
    }
    let new = read(&mut s, NEW).await;
    let mut texts: Vec<(&str, &str)> = Vec::new();
    for source in new["sources"].as_array().expect("sources") {
        texts.push((
            source["chat"].as_str().unwrap_or_default(),
            source["text"].as_str().unwrap_or_default(),
        ));
    }
    texts.sort_unstable();
    let mut want = [(CH1, "MARK-N1 use pnpm here"), (CH2, "MARK-N2 pnpm please")];
    want.sort_unstable();
    assert_eq!(texts, want);

    s.edit(NEW, "title", json!("pnpm only")).await;
    let one = read(&mut s, NEW).await;
    assert_eq!(one["title"], "pnpm only");
    assert!(one["body"].is_string());
    let params = json!({ "id": NEW, "base": s.live() });
    ok(&mut s.dd.a, "dream.reject", params).await;
    let one = read(&mut s, NEW).await;
    let shown = (&one["now"], &one["outcome"], &one["title"], one.get("body"));
    assert_eq!(
        shown,
        (
            &json!("rejected"),
            &json!("live"),
            &json!("pnpm only"),
            None
        ),
        "{one}"
    );
    s.plan(26, |deal| deal.promote("PA/cmmt0001", &wait_record()));
    s.night(26).await;
    let one = read(&mut s, WAIT).await;
    assert_eq!(
        (&one["now"], &one["outcome"]),
        (&json!("live"), &json!("benched"))
    );
    ok(
        &mut s.dd.a,
        "chat.delete",
        json!({ "chatId": CH2, "memories": [], "items": [] }),
    )
    .await;
    s.dd.settle().await;
    let shown = ok(&mut s.dd.a, "dream.run", json!({ "run": run })).await;
    for words in ["MARK-H1", "MARK-N2"] {
        assert!(!shown.to_string().contains(words), "{words}: {shown}");
    }
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t58_the_marks() {
    let mut setup = Setup::base();
    let seen = typed(CH3, 1, "go on 1").from(Source::Repo);
    let stale = NodeFile {
        code_refs: vec![code_ref(SEEDS)],
        ..memory("Seeds of B", Kind::ProjectPointer, &[seen])
    };
    setup.files.add("PB/bench/ptrb0001", stale);
    // Words said after a memory began to fade would rescue it.
    setup.changes.retain(|change| {
        let is_said = |key: &str| key.starts_with("source:fade0001:");
        !matches!(change, Change::Event { key, .. } if is_said(key))
    });
    let own = [
        bench_line(FADE, BenchState::Deletion, "2026-12-10"),
        bench_line("ptrb0001", BenchState::Stale, "2026-12-25"),
        score(OWN, 15_000),
        bench_line(OWN, BenchState::Deletion, "2026-12-01"),
    ];
    setup.changes.extend(own);
    for (node, tasks) in [(TESTS, 2), (KID, 1)] {
        for n in 0..tasks {
            let task = task_of(CH2, n);
            let event = Event::NotWorking {
                node: id(node),
                task: task.clone(),
            };
            setup.changes.push(Change::Event {
                key: format!("notWorking:{node}:{task}"),
                event,
            });
        }
    }
    let mut s = setup.on("t58", "25 21:45").await;
    s.plan(25, |deal| deal.hide("PA/ptrz0001"));
    s.night(25).await;
    let shown = ok(&mut s.dd.a, "dream.marks", json!({})).await;
    let set =
        |list: &Value| -> BTreeSet<String> { ids(list).into_iter().map(str::to_owned).collect() };
    let of =
        |all: &[&str]| -> BTreeSet<String> { all.iter().map(|one| (*one).to_owned()).collect() };
    assert_eq!(set(&shown["stale"]), of(&[PTR, "ptrb0001"]), "{shown}");
    let about = s.dd.a.call("dream.memory", json!({ "id": FADE })).await;
    let lines = ledger(s.dd.home()).into_iter();
    let lines: Vec<_> = lines
        .filter(|line| line.to_string().contains(FADE))
        .collect();
    assert_eq!(
        set(&shown["fading"]),
        of(&[FADE, OWN]),
        "{shown} {about} {lines:?}"
    );
    assert_eq!(set(&shown["notWorking"]), of(&[TESTS]), "{shown}");
    let only = ok(&mut s.dd.a, "dream.marks", json!({ "projectId": PA })).await;
    assert_eq!(set(&only["stale"]), of(&[PTR]));
    s.edit(TESTS, "body", json!("The user's words.\n")).await;
    s.edit(PTR, "body", json!("The user's words.\n")).await;
    let only = ok(&mut s.dd.a, "dream.marks", json!({ "projectId": PA })).await;
    assert_eq!(
        (set(&only["stale"]), set(&only["notWorking"])),
        (of(&[]), of(&[]))
    );
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t58_who_hears_of_a_change() {
    let (mut s, run) = Story::full("t58p").await;
    s.dd.to("26 12:00").await;
    let mut b = s.dd.c().await;
    let mut heard = 0;
    let mut log = Vec::new();
    let about = |s: &Story, node: &str| json!({ "id": node, "base": s.live() });
    let rows = [
        ("dream.noteSeen", json!({ "run": run }), 1),
        ("dream.noteSeen", json!({ "run": run }), 0),
        ("dream.notes", json!({ "limit": 9 }), 0),
        ("dream.items", json!({}), 0),
        ("dream.marks", json!({}), 0),
        ("dream.stop", json!({}), 0),
        ("dream.accept", about(&s, HOLD), 1),
        ("dream.accept", about(&s, HOLD), 0),
        ("dream.accept", about(&s, "zzzz9999"), 0),
        ("dream.reject", about(&s, HOLD), 1),
        ("dream.reject", about(&s, OWN), 0),
        ("dream.setSettings", json!({ "nightlyTokens": 90_000 }), 1),
        ("dream.setSettings", json!({ "nightlyTokens": -1 }), 0),
        ("dream.undoPreview", json!({}), 0),
        ("dream.consent", answer(false, &["gemini"], false), 1),
    ];
    for (method, params, more) in rows {
        s.dd.settle().await;
        let idle = pushes(&mut b).await;
        let r = s.dd.a.call(method, params).await;
        let at_once = pushes(&mut b).await;
        s.dd.settle().await;
        heard += more;
        let now = pushes(&mut b).await;
        let lines = ledger(s.dd.home()).into_iter();
        let applied = lines.filter(|line| line["event"]["kind"] == "dreamed");
        log.push(format!(
            "{method} at {}: {} applied; heard {idle} before, {at_once} with the answer, {now} settled; {r}",
            s.dd.fc.label(),
            applied.count(),
        ));
        assert_eq!(now, heard, "{log:#?}");
    }
    assert!(
        !ok(&mut b, "dream.items", json!({}))
            .await
            .to_string()
            .contains(HOLD)
    );
    s.undo().await;
    assert_eq!(pushes(&mut b).await, heard + 1, "undo");
    ok(
        &mut s.dd.a,
        "chat.delete",
        json!({ "chatId": CH1, "memories": [], "items": [] }),
    )
    .await;
    s.dd.settle().await;
    assert_eq!(pushes(&mut b).await, heard + 2, "the cleaning");
    drop(b);
    s.dd.stop().await;
}

/// T-D10a-62 a, and T-D8-28 a, d and e.
#[tokio::test(flavor = "multi_thread")]
async fn t62_whether_dreams_help() {
    let mut s = Story::new("t62").await;
    let empty = json!({ "windows": [], "compared": 0, "cut": 0, "filling": 0, "drops": null });
    assert_eq!(ok(&mut s.dd.a, "dream.report", json!({})).await, empty);
    s.plan(25, Deal::full);
    s.night(25).await;
    let before = s.snap();
    let first = ok(&mut s.dd.a, "dream.report", json!({})).await;
    assert_eq!(ok(&mut s.dd.a, "dream.report", json!({})).await, first);
    assert_eq!(s.snap(), before);
    set(&mut s.dd, json!({ "enabled": false })).await;
    assert_eq!(ok(&mut s.dd.a, "dream.report", json!({})).await, first, "e");
    for (line, why) in [
        ("not json\n", "damaged"),
        ("{\"v\":2,\"key\":\"x\"}\n", "newerFormat"),
    ] {
        let image = s.dd.image();
        let file = image.home.lab.home.join("dreams").join("ledger.jsonl");
        let text = std::fs::read_to_string(&file).expect("the ledger");
        let (head, tail) = text.split_once('\n').expect("two lines");
        std::fs::write(&file, format!("{head}\n{line}{tail}")).expect("a bad line");
        let _ = std::fs::remove_file(file.with_file_name("ledger.snapshot.json"));
        let mut dd = image.start(&next_start()).await;
        let no = refused(&mut dd.a, "dream.report", json!({})).await;
        assert_eq!(
            (&no["reason"], &no["why"]),
            (&json!("dreamStateUnavailable"), &json!(why))
        );
        dd.stop().await;
    }
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t63_starting_fresh() {
    for (text, why, other) in [
        ("{\"v\":1,", "damaged", "newerFormat"),
        ("{\"v\":2,\"items\":{}}", "newerFormat", "damaged"),
    ] {
        let (mut s, run) = Story::full("t63").await;
        let not_now = refused(&mut s.dd.a, "dream.startFresh", json!({ "seen": why })).await;
        assert_eq!(not_now["reason"], "notAllowed", "d");
        set(
            &mut s.dd,
            json!({ "nightlyTokens": 90_000, "keepAwake": true }),
        )
        .await;
        let image = s.dd.image();
        let root = image.home.lab.home.clone();
        let file = root
            .join("dreams")
            .join("candidates")
            .join(format!("{PA}.json"));
        std::fs::write(file, text).expect("damage");
        let mut s = s.starts_on(image).await;
        let known = settings(&mut s.dd.a).await;
        let own = |folder: &std::path::Path| -> Vec<(String, Vec<u8>)> {
            let all = crate::support::all_files(folder).into_iter();
            let mut all: Vec<_> = all
                .map(|(path, bytes)| {
                    (
                        path.strip_prefix(folder)
                            .expect("inside")
                            .display()
                            .to_string(),
                        bytes,
                    )
                })
                .collect();
            all.sort();
            all
        };
        let (old, live) = (own(&root.join("dreams")), s.live());
        let mut b = s.dd.c().await;
        let no = refused(&mut s.dd.a, "dream.startFresh", json!({ "seen": other })).await;
        assert_eq!(no["reason"], "notAllowed", "c");
        for bad in [
            json!({}),
            json!({ "seen": "guardFailed" }),
            json!({ "seen": "x" }),
        ] {
            wrong(&mut s.dd.a, "dream.startFresh", bad).await;
        }
        assert_eq!(own(&root.join("dreams")), old);
        assert_eq!(pushes(&mut b).await, 0);

        let seen = json!({ "seen": why });
        let one = s.dd.a.ask("dream.startFresh", seen.clone()).await;
        let two = b.ask("dream.startFresh", seen).await;
        let both = [s.dd.a.answer(one).await, b.answer(two).await];
        let done = both.iter().filter(|r| r["result"] == json!({})).count();
        assert_eq!(done, 1, "h: {both:?}");
        assert!(
            both.iter()
                .any(|r| r["error"]["data"]["reason"] == "notAllowed"),
            "{both:?}"
        );
        assert_eq!(pushes(&mut b).await, 1);
        let folders = std::fs::read_dir(&root).expect("the home").flatten();
        let aside: Vec<_> = folders
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("dreams.broken")
            })
            .collect();
        assert_eq!(aside.len(), 1);
        assert_eq!(own(&aside[0].path()), old, "byte for byte");
        assert_eq!(s.live(), live, "no commit");
        let notes = ok(&mut b, "dream.notes", json!({ "limit": 9 })).await;
        assert_eq!((&notes["notes"], &notes["left"]), (&json!([]), &json!(0)));
        assert_eq!(
            ok(&mut b, "dream.runs", json!({ "limit": 9 })).await["runs"],
            json!([])
        );
        assert_eq!(
            refused(&mut b, "dream.run", json!({ "run": run })).await["reason"],
            "unknownRun"
        );
        assert_eq!(s.preview().await, json!({ "none": "nothingToUndo" }));
        let after = settings(&mut b).await;
        for key in ["enabled", "nightlyTokens", "keepAwake", "agreed", "ask"] {
            assert_eq!(after[key], known[key], "{key}");
        }
        let tests = ok(&mut b, "dream.memory", json!({ "id": TESTS })).await;
        assert_eq!(
            (&tests["score"], &tests["history"]),
            (&Value::Null, &json!([]))
        );
        assert_eq!(s.dd.now().await, "capUsed");
        drop(b);
        s.night(26).await;
        s.dd.stop().await;
    }
}

/// T-D10a-49's run through every method: the log holds ids and counts only.
#[tokio::test(flavor = "multi_thread")]
async fn t49_the_logs() {
    let mut s = Story::full("t49").await.0;
    let run = s.newest();
    for (method, params) in methods(&s, &run) {
        let _ = s.dd.a.call(method, params).await;
    }
    s.dd.settle().await;
    let home = s.dd.home().to_path_buf();
    s.dd.drop_daemon().await;
    for (path, bytes) in crate::support::all_files(&home.join("daemon")) {
        let text = String::from_utf8_lossy(&bytes).into_owned();
        for words in [
            "MARK-",
            "Use pnpm",
            "Snapshot tests",
            "Short commit",
            "Accepted.",
        ] {
            assert!(!text.contains(words), "{}: {words}", path.display());
        }
    }
}

/// T-D10a-49 [S].
#[test]
fn t49_one_way_to_write_memory() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for folder in ["src/dreams", "../dream/src/view", "../dream/src/purge"] {
        files.extend(crate::support::all_files(&root.join(folder)));
    }
    assert!(files.len() > 8, "{}", files.len());
    for (path, bytes) in files {
        let text = String::from_utf8(bytes).expect("utf-8");
        for call in [".write_run(", "repo.write(", "std::fs::write"] {
            assert!(!text.contains(call), "{}: {call}", path.display());
        }
    }
    let types = root.join("../../app/src");
    let types = crate::support::all_files(&types).into_iter();
    let types: String = types
        .map(|(_, bytes)| String::from_utf8_lossy(&bytes).into_owned())
        .collect();
    assert!(!types.contains("dream.consentClosed"));
}

/// The id of the `n`th run that a test wrote itself, all before the real ones.
fn made(n: usize) -> String {
    format!("019f0000-{n:04x}-7000-8000-{n:012x}")
}

/// The files of a run, by name.
fn files_of(folder: &std::path::Path) -> Vec<(String, String)> {
    let files = std::fs::read_dir(folder).expect("the run").flatten();
    files
        .map(|file| {
            let text = std::fs::read_to_string(file.path()).expect("a file");
            (file.file_name().to_string_lossy().into_owned(), text)
        })
        .collect()
}

fn spent(n: usize, input: u64, output: u64) -> String {
    let key = format!("spend:{n}:done");
    let cost = input + output;
    json!({ "v": 1, "key": key, "chats": [], "cost": cost, "input": input, "output": output })
        .to_string()
        + "\n"
}

/// T-D10a-53 c, d, g, i, 230 runs and a run whose lines are trimmed, which T-D10a-57 opens.
#[tokio::test(flavor = "multi_thread")]
async fn t53_runs_of_every_kind() {
    const COUNT: usize = 228;
    let (s, run) = Story::full("t53k").await;
    let image = s.dd.image();
    let home = image.home.lab.home.clone();
    let folder = home.join("dreams").join("runs");
    let full = files_of(&folder.join(&run));
    let write = |n: usize, name: &str, text: &str| {
        let at = folder.join(made(n));
        std::fs::create_dir_all(&at).expect("a folder");
        std::fs::write(at.join(name), text).expect("a file");
    };
    let (old, cancelled, two_models) = (0, 1, 2);
    for n in 0..COUNT {
        if n == old || n == two_models {
            for (name, text) in &full {
                let mut text = text.replace(&run, &made(n));
                if n == old {
                    text = text.replace("2026-12-25T", "2026-09-10T");
                } else if name == "note.json" {
                    let mut note: Value = serde_json::from_str(&text).expect("a note");
                    note["cost"] = json!([
                        { "model": "gemini-4-hydrogen", "input": 5_000, "output": 300, "standard": 0 },
                        { "model": "gemini-helium", "input": 20_000, "output": 1_000, "standard": 1 },
                    ]);
                    text = note.to_string();
                }
                write(n, name, &text);
            }
            continue;
        }
        let why = if n == cancelled { "cancelled" } else { "empty" };
        let meta = json!({
            "v": 1, "run": made(n), "trigger": "schedule",
            "startedAt": "2026-12-20T16:30:00.000Z",
            "ended": { "at": "2026-12-20T16:40:00.000Z", "why": why },
        });
        write(n, "meta.json", &meta.to_string());
    }
    let lines = spent(1, 7_000, 1_000) + &spent(2, 3_500, 500);
    write(cancelled, "debates.jsonl", &lines);
    write(old, "debates.jsonl", &spent(1, 10, 10));
    let trial = home.join("dream-trial").join("runs").join(made(900));
    std::fs::create_dir_all(&trial).expect("a folder");
    let meta = json!({
        "v": 1, "run": made(900), "trigger": "schedule",
        "startedAt": "2026-12-20T16:30:00.000Z",
        "ended": { "at": "2026-12-20T16:40:00.000Z", "why": "empty" },
    });
    std::fs::write(trial.join("meta.json"), meta.to_string()).expect("a trial's run");
    let trials = |s: &Story| crate::support::all_files(&s.dd.home().join("dream-trial"));

    let mut s = s.starts_on(image).await;
    let before = trials(&s);
    let first = ok(&mut s.dd.a, "dream.runs", json!({ "limit": 500 })).await;
    let of = |shown: &Value| shown["runs"].as_array().expect("runs").clone();
    assert_eq!((of(&first).len(), &first["left"]), (200, &json!(30)));
    let last = of(&first)[199]["run"].clone();
    let rest = json!({ "limit": 500, "before": last });
    let rest = ok(&mut s.dd.a, "dream.runs", rest).await;
    assert_eq!((of(&rest).len(), &rest["left"]), (30, &json!(0)));
    let all: Vec<Value> = of(&first).into_iter().chain(of(&rest)).collect();
    let names: BTreeSet<&str> = all.iter().filter_map(|one| one["run"].as_str()).collect();
    assert_eq!(names.len(), 230, "none twice, none missing");
    assert!(!names.contains(&*made(900)), "i: a trial's isn't there");
    let of = |n: usize| {
        let own = all.iter().find(|one| one["run"] == made(n));
        own.expect("a run")
    };
    let brief = |n: usize| {
        let one = of(n);
        let of = |name: &str| one[name].clone();
        (of("end"), of("note"), of("input"), of("output"))
    };
    let row = |end: &str, note: bool, input: u64, output: u64| {
        (json!(end), json!(note), json!(input), json!(output))
    };
    assert_eq!(brief(3), row("empty", false, 0, 0), "c");
    assert_eq!(
        brief(cancelled),
        row("cancelled", false, 10_500, 1_500),
        "d"
    );
    assert_eq!(brief(two_models), row("applied", true, 25_000, 1_300), "g");
    for n in [3, cancelled] {
        let one = of(n);
        assert!(
            one.get("seen").is_none() && one.get("counts").is_none(),
            "{one}"
        );
    }
    assert_eq!(of(old)["end"], "applied");

    let params = json!({ "run": made(old) });
    let lines = s.dd.home().join("dreams").join("runs").join(made(old));
    let lines = lines.join("debates.jsonl");
    for is_trimmed in [false, true] {
        assert_eq!(!lines.exists(), is_trimmed);
        let shown = ok(&mut s.dd.a, "dream.run", params.clone()).await;
        assert_eq!(shown["trimmed"], true, "{shown}");
        let nothing = (&json!([]), &json!([]));
        assert_eq!((&shown["lines"], &shown["learnings"]), nothing, "{shown}");
        assert_eq!(ids(&shown["note"]["learned"]), [NEW], "{shown}");
        if !is_trimmed {
            s.night(26).await;
        }
    }
    let page = json!({ "limit": 9, "before": made(1) });
    let page = ok(&mut s.dd.a, "dream.runs", page).await;
    assert_eq!(page["runs"], json!([of(old)]), "still listed");
    assert_eq!(trials(&s), before);
    s.dd.stop().await;
}

/// T-D10a-57: what a debate said of four claims, and a memory on the bench that the user contradicted.
#[tokio::test(flavor = "multi_thread")]
async fn t57_what_was_debated() {
    const AGAINST: &str = "mrvx0001";
    let mut setup = Setup::base();
    let said = typed(CH2, 8, "go on 8");
    setup.files.add(
        &bench(AGAINST),
        convention("Contradicted one", std::slice::from_ref(&said)),
    );
    let file = setup.files.node(&bench(AGAINST));
    let claim = Claim::new(
        AGAINST,
        "convention",
        "What is contradicted.",
        std::slice::from_ref(&said),
    );
    setup.changes.extend([
        approved(AGAINST, &file),
        bench_line(AGAINST, BenchState::Probation, "2026-12-21"),
        said.line(AGAINST),
        claim.accepted("none").benched(false).put("PA"),
    ]);
    // The word of the verdict and its reason, the candidate's state, then the outcome and what it is now.
    let rows = [
        (
            "mrva0001",
            "notYet",
            "not_shown_lasting",
            "open",
            "notYet",
            "open",
        ),
        (
            "mrvb0001",
            "reject",
            "too_broad",
            "refused",
            "refused",
            "refused",
        ),
        (
            "mrvc0001",
            "failedCheck",
            "failedCheck",
            "refused",
            "refused",
            "refused",
        ),
        ("mrvd0001", "accept", "none", "open", "notYet", "open"),
    ];
    for (node, verdict, reason, state, ..) in rows {
        let debated = json!({
            "day": "2026-12-25", "verdict": verdict, "reason": reason, "evidence": [],
        });
        let claim = Claim::new(
            node,
            "convention",
            &format!("Claim {node}."),
            std::slice::from_ref(&said),
        );
        let claim = claim.with("state", json!(state)).with("debated", debated);
        setup.changes.push(claim.put("PA"));
    }
    let mut s = setup.on("t57d", "25 21:45").await;
    s.plan(25, |deal| {
        deal.full();
        deal.contradicted("PA/mrvx0001");
    });
    let run = s.night(25).await;
    let line = |key: String, fields: Value| {
        let mut line = json!({ "v": 1, "key": key, "chats": [CH2] });
        for (name, field) in fields.as_object().expect("fields") {
            line[name] = field.clone();
        }
        line.to_string() + "\n"
    };
    let mut lines = String::new();
    for (node, verdict, reason, ..) in rows {
        let memory = json!({
            "kind": "convention", "scope": "project", "title": format!("Title {node}"),
            "summary": "It.", "open_when": "always", "body": "It.",
        });
        let spoke = |role: &str| format!("d:{node}:00ff00ff:{role}:2");
        let kept = json!({ "memory": memory, "argument": format!("MODEL-FOR {node}") });
        lines += &line(spoke("advocate"), json!({ "kept": { "answer": kept } }));
        let kept = json!({ "argument": format!("MODEL-AGAINST {node}") });
        lines += &line(spoke("skeptic"), json!({ "kept": { "answer": kept } }));
        lines += &line(
            format!("v:{node}"),
            json!({ "verdict": verdict, "reason": reason }),
        );
    }
    let folder = s.dd.home().join("dreams").join("runs").join(&run);
    std::fs::write(folder.join("debates.jsonl"), lines).expect("a trace");

    let before = s.snap();
    let shown = ok(&mut s.dd.a, "dream.run", json!({ "run": run })).await;
    assert_eq!(s.snap(), before, "no file changes");
    let learnings = shown["learnings"].as_array().expect("learnings").clone();
    let of = |node: &str| -> Value {
        let own = learnings.iter().find(|one| one["id"] == node);
        own.unwrap_or_else(|| panic!("no {node}: {shown}")).clone()
    };
    for (node, _, reason, _, outcome, now) in rows {
        let one = of(node);
        let want = json!({ "outcome": outcome, "reason": reason, "now": now,
            "for": format!("MODEL-FOR {node}"), "against": format!("MODEL-AGAINST {node}"),
            "kind": "projectConvention", "scope": PA });
        for (name, value) in want.as_object().expect("fields") {
            assert_eq!(&one[name], value, "{name}: {one}");
        }
        let source = &one["sources"][0];
        assert_eq!(
            (&source["chat"], &source["text"]),
            (&json!(CH2), &json!("go on 8"))
        );
    }
    let one = of(AGAINST);
    assert_eq!(
        (&one["outcome"], &one["reason"], &one["now"]),
        (&json!("dropped"), &json!("contradicted"), &json!("deleted")),
        "{one}"
    );
    for node in [FADE, PTR, AGAINST] {
        let one = of(node);
        assert!(
            one.get("for").is_none() && one.get("against").is_none(),
            "{one}"
        );
    }

    let params = json!({ "chatId": CH2, "memories": [], "items": [] });
    ok(&mut s.dd.a, "chat.delete", params).await;
    s.dd.settle().await;
    let shown = ok(&mut s.dd.a, "dream.run", json!({ "run": run })).await;
    assert!(!shown.to_string().contains("MODEL-"), "{shown}");

    let unknown = made(1);
    let why = refused(&mut s.dd.a, "dream.run", json!({ "run": unknown })).await;
    assert_eq!(why["reason"], "unknownRun");
    s.dd.script.hold("labels");
    s.dd.to("26 21:59").await;
    s.dd.fc.advance(std::time::Duration::from_mins(20));
    until("the night's run", || s.dd.script.is_held()).await;
    let open = s.newest();
    assert_ne!(open, run);
    let why = refused(&mut s.dd.a, "dream.run", json!({ "run": open })).await;
    assert_eq!(why["reason"], "unknownRun", "an open one");
    s.dd.script.release();
    s.dd.settle().await;
    ok(&mut s.dd.a, "dream.run", json!({ "run": open })).await;
    s.dd.stop().await;
}

/// T-D10a-57's long list.
#[tokio::test(flavor = "multi_thread")]
async fn t57_two_hundred_and_thirty() {
    let mut setup = Setup::base();
    let nodes: Vec<String> = (0..230).map(|n| format!("mrvv{n:04}")).collect();
    let said = typed(CH2, 8, "go on 8");
    for node in &nodes {
        let claim = Claim::new(
            node,
            "convention",
            &format!("Claim {node}."),
            std::slice::from_ref(&said),
        );
        setup.changes.push(claim.put("PA"));
    }
    let mut s = setup.on("t57b", "25 21:45").await;
    let run = s.night(25).await;
    let line = |node: &String| {
        let line = json!({ "v": 1, "key": format!("v:{node}"), "chats": [CH2],
            "verdict": "notYet", "reason": "not_shown_lasting" });
        line.to_string() + "\n"
    };
    let lines: Vec<String> = nodes.iter().map(line).collect();
    let folder = s.dd.home().join("dreams").join("runs").join(&run);
    std::fs::write(folder.join("debates.jsonl"), lines.concat()).expect("a trace");
    let shown = ok(&mut s.dd.a, "dream.run", json!({ "run": run })).await;
    let own: BTreeSet<&str> = ids(&shown["learnings"]).into_iter().collect();
    assert_eq!((own.len(), &shown["left"]), (200, &json!(30)));
    s.dd.stop().await;
}
