//! What goes with a deleted chat (T-D10a-38, 39, 41, 42, 43, 46, 65, 76 and 83 to 85).

use std::collections::BTreeSet;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::test_support::DeleteStep;
use svapna_dream::BenchState;
use svapna_memory::{Kind, Source};

use crate::build::opens;
use crate::cast::*;
use crate::home::{CH1, CH2};
use crate::n::*;
use crate::nodes::PA;
use crate::support::{call, turn};
use crate::w::{Dd, lock, until};
use crate::x::*;

/// Live, from CH1 only.
const L1: &str = "mraa0001";
/// Live, from CH1 and CH2.
const L2: &str = "mrbb0001";
/// Live, with a snippet of CH1 that newer ones pushed out.
const L3: &str = "mrcc0001";
/// Live, from CH2 only.
const L4: &str = "mrdd0001";
/// On the bench, from CH1 only.
const B1: &str = "mree0001";
/// Stale, from CH1 only.
const L5: &str = "mrff0001";
const C1: &str = "mrgg0001";
const C2: &str = "mrhh0001";
const REJECTED: &str = "mrjj0001";
const W1: &str = "mrww0001";
const W2: &str = "mrww0002";

/// A memory under IDX that has been live for a while.
pub fn keep_live(setup: &mut Setup, node: &str, title: &str, said: &[Said]) {
    keep_under(setup, &live(IDX), (node, title), said);
}

pub fn keep_under(setup: &mut Setup, parent: &str, (node, title): (&str, &str), said: &[Said]) {
    setup.files.add(&live(node), convention(title, said));
    setup.files.join(parent, opens([node]));
    setup.changes.push(score(node, 50_000));
    setup.changes.extend(said.iter().map(|one| one.line(node)));
}

/// A memory of tonight or the nights before, that waits on the bench.
pub fn keep_benched(setup: &mut Setup, node: &str, file: svapna_memory::NodeFile, said: &[Said]) {
    let kind = match file.kind {
        Kind::AiFailure => "aiFailure",
        _ => "convention",
    };
    setup.files.add(&bench(node), file);
    let file = setup.files.node(&bench(node));
    let claim = Claim::new(node, kind, "What is benched.", said);
    setup.changes.extend([
        approved(node, &file),
        bench_line(node, BenchState::Probation, "2026-12-25"),
        claim.accepted("none").benched(false).put("PA"),
    ]);
    setup.changes.extend(said.iter().map(|one| one.line(node)));
}

/// CH1's `n`th sentence of the story.
fn s(n: u64) -> Said {
    typed(CH1, n, &format!("MARK-S{n} of the first chat"))
}

/// A home in which CH1 is behind much, on 26 Dec in the morning.
fn story() -> Setup {
    let mut setup = Setup::base();
    for n in 2..=9 {
        setup.words[0][usize::try_from(n).expect("small") - 1] = s(n).words;
    }
    // Every new task is shown what the root holds.
    keep_under(&mut setup, "PA/root", (L1, "Ticked one"), &[s(2)]);
    let other = typed(CH2, 9, "MARK-T2 snapshots again");
    keep_live(&mut setup, L2, "Kept one", &[s(3), other.clone()]);
    keep_live(
        &mut setup,
        L4,
        "Of the other chat",
        std::slice::from_ref(&other),
    );
    let newer: Vec<Said> = (4..=8).map(|n| typed(CH2, n, "go on")).collect();
    keep_live(&mut setup, L3, "Pushed out", &newer);
    setup.changes.push(s(9).line(L3));
    keep_benched(&mut setup, B1, convention("Benched one", &[s(4)]), &[s(4)]);
    setup
        .files
        .add(&bench(L5), convention("Stale one", &[s(5)]));
    setup
        .changes
        .push(bench_line(L5, BenchState::Stale, "2026-12-25"));
    setup.changes.push(s(5).line(L5));
    let one = Claim::new(C1, "convention", "MODEL-C1 a claim.", &[s(6)]);
    let two = Claim::new(C2, "convention", "MODEL-C2 a claim.", &[s(6), other]);
    let no = Claim::new(REJECTED, "convention", "MODEL-RJ a claim.", &[s(6)]);
    setup
        .changes
        .extend([one, two, no].iter().map(|claim| claim.put("PA")));
    for (item, n) in [(W1, 7), (W2, 8)] {
        setup
            .changes
            .extend(waiting(item, &s(n).words, &s(n), None));
    }
    setup
}

/// The story's home, with a claim rejected and lines of CH1 in the trace of a night.
async fn behind(label: &str) -> Story {
    rejected(story(), label).await
}

async fn rejected(setup: Setup, label: &str) -> Story {
    let mut story = setup.on(label, "26 08:00").await;
    let params = json!({ "id": REJECTED, "base": story.live() });
    ok(&mut story.dd.a, "dream.reject", params).await;
    story
}

/// The trace of a night, whose lines rest on CH1, CH2 and both.
fn trace(home: &std::path::Path, run: &str) -> PathBuf {
    let line = |key: &str, chats: &[&str], text: &str| {
        json!({ "v": 1, "key": key, "chats": chats, "answer": text }).to_string()
    };
    let lines = [
        line("one", &[CH1], "MODEL-T1 of the first"),
        line("two", &[CH2], "MODEL-T2 of the second"),
        line("three", &[CH1, CH2], "MODEL-T3 of both"),
    ];
    let file = home.join("dreams").join("runs").join(run);
    let file = file.join("observations.jsonl");
    std::fs::write(&file, lines.map(|line| line + "\n").concat()).expect("a trace");
    file
}

pub fn with_ticks(chat: &str, memories: &[&str], items: &[&str]) -> Value {
    json!({ "chatId": chat, "memories": memories, "items": items })
}

pub async fn delete(dd: &mut Dd, chat: &str, memories: &[&str], items: &[&str]) {
    let done = ok(&mut dd.a, "chat.delete", with_ticks(chat, memories, items)).await;
    assert_eq!(done["deleted"], true, "{done}");
}

/// What is written down about a deleted chat.
pub fn deleted(home: &std::path::Path, chat: &str) -> Value {
    let file = home.join("chats").join(chat).join("deleted.json");
    let text = std::fs::read_to_string(file);
    text.map_or(Value::Null, |text| {
        serde_json::from_str(&text).expect("json")
    })
}

