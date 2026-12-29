//! A take that a crash cut off is finished before anything else, and one that can't be finished refuses the message: T-CU-44 c, g and i, 46 and 48 f.

use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use serde_json::{Value, json};

use crate::x::*;

const OLD: &str = "2026-01-02T03:04:05.000Z";

fn meta(home: &Path, chat: &str) -> std::path::PathBuf {
    home.join("chats").join(chat).join("meta.json")
}

fn set_activity(home: &Path, chat: &str) {
    let file = meta(home, chat);
    let text = std::fs::read_to_string(&file).expect("meta");
    let mut meta: Value = serde_json::from_str(&text).expect("json");
    meta["lastActivityAt"] = json!(OLD);
    std::fs::write(&file, meta.to_string()).expect("meta");
}

fn is_note(r: &Value) -> bool {
    r["type"] == "harnessNote" && r["kind"] == "caughtUp"
}

/// A chat whose last take was cut off: its message and task never came to be, and the records after `catchUpStarted` are gone but for the note when `note`, and `caughtUp` when `stored`. Answers the commit it started on.
async fn cut(label: &str, note: bool, stored: bool) -> (L, String) {
    let l = L::new(label).await;
    l.done(&[m(UTIL)]).await;
    let on = copy_head(&l);
    edits(&l);
    let seq = l.last_seq();
    let next = open(&l).await;
    let base = word(&l.trecs("caughtUp").pop().expect("taken")["base"]);
    let clone = l.chat().clone.clone();
    gout(&clone, &["update-ref", "refs/svapna/caught-up", &base]);
    if !note {
        gout(&clone, &["reset", "-q", "--hard", &on]);
        let index = svapna_store::layout::workspace_index_path(
            l.g.d.home(),
            &svapna_store::ChatId::parse(l.id()).expect("id"),
        );
        std::fs::copy(clone.join(".git").join("index"), index).expect("svapna's index");
    }
    let l = l
        .cut(|home, chat| {
            only_tasks(home, chat, |r| match r["type"].as_str() {
                Some("catchUpStarted") => true,
                Some("caughtUp") => stored,
                _ => r["taskId"] != next.as_str(),
            });
            keep_messages(home, chat, |r| {
                let old = r["seq"].as_u64().is_some_and(|s| s <= seq);
                old || note && is_note(r)
            });
            set_activity(home, chat);
        })
        .await;
    (l, on)
}

/// One take in the records, one note, one event, and the copy at its commit.
#[track_caller]
fn finished_once(l: &L, on: &str, what: &str) -> String {
    let base = taken(l, on, &[NEW], &[DOC], &[GONE]);
    for kind in ["catchUpStarted", "caughtUp"] {
        assert_eq!(l.trecs(kind).len(), 1, "{what}: {kind}");
    }
    assert_eq!(l.recs("caughtUp").len(), 1, "{what}: the event");
    assert_eq!(notes(l, "caughtUp").len(), 1, "{what}: the note");
    base
}

/// T-CU-44 c, g, i, 46 a: the start finishes the take, once, which counts as no activity, and the next message opens its task on it.
#[tokio::test]
async fn t44_finished_at_the_start() {
    for (row, note, stored) in [("c", false, false), ("g", true, false), ("i", true, true)] {
        let (l, on) = cut(&format!("cu44{row}"), note, stored).await;
        let base = finished_once(&l, &on, row);
        assert_eq!(copy_head(&l), base, "{row}");
        assert_eq!(in_copy(&l, DOC).as_deref(), Some("by the user\n"), "{row}");
        let file = meta(l.g.d.home(), l.id());
        let text = std::fs::read_to_string(&file).expect("meta");
        assert!(text.contains(OLD), "{row}: no activity: {text}");
        let before = state(&l);
        let l = l.restart().await;
        assert_eq!(state(&l), before, "{row}: a second start adds nothing");
        let task = open(&l).await;
        assert_eq!(start_commit(&l, &task), base, "{row}");
        finished_once(&l, &on, row);
        l.audit().await;
    }
}

