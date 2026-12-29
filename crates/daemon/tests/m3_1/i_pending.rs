//! Queued messages stay pending until the turn that delivers them is stored (PN4's queue bullet, P1.6 Q). T-M3-103 to 107.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;

use serde_json::{Value, json};

use crate::c::C;
use crate::fix::{mem, mem_in_pa};
use crate::h::put;
use crate::h_queue::{next_turn, said, texts};
use crate::support::{Req, Step, gate, jsonl, reason, say};
use crate::w::*;

fn list(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

/// `queue.json` as it is.
fn queue(w: &W, chat: &str) -> Value {
    let file = w.d().chat_dir(chat).join("queue.json");
    let text = std::fs::read_to_string(file);
    text.map_or_else(
        |_| json!({ "pending": [], "returned": [] }),
        |text| serde_json::from_str(&text).expect("json"),
    )
}

/// The texts of one of its lists; an entry without spans is an empty text.
fn of(queue: &Value, which: &str) -> Vec<String> {
    let entries = queue[which].as_array().expect("a list");
    entries
        .iter()
        .map(|e| e["spans"][0]["text"].as_str().unwrap_or("").to_owned())
        .collect()
}

/// Waits until the queue file and the newest notice hold exactly these.
async fn holds(w: &W, c: &C, chat: &str, pending: &[&str], returned: &[&str]) {
    let want = (list(pending), list(returned));
    until(&format!("the queue {want:?}"), || {
        let file = queue(w, chat);
        let told =
            c.got().into_iter().rev().find(|line| {
                line["method"] == "chat.queueChanged" && line["params"]["chatId"] == chat
            });
        let told = told.map(|line| line["params"].clone());
        (of(&file, "pending"), of(&file, "returned")) == want
            && told.is_some_and(|told| (of(&told, "pending"), of(&told, "returned")) == want)
    })
    .await;
}

fn id_of(queue: &Value, text: &str) -> String {
    let all = ["pending", "returned"].map(|which| queue[which].as_array().expect("a list"));
    let entry = all.into_iter().flatten().find(|entry| {
        let texts = texts(&json!({ "pending": [entry] }));
        texts == [text]
    });
    let id = &entry.expect("an entry")["queueId"];
    id.as_str().expect("an id").to_owned()
}

/// Takes an entry back, which works once.
async fn take_back(w: &W, c: &mut C, chat: &str, text: &str) {
    let entry = json!({ "chatId": chat, "queueId": id_of(&queue(w, chat), text) });
    let got = c.call("chat.unqueue", entry.clone()).await;
    let spans = json!([{ "text": text, "origin": "typed" }]);
    assert_eq!(got["result"]["spans"], spans, "{text}: {got}");
    let again = c.call("chat.unqueue", entry).await;
    assert_eq!(reason(&again), Some("notQueued"), "{text}: {again}");
}

async fn add(c: &mut C, chat: &str, text: &str) {
    let queued = c.line_up(chat, text).await;
    let answer = c.answer(queued).await;
    assert_eq!(answer["result"]["delivered"], json!(false), "{answer}");
}

/// The chat's state as `chat.list` gives it.
async fn state(c: &mut C, chat: &str) -> Value {
    let list = c.call("chat.list", json!({})).await;
    let chats = list["result"]["chats"].as_array().expect("chats");
    let chat = chats.iter().find(|entry| entry["chatId"] == chat);
    chat.expect("the chat")["state"].clone()
}

/// The texts of the last contents of a request, which must all be the user's.
fn tail(req: &Req, len: usize) -> Vec<String> {
    let contents = req.body["contents"].as_array().expect("contents");
    let last = &contents[contents.len() - len..];
    last.iter()
        .map(|content| {
            assert_eq!(content["role"], "user", "{content}");
            assert_eq!(content["parts"].as_array().map(Vec::len), Some(1));
            content["parts"][0]["text"]
                .as_str()
                .expect("text")
                .to_owned()
        })
        .collect()
}

/// T-M3-103 (a) (PN4, P1.6 Q1): one of two is taken back, and the other is the turn.
#[tokio::test(flavor = "multi_thread")]
async fn t103_one_of_two() {
    for (gone, left) in [("one", "two"), ("two", "one")] {
        let (w, mut c, chat) = next_turn("one-of-two", &["one", "two"]).await;
        take_back(&w, &mut c, &chat, gone).await;
        holds(&w, &c, &chat, &[left], &[]).await;
        w.tt.push(say("ok"));
        w.steps.release();
        until("the turn", || w.tt.model_requests().len() == 2).await;
        w.quiet().await;
        assert_eq!(said(&w, &chat), ["first", left]);
        assert_eq!(tail(&w.tt.model_requests()[1], 1), [left]);
        assert_eq!(w.starts(&chat).len(), 2);
        assert_eq!(w.sm(&chat)["state"], "ok");
        holds(&w, &c, &chat, &[], &[]).await;
        w.stop().await;
    }
}

/// T-M3-103 (b), (e) (PN4): with every entry taken back nothing is stored, no task opens, and the chat is as it was.
#[tokio::test(flavor = "multi_thread")]
async fn t103_none_left() {
    for queued in [&["one"][..], &["one", "two"]] {
        let (w, mut c, chat) = next_turn("none-left", queued).await;
        let (messages, tasks) = (w.d().messages(&chat), w.d().tasks(&chat));
        for text in queued {
            take_back(&w, &mut c, &chat, text).await;
        }
        holds(&w, &c, &chat, &[], &[]).await;
        w.steps.release();
        w.quiet().await;
        assert_eq!(w.d().messages(&chat), messages);
        assert_eq!(w.d().tasks(&chat), tasks);
        assert_eq!(w.tt.model_requests().len(), 1, "no model call");
        assert_eq!(state(&mut c, &chat).await, "idle");
        let told = c.got().into_iter().rev().find(|line| {
            line["method"] == "chat.stateChanged" && line["params"]["chatId"] == chat.as_str()
        });
        let told = told.expect("a state notice");
        assert_eq!(told["params"]["state"], "idle", "{told}");
        let mut a = w.client().await;
        let req = w.run(&mut a, &chat).await;
        assert_eq!(slot(&req), Some(mem_in_pa()));
        assert_eq!(w.starts(&chat).len(), 2);
        assert_eq!(said(&w, &chat), ["first", "hi"]);
        w.stop().await;
    }
}

/// T-M3-103 (c) (PN4): with its own entry taken back, the turn is the newer one.
#[tokio::test(flavor = "multi_thread")]
async fn t103_only_a_newer_one_left() {
    let (w, mut c, chat) = next_turn("newer", &["one"]).await;
    add(&mut c, &chat, "newer").await;
    take_back(&w, &mut c, &chat, "one").await;
    holds(&w, &c, &chat, &["newer"], &[]).await;
    w.tt.push(say("ok"));
    w.steps.release();
    until("the turn", || w.tt.model_requests().len() == 2).await;
    w.quiet().await;
    assert_eq!(said(&w, &chat), ["first", "newer"]);
    assert_eq!(slot(&w.tt.model_requests()[1]), Some(mem_in_pa()));
    assert_eq!(w.starts(&chat).len(), 2);
    assert_eq!(w.steps.count("check"), 2);
    holds(&w, &c, &chat, &[], &[]).await;
    w.stop().await;
}

/// T-M3-103 (d) (PN4): one queued behind a waiting message is taken back, and only the message is stored.
#[tokio::test(flavor = "multi_thread")]
async fn t103_behind_a_send() {
    let mut turn = held(Kind::Send).await;
    let (w, chat) = (&turn.w, turn.chat.as_str());
    add(&mut turn.c, chat, "later").await;
    holds(w, &turn.c, chat, &["later"], &[]).await;
    take_back(w, &mut turn.c, chat, "later").await;
    holds(w, &turn.c, chat, &[], &[]).await;
    w.tt.push(say("ok"));
    w.steps.release();
    turn.taken().await;
    w.quiet().await;
    assert_eq!(said(w, chat), ["own"]);
    assert_eq!(w.tt.model_requests().len(), 1);
    turn.w.stop().await;
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Send,
    /// `chat.queue` in an idle chat.
    AtOnce,
    /// A queued message whose task before it finished.
    Next,
}

const KINDS: [Kind; 3] = [Kind::Send, Kind::AtOnce, Kind::Next];

/// A turn with the message `own` that waits at memory's check.
struct Turn {
    w: W,
    c: C,
    chat: String,
    kind: Kind,
    asked: Option<i64>,
    calls: usize,
    tasks: usize,
}

async fn held(kind: Kind) -> Turn {
    if kind == Kind::Next {
        let (w, c, chat) = next_turn("kind", &["own"]).await;
        return Turn {
            w,
            c,
            chat,
            kind,
            asked: None,
            calls: 1,
            tasks: 1,
        };
    }
    let w = W::holding("kind", &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    let chat = w.chat(&mut a, "pa").await;
    let mut c = w.c().await;
    w.steps.hold("check");
    let asked = if kind == Kind::Send {
        c.say(&chat, "own").await
    } else {
        c.line_up(&chat, "own").await
    };
    w.steps.held("check").await;
    Turn {
        w,
        c,
        chat,
        kind,
        asked: Some(asked),
        calls: 0,
        tasks: 0,
    }
}

impl Turn {
    /// The chat's texts before the turn, then these.
    fn all(&self, then: &[&str]) -> Vec<String> {
        let first: &[&str] = if self.kind == Kind::Next {
            &["first"]
        } else {
            &[]
        };
        list(&[first, then].concat())
    }

    /// The message is answered as one that was taken.
    async fn taken(&self) {
        let Some(asked) = self.asked else {
            return;
        };
        let answer = self.c.answer(asked).await;
        if self.kind == Kind::Send {
            assert!(answer["result"]["taskId"].is_string(), "{answer}");
        } else {
            assert_eq!(answer["result"]["delivered"], json!(true), "{answer}");
        }
    }
}

/// T-M3-104 (PN4, P1.6 Q5): what is queued during the wait comes at the run's first boundary, its start: after the turn's own message, once and in order.
#[tokio::test(flavor = "multi_thread")]
async fn t104_after_the_turn() {
    for kind in KINDS {
        let what = format!("{kind:?}");
        let mut turn = held(kind).await;
        for text in ["later", "last"] {
            add(&mut turn.c, &turn.chat, text).await;
        }
        let (w, chat) = (&turn.w, turn.chat.as_str());
        let pending: &[&str] = if kind == Kind::Next {
            &["own", "later", "last"]
        } else {
            &["later", "last"]
        };
        holds(w, &turn.c, chat, pending, &[]).await;
        assert_eq!(said(w, chat), turn.all(&[]), "{what}: nothing stored");
        let read = json!({ "path": "a.txt" });
        w.tt.push_all([crate::h24::one("read_file", &read), say("ok")]);
        w.steps.release();
        turn.taken().await;
        until(&what, || w.tt.model_requests().len() == turn.calls + 2).await;
        w.quiet().await;
        let own = ["own", "later", "last"];
        assert_eq!(said(w, chat), turn.all(&own), "{what}");
        let calls = &w.tt.model_requests()[turn.calls..];
        assert_eq!(calls.len(), 2, "{what}");
        assert_eq!(tail(&calls[0], 3), own, "{what}");
        let sent = calls[1].body["contents"].to_string();
        for text in own {
            let text = format!("\"{text}\"");
            assert_eq!(sent.matches(&text).count(), 1, "{what}: {text}");
        }
        let records = w.d().messages(chat);
        let runs = records.iter().filter(|r| r["state"] == "running").count();
        assert_eq!(runs, turn.tasks + 1, "{what}: one run");
        assert_eq!(w.starts(chat).len(), turn.tasks + 1, "{what}");
        let own_seq = records.iter().find(|r| r["spans"][0]["text"] == "own");
        let start = w.starts(chat).pop().expect("a task");
        assert_eq!(start["requestSeq"], own_seq.expect("own")["seq"], "{what}");
        assert_eq!(w.steps.count("check"), turn.tasks + 1, "{what}");
        holds(w, &turn.c, chat, &[], &[]).await;
        turn.w.stop().await;
    }
}

/// What a stopped turn leaves: a sent message kept and stopped, every queued one returned.
fn left(turn: &Turn, what: &str) {
    let w = &turn.w;
    let chat = turn.chat.as_str();
    let is_sent = turn.kind != Kind::Next;
    let own: &[&str] = if is_sent { &["own"] } else { &[] };
    assert_eq!(said(w, chat), turn.all(own), "{what}");
    assert_eq!(
        w.starts(chat).len(),
        turn.tasks + usize::from(is_sent),
        "{what}"
    );
    let records = w.d().messages(chat);
    let last = records.iter().rev().find(|r| r["type"] == "taskState");
    let last = last.expect("a task state");
    if is_sent {
        assert_eq!(w.sm(chat), not_ready(), "{what}");
        assert_eq!(last["state"], "stopped", "{what}");
        assert_eq!(last["reason"], "userStopped", "{what}");
    } else {
        assert_eq!(last["state"], "finished", "{what}");
    }
    assert_eq!(w.tt.model_requests().len(), turn.calls, "{what}");
}

/// T-M3-105 (PN4, P1.6 Q7): a Stop during the wait returns every queued message, and stores one that was sent.
#[tokio::test(flavor = "multi_thread")]
async fn t105_a_stop() {
    for kind in KINDS {
        let what = format!("{kind:?}");
        let mut turn = held(kind).await;
        add(&mut turn.c, &turn.chat, "later").await;
        let stopped = turn.c.on("chat.cancel", &turn.chat).await;
        assert_eq!(stopped["result"], json!({}), "{what}: {stopped}");
        turn.taken().await;
        turn.w.quiet().await;
        turn.w.steps.release();
        let returned: &[&str] = if kind == Kind::Next {
            &["own", "later"]
        } else {
            &["later"]
        };
        holds(&turn.w, &turn.c, &turn.chat, &[], returned).await;
        left(&turn, &what);
        let want = if kind == Kind::Next {
            "idle"
        } else {
            "stopped"
        };
        assert_eq!(state(&mut turn.c, &turn.chat).await, want, "{what}");
        for text in returned {
            take_back(&turn.w, &mut turn.c, &turn.chat, text).await;
        }
        holds(&turn.w, &turn.c, &turn.chat, &[], &[]).await;
        left(&turn, &what);
        turn.w.stop().await;
    }
}

/// T-M3-105 (PN4, P1.6 Q7, P1.1 L3): a Quit during the wait does the same, and the next start delivers nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t105_a_quit() {
    for kind in KINDS {
        let what = format!("{kind:?}");
        let mut turn = held(kind).await;
        add(&mut turn.c, &turn.chat, "later").await;
        let quit = json!({
            "reason": "userQuit",
            "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
        });
        let _ = turn.c.ask("daemon.shutdown", quit).await;
        turn.taken().await;
        until("the daemon to stop", || !turn.w.d().daemon.is_running()).await;
        let returned: &[&str] = if kind == Kind::Next {
            &["own", "later"]
        } else {
            &["later"]
        };
        let file = queue(&turn.w, &turn.chat);
        assert_eq!(of(&file, "pending"), list(&[]), "{what}");
        assert_eq!(of(&file, "returned"), list(returned), "{what}");
        left(&turn, &what);
        let Turn {
            w,
            c,
            chat,
            calls,
            tasks,
            ..
        } = turn;
        let w = w.stop().await.on(&Opts::default()).await;
        drop(c);
        let mut turn = Turn {
            c: w.c().await,
            w,
            chat,
            kind,
            asked: None,
            calls,
            tasks,
        };
        turn.w.quiet().await;
        left(&turn, &what);
        for text in returned {
            take_back(&turn.w, &mut turn.c, &turn.chat, text).await;
        }
        holds(&turn.w, &turn.c, &turn.chat, &[], &[]).await;
        turn.w.stop().await;
    }
}

/// Others can read the file but not write it while this is held.
fn no_writes(file: &Path) -> std::fs::File {
    let mut open = std::fs::OpenOptions::new();
    let open = open.read(true).share_mode(1);
    open.open(file).expect("hold the file")
}

/// T-M3-106 (PN4, P1.6 Q3): with nothing recorded every entry is returned, and with all recorded none is.
#[tokio::test(flavor = "multi_thread")]
async fn t106_storing_fails_at_an_end() {
    for (file, recorded, returned) in [
        ("messages.jsonl", &[][..], &["one", "two", "three"][..]),
        ("tasks.jsonl", &["one", "two", "three"], &[]),
    ] {
        let (w, c, chat) = next_turn("fails", &["one", "two", "three"]).await;
        let lock = no_writes(&w.d().chat_dir(&chat).join(file));
        w.steps.release();
        w.quiet().await;
        holds(&w, &c, &chat, &[], returned).await;
        drop(lock);
        let said_then = list(&[&["first"], recorded].concat());
        assert_eq!(said(&w, &chat), said_then, "{file}");
        assert_eq!(w.tt.model_requests().len(), 1, "{file}");
        let held_back = Opts {
            gate: Some(svapna_daemon_lib::ResumeGate::new()),
            ..Opts::default()
        };
        let w = w.restart(&held_back).await;
        assert_eq!(said(&w, &chat), said_then, "{file}");
        assert_eq!(of(&queue(&w, &chat), "returned"), list(returned), "{file}");
        assert_eq!(of(&queue(&w, &chat), "pending"), list(&[]), "{file}");
        assert_eq!(w.tt.model_requests().len(), 1, "{file}");
        let mut a = w.client().await;
        let req = w.run(&mut a, &chat).await;
        let sent = req.body["contents"].to_string();
        for text in ["one", "two", "three"] {
            let times = usize::from(recorded.contains(&text));
            assert_eq!(sent.matches(&format!("\"{text}\"")).count(), times);
        }
        assert_eq!(said(&w, &chat), [said_then, list(&["hi"])].concat());
        w.stop().await;
    }
}

/// A chat whose task, from before clones and memory, was cut off in its run; its files can be changed before the next start.
async fn older_cut_off(label: &str) -> (W, Stopped, String) {
    let w = W::holding(label, &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    let chat = w.chat(&mut a, "pa").await;
    w.tt.push(say("cut").with_step(0, Step::Gate(gate())));
    let sent = w.d().send(&mut a, &chat, "first").await;
    assert!(sent.get("result").is_some(), "{sent}");
    until("the request", || !w.tt.model_requests().is_empty()).await;
    let cut = w.cut_off();
    let file = cut.lab.home.join("chats").join(&chat).join("tasks.jsonl");
    let mut out = String::new();
    for mut record in jsonl(&file) {
        let record = record.as_object_mut().expect("a record");
        record.remove("memory");
        record.remove("startCommit");
        record.insert("systemPromptVersion".to_owned(), json!(1));
        out.push_str(&format!("{}\n", json!(record)));
    }
    put(&file, &out);
    (w, cut, chat)
}

/// T-M3-106 (PN4, P1.6 Q3, Q8): the second of three queued messages can't be stored: the first stays recorded, the others are returned, and none comes twice.
#[tokio::test(flavor = "multi_thread")]
async fn t106_storing_fails_partway() {
    let (old, cut, chat) = older_cut_off("partway").await;
    let entry = |id: &str, spans: Value| json!({ "queueId": id, "spans": spans });
    let typed = |text: &str| json!([{ "text": text, "origin": "typed" }]);
    let file = cut.lab.home.join("chats").join(&chat).join("queue.json");
    let pending = [
        entry("q-one", typed("one")),
        // An entry with no spans is read, but its record is refused.
        entry("q-two", json!([])),
        entry("q-three", typed("three")),
    ];
    let whole = json!({ "v": 1, "pending": pending, "returned": [] });
    put(&file, whole.to_string());
    let held_back = Opts {
        gate: Some(svapna_daemon_lib::ResumeGate::new()),
        ..Opts::default()
    };
    let w = cut.on(&held_back).await;
    w.d().ready().await;
    let mut c = w.c().await;
    w.steps.hold("check");
    let sent = c.say(&chat, "own").await;
    w.steps.held("check").await;
    assert_eq!(of(&queue(&w, &chat), "pending"), ["one", "", "three"]);
    w.steps.release();
    let answer = c.answer(sent).await;
    assert!(answer.get("error").is_some(), "{answer}");
    w.quiet().await;
    holds(&w, &c, &chat, &[], &["", "three"]).await;
    assert_eq!(said(&w, &chat), ["first", "one"]);
    assert_eq!(w.tt.model_requests().len(), 0, "no model call");
    let w = w.restart(&held_back).await;
    assert_eq!(said(&w, &chat), ["first", "one"]);
    let mut a = w.client().await;
    let req = w.run(&mut a, &chat).await;
    let sent = req.body["contents"].to_string();
    assert_eq!(sent.matches("\"one\"").count(), 1, "{sent}");
    assert_eq!(sent.matches("\"three\"").count(), 0, "{sent}");
    assert_eq!(said(&w, &chat), ["first", "one", "hi"]);
    assert_eq!(of(&queue(&w, &chat), "returned"), ["", "three"]);
    assert_eq!(of(&queue(&w, &chat), "pending"), list(&[]));
    w.stop().await;
    old.stop().await;
}

/// T-M3-107 (PN1, PN2): after a task from before clones has run again without one, the next message opens a task that has its memory.
#[tokio::test(flavor = "multi_thread")]
async fn t107_an_older_task_run_again() {
    let (old, cut, chat) = older_cut_off("older-again").await;
    let resume = svapna_daemon_lib::ResumeGate::new();
    let opts = Opts {
        gate: Some(resume.clone()),
        ..Opts::default()
    };
    let w = cut.on(&opts).await;
    w.d().ready().await;
    w.tt.push(say("on again"));
    resume.open();
    until("the resumed run", || !w.tt.model_requests().is_empty()).await;
    w.quiet().await;
    assert_eq!(w.steps.count("check"), 0, "the older task asks nothing");
    assert_eq!(sys(&w.tt.model_requests()[0]), prompt());
    assert_eq!(w.starts(&chat).len(), 1);
    let mut a = w.client().await;
    let req = w.run(&mut a, &chat).await;
    assert_eq!(w.steps.count("check"), 1);
    assert_eq!(slot(&req), Some(mem_in_pa()));
    assert_eq!(w.starts(&chat).len(), 2, "{:?}", w.d().tasks(&chat));
    assert_eq!(w.sm(&chat)["state"], "ok");
    assert_eq!(w.sm(&chat)["commit"], w.head().to_string());
    let next = w.run(&mut a, &chat).await;
    assert_eq!(slot(&next), Some(mem_in_pa()));
    assert_eq!(w.steps.count("check"), 1, "it goes on with that task");
    assert_eq!(w.starts(&chat).len(), 2);
    w.stop().await;
    old.stop().await;
}