/// Waits until nothing is left to clean after this chat.
pub async fn cleaned(dd: &Dd, chat: &str) {
    dd.settle().await;
    let home = dd.home().to_path_buf();
    until("the cleaning", || {
        deleted(&home, chat).get("purge").is_none_or(Value::is_null)
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t38_what_the_dialog_is_given() {
    let mut setup = story();
    let also = Claim::new("mrgg0002", "convention", "MODEL-C3 a claim.", &[s(6)]);
    setup.changes.push(also.put("PA"));
    let mut s = rejected(setup, "t38").await;
    let run = s.night(26).await;
    trace(s.dd.home(), &run);
    let before = s.snap();
    let shown = ok(&mut s.dd.a, "chat.deletePreview", json!({ "chatId": CH1 })).await;
    assert_eq!(s.snap(), before, "the preview changes nothing");
    let mut all: Vec<(&str, &Value, &Value, &Value)> = Vec::new();
    for one in shown["memories"].as_array().expect("memories") {
        let id = one["id"].as_str().expect("an id");
        all.push((id, &one["scope"], &one["title"], &one["stale"]));
    }
    all.sort_by_key(|one| one.0);
    let row = |id, title: &str, stale: bool| (id, json!(PA), json!(title), json!(stale));
    let want = [
        row(L1, "Ticked one", false),
        row(L2, "Kept one", false),
        row(L3, "Pushed out", false),
        row(L5, "Stale one", true),
    ];
    let want: Vec<_> = want.iter().map(|(a, b, c, d)| (*a, b, c, d)).collect();
    assert_eq!(all, want, "{shown}");
    assert_eq!(shown["left"], 0);
    let items =
        json!([{ "id": W1, "text": self::s(7).words }, { "id": W2, "text": self::s(8).words }]);
    assert_eq!(shown["items"], items);
    assert_eq!(
        shown["goes"],
        json!({ "candidates": 2, "benched": 1, "lines": 2 })
    );
    let stays: BTreeSet<&str> = shown["stays"]
        .as_array()
        .expect("stays")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let every = [
        "history",
        "notTicked",
        "otherChats",
        "rejections",
        "startRecords",
        "taskRecords",
        "tombstones",
    ];
    assert_eq!(stays, every.into());

    let new = s.dd.chat().await;
    let shown = ok(&mut s.dd.a, "chat.deletePreview", json!({ "chatId": new })).await;
    assert_eq!(
        (&shown["memories"], &shown["items"]),
        (&json!([]), &json!([]))
    );
    assert_eq!(
        shown["goes"],
        json!({ "candidates": 0, "benched": 0, "lines": 0 })
    );
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t38_two_hundred_and_thirty() {
    let mut setup = Setup::base();
    // An index opens at most 20.
    let indexes: Vec<String> = (0..12).map(|n| format!("mrkk{n:04}")).collect();
    let top = "mrkt0001";
    let links = opens(indexes.iter().map(String::as_str));
    let heading = crate::mem::index("All of them", Kind::ProjectConvention, links);
    setup.files.add(&live(top), heading);
    setup.files.join("PA/root", opens([top]));
    for (n, index) in indexes.iter().enumerate() {
        let many: Vec<String> = (0..20).map(|m| format!("mrmm{:04}", n * 20 + m)).collect();
        let many: Vec<&String> = many.iter().take(if n == 11 { 10 } else { 20 }).collect();
        for node in &many {
            let said = typed(CH1, 2, "go on 2");
            setup.files.add(
                &live(node),
                convention(&format!("Memory {node}"), std::slice::from_ref(&said)),
            );
            setup.changes.push(said.line(node));
        }
        let links = opens(many.iter().map(|node| node.as_str()));
        let title = format!("More {index}");
        let heading = crate::mem::index(&title, Kind::ProjectConvention, links);
        setup.files.add(&live(index), heading);
    }
    let mut s = setup.on("t38b", "26 08:00").await;
    let shown = ok(&mut s.dd.a, "chat.deletePreview", json!({ "chatId": CH1 })).await;
    assert_eq!(
        (ids(&shown["memories"]).len(), &shown["left"]),
        (200, &json!(30))
    );
    s.dd.stop().await;
}

/// T-D10a-39 a to f, h and j, all at once.
#[tokio::test(flavor = "multi_thread")]
async fn t39_what_was_benched() {
    let mut setup = Setup::base();
    let one = |n| typed(CH1, n, "go on");
    let two = |n| typed(CH2, n, "go on");
    let fact = |chat, n| typed(chat, n, "The tests failed.").from(Source::HarnessFact);
    let rows: [(&str, bool, Vec<Said>, Option<usize>); 7] = [
        ("mraa0001", false, vec![one(2), one(3)], None),
        ("mrbb0001", false, vec![one(2), two(5)], Some(1)),
        (
            "mrcc0001",
            false,
            vec![one(2), two(5).from(Source::UserReply)],
            None,
        ),
        (
            "mrdd0001",
            false,
            vec![one(2), two(5).from(Source::UserPasted)],
            None,
        ),
        ("mree0001", true, vec![fact(CH1, 4), fact(CH2, 6)], Some(1)),
        ("mrgg0001", true, vec![fact(CH1, 4)], None),
        ("mrhh0001", false, vec![one(6)], None),
    ];
    for (node, is_failure, said, _) in &rows {
        let kind = if *is_failure {
            Kind::AiFailure
        } else {
            Kind::ProjectConvention
        };
        let file = memory(&format!("Row {node}"), kind, said);
        keep_benched(&mut setup, node, file, said);
    }
    let accepted = svapna_dream::Change::Event {
        key: "accepted:mrhh0001".to_owned(),
        event: svapna_dream::Event::Accepted {
            node: crate::nodes::id("mrhh0001"),
        },
    };
    setup.changes.push(accepted);
    setup
        .files
        .add(&bench(L5), convention("Stale one", &[one(5)]));
    setup.changes.extend([
        bench_line(L5, BenchState::Stale, "2026-12-25"),
        one(5).line(L5),
    ]);
    let mut s = setup.on("t39", "26 08:00").await;
    let (before, commits) = (s.files(), s.commits());
    delete(&mut s.dd, CH1, &[], &[]).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.commits(), commits + 1, "one commit for all of it");
    let message = s.message();
    assert!(message.contains("Svapna-Actor: user"), "{message}");
    assert!(
        message.contains(&format!("Svapna-Chat-Deleted: {CH1}")),
        "{message}"
    );
    for (node, _, said, stays) in &rows {
        match stays {
            None => {
                assert_eq!(s.reason(node), "reason = [\"dropped\"]", "{node}");
                assert!(s.text(&bench(node)).is_none(), "{node}");
            }
            Some(kept) => {
                let file = s.files().node(&bench(node));
                assert_eq!(file.evidence, [said[*kept].evidence()], "{node}");
                let hash = &s.items("candidates")[*node];
                assert!(
                    hash.to_string().contains(CH2) && !hash.to_string().contains(CH1),
                    "{hash}"
                );
            }
        }
    }
    assert!(s.text(&bench(L5)).is_some(), "j");
    let after = s.files();
    for (path, bytes) in &before.0 {
        if path.as_str().contains("/nodes/") {
            assert_eq!(after.0.get(path), Some(bytes), "{path:?}");
        }
    }
    s.night(26).await;
    for node in ["mrbb0001", "mree0001"] {
        assert!(s.text(&bench(node)).is_some(), "{node} waits for its day");
    }
    s.dd.stop().await;
}

/// The words of CH1 that are left when all is done, and where.
fn is_done(s: &Story, first: &str, last: u64, row: &str) {
    let candidates = format!("dreams/candidates/{PA}.json");
    let pending = format!("dreams/pending/{PA}.json");
    let start = format!("chats/{first}/");
    let in_first = |places: Vec<String>| -> Vec<String> {
        let mut places = places;
        places.retain(|place| !place.starts_with(&start));
        places
    };
    for gone in [
        "MARK-S2", "MARK-S4", "MARK-S5", "MARK-S6", "MARK-S7", "MARK-S9", "MARK-N1", "MODEL-C1",
        "MODEL-T1", "MODEL-T3",
    ] {
        let left = in_first(s.found(gone));
        let stale = gone == "MARK-S5";
        let want: &[String] = if stale {
            &[format!("live {}", bench(L5))]
        } else {
            &[]
        };
        assert_eq!(left, want, "{row}: {gone}");
    }
    assert_eq!(
        in_first(s.found("MARK-S3")),
        [format!("live {}", live(L2))],
        "{row}"
    );
    assert_eq!(in_first(s.found("MARK-S8")), [pending], "{row}");
    assert_eq!(in_first(s.found("MODEL-RJ")), [candidates], "{row}");
    assert_eq!(s.found("MODEL-T2").len(), 1, "{row}");
    assert_eq!(s.reason(L1), "reason = [\"userDeleted\"]", "{row}");
    assert_eq!(s.reason(B1), "reason = [\"dropped\"]", "{row}");
    let new = s.files().node(&bench(NEW));
    assert_eq!(new.evidence, [new_said()[1].evidence()], "{row}");
    let known = deleted(s.dd.home(), CH1);
    assert!(
        known.get("purge").is_none_or(Value::is_null),
        "{row}: {known}"
    );
    assert_eq!(known["shape"]["messages"], last, "{row}: {known}");
    let left = s.events("pendingLeft");
    assert_eq!(left.len(), 1, "{row}: {left:?}");
    assert_eq!(
        (&left[0]["event"]["item"], &left[0]["event"]["why"]),
        (&json!(W1), &json!("chatDeleted")),
        "{row}"
    );
}

/// T-D10a-41: the home after a cut at every kind of point ends like the one without.
#[tokio::test(flavor = "multi_thread")]
async fn t41_cut_anywhere() {
    let mut ready = behind("t41").await;
    let run = ready.night(26).await;
    trace(ready.dd.home(), &run);
    let first = ready.dd.task().await;
    let chat = first.chat.clone();
    ready.dd.end(first).await;
    let asked = ready.dd.tf.tt.model_requests();
    let asked = asked.last().expect("a request").body.to_string();
    assert!(asked.contains("Ticked one"), "a task before it is shown it");
    let (l2, commits) = (ready.text(&live(L2)), ready.commits());
    let log = ready
        .dd
        .home()
        .join("chats")
        .join(CH1)
        .join("messages.jsonl");
    let log = std::fs::read_to_string(log).expect("the log");
    let last: Value = serde_json::from_str(log.lines().last().expect("a line")).expect("json");
    let last = last["seq"].as_u64().expect("a seq");
    let shown = ok(
        &mut ready.dd.a,
        "chat.deletePreview",
        json!({ "chatId": CH1 }),
    )
    .await;
    assert!(ids(&shown["memories"]).contains(&L1), "{shown}");
    for row in [
        "none",
        "choice",
        "half",
        "placed candidates/PA.json",
        "temp runs/R/observations.jsonl",
        "placed runs/R/observations.jsonl",
        "memory CommitBuilt",
        "memory PendingRecorded",
        "memory RefMoved",
        "memory LastRecorded",
    ] {
        let mut s = ready.twin().await;
        let mut s = match row {
            "none" => {
                delete(&mut s.dd, CH1, &[L1], &[W1]).await;
                s
            }
            "choice" | "half" => {
                let image = s.dd.image();
                delete(&mut s.dd, CH1, &[L1], &[W1]).await;
                let choice = json!({ "memories": [L1], "items": [W1] });
                let mut known = deleted(s.dd.home(), CH1);
                known["purge"] = choice;
                let file = image
                    .home
                    .lab
                    .home
                    .join("chats")
                    .join(CH1)
                    .join("deleted.json");
                std::fs::write(&file, known.to_string()).expect("the choice");
                if row == "half" {
                    let log = file.with_file_name("messages.jsonl");
                    std::fs::remove_file(log).expect("the first part of it");
                }
                cleaned(&s.dd, CH1).await;
                s.starts_on(image).await
            }
            point => {
                let gate = s.dd.seam.gate(point);
                delete(&mut s.dd, CH1, &[L1], &[W1]).await;
                gate.wait();
                let image = s.dd.image();
                gate.open();
                cleaned(&s.dd, CH1).await;
                s.starts_on(image).await
            }
        };
        assert!(
            !s.dd
                .home()
                .join("chats")
                .join(CH1)
                .join("messages.jsonl")
                .exists(),
            "{row}"
        );
        let opening = s.opening().await;
        assert!(
            !opening.contains("MARK-S7") && !opening.contains("Ticked one"),
            "{row}: {opening}"
        );
        cleaned(&s.dd, CH1).await;
        assert_eq!(s.waiting().await, [ITEM, W2], "{row}");
        is_done(&s, &chat, last, row);
        assert_eq!(s.commits(), commits + 1, "{row}: one commit");
        assert_eq!(s.text(&live(L2)), l2, "{row}");
        if row == "none" {
            let log = s.dd.seam.take();
            let at = |what: &str| {
                log.iter()
                    .position(|line| line.starts_with(what))
                    .unwrap_or_else(|| panic!("{what}: {log:?}"))
            };
            assert!(at("placed candidates/PA.json") < at("placed runs/R/observations.jsonl"));
            assert!(at("placed runs/R/observations.jsonl") < at("memory RefMoved"));
        }
        s.night(27).await;
        s.dd.stop().await;
    }
    ready.dd.stop().await;
}

/// A delete that can't begin takes nothing away, and hides nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t41_a_delete_that_never_began() {
    let mut s = behind("t41l").await;
    let folder = s.dd.home().join("chats").join(CH1);
    let held = lock(&folder.join("messages.jsonl"));
    let before = s.snap();
    let params = with_ticks(CH1, &[L1], &[W1]);
    let r = s.dd.a.call("chat.delete", params).await;
    assert!(r.get("error").is_some(), "{r}");
    s.dd.settle().await;
    assert!(!folder.join("deleted.json").exists());
    assert_eq!(s.snap(), before);
    assert!(s.opening().await.contains("Ticked one"));
    drop(held);
    delete(&mut s.dd, CH1, &[L1], &[W1]).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.reason(L1), "reason = [\"userDeleted\"]");
    s.dd.stop().await;
}

/// Opens a file so that others can read it and not remove it.
fn readable(file: &std::path::Path) -> std::fs::File {
    let mut open = std::fs::OpenOptions::new();
    let held = open.read(true).share_mode(1).open(file);
    held.expect("a file that can be read and not deleted")
}

/// The files of a chat that a delete removes, with what they hold.
fn own_files(folder: &std::path::Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = crate::support::all_files(folder);
    files.retain(|(path, _)| !path.ends_with("tasks.jsonl"));
    files
}

/// Once a delete has begun, every file of the chat is held until what this gives is emptied.
fn hold_once_begun(dd: &Dd, folder: &std::path::Path) -> Arc<Mutex<Vec<std::fs::File>>> {
    let held: Arc<Mutex<Vec<std::fs::File>>> = Arc::default();
    let (kept, dir) = (Arc::clone(&held), folder.to_owned());
    dd.d().daemon.on_delete_step(Arc::new(move |_, step| {
        if step == DeleteStep::Recorded {
            let files = own_files(&dir).into_iter();
            let files = files.map(|(path, _)| readable(&path)).collect();
            *kept.lock().expect("held") = files;
        }
    }));
    held
}

/// Nothing of the choice went on, and a dream can start.
async fn nothing_goes_on(s: &mut Story, commits: usize, at: &str) {
    s.dd.settle().await;
    assert!(s.text(&live(L1)).is_some(), "{at}");
    assert!(s.waiting().await.contains(&W1.to_owned()), "{at}");
    assert!(s.opening().await.contains("Ticked one"), "{at}");
    assert_eq!(s.commits(), commits, "{at}");
    assert_eq!(s.dd.now().await, "started", "{at}");
    s.dd.settle().await;
}

/// T-D10a-83 a: every file of the chat is held once the delete has begun; the chat is as before, now and after a start.
#[tokio::test(flavor = "multi_thread")]
async fn t83_a_failed_delete_changes_nothing() {
    let mut s = behind("t83a").await;
    let folder = s.dd.home().join("chats").join(CH1);
    let (before, commits) = (own_files(&folder), s.commits());
    let held = hold_once_begun(&s.dd, &folder);
    let r =
        s.dd.a
            .call("chat.delete", with_ticks(CH1, &[L1], &[W1]))
            .await;
    assert!(r.get("error").is_some(), "{r}");
    let held = std::mem::take(&mut *held.lock().expect("held"));
    assert_eq!(held.len(), before.len(), "the step");
    drop(held);
    assert_eq!(own_files(&folder), before);
    let shown = ok(&mut s.dd.a, "chat.deletePreview", json!({ "chatId": CH1 })).await;
    assert!(ids(&shown["memories"]).contains(&L1), "{shown}");
    nothing_goes_on(&mut s, commits, "at once").await;
    s.dd.to("26 09:00").await;
    let mut s = s.restart().await;
    assert_eq!(own_files(&folder), before);
    nothing_goes_on(&mut s, commits, "after a start").await;
    s.dd.to("26 10:00").await;
    s.dd.stop().await;
}

/// T-D10a-83 d: an unused chat that couldn't be removed is a chat like any other, now and after a start.
#[tokio::test(flavor = "multi_thread")]
async fn t83_an_unused_chat_stays() {
    let mut s = Setup::base().on("t83d", "26 08:00").await;
    let chat = s.dd.chat().await;
    let folder = s.dd.home().join("chats").join(&chat);
    let held = hold_once_begun(&s.dd, &folder);
    let params = json!({ "chatId": chat, "ifUnused": true });
    let done = ok(&mut s.dd.a, "chat.delete", params).await;
    assert_eq!(done, json!({ "deleted": false, "cloneDeleted": false }));
    let held = std::mem::take(&mut *held.lock().expect("held"));
    assert!(!held.is_empty(), "the step");
    drop(held);
    let id = svapna_store::ChatId::parse(&chat).expect("a chat");
    for at in ["at once", "after a start"] {
        assert!(folder.join("meta.json").exists(), "{at}");
        assert!(!folder.join("deleted.json").exists(), "{at}");
        let params = json!({ "chatId": chat });
        let shown = ok(&mut s.dd.a, "chat.deletePreview", params).await;
        assert_eq!(shown["memories"], json!([]), "{at}");
        let origin = s.dd.d().daemon.store().chat_origin(&id);
        let origin = origin.expect(at).expect(at);
        assert!(!origin.deleted, "{at}: dreams read it");
        s = s.restart().await;
    }
    s.dd.stop().await;
}

/// T-D10a-83 b: some files went before the delete failed; no start goes on with its choice, and a new delete finishes it with its own.
#[tokio::test(flavor = "multi_thread")]
async fn t83_a_delete_that_failed_half_way() {
    let mut s = behind("t83b").await;
    let folder = s.dd.home().join("chats").join(CH1);
    let inner = folder.join("inner");
    std::fs::create_dir(&inner).expect("a folder");
    std::fs::write(inner.join("one.txt"), "one").expect("a file");
    let held = readable(&inner.join("one.txt"));
    let commits = s.commits();
    let r =
        s.dd.a
            .call("chat.delete", with_ticks(CH1, &[L1], &[W1]))
            .await;
    assert!(r.get("error").is_some(), "{r}");
    assert!(!folder.join("messages.jsonl").exists(), "the control");
    assert!(folder.join("meta.json").exists(), "it can be deleted again");
    let known = deleted(s.dd.home(), CH1);
    assert!(known.is_object() && known.get("purge").is_none(), "{known}");
    nothing_goes_on(&mut s, commits, "at once").await;
    s.dd.to("26 09:00").await;
    let image = s.dd.image();
    drop(held);
    let mut s = s.starts_on(image).await;
    let folder = s.dd.home().join("chats").join(CH1);
    assert!(folder.join("meta.json").exists(), "the chat stays");
    nothing_goes_on(&mut s, commits, "after a start").await;
    s.dd.to("26 10:00").await;

    delete(&mut s.dd, CH1, &[], &[]).await;
    cleaned(&s.dd, CH1).await;
    assert!(!folder.join("meta.json").exists());
    assert_eq!(s.reason(B1), "reason = [\"dropped\"]", "it is cleaned");
    assert!(s.text(&live(L1)).is_some(), "it wasn't ticked this time");
    assert!(s.waiting().await.contains(&W1.to_owned()));
    s.dd.stop().await;
}

/// T-D10a-84: a delete that was cut off after its choice can't be finished at the first start, since a program holds the chat's files; the second one does, with the choice.
#[tokio::test(flavor = "multi_thread")]
async fn t84_a_cut_off_delete_waits_for_the_next_start() {
    let s = behind("t84").await;
    let image = s.dd.image();
    let folder = image.home.lab.home.join("chats").join(CH1);
    let store = svapna_store::Store::open(&image.home.lab.home);
    let chat = svapna_store::ChatId::parse(CH1).expect("a chat");
    let shape = store.shape_of(&chat).expect("its shape");
    drop(store);
    let files = own_files(&folder).into_iter();
    let held: Vec<_> = files.map(|(path, _)| readable(&path)).collect();
    let choice = json!({ "memories": [L1], "items": [W1] });
    let known = json!({
        "v": 1, "deletedAt": "2026-12-26T02:30:00.000Z", "projectId": PA,
        "shape": shape, "purge": choice,
    });
    std::fs::write(folder.join("deleted.json"), known.to_string()).expect("the choice");

    let s = s.starts_on(image).await;
    assert_eq!(deleted(s.dd.home(), CH1)["purge"], choice);
    assert!(folder.join("messages.jsonl").exists(), "it is held");
    assert!(s.text(&live(L1)).is_some(), "not before the chat is gone");
    drop(held);
    let mut s = s.restart().await;
    cleaned(&s.dd, CH1).await;
    assert!(!folder.join("meta.json").exists());
    assert!(!folder.join("messages.jsonl").exists());
    assert_eq!(s.reason(L1), "reason = [\"userDeleted\"]");
    assert_eq!(s.waiting().await, [ITEM, W2]);
    s.dd.stop().await;
}

/// T-D10a-85 a: a chat that never held anything goes whole, and a dream can start right away.
#[tokio::test(flavor = "multi_thread")]
async fn t85_nothing_waits_after_an_empty_chat() {
    let mut s = Setup::base().on("t85", "26 08:00").await;
    let chat = s.dd.chat().await;
    let folder = s.dd.home().join("chats").join(&chat);
    assert!(folder.join("meta.json").exists());
    delete(&mut s.dd, &chat, &[], &[]).await;
    assert!(!folder.exists());
    assert_eq!(s.dd.now().await, "started");
    s.dd.to("26 09:00").await;
    s.dd.stop().await;
}

/// T-D10a-42 a to e and g.
#[tokio::test(flavor = "multi_thread")]
async fn t42_what_was_ticked() {
    let child = "mrnn0001";
    let mut setup = story();
    let mine: [&str; 4] = ["mrpp0001", "mrqq0001", "mrrr0001", "mrss0001"];
    for node in mine {
        keep_live(&mut setup, node, &format!("Ticked {node}"), &[s(2)]);
    }
    let own = typed(CH2, 5, "MARK-K1 prefix the branch");
    setup.files.add(
        &live(child),
        convention("Its child", std::slice::from_ref(&own)),
    );
    setup.changes.push(own.line(child));
    setup.files.join(&live(mine[3]), opens([child]));
    let mut s = setup.on("t42", "26 08:00").await;
    let shown = ok(&mut s.dd.a, "chat.deletePreview", json!({ "chatId": CH1 })).await;
    assert!(
        mine.iter()
            .all(|node| ids(&shown["memories"]).contains(node)),
        "{shown}"
    );

    let before = s.snap();
    for (memories, items) in [
        (&[L4][..], &[][..]),
        (&[OWN], &[]),
        (&["zzzz9999"], &[]),
        (&["no id"], &[]),
        (&["root"], &[]),
        (&[B1], &[]),
        (&[L1], &[ITEM]),
        (&[], &["no id"]),
    ] {
        wrong(&mut s.dd.a, "chat.delete", with_ticks(CH1, memories, items)).await;
        assert_eq!(s.snap(), before, "g: {memories:?} {items:?}");
        assert!(
            s.dd.home()
                .join("chats")
                .join(CH1)
                .join("messages.jsonl")
                .exists()
        );
    }

    s.pin(mine[0], true).await;
    s.edit(mine[1], "body", json!("The user's words.\n")).await;
    s.remove(mine[2]).await;
    let (kept, commits) = ([L1, L2].map(|node| s.text(&live(node))), s.commits());
    delete(&mut s.dd, CH1, &mine, &[]).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.commits(), commits + 1);
    for node in mine {
        assert_eq!(s.reason(node), "reason = [\"userDeleted\"]", "{node}");
    }
    assert_eq!([L1, L2].map(|node| s.text(&live(node))), kept, "a");
    let files = s.files();
    let parents: Vec<_> = files
        .0
        .keys()
        .filter(|path| path.as_str().contains("nodes") || path.as_str().contains("root"))
        .collect();
    assert!(files.0.contains_key(&crate::build::full(&live(child))), "e");
    let is_under = |at: &str| {
        files
            .node(at)
            .links
            .iter()
            .any(|link| link.to.as_str() == child)
    };
    assert!(
        is_under(&live(IDX)) || is_under("PA/root"),
        "e: {parents:?}"
    );
    assert_eq!(s.items("pending").len(), 3, "nothing ticked there");
    s.dd.stop().await;
}

