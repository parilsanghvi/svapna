//! Cuts, faults and a dream at work around a reject and an undo, and the first moments after a start (T-D10a-17, 27, 28, 35, 36, 45, 50, 51, 64, 66 and 74).

use std::time::Duration;

use serde_json::{Value, json};
use svapna_dream::{BenchState, Change, Event};
use svapna_memory::{DeleteReason, Kind, NodeFile, Source};

use crate::build::{Files, code_ref, opens};
use crate::cast::*;
use crate::home::{CH1, CH2, CH3};
use crate::n::*;
use crate::nodes::{PA, PB, id};
use crate::support::canary_key;
use crate::w::{Dd, lock, until};
use crate::x::*;

fn about(s: &Story, node: &str) -> Value {
    json!({ "id": node, "base": s.live() })
}

fn delete(chat: &str, memories: &[&str]) -> Value {
    json!({ "chatId": chat, "memories": memories, "items": [] })
}

/// The answer to each call in a state that lets it do nothing, and that nothing changed.
async fn none_works(s: &mut Story, calls: &[(&str, Value)], word: &str) {
    for (method, params) in calls {
        let before = s.snap();
        let no = refused(&mut s.dd.a, method, params.clone()).await;
        assert_eq!(no["reason"], word, "{method}");
        assert_eq!(s.snap(), before, "{method}");
    }
}

/// FULLNIGHT with a claim, and then a night whose rest can't be written.
async fn in_doubt() -> Story {
    let mut setup = Setup::base();
    let claim = Claim::new(
        "cand0001",
        "convention",
        "A claim.",
        &[typed(CH1, 2, "go on 2")],
    );
    setup.changes.push(claim.put("PA"));
    let mut s = setup.on("t17", "25 21:45").await;
    s.plan(25, Deal::full);
    s.night(25).await;
    s.plan(26, |deal| deal.promote("PA/cmmt0001", &wait_record()));
    let seam = s.dd.seam.clone();
    s.dd.seam.on("memory RefMoved", move || {
        seam.refuse("append ledger.jsonl");
    });
    s.dd.to("26 22:15").await;
    assert!(s.text(&live(WAIT)).is_some(), "the commit was made");
    s
}

const READS: [&str; 7] = [
    "dream.notes",
    "dream.items",
    "dream.runs",
    "dream.memory",
    "dream.marks",
    "dream.undoPreview",
    "dream.run",
];