/// T-CU-46 b, 69: a take whose repair can't end refuses the message with what is wrong and stores nothing of it; the next message ends it.
#[tokio::test]
async fn t46_b_a_repair_that_fails() {
    let (l, on) = cut("cu46b", true, true).await;
    let mut options = std::fs::OpenOptions::new();
    let file = options.read(true).share_mode(1);
    let held = file.open(l.chat().clone.join(DOC)).expect("lock");
    let l = l
        .cut(|home, chat| {
            only_tasks(home, chat, |r| r["type"] != "caughtUp");
            keep_messages(home, chat, |r| r["type"] != "caughtUp");
        })
        .await;
    assert_eq!(l.trecs("caughtUp"), Vec::<Value>::new(), "still open");
    let (messages, tasks) = (l.messages(), l.tasks());
    let mut c = l.listen().await;
    for _ in 0..2 {
        let r = l.g.d.send(&mut c, l.id(), "go").await;
        assert_eq!(reason(&r), Some("catchUpFailed"), "{r}");
        let why = r["error"]["data"]["message"].as_str();
        assert!(why.is_some_and(|w| !w.is_empty()), "{r}");
        assert_eq!((l.messages(), l.tasks()), (messages.clone(), tasks.clone()));
    }
    let r = l
        .call(
            "chat.queue",
            json!({ "chatId": l.id(), "spans": [{ "text": "later", "origin": "typed" }] }),
        )
        .await;
    assert_eq!(reason(&r), Some("catchUpFailed"), "{r}");
    drop(held);
    let task = open(&l).await;
    let base = finished_once(&l, &on, "after the lock");
    assert_eq!(start_commit(&l, &task), base);
}

/// T-CU-46 c, 48 f: a chat deleted with a cut-off take, or right after one, loses its copy: the user's edits aren't unsaved work.
#[tokio::test]
async fn t46_c_deleted() {
    let (l, _) = cut("cu46c", false, false).await;
    let before = l.snap();
    let took = l.trecs("caughtUp").pop().expect("taken")["base"].clone();
    let r = l.call("chat.delete", json!({ "chatId": l.id() })).await;
    assert_eq!(r["result"]["cloneDeleted"], json!(true), "took {took}: {r}");
    assert!(!l.chat().clone.exists());
    assert_eq!(l.snap(), before);
}

/// T-CU-46 d, 17 i: a move repairs first; a bring-back that can't be repaired yet refuses it.
#[tokio::test]
async fn t46_d_a_move() {
    let (l, on) = cut("cu46d", false, false).await;
    commit(&l, "the user's edits");
    goes_to_new(&l, X);
    moves(&l).await;
    let base = finished_once(&l, &on, "repaired");
    assert_eq!(copy_head(&l), base);
    let types: Vec<String> = l.tasks().iter().map(|r| word(&r["type"])).collect();
    let at = |kind: &str| types.iter().position(|t| t == kind).expect("a record");
    assert!(at("caughtUp") < at("chatMoved"), "{types:?}");
}

/// T-CU-48 a, b, d, e: the user's edits are never svapna's work: not in the change, the review, the card or what is brought in.
#[tokio::test]
async fn t48_never_svapnas_work() {
    let l = L::new("cu48").await;
    l.user(LOGIN, "by the user\n");
    l.user("mine.txt", "mine\n");
    let nothing = open(&l).await;
    let base = word(&l.trecs("caughtUp").pop().expect("taken")["base"]);
    let next = l.done(&[m(UTIL)]).await;
    assert_eq!(start_commit(&l, &nothing), base);
    assert_eq!(start_commit(&l, &next), base, "a task with no change");
    assert_eq!(l.floor_of(&next).0, "auto");
    assert_eq!(l.finished(&next)["filesChanged"], 1);
    assert_eq!(
        l.recs("taskBroughtBack").pop().expect("event")["paths"],
        json!([UTIL])
    );
    let on_top = l.done(&[ed(LOGIN, "by the user", "by both")]).await;
    let card = l.card();
    assert_eq!(words(&card["taskIds"]), [on_top]);
    assert!(!card.to_string().contains("mine.txt"), "{card}");
    l.bring().await;
    assert_eq!(l.text(LOGIN).as_deref(), Some("by both\n"), "no clash");
    let l = l.restart().await;
    l.leave(&[ed("mine.txt", "mine", "svapna's"), m(APP)]).await;
    l.act_ok("discard").await;
    assert_eq!(in_copy(&l, "mine.txt").as_deref(), Some("mine\n"));
    let r = l.call("chat.delete", json!({ "chatId": l.id() })).await;
    assert_eq!(r["result"]["cloneDeleted"], json!(true), "{r}");
    assert_eq!(l.text("mine.txt").as_deref(), Some("mine\n"));
}