/// T-D10a-42 f.
#[tokio::test(flavor = "multi_thread")]
async fn t42_sixty_in_one_commit() {
    let mut setup = Setup::base();
    let many: Vec<String> = (0..60).map(|n| format!("mrmm{n:04}")).collect();
    for (n, all) in many.chunks(20).enumerate() {
        let said = typed(CH1, 2, "go on 2");
        for node in all {
            setup.files.add(
                &live(node),
                convention(&format!("Memory {node}"), std::slice::from_ref(&said)),
            );
            setup.changes.push(said.line(node));
        }
        let index = format!("mrkk{n:04}");
        let links = opens(all.iter().map(String::as_str));
        setup.files.add(
            &live(&index),
            crate::mem::index(&format!("More {index}"), Kind::ProjectConvention, links),
        );
        setup.files.join("PA/root", opens([index.as_str()]));
    }
    let mut s = setup.on("t42f", "26 08:00").await;
    let commits = s.commits();
    let all: Vec<&str> = many.iter().map(String::as_str).collect();
    delete(&mut s.dd, CH1, &all, &[]).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.commits(), commits + 1);
    assert!(all.iter().all(|node| s.text(&live(node)).is_none()));
    s.dd.stop().await;
}

/// T-D10a-42 i.
#[tokio::test(flavor = "multi_thread")]
async fn t42_memory_on_hold() {
    let mut s = behind("t42i").await;
    let held = s.held().await;
    delete(&mut s.dd, CH1, &[L1], &[W1]).await;
    s.dd.settle().await;
    assert!(
        !s.dd
            .home()
            .join("chats")
            .join(CH1)
            .join("messages.jsonl")
            .exists()
    );
    assert!(
        !s.items("candidates").contains_key(C1),
        "dream state is clean"
    );
    assert!(!s.items("pending").contains_key(W1));
    assert!(
        !deleted(s.dd.home(), CH1)["purge"].is_null(),
        "the ticks wait"
    );
    let opening = s.opening().await;
    assert!(
        !opening.contains("Ticked one") && !opening.contains("MARK-S7"),
        "{opening}"
    );
    assert_eq!(s.dd.now().await, "purgeWaiting");
    s.dd.accept(held).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.reason(L1), "reason = [\"userDeleted\"]");
    s.dd.stop().await;
}