fn params_of(method: &str, run: &str) -> Value {
    match method {
        "dream.notes" | "dream.runs" => json!({ "limit": 9 }),
        "dream.memory" => json!({ "id": TESTS }),
        "dream.run" => json!({ "run": run }),
        _ => json!({}),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn t17_a_run_in_doubt() {
    let mut s = in_doubt().await;
    let run = s.newest();
    for method in &READS[..6] {
        ok(&mut s.dd.a, method, params_of(method, &run)).await;
    }
    ok(&mut s.dd.a, "dream.report", json!({})).await;
    let no = refused(&mut s.dd.a, "dream.run", json!({ "run": run })).await;
    assert_eq!(no["reason"], "unknownRun");
    let calls = [
        ("dream.accept", about(&s, HOLD)),
        ("dream.reject", about(&s, "cand0001")),
        ("dream.dropRejection", json!({ "id": "cand0001" })),
        ("dream.reject", about(&s, TESTS)),
        ("dream.undo", json!({ "run": run, "base": s.live() })),
    ];
    none_works(&mut s, &calls, "dreamStateBusy").await;
    let calls = [("dream.startFresh", json!({ "seen": "damaged" }))];
    none_works(&mut s, &calls, "notAllowed").await;
    assert_eq!(ok(&mut s.dd.a, "dream.stop", json!({})).await, json!({}));
    set(&mut s.dd, json!({ "nightlyTokens": 90_000 })).await;
    assert_eq!(
        ok(&mut s.dd.a, "chat.delete", delete(CH3, &[])).await["deleted"],
        true
    );
    assert!(
        !s.dd
            .home()
            .join("chats")
            .join(CH3)
            .join("messages.jsonl")
            .exists()
    );

    s.dd.seam.calm();
    let mut s = s.restart().await;
    s.dd.settle().await;
    let params = about(&s, "cand0001");
    assert_eq!(
        ok(&mut s.dd.a, "dream.reject", params).await,
        json!({ "ids": ["cand0001"] })
    );
    let params = about(&s, HOLD);
    ok(&mut s.dd.a, "dream.accept", params).await;
    let shown = s.undo().await;
    assert!(ids(&shown["goes"]).contains(&WAIT), "{shown}");
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t17_damaged_and_newer() {
    for (text, why) in [
        ("{\"v\":1,", "damaged"),
        ("{\"v\":2,\"items\":{}}", "newerFormat"),
    ] {
        let (s, run) = Story::full("t17d").await;
        let image = s.dd.image();
        let file = image
            .home
            .lab
            .home
            .join("dreams")
            .join("candidates")
            .join(format!("{PA}.json"));
        std::fs::write(file, text).expect("damage");
        let mut s = s.starts_on(image).await;
        let mut calls: Vec<(&str, Value)> = READS
            .iter()
            .map(|method| (*method, params_of(method, &run)))
            .collect();
        calls.extend([
            ("dream.noteSeen", json!({ "run": run })),
            ("dream.accept", about(&s, HOLD)),
            ("dream.reject", about(&s, TESTS)),
            ("dream.dropRejection", json!({ "id": NEW })),
            ("dream.undo", json!({ "run": run, "base": s.live() })),
            ("chat.deletePreview", json!({ "chatId": CH1 })),
        ]);
        none_works(&mut s, &calls, "dreamStateUnavailable").await;
        let no = refused(&mut s.dd.a, "dream.notes", json!({ "limit": 9 })).await;
        assert_eq!(no["why"], why);
        ok(&mut s.dd.a, "dream.report", json!({})).await;
        settings(&mut s.dd.a).await;
        ok(
            &mut s.dd.a,
            "dream.consent",
            answer(true, &["gemini"], false),
        )
        .await;
        assert_eq!(
            ok(&mut s.dd.a, "chat.delete", delete(CH1, &[])).await["deleted"],
            true
        );
        s.dd.stop().await;
    }
}

/// The last column: a night that is held in one of its steps.
#[tokio::test(flavor = "multi_thread")]
async fn t17_a_dream_runs() {
    let mut setup = Setup::base();
    for (n, claim) in ["cand0001", "cand0002"].into_iter().enumerate() {
        let said = [typed(CH2, 2 + n as u64, "go on")];
        let claim = Claim::new(claim, "convention", "A claim.", &said);
        setup.changes.push(claim.put("PA"));
    }
    let mut s = setup.on("t17w", "25 21:45").await;
    s.plan(25, Deal::full);
    let run = s.night(25).await;
    let params = about(&s, "cand0002");
    ok(&mut s.dd.a, "dream.reject", params).await;
    s.dd.to("26 21:50").await;
    s.plan(26, |deal| deal.score(TESTS, -500));
    s.dd.script.hold("debate");
    s.dd.fc.advance(Duration::from_mins(11));
    until("the step", || s.dd.script.is_held()).await;
    for method in READS.into_iter().chain(["dream.report", "dream.settings"]) {
        ok(&mut s.dd.a, method, params_of(method, &run)).await;
    }
    ok(&mut s.dd.a, "dream.noteSeen", json!({ "run": run })).await;
    let before = s.snap();
    let fresh = json!({ "seen": "damaged" });
    let no = refused(&mut s.dd.a, "dream.startFresh", fresh).await;
    assert_eq!(no["reason"], "notAllowed");
    assert_eq!(s.snap(), before);
    for (method, node) in [
        ("dream.accept", HOLD),
        ("dream.reject", "cand0001"),
        ("dream.reject", TESTS),
    ] {
        let params = about(&s, node);
        ok(&mut s.dd.a, method, params).await;
    }
    let params = json!({ "id": "cand0002" });
    ok(&mut s.dd.a, "dream.dropRejection", params).await;
    set(&mut s.dd, json!({ "nightlyTokens": 90_000 })).await;
    let yes = answer(true, &["gemini"], false);
    ok(&mut s.dd.a, "dream.consent", yes).await;
    let done = ok(&mut s.dd.a, "chat.delete", delete(CH3, &[])).await;
    assert_eq!(done["deleted"], true);
    let undone = s.undo().await;
    assert_eq!(undone["run"], json!(run));
    s.dd.script.release();
    s.dd.to("26 23:30").await;
    assert!(s.dd.runs().iter().all(|run| !run["ended"].is_null()));
    assert_eq!(s.reason(TESTS), "reason = [\"userRejected\"]");
    assert_eq!(s.reason(NEW), "reason = [\"undone\"]");
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t17_memory_on_hold() {
    let (mut s, run) = with_candidates("t17h").await;
    s.preview().await;
    let base = s.live();
    let held = s.held().await;
    for method in READS {
        ok(&mut s.dd.a, method, params_of(method, &run)).await;
    }
    ok(&mut s.dd.a, "dream.noteSeen", json!({ "run": run })).await;
    ok(
        &mut s.dd.a,
        "dream.accept",
        json!({ "id": HOLD, "base": base }),
    )
    .await;
    judges_candidates(&mut s, &base).await;
    let before = s.snap();
    for (method, params) in [
        ("dream.reject", json!({ "id": TESTS, "base": base })),
        ("dream.undo", json!({ "run": run, "base": base })),
    ] {
        let r = s.dd.a.call(method, params).await;
        assert_eq!(r["error"]["data"]["reason"], "held", "{method}: {r}");
        assert_eq!(s.snap(), before, "{method}");
    }
    s.dd.accept(held).await;
    let params = about(&s, TESTS);
    ok(&mut s.dd.a, "dream.reject", params).await;
    s.dd.stop().await;
}

/// The cuts of a commit of the user's, and whether it happened by then.
const CUTS: [(&str, bool); 9] = [
    ("memory BlobsStored", false),
    ("memory CommitBuilt", false),
    // W4.11: the next start finishes the commit.
    ("memory PendingRecorded", true),
    ("memory RefMoved", true),
    ("memory LastRecorded", true),
    ("append ledger.jsonl", true),
    ("appended ledger.jsonl", true),
    ("placed candidates/PA.json", true),
    ("deleted pending/PA.json", true),
];

/// What may not be in a new task once the commit was made.
fn shows_none(opening: &str, row: &str) {
    for words in ["MARK-W1", "Short commit messages"] {
        assert!(!opening.contains(words), "{row}: {opening}");
    }
}

/// The ids that are new in each home, each with the name that all homes give it.
fn new_names(s: &Story, files: &Files) -> Vec<(String, String)> {
    let mut names = Vec::new();
    for (n, run) in s.dd.runs().iter().enumerate() {
        let id = run["run"].as_str().expect("an id");
        names.push((id.to_owned(), format!("run{n}")));
    }
    for (path, bytes) in &files.0 {
        let file = String::from_utf8_lossy(bytes);
        let is_new_index = file.contains("kind = \"index\"") && file.contains("dreamLogic");
        let id = path.id().as_str().to_owned();
        if is_new_index && ![IDX, PIDX].contains(&id.as_str()) {
            let title = file.lines().find(|line| line.starts_with("title"));
            names.push((id, title.expect("a title").to_owned()));
        }
    }
    names
}

/// Everything a cut may not change: memory without its times, and the ledger's keys.
fn end_of(s: &Story) -> (Vec<String>, Vec<String>, Vec<String>) {
    let without_times = |text: String| -> String {
        let lines = text
            .lines()
            .filter(|line| !line.starts_with("deleted") && !line.starts_with("updated"));
        lines.map(|line| format!("{line}\n")).collect()
    };
    let files = s.files();
    let names = new_names(s, &files);
    let with_names = |text: &str| {
        let text = text.to_owned();
        let names = names.iter();
        names.fold(text, |text, (id, name)| text.replace(id, name))
    };
    let files = files.0.into_iter().map(|(path, bytes)| {
        let text = String::from_utf8(bytes).expect("utf-8");
        with_names(&format!("{}\n{}", path.as_str(), without_times(text)))
    });
    let mut files: Vec<String> = files.collect();
    files.sort();
    let lines = ledger(s.dd.home()).into_iter();
    let mut keys: Vec<String> = lines
        .map(|line| with_names(line["key"].as_str().expect("a key")))
        .collect();
    keys.sort();
    let mut items = Vec::new();
    for store in ["candidates", "pending"] {
        items.extend(
            s.items(store)
                .into_iter()
                .map(|(id, item)| with_names(&format!("{store} {id} {item}"))),
        );
    }
    (files, keys, items)
}

#[tokio::test(flavor = "multi_thread")]
async fn t27_a_cut_in_a_reject() {
    let ready = Story::full("t27").await.0;
    let mut whole = None;
    for (point, happened) in std::iter::once(("none", true)).chain(CUTS) {
        let mut s = ready.twin().await;
        let before = end_of(&s);
        let commits = s.commits();
        let params = about(&s, WAIT);
        if point == "none" {
            ok(&mut s.dd.a, "dream.reject", params).await;
        } else {
            let gate = s.dd.seam.gate(point);
            let asked = s.dd.a.ask("dream.reject", params).await;
            tokio::task::block_in_place(|| gate.wait());
            let image = s.dd.image();
            gate.open();
            result(s.dd.a.answer(asked).await);
            s = s.starts_on(image).await;
        }
        let opening = s.opening().await;
        if happened {
            shows_none(&opening, point);
        } else {
            assert_eq!(s.waiting().await, [ITEM], "{point}");
        }
        s.dd.settle().await;
        let end = end_of(&s);
        assert_eq!(s.commits(), commits + usize::from(happened), "{point}");
        if happened {
            let mut keys = end.1.clone();
            keys.dedup();
            assert_eq!(keys, end.1, "{point}: each key on one line");
            assert_eq!(&end, whole.get_or_insert_with(|| end.clone()), "{point}");
        } else {
            assert_eq!(end, before, "{point}");
        }
        if happened {
            assert_eq!(s.waiting().await, [""; 0], "{point}");
        }
        let after = s.snap();
        let s = s.restart().await;
        s.dd.settle().await;
        assert_eq!(s.snap(), after, "{point}: another start changes no byte");
        s.dd.stop().await;
    }
    ready.dd.stop().await;
}

/// T-D10a-27's second part.
#[tokio::test(flavor = "multi_thread")]
async fn t27_a_locked_waiting_list() {
    let mut s = Story::full("t27b").await.0;
    let file =
        s.dd.home()
            .join("dreams")
            .join("pending")
            .join(format!("{PA}.json"));
    let held = lock(&file);
    let params = about(&s, WAIT);
    let done = ok(&mut s.dd.a, "dream.reject", params).await;
    assert_eq!(done["commit"], json!(s.live()));
    shows_none(&s.opening().await, "while it is locked");
    drop(held);
    shows_none(&s.opening().await, "after it");
    s.night(26).await;
    assert!(s.items("pending").is_empty());
    assert_eq!(s.events("pendingLeft").len(), 1);
    s.dd.stop().await;
}

/// T-D10a-36's cuts.
#[tokio::test(flavor = "multi_thread")]
async fn t36_a_cut_in_an_undo() {
    let mut ready = Story::full("t36").await.0;
    ready.plan(26, |deal| {
        deal.learn("PA/tests001", &[typed(CH2, 8, "go on 8")]);
        deal.score(TESTS, -500);
    });
    ready.night(26).await;
    ready.dd.to("27 08:00").await;
    let mut whole = None;
    for (point, happened) in std::iter::once(("none", true)).chain(CUTS) {
        // The undo takes the last candidate of the project, and its file goes.
        let point = match point {
            "placed candidates/PA.json" => "deleted candidates/PA.json",
            point => point,
        };
        let mut s = ready.twin().await;
        let commits = s.commits();
        if point == "none" {
            s.undo().await;
        } else {
            let shown = s.preview().await;
            let gate = s.dd.seam.gate(point);
            let params = json!({ "run": shown["run"], "base": shown["base"] });
            let asked = s.dd.a.ask("dream.undo", params).await;
            let since = std::time::Instant::now();
            while !gate.reached() {
                if since.elapsed() > Duration::from_secs(30) {
                    gate.open();
                    let r = s.dd.a.answer(asked).await;
                    panic!("{point} never came: {r} {:?}", s.found("MARK-W1"));
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let image = s.dd.image();
            gate.open();
            result(s.dd.a.answer(asked).await);
            s = s.starts_on(image).await;
        }
        let opening = s.opening().await;
        if happened {
            shows_none(&opening, point);
        }
        s.dd.settle().await;
        assert_eq!(s.commits(), commits + usize::from(happened), "{point}");
        if !happened {
            assert!(s.text(&live(NEW)).is_some(), "{point}");
            s.undo().await;
        }
        let end = end_of(&s);
        let mut keys = end.1.clone();
        keys.dedup();
        assert_eq!(keys, end.1, "{point}: each key on one line");
        assert_eq!(&end, whole.get_or_insert_with(|| end.clone()), "{point}");
        for words in ["MARK-W1", "Accepted."] {
            let mut places = s.found(words);
            places.retain(|place| {
                place.starts_with("live")
                    || place.starts_with("dreams/candidates")
                    || place.starts_with("dreams/pending")
            });
            assert_eq!(places, [""; 0], "{point}: {words}");
        }
        s.night(27).await;
        assert!(s.text(&live(NEW)).is_none(), "{point}: after a night");
        s.dd.stop().await;
    }
    ready.dd.stop().await;
}

/// T-D10a-28 and 35: a night at a gate while the user rejects or undoes.
#[tokio::test(flavor = "multi_thread")]
async fn t28_t35_while_a_dream_commits() {
    for (point, what) in [
        ("placed runs/R/result.json", "reject"),
        ("memory CommitBuilt", "reject"),
        ("memory RefMoved", "reject"),
        ("placed runs/R/result.json", "undo"),
        ("memory RefMoved", "undo"),
    ] {
        let (mut s, run) = Story::full("t28").await;
        s.plan(26, |deal| {
            deal.promote("PA/cmmt0001", &wait_record());
            deal.learn("PA/tests001", &[typed(CH2, 8, "go on 8")]);
        });
        let shown = s.preview().await;
        s.dd.to("26 21:59").await;
        let gate = s.dd.seam.gate(point);
        s.dd.fc.advance(Duration::from_mins(20));
        tokio::task::block_in_place(|| gate.wait());
        let (method, params) = match what {
            "reject" => ("dream.reject", json!({ "id": NEW, "base": shown["base"] })),
            _ => ("dream.undo", json!({ "run": run, "base": shown["base"] })),
        };
        let asked = s.dd.a.ask(method, params).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        gate.open();
        let r = s.dd.a.answer(asked).await;
        s.dd.settle().await;
        s.dd.to("26 23:30").await;
        assert_ne!(
            r["error"]["data"]["reason"], "dreamStateBusy",
            "{point} {what}: {r}"
        );
        if what == "reject" {
            assert!(r.get("result").is_some(), "{point}: {r}");
            assert_eq!(s.reason(NEW), "reason = [\"userRejected\"]", "{point}");
            assert!(
                s.text(&live(WAIT)).is_some(),
                "{point}: the rest of the night is there"
            );
        } else if r.get("result").is_some() {
            assert!(
                s.text(&live(NEW)).is_none() && s.text(&live(WAIT)).is_none(),
                "{point}"
            );
            assert!(s.text(&bench(WAIT)).is_none(), "{point}");
        } else {
            assert_eq!(r["error"]["data"]["reason"], "notNewest", "{point}: {r}");
            assert!(
                s.text(&live(NEW)).is_some() && s.text(&live(WAIT)).is_some(),
                "{point}"
            );
        }
        s.dd.stop().await;
    }
}

/// T-D10a-45: a reject, the chat's delete and the undo, in both orders.
#[tokio::test(flavor = "multi_thread")]
async fn t45_reject_delete_undo() {
    for (row, undo_first) in [
        ("as told", false),
        ("the undo first", true),
        ("a second source", false),
    ] {
        let mut setup = Setup::base();
        let mut fade = setup.files.node(&live(FADE));
        let mut said = vec![typed(CH1, 4, "MARK-F9 short branch names")];
        if row == "a second source" {
            said.push(fade_said());
        }
        fade.evidence = said.iter().map(Said::evidence).collect();
        setup.files.add(&live(FADE), fade);
        setup.changes.retain(|change| !matches!(change, Change::Event { key, .. } if key.starts_with(&format!("source:{FADE}"))));
        setup.changes.extend(said.iter().map(|one| one.line(FADE)));
        let claim = Claim::new(
            "cand0001",
            "convention",
            "MARK-R1 a claim.",
            &[typed(CH1, 5, "go on 5")],
        );
        setup.changes.push(claim.put("PA"));
        let mut s = setup.on("t45", "25 21:45").await;
        let mine = typed(CH1, 6, "MARK-W9 short commits");
        s.plan(25, |deal| {
            deal.promote("PA/pnpm0001", &new_record());
            deal.delete("PA/fade0001", DeleteReason::Faded);
            let file = preference("Short commit messages", std::slice::from_ref(&mine));
            let record = Claim::new(
                WAIT,
                "preference",
                "Keep them short.",
                std::slice::from_ref(&mine),
            );
            deal.bench(
                "PA/cmmt0001",
                file,
                &record.benched(false),
                std::slice::from_ref(&mine),
                3,
            );
        });
        s.night(25).await;
        s.dd.to("26 08:00").await;
        let params = about(&s, "cand0001");
        ok(&mut s.dd.a, "dream.reject", params).await;
        if undo_first {
            s.undo().await;
            let shown = ok(&mut s.dd.a, "chat.deletePreview", json!({ "chatId": CH1 })).await;
            assert!(ids(&shown["memories"]).contains(&FADE), "{shown}");
        }
        ok(&mut s.dd.a, "chat.delete", delete(CH1, &[])).await;
        s.dd.settle().await;
        if !undo_first {
            assert_eq!(s.reason(WAIT), "reason = [\"dropped\"]", "{row}");
            let shown = s.undo().await;
            let stays = shown["stays"].as_array().expect("stays");
            let why = |node: &str| {
                stays
                    .iter()
                    .find(|one| one["id"] == node)
                    .map(|one| one["why"].clone())
            };
            assert_eq!(why(WAIT), Some(json!("gone")), "{row}: {shown}");
            assert_eq!(s.reason(WAIT), "reason = [\"dropped\"]", "{row}");
            if row == "as told" {
                assert_eq!(why(FADE), Some(json!("evidenceGone")), "{shown}");
                assert!(s.text(&live(FADE)).is_none());
            } else {
                let file = s.files().node(&live(FADE));
                assert_eq!(file.evidence, [fade_said().evidence()], "{row}");
            }
        }
        assert_eq!(s.reason(NEW), "reason = [\"undone\"]", "{row}");
        s.night(26).await;
        for words in ["MARK-W9", "MARK-N1"] {
            assert_eq!(s.found(words), [""; 0], "{row}: {words}");
        }
        assert_eq!(
            s.found("MARK-R1"),
            [format!("dreams/candidates/{PA}.json")],
            "{row}"
        );
        s.dd.stop().await;
    }
}

/// T-D10a-64: a commit whose rest never followed, and then a fresh start.
#[tokio::test(flavor = "multi_thread")]
async fn t64_nothing_from_before_a_fresh_start() {
    for row in ["reject", "undo", "chat"] {
        let mut s = Story::full("t64").await.0;
        let (method, params) = match row {
            "reject" => ("dream.reject", about(&s, WAIT)),
            "undo" => {
                let shown = s.preview().await;
                (
                    "dream.undo",
                    json!({ "run": shown["run"], "base": shown["base"] }),
                )
            }
            _ => ("chat.delete", delete(CH2, &[TESTS])),
        };
        let gate = s.dd.seam.gate("memory LastRecorded");
        let asked = s.dd.a.ask(method, params).await;
        tokio::task::block_in_place(|| gate.wait());
        let image = s.dd.image();
        gate.open();
        s.dd.a.answer(asked).await;
        s.dd.settle().await;
        let dreams = image.home.lab.home.join("dreams");
        let text = std::fs::read_to_string(dreams.join("ledger.jsonl")).expect("the ledger");
        std::fs::write(dreams.join("ledger.jsonl"), format!("not json\n{text}")).expect("damage");
        let _ = std::fs::remove_file(dreams.join("ledger.snapshot.json"));
        let mut s = s.starts_on(image).await;
        let commits = s.commits();
        ok(
            &mut s.dd.a,
            "dream.startFresh",
            json!({ "seen": "damaged" }),
        )
        .await;
        shows_none(&s.opening().await, row);
        s.dd.settle().await;
        assert_eq!(s.commits(), commits, "{row}: no second commit");
        s.night(26).await;
        let s = s.restart().await;
        s.dd.settle().await;
        for kind in ["undone", "pendingLeft"] {
            assert_eq!(s.events(kind), [Value::Null; 0], "{row}: {kind}");
        }
        assert!(
            ledger(s.dd.home())
                .iter()
                .all(|line| !line["key"].as_str().expect("a key").contains(":undo:")),
            "{row}"
        );
        let (node, reason) = match row {
            "reject" => (WAIT, "userRejected"),
            "undo" => (NEW, "undone"),
            _ => (TESTS, "userDeleted"),
        };
        assert_eq!(s.reason(node), format!("reason = [\"{reason}\"]"), "{row}");
        s.dd.stop().await;
    }
}

/// T-D10a-66: the hashes alone tell what rests on a chat.
#[tokio::test(flavor = "multi_thread")]
async fn t66_the_dialog_after_a_fresh_start() {
    let one = |n| typed(CH1, n, "go on");
    let two = |n| typed(CH2, n, "go on");
    let rows: [(&str, Vec<Said>, bool); 5] = [
        ("mraa0001", vec![one(2)], true),
        ("mrbb0001", vec![one(2), two(5)], true),
        (
            "mrcc0001",
            vec![typed(CH1, 3, "The tests failed.").from(Source::HarnessFact)],
            true,
        ),
        (
            "mrdd0001",
            vec![one(4).from(Source::UserReply), two(6)],
            true,
        ),
        ("mree0001", vec![two(8)], false),
    ];
    let mut setup = Setup::base();
    for (node, said, _) in &rows {
        let title = format!("Row {node}");
        let is_fact = said[0].source == Source::HarnessFact;
        let (file, parent) = if is_fact {
            (memory(&title, Kind::AiFailure, said), "PA/root".to_owned())
        } else {
            (convention(&title, said), live(IDX))
        };
        setup.files.add(&live(node), file);
        setup.files.join(&parent, opens([*node]));
        setup.changes.extend(said.iter().map(|one| one.line(node)));
    }
    let pushed = "mrjj0001";
    let newer: Vec<Said> = (4..=8).map(two).collect();
    setup
        .files
        .add(&live(pushed), convention("Pushed out", &newer));
    setup.files.join(&live(IDX), opens([pushed]));
    setup.changes.push(one(9).line(pushed));
    let mut s = setup.on("t66", "26 08:00").await;
    let listed = async |s: &mut Story| -> Vec<String> {
        let shown = ok(&mut s.dd.a, "chat.deletePreview", json!({ "chatId": CH1 })).await;
        let mut all: Vec<String> = ids(&shown["memories"])
            .into_iter()
            .map(str::to_owned)
            .collect();
        all.sort();
        all
    };
    let mut want: Vec<String> = rows
        .iter()
        .filter(|row| row.2)
        .map(|row| row.0.to_owned())
        .collect();
    let mut with_old = want.clone();
    with_old.push(pushed.to_owned());
    assert_eq!(listed(&mut s).await, with_old, "the control");
    let image = s.dd.image();
    let file = image
        .home
        .lab
        .home
        .join("dreams")
        .join("candidates")
        .join(format!("{PA}.json"));
    std::fs::write(file, "{\"v\":1,").expect("damage");
    let mut s = s.starts_on(image).await;
    ok(
        &mut s.dd.a,
        "dream.startFresh",
        json!({ "seen": "damaged" }),
    )
    .await;
    want.sort();
    assert_eq!(listed(&mut s).await, want);
    let kept: Vec<Option<String>> = rows[1..].iter().map(|row| s.text(&live(row.0))).collect();
    ok(&mut s.dd.a, "chat.delete", delete(CH1, &["mraa0001"])).await;
    s.dd.settle().await;
    assert_eq!(s.reason("mraa0001"), "reason = [\"userDeleted\"]");
    let after: Vec<Option<String>> = rows[1..].iter().map(|row| s.text(&live(row.0))).collect();
    assert_eq!(after, kept);
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t74_not_only_memory_changes() {
    for (row, word) in [("a", ""), ("b", "evidenceGone"), ("d", "secret"), ("e", "")] {
        let value = canary_key();
        let mut setup = Setup::base();
        let said = [typed(CH1, 4, "go on 4"), fade_said()];
        let fade = setup.files.node(&live(FADE));
        let fade = NodeFile {
            evidence: said.iter().map(Said::evidence).collect(),
            body: format!("Short names, never {value}.\n"),
            ..fade
        };
        setup.files.add(&live(FADE), fade);
        setup.changes.push(said[0].line(FADE));
        let mut s = setup.on("t74", "25 21:45").await;
        s.plan(25, |deal| deal.delete("PA/fade0001", DeleteReason::Faded));
        s.night(25).await;
        s.dd.to("26 08:00").await;
        let shown = s.preview().await;
        assert_eq!(ids(&shown["back"]), [FADE], "{row}: {shown}");
        match row {
            "b" => {
                for chat in [CH1, CH2] {
                    ok(&mut s.dd.a, "chat.delete", delete(chat, &[])).await;
                }
                s.dd.settle().await;
            }
            "d" => {
                let stored = json!({ "provider": "gemini", "key": value });
                ok(&mut s.dd.a, "provider.setKey", stored).await;
            }
            "e" => {
                let empty = s.dd.chat().await;
                ok(&mut s.dd.a, "chat.delete", json!({ "chatId": empty })).await;
                s.dd.settle().await;
            }
            _ => {}
        }
        let before = s.snap();
        let params = json!({ "run": shown["run"], "base": shown["base"] });
        let r = s.dd.a.call("dream.undo", params).await;
        if word.is_empty() {
            assert!(r.get("result").is_some(), "{row}: {r}");
            assert!(s.text(&live(FADE)).is_some(), "{row}");
        } else {
            assert_eq!(r["error"]["data"]["reason"], "staleBase", "{row}: {r}");
            assert_eq!(s.snap(), before, "{row}: nothing written");
            let shown = s.preview().await;
            assert_eq!(
                (&shown["back"], &shown["stays"][0]["why"]),
                (&json!([]), &json!(word)),
                "{shown}"
            );
            assert!(!shown.to_string().contains(&value), "{row}");
        }
        s.dd.stop().await;
    }
}

/// A repo with one commit, the same one each time.
fn one_commit(folder: &std::path::Path) -> String {
    std::fs::create_dir_all(folder.join("src")).expect("a folder");
    std::fs::write(folder.join(SEEDS), "pub fn seeds() {}\n").expect("a file");
    let git = |args: &[&str]| -> String {
        let mut command = std::process::Command::new(crate::h::real_git());
        command.current_dir(folder).args(args);
        for who in ["AUTHOR", "COMMITTER"] {
            command
                .env(format!("GIT_{who}_NAME"), "one")
                .env(format!("GIT_{who}_EMAIL"), "one@example.com")
                .env(format!("GIT_{who}_DATE"), "2026-12-01T00:00:00Z");
        }
        let done = command.output().expect("git");
        assert!(done.status.success(), "{args:?}: {done:?}");
        String::from_utf8(done.stdout)
            .expect("utf-8")
            .trim()
            .to_owned()
    };
    git(&["-c", "init.defaultBranch=main", "init", "-q"]);
    git(&["-c", "core.autocrlf=false", "add", SEEDS]);
    git(&["-c", "commit.gpgsign=false", "commit", "-q", "-m", "seeds"]);
    git(&["rev-parse", "HEAD"])
}

/// T-D10a-74 c.
#[tokio::test(flavor = "multi_thread")]
async fn t74_the_code_is_gone() {
    let first = crate::h::Lab::empty("t74c");
    let commit = one_commit(&first.home.join("repo"));
    let mut setup = Setup::base();
    let fade = setup.files.node(&live(FADE));
    let mut code = code_ref(SEEDS);
    code.commit.clone_from(&commit);
    let fade = NodeFile {
        code_refs: vec![code],
        ..fade
    };
    setup.files.add(&live(FADE), fade);
    let off = setup.off("t74c", "25 21:45");
    let folder = off.folder("pa");
    assert_eq!(one_commit(&folder), commit);
    let record = off
        .home
        .lab
        .home
        .join("projects")
        .join(format!("{PA}.json"));
    crate::rec::edit(&record, "rootCommits", Some(json!([commit])));
    let mut s = Story::begins(off).await;
    s.dd.fc.advance(Duration::from_mins(11));
    s.dd.settle().await;
    s.plan(25, |deal| deal.delete("PA/fade0001", DeleteReason::Faded));
    s.night(25).await;
    s.dd.to("26 08:00").await;
    let shown = s.preview().await;
    assert_eq!(ids(&shown["back"]), [FADE], "{shown}");
    let object = folder.join(".git").join("objects").join(&commit[..2]);
    std::fs::rename(object.join(&commit[2..]), folder.join("away")).expect("the commit");
    let before = s.snap();
    let params = json!({ "run": shown["run"], "base": shown["base"] });
    let r = s.dd.a.call("dream.undo", params).await;
    assert_eq!(r["error"]["data"]["reason"], "staleBase", "{r}");
    assert_eq!(s.snap(), before);
    let shown = s.preview().await;
    assert_eq!(
        (&shown["back"], &shown["stays"][0]["why"]),
        (&json!([]), &json!("codeRefGone")),
        "{shown}"
    );
    s.dd.stop().await;
}

/// FULLNIGHT with two candidates, of which the user rejected cand0002.
async fn with_candidates(label: &str) -> (Story, String) {
    let mut setup = Setup::base();
    for (claim, message) in [("cand0001", 4), ("cand0002", 8)] {
        let said = [typed(CH1, message, "go on")];
        let claim = Claim::new(claim, "convention", "A claim.", &said);
        setup.changes.push(claim.put("PA"));
    }
    let mut s = setup.on(label, "25 21:45").await;
    s.plan(25, Deal::full);
    let run = s.night(25).await;
    let params = about(&s, "cand0002");
    ok(&mut s.dd.a, "dream.reject", params).await;
    (s, run)
}

/// What a candidate needs while memory can't be used: dream state alone.
async fn judges_candidates(s: &mut Story, base: &str) {
    for (method, params) in of_candidates(base) {
        ok(&mut s.dd.a, method, params).await;
    }
}

fn of_candidates(base: &str) -> [(&'static str, Value); 2] {
    [
        ("dream.reject", json!({ "id": "cand0001", "base": base })),
        ("dream.dropRejection", json!({ "id": "cand0002" })),
    ]
}

/// T-D10a-50 a to d: what is asked while memory still starts.
#[tokio::test(flavor = "multi_thread")]
async fn t50_the_first_moments() {
    for row in ["a", "doubt", "undo", "chat"] {
        let (mut s, run) = with_candidates("t50").await;
        let image = match row {
            "a" => s.dd.image(),
            "doubt" => {
                s.plan(26, |deal| {
                    deal.learn("PA/tests001", &[typed(CH2, 8, "go on 8")]);
                });
                s.dd.to("26 21:59").await;
                let gate = s.dd.seam.gate("memory RefMoved");
                s.dd.fc.advance(Duration::from_mins(20));
                until(&format!("the gate in row {row}"), || gate.reached()).await;
                let image = s.dd.image();
                gate.open();
                image
            }
            "chat" => {
                let image = s.dd.image();
                ok(&mut s.dd.a, "chat.delete", delete(CH1, &[])).await;
                let record =
                    |home: &std::path::Path| home.join("chats").join(CH1).join("deleted.json");
                let text = std::fs::read_to_string(record(s.dd.home())).expect("the record");
                let mut known: Value = serde_json::from_str(&text).expect("json");
                known["purge"] = json!({ "memories": [], "items": [] });
                let file = record(&image.home.lab.home);
                std::fs::write(file, known.to_string()).expect("the choice");
                image
            }
            _ => {
                let shown = s.preview().await;
                let params = json!({ "run": shown["run"], "base": shown["base"] });
                let gate = s.dd.seam.gate("memory LastRecorded");
                let asked = s.dd.a.ask("dream.undo", params).await;
                until(&format!("the gate in row {row}"), || gate.reached()).await;
                let image = s.dd.image();
                gate.open();
                s.dd.a.answer(asked).await;
                image
            }
        };
        let base = image.home.lab.live().to_string();
        let spy = image.home.lab.spy();
        let at = crate::build::full(&live(TESTS));
        let start = spy.hold(image.home.lab.id_at(image.home.lab.live(), at.as_str()));
        let Story { dd, how, .. } = s;
        dd.drop_daemon().await;
        let how = crate::w::How {
            keyless: false,
            config: None,
            steps: None,
            waits: false,
            git: Some(spy.located()),
            ..how
        };
        image.script.nothing();
        let mut dd: Dd = image.start(&how).await;
        tokio::task::block_in_place(|| start.wait());
        let held = std::time::Instant::now();
        let mut took = Vec::new();
        ok(&mut dd.a, "dream.settings", json!({})).await;
        took.push(("dream.settings", held.elapsed()));
        set(&mut dd, json!({ "enabled": false })).await;
        took.push(("dream.setSettings", held.elapsed()));
        let no = answer(false, &["gemini"], false);
        ok(&mut dd.a, "dream.consent", no).await;
        took.push(("dream.consent", held.elapsed()));
        let mut b = dd.c().await;
        let notes = b.ask("dream.notes", json!({ "limit": 9 })).await;
        for (method, params) in [
            ("dream.reject", json!({ "id": TESTS, "base": base })),
            ("dream.accept", json!({ "id": HOLD, "base": base })),
            ("dream.undo", json!({ "run": run, "base": base })),
        ] {
            let r = dd.a.call(method, params).await;
            took.push((method, held.elapsed()));
            assert_eq!(r["error"]["code"], -32011, "{row} {method}: {r}");
            assert_eq!(r["error"]["data"]["reason"], "notReady", "{row}: {r}");
        }
        let mut asked = Vec::new();
        for (method, params) in of_candidates(&base) {
            asked.push(b.ask(method, params).await);
        }
        let done = ok(&mut dd.a, "chat.delete", delete(CH2, &[])).await;
        took.push(("chat.delete", held.elapsed()));
        assert_eq!(done["deleted"], true, "{row}");
        let gone = |chat: &str| {
            let folder = dd.home().join("chats").join(chat);
            !folder.join("messages.jsonl").exists()
        };
        assert!(gone(CH2), "{row}");
        assert_eq!(gone(CH1), row == "chat", "{row}: before memory is there");
        // The task waits its own five seconds for memory.
        if row == "undo" {
            let task = dd.task().await;
            dd.end(task).await;
            let sent = dd.tf.tt.model_requests();
            let opening = sent.last().expect("a request").body.to_string();
            shows_none(&opening, row);
        }
        took.push(("all", held.elapsed()));
        start.release();
        // Memory gives up on an object that git holds back for twice ten seconds, and a read after ten.
        let most = Duration::from_secs(if row == "undo" { 18 } else { 9 });
        assert!(held.elapsed() < most, "{row}: {took:?}");
        let shown = result(b.answer(notes).await);
        if row != "undo" {
            let first = shown["notes"].as_array().and_then(|all| all.last());
            let learned = &first.expect("a note")["learned"][0];
            assert_eq!(learned["title"], "Use pnpm", "{row}: {shown}");
        }
        // They wait for the first look at dream state, and never for a memory that can be used.
        let may_be = match row {
            "doubt" => Some("dreamStateBusy"),
            "chat" => Some("unknownLearning"),
            _ => None,
        };
        for id in asked {
            let r = b.answer(id).await;
            let why = r["error"]["data"]["reason"].as_str();
            assert!(why.is_none() || why == may_be, "{row}: {r}");
        }
        drop(b);
        let since = std::time::Instant::now();
        let deleted = if row == "chat" {
            vec![CH1, CH2]
        } else {
            vec![CH2]
        };
        for chat in deleted {
            let file = dd.home().join("chats").join(chat).join("deleted.json");
            loop {
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                if !text.is_empty() && !text.contains("purge") {
                    break;
                }
                if since.elapsed() > Duration::from_secs(60) {
                    let memory = dd.a.call("memory.getStatus", json!({})).await;
                    let dreams = dd.a.call("dream.status", json!({})).await;
                    panic!("{row}: not cleaned: {text} {memory} {dreams}");
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
        let undone = ledger(dd.home())
            .iter()
            .filter(|line| line["event"]["kind"] == "undone")
            .count();
        assert_eq!(undone, usize::from(row == "undo"), "{row}");
        let nights = ledger(dd.home())
            .iter()
            .filter(|line| line["event"]["kind"] == "dreamed")
            .count();
        assert_eq!(nights, 1 + usize::from(row == "doubt"), "{row}");
        let tests = crate::build::full(&live(TESTS));
        let tree = dd.lab().tree(dd.lab().live());
        assert!(
            tree.keys().any(|path| path.as_str() == tests.as_str()),
            "{row}: nothing was written before its time"
        );
        dd.stop().await;
    }
}

/// T-D10a-44 g, h and i: a memory that this very commit put on the bench goes, one that it promoted stays.
#[tokio::test(flavor = "multi_thread")]
async fn t44_deleted_during_the_commit() {
    for row in ["placed runs/R/result.json", "memory RefMoved", "doubt"] {
        let said = typed(CH1, 8, "MARK-B8 only in the first chat");
        let mut setup = Setup::base();
        setup.words[0][7].clone_from(&said.words);
        let mut s = setup.on("t44c", "25 21:45").await;
        s.plan(25, |deal| {
            deal.promote("PA/pnpm0001", &new_record());
            let said = std::slice::from_ref(&said);
            let file = convention("Benched tonight", said);
            let claim = Claim::new("mrgg0008", "convention", "MARK-B8 a claim", said);
            deal.bench("PA/mrgg0008", file, &claim.benched(false), said, 3);
        });
        let is_doubt = row == "doubt";
        let gate = (!is_doubt).then(|| s.dd.seam.gate(row));
        if is_doubt {
            let seam = s.dd.seam.clone();
            s.dd.seam.on("memory RefMoved", move || {
                seam.refuse("append ledger.jsonl");
            });
            s.dd.to("25 22:15").await;
        } else {
            s.dd.to("25 21:59:59").await;
            s.dd.fc.advance(Duration::from_secs(1));
        }
        if let Some(gate) = &gate {
            tokio::task::block_in_place(|| gate.wait());
        }
        let done = ok(&mut s.dd.a, "chat.delete", delete(CH1, &[])).await;
        assert_eq!(done["deleted"], true, "{row}");
        let messages = s.dd.home().join("chats").join(CH1).join("messages.jsonl");
        assert!(!messages.exists(), "{row}: at once");
        if let Some(gate) = &gate {
            gate.open();
        }
        s.dd.seam.calm();
        if is_doubt {
            s = s.restart().await;
        }
        s.dd.settle().await;
        let file = s.dd.home().join("chats").join(CH1).join("deleted.json");
        until("the cleaning", || {
            std::fs::read_to_string(&file).is_ok_and(|text| !text.contains("purge"))
        })
        .await;
        assert!(s.text(&live(NEW)).is_some(), "{row}: it was never offered");
        assert_eq!(s.reason("mrgg0008"), "reason = [\"dropped\"]", "{row}");
        assert_eq!(s.found("MARK-B8"), [""; 0], "{row}");
        s.dd.stop().await;
    }
}

/// T-D10a-50 e: memory can't be used at all.
#[tokio::test(flavor = "multi_thread")]
async fn t50_memory_ends_unavailable() {
    let (s, run) = with_candidates("t50e").await;
    let base = s.live();
    let image = s.dd.image();
    let extra = image.home.lab.repo().join("commondir");
    crate::h::put(&extra, "..\n");
    let mut s = s.starts_on(image).await;
    for method in ["dream.notes", "dream.runs", "dream.run", "dream.items"] {
        ok(&mut s.dd.a, method, params_of(method, &run)).await;
    }
    let shown = ok(&mut s.dd.a, "dream.notes", json!({ "limit": 9 })).await;
    let learned = &shown["notes"][0]["learned"][0];
    assert_eq!(learned["id"], NEW, "{shown}");
    assert!(learned.get("title").is_none(), "{shown}");
    assert!(!shown.to_string().contains("Use pnpm"), "{shown}");
    for (method, params) in [
        ("dream.reject", json!({ "id": TESTS, "base": base })),
        ("dream.undo", json!({ "run": run, "base": base })),
    ] {
        let r = s.dd.a.call(method, params).await;
        assert_eq!(r["error"]["data"]["reason"], "unavailable", "{method}: {r}");
    }
    judges_candidates(&mut s, &base).await;
    let done = ok(&mut s.dd.a, "chat.delete", delete(CH2, &[TESTS])).await;
    assert_eq!(done["deleted"], true);
    s.dd.settle().await;
    let known = |s: &Story| {
        let file = s.dd.home().join("chats").join(CH2).join("deleted.json");
        std::fs::read_to_string(file).expect("deleted.json")
    };
    assert!(known(&s).contains("purge"), "the tick waits");
    assert_eq!(s.dd.now().await, "purgeWaiting");
    let image = s.dd.image();
    std::fs::remove_file(image.home.lab.repo().join("commondir")).expect("repaired");
    let s = s.starts_on(image).await;
    s.dd.settle().await;
    until("the cleaning", || !known(&s).contains("purge")).await;
    assert_eq!(s.reason(TESTS), "reason = [\"userDeleted\"]");
    s.dd.stop().await;
}

/// T-D10a-51 a and d.
#[tokio::test(flavor = "multi_thread")]
async fn t51_made_from_two() {
    let mut setup = Setup::base();
    let made = "mrvv0001";
    let pair = [("PA", "mrpa0001", CH2, 5), ("PB", "mrpb0001", CH3, 1)];
    let mut said = Vec::new();
    for (scope, node, chat, n) in pair {
        let one = typed(chat, n, "use pnpm");
        setup.files.add(
            &format!("{scope}/nodes/{node}"),
            preference("Use pnpm always", std::slice::from_ref(&one)),
        );
        setup.files.join(&format!("{scope}/root"), opens([node]));
        setup.changes.push(one.line(node));
        said.push(one);
    }
    setup.files.add(
        &format!("user/nodes/{made}"),
        preference("Use pnpm always", &said),
    );
    setup.files.join("user/root", opens([made]));
    setup.changes.push(Change::Event {
        key: format!("paired:{}:{}:0123456789abcdef:made", pair[0].1, pair[1].1),
        event: Event::Paired {
            one: id(pair[0].1),
            other: id(pair[1].1),
            texts: "0123456789abcdef".to_owned(),
            came: svapna_dream::Pair::Made(id(made)),
        },
    });
    setup
        .changes
        .push(bench_line(made, BenchState::None, "2026-12-20"));
    let mut s = setup.on("t51", "26 08:00").await;
    let params = about(&s, made);
    let done = ok(&mut s.dd.a, "dream.reject", params).await;
    let named =
        |scope: &str, node: &str| json!({ "id": node, "scope": scope, "title": "Use pnpm always" });
    let both = json!([named(PA, pair[0].1), named(PB, pair[1].1)]);
    assert_eq!(done["madeFrom"], both, "{done}");
    for (scope, node, _, _) in pair {
        assert!(
            s.text(&format!("{scope}/nodes/{node}")).is_some(),
            "{node} stays"
        );
        let params = about(&s, node);
        let done = ok(&mut s.dd.a, "dream.reject", params).await;
        assert!(done.get("madeFrom").is_none(), "{done}");
        assert!(s.text(&format!("{scope}/nodes/{node}")).is_none());
    }
    s.dd.stop().await;
}