/// What keeps dream state from being cleaned in T-D10a-43.
fn spoil(s: &Story, row: &str, run: &str) -> Option<std::fs::File> {
    let folder = s.dd.home().join("dreams");
    let candidates = folder.join("candidates").join(format!("{PA}.json"));
    match row {
        "damaged" => std::fs::write(candidates, "{\"v\":1,").expect("damage"),
        "newer" => std::fs::write(candidates, "{\"v\":2,\"items\":{}}").expect("a newer file"),
        _ => {
            return Some(lock(
                &folder.join("runs").join(run).join("observations.jsonl"),
            ));
        }
    }
    None
}

/// T-D10a-43 b, c and e for two chats over three evenings, and T-D10a-65's way out of b and c.
#[tokio::test(flavor = "multi_thread")]
async fn t43_dream_state_cant_be_cleaned() {
    for (row, by) in [
        ("damaged", "repair"),
        ("newer", "repair"),
        ("locked", "now"),
        ("damaged", "startFresh"),
        ("newer", "startFresh"),
    ] {
        let mut s = behind("t43").await;
        let run = s.night(26).await;
        trace(s.dd.home(), &run);
        let folder = s.dd.home().join("dreams").join("candidates");
        let file = folder.join(format!("{PA}.json"));
        let whole = std::fs::read(&file).expect("candidates");
        ok(&mut s.dd.a, "chat.deletePreview", json!({ "chatId": CH1 })).await;
        let mut held = None;
        if row == "locked" {
            held = spoil(&s, row, &run);
        } else {
            let off = s.dd.image();
            s = s.starts_on(off).await;
            spoil(&s, row, &run);
            s = s.restart().await;
        }
        let file =
            s.dd.home()
                .join("dreams")
                .join("candidates")
                .join(format!("{PA}.json"));
        let spoiled = std::fs::read(&file).expect("candidates");
        let runs = s.dd.runs().len();
        for (chat, ticks) in [(CH1, &[L1][..]), (CH2, &[])] {
            let items: &[&str] = if chat == CH1 { &[W1] } else { &[] };
            delete(&mut s.dd, chat, ticks, items).await;
            assert!(
                !s.dd
                    .home()
                    .join("chats")
                    .join(chat)
                    .join("messages.jsonl")
                    .exists()
            );
        }
        let opening = s.opening().await;
        assert!(
            !opening.contains("Ticked one") && !opening.contains("MARK-S7"),
            "{row}: {opening}"
        );
        if row == "locked" {
            // Each try waits for the lock in real time, so there are only two.
            assert_eq!(s.dd.now().await, "purgeWaiting", "{row}");
            s.dd.fc.advance(std::time::Duration::from_mins(11));
            s.dd.settle().await;
            assert_eq!(s.dd.now().await, "purgeWaiting", "{row}: still");
            assert_eq!(s.dd.runs().len(), runs, "{row}: no run");
        } else {
            for day in 27..=29 {
                tries(&s.dd, &format!("{day} 23:00")).await;
                assert_eq!(s.dd.now().await, "purgeWaiting", "{row}");
                s = s.restart().await;
                assert_eq!(s.dd.runs().len(), runs, "{row}: no run on {day}");
            }
        }
        assert!(!deleted(s.dd.home(), CH1)["purge"].is_null(), "{row}");
        if row != "locked" {
            let now = std::fs::read(&file).expect("candidates");
            assert_eq!(now, spoiled, "{row}: nothing is written over it");
        }
        drop(held);
        match by {
            "repair" => {
                let off = s.dd.image();
                let at = off.home.lab.home.join("dreams").join("candidates");
                std::fs::write(at.join(format!("{PA}.json")), &whole).expect("whole again");
                s = s.starts_on(off).await;
            }
            "startFresh" => {
                let why = if row == "newer" { "newerFormat" } else { row };
                let done = ok(&mut s.dd.a, "dream.startFresh", json!({ "seen": why })).await;
                assert_eq!(done, json!({}));
            }
            _ => {
                s.dd.fc.advance(std::time::Duration::from_mins(11));
                s.dd.settle().await;
            }
        }
        cleaned(&s.dd, CH1).await;
        cleaned(&s.dd, CH2).await;
        assert_eq!(s.reason(L1), "reason = [\"userDeleted\"]", "{row} {by}");
        assert!(s.text(&live(L2)).is_some(), "{row}: nobody ticked it");
        for gone in [
            "MARK-S2", "MARK-S4", "MARK-S6", "MODEL-T1", "MODEL-T2", "MODEL-C2",
        ] {
            assert_eq!(s.found(gone), [""; 0], "{row} {by}: {gone}");
        }
        if by == "startFresh" {
            let folders = std::fs::read_dir(s.dd.home()).expect("the home").flatten();
            let mut old = folders.map(|entry| entry.file_name().to_string_lossy().into_owned());
            assert!(!old.any(|name| name.starts_with("dreams.broken")), "{row}");
        }
        s.dd.to("30 22:15").await;
        assert!(
            s.dd.runs().iter().any(|run| run["startedAt"]
                .as_str()
                .is_some_and(|at| at >= "2026-12-29T18:30")),
            "{row} {by}: a night again"
        );
        s.dd.stop().await;
    }
}

/// T-D10a-43 a: a run whose commit was made can't be written down, and the chat goes all the same.
#[tokio::test(flavor = "multi_thread")]
async fn t43_a_run_in_doubt() {
    let mut s = behind("t43a").await;
    s.plan(26, |deal| {
        deal.delete("PA/fade0001", svapna_memory::DeleteReason::Faded);
    });
    let seam = s.dd.seam.clone();
    s.dd.seam.on("memory RefMoved", move || {
        seam.refuse("append ledger.jsonl");
    });
    s.dd.to("26 22:15").await;
    delete(&mut s.dd, CH1, &[L1], &[W1]).await;
    s.dd.settle().await;
    let messages = s.dd.home().join("chats").join(CH1).join("messages.jsonl");
    assert!(!messages.exists());
    assert!(!deleted(s.dd.home(), CH1)["purge"].is_null(), "it waits");
    let opening = s.opening().await;
    assert!(!opening.contains("Ticked one") && !opening.contains("MARK-S7"));
    assert_eq!(s.dd.now().await, "purgeWaiting");
    assert!(s.text(&live(L1)).is_some());
    s.dd.seam.calm();
    let s = s.restart().await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.reason(L1), "reason = [\"userDeleted\"]");
    assert_eq!(s.events("dreamed").len(), 1, "the night is written down");
    assert_eq!(s.found("MARK-S6"), [""; 0]);
    s.dd.stop().await;
}

/// T-D10a-43 for 45 days with a file that can't be read.
#[tokio::test(flavor = "multi_thread")]
async fn t43_forty_five_days() {
    let mut s = behind("t43l").await;
    let run = s.night(26).await;
    let folder = s.dd.home().join("dreams").join("candidates");
    let whole = std::fs::read(folder.join(format!("{PA}.json"))).expect("candidates");
    let image = s.dd.image();
    s = s.starts_on(image).await;
    spoil(&s, "damaged", &run);
    s = s.restart().await;
    delete(&mut s.dd, CH1, &[L1], &[W1]).await;
    let runs = s.dd.runs().len();
    let chat = s.dd.home().join("chats").join(CH1);
    for day in 1..=45 {
        s.dd.fc.advance(std::time::Duration::from_hours(24));
        s.dd.settle().await;
        assert_eq!(s.dd.now().await, "purgeWaiting", "day {day}");
        s = s.restart().await;
        assert_eq!(s.dd.runs().len(), runs, "day {day}: no run");
        assert!(!deleted(s.dd.home(), CH1)["purge"].is_null(), "day {day}");
        if day < 30 {
            assert!(chat.join("tasks.jsonl").exists(), "day {day}");
        }
    }
    assert!(!chat.join("tasks.jsonl").exists(), "the job took them");
    let image = s.dd.image();
    let at = image.home.lab.home.join("dreams").join("candidates");
    std::fs::write(at.join(format!("{PA}.json")), &whole).expect("whole again");
    s = s.starts_on(image).await;
    let known = s.dd.home().join("chats").join(CH1).join("deleted.json");
    until("the cleaning", || {
        !std::fs::read_to_string(&known).is_ok_and(|text| text.contains("purge"))
    })
    .await;
    assert_eq!(s.reason(L1), "reason = [\"userDeleted\"]");
    let s = s.restart().await;
    s.dd.settle().await;
    assert!(!known.exists(), "then the job takes the file");
    s.dd.stop().await;
}

/// T-D10a-43 d: `dreams\runs` is a junction; what it leads to is left alone.
#[tokio::test(flavor = "multi_thread")]
async fn t43_a_folder_that_is_a_junction() {
    let mut s = behind("t43d").await;
    let run = s.night(26).await;
    trace(s.dd.home(), &run);
    let image = s.dd.image();
    let runs = image.home.lab.home.join("dreams").join("runs");
    // Beside the home, since the user's folders may be on another disk.
    let outside = image.home.lab.dir.join("runs-outside");
    std::fs::rename(&runs, &outside).expect("moved away");
    crate::h::junction(&runs, &outside);
    let whole = crate::support::all_files(&outside);
    s = s.starts_on(image).await;
    delete(&mut s.dd, CH1, &[L1], &[]).await;
    s.dd.settle().await;
    assert!(!deleted(s.dd.home(), CH1)["purge"].is_null(), "it waits");
    assert_eq!(s.dd.now().await, "purgeWaiting");
    assert!(!s.opening().await.contains("Ticked one"));
    s.dd.to("27 23:00").await;
    assert_eq!(s.dd.runs().len(), 2, "no run starts");
    let now = crate::support::all_files(&outside);
    assert_eq!(now, whole, "nothing is written there");
    // The copy has a folder of its own in its place.
    let image = s.dd.image();
    let s = s.starts_on(image).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.reason(L1), "reason = [\"userDeleted\"]");
    assert_eq!(s.found("MODEL-T1"), [""; 0]);
    s.dd.stop().await;
}

/// T-D10a-46: only the user's own delete cleans up.
#[tokio::test(flavor = "multi_thread")]
async fn t46_a_chat_that_went_by_itself() {
    let mut s = behind("t46").await;
    let run = s.night(26).await;
    trace(s.dd.home(), &run);
    let image = s.dd.image();
    let store = svapna_store::Store::open(&image.home.lab.home);
    let chat = svapna_store::ChatId::parse(CH1).expect("a chat");
    store.delete_chat(&chat).expect("the retention job");
    drop(store);
    let mut s = s.starts_on(image).await;
    s.dd.settle().await;
    let words =
        ["MARK-S2", "MARK-S4", "MARK-S6", "MARK-S7", "MODEL-T1"].map(|words| s.found(words).len());
    assert!(words.iter().all(|places| *places > 0), "{words:?}");
    assert!(
        deleted(s.dd.home(), CH1)
            .get("purge")
            .is_none_or(Value::is_null)
    );
    let commits = s.commits();
    s.night(27).await;
    assert_eq!(s.commits(), commits);
    delete(&mut s.dd, CH2, &[], &[]).await;
    cleaned(&s.dd, CH2).await;
    assert!(s.found("MODEL-T2").is_empty(), "the control");
    assert!(!s.found("MODEL-T1").is_empty(), "CH1's stays");
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t76_brought_back_while_its_purge_waits() {
    for row in ["a", "b", "c", "d"] {
        let one = if row == "d" { L2 } else { L1 };
        let mut s = behind("t76").await;
        let gate = s.dd.seam.gate("memory LastRecorded");
        delete(&mut s.dd, CH1, &[one], &[]).await;
        gate.wait();
        let image = s.dd.image();
        gate.open();
        let known = image
            .home
            .lab
            .home
            .join("chats")
            .join(CH1)
            .join("deleted.json");
        let held = (row != "b").then(|| lock(&known));
        let mut s = if row == "b" {
            cleaned(&s.dd, CH1).await;
            s.starts_on(image).await
        } else {
            s.dd.seam.drop_acts();
            s.starts_on(image).await
        };
        let commits = s.commits();
        if row != "c" {
            s.restore(one, IDX).await;
        }
        drop(held);
        s.dd.to("26 09:00").await;
        cleaned(&s.dd, CH1).await;
        let restored = usize::from(row != "c");
        assert_eq!(s.commits(), commits + restored, "{row}: no second commit");
        assert_eq!(s.text(&live(one)).is_some(), row != "c", "{row}");
        if row == "d" {
            let r = ok(&mut s.dd.a, "chat.deletePreview", json!({ "chatId": CH2 })).await;
            assert!(ids(&r["memories"]).contains(&one), "{r}");
            delete(&mut s.dd, CH2, &[one], &[]).await;
            cleaned(&s.dd, CH2).await;
            assert_eq!(s.reason(one), "reason = [\"userDeleted\"]", "a new choice");
        }
        s.night(26).await;
        assert_eq!(
            s.text(&live(one)).is_some(),
            ["a", "b"].contains(&row),
            "{row}: after a night"
        );
        s.dd.stop().await;
    }
}

/// T-D10a-41: a task of another chat that opened the memory keeps what it read, as the preview says (Q30); no task is shown waiting items before D9 PR2.
#[tokio::test(flavor = "multi_thread")]
async fn t41_what_another_chat_was_shown() {
    let mut s = behind("t41o").await;
    let chat = s.dd.chat().await;
    let open = call("memory_open", &json!({ "id": L1 }));
    s.dd.tf.tt.push(turn(&[open], "STOP"));
    let task = s.dd.stream(chat.clone()).await;
    s.dd.end(task).await;
    let opened = format!(r#"<memory-node id=\"{L1}\""#);
    let own = format!("chats/{chat}/");
    let before = s.found(&opened);
    let is_there = !before.is_empty() && before.iter().all(|place| place.starts_with(&own));
    assert!(is_there, "{before:?}");
    let shown = ok(&mut s.dd.a, "chat.deletePreview", json!({ "chatId": CH1 })).await;
    let stays = shown["stays"].as_array().expect("stays");
    assert!(stays.contains(&json!("otherChats")), "{shown}");

    delete(&mut s.dd, CH1, &[L1], &[W1]).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.found(&opened), before);
    assert_eq!(s.reason(L1), "reason = [\"userDeleted\"]");
    let opening = s.opening().await;
    assert!(
        !opening.contains("MARK-S7") && !opening.contains("Ticked one"),
        "{opening}"
    );
    s.dd.stop().await;
}

/// T-D10a-42 h: a memory from the chat alone that went live after the preview was never offered, so it stays.
#[tokio::test(flavor = "multi_thread")]
async fn t42_what_went_live_meanwhile() {
    let mut s = behind("t42h").await;
    let shown = ok(&mut s.dd.a, "chat.deletePreview", json!({ "chatId": CH1 })).await;
    let offered = ids(&shown["memories"]);
    assert!(offered.contains(&L1) && !offered.contains(&B1), "{shown}");
    let record = Claim::new(B1, "convention", "What is benched.", &[self::s(4)]);
    let record = record.accepted("none").benched(false);
    s.plan(26, |deal| deal.promote("PA/mree0001", &record));
    s.night(26).await;
    let own = s.text(&live(B1)).expect("it is live");
    assert!(own.contains("MARK-S4"), "{own}");
    delete(&mut s.dd, CH1, &[L1], &[]).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.text(&live(B1)), Some(own));
    assert_eq!(s.reason(L1), "reason = [\"userDeleted\"]");
    s.dd.stop().await;
}

/// T-D10a-43: a run that has been open for more than a week when the cleaning is through is dropped, and its lines are cleaned all the same.
#[tokio::test(flavor = "multi_thread")]
async fn t43_an_open_run_that_got_too_old() {
    let s = behind("t43o").await;
    s.dd.script.hold("labels");
    s.dd.to("26 21:59").await;
    s.dd.fc.advance(Duration::from_mins(20));
    until("the night's run", || s.dd.script.is_held()).await;
    let run = s.newest();
    let image = s.dd.image();
    s.dd.script.release();
    s.dd.settle().await;
    let dreams = image.home.lab.home.join("dreams");
    trace(&image.home.lab.home, &run);
    let name = format!("{PA}.json");
    let file = dreams.join("candidates").join(&name);
    let whole = std::fs::read(&file).expect("candidates");
    std::fs::write(&file, "{\"v\":1,").expect("damage");

    let mut s = s.starts_on(image).await;
    let open = |s: &Story| -> Value {
        let mut runs = s.dd.runs().into_iter();
        let own = runs.find(|one| one["run"] == run.as_str());
        own.expect("the run")["ended"].clone()
    };
    assert!(open(&s).is_null());
    delete(&mut s.dd, CH1, &[L1], &[W1]).await;
    let runs = s.dd.runs().len();
    s.dd.fc.advance(Duration::from_hours(8 * 24));
    s.dd.settle().await;
    assert_eq!(s.dd.now().await, "purgeWaiting");
    assert_eq!((s.dd.runs().len(), open(&s)), (runs, Value::Null));
    assert_ne!(s.found("MODEL-T1"), [""; 0], "it waits");

    let image = s.dd.image();
    let dreams = image.home.lab.home.join("dreams");
    std::fs::write(dreams.join("candidates").join(&name), &whole).expect("whole again");
    let mut s = s.starts_on(image).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.reason(L1), "reason = [\"userDeleted\"]");
    s.dd.fc.advance(Duration::from_mins(11));
    s.dd.settle().await;
    assert_eq!(s.dd.runs().len(), runs + 1, "{:?}", s.dd.runs());
    assert_eq!(open(&s)["why"], "cancelled");
    assert_ne!(s.newest(), run);
    let shown = ok(&mut s.dd.a, "dream.runs", json!({ "limit": 9 })).await;
    let mut all = shown["runs"].as_array().expect("runs").iter();
    let own = all.find(|one| one["run"] == run.as_str());
    assert_eq!(own.expect("it is listed")["end"], "cancelled", "{shown}");
    for gone in ["MODEL-T1", "MODEL-T3", "MARK-S4", "MARK-S6"] {
        assert_eq!(s.found(gone), [""; 0], "{gone}");
    }
    assert_eq!(s.found("MODEL-T2").len(), 1);
    s.dd.stop().await;
}
