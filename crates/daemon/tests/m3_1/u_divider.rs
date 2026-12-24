//! What a closed task's event says of the memories it declared (DV): T-M3-95 to 97.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::memory::StartMemory;

use crate::build::nth;
use crate::fix::*;
use crate::j_tools::rewrite;
use crate::nodes::PA;
use crate::r::{R, lends};
use crate::support::{Client, jsonl, turn};
use crate::t::*;
use crate::w::*;

const CLOSES: [&str; 3] = ["", "task.markDone", "task.close"];

fn has_neither(event: &Value) {
    for key in ["memories", "memoriesMore"] {
        assert_eq!(event.get(key), None, "{event}");
    }
}

/// The chat's newest `taskFinished` as `chat.get` gives it, which a replay must give too.
async fn served(w: &W, chat: &str) -> Value {
    let mut c = w.client().await;
    let got = c.call("chat.get", json!({ "chatId": chat })).await;
    let events = got["result"]["events"].as_array().expect("events").clone();
    let is_close = |e: &&Value| e["event"]["type"] == "taskFinished";
    let close = events.iter().rfind(is_close).expect("a close").clone();
    let from = json!({ "chatId": chat, "afterSeq": 0 });
    let r = c.call("chat.subscribe", from).await;
    assert!(r.get("result").is_some(), "{r}");
    loop {
        let wait = Duration::from_secs(20);
        let note = c.chat_event(chat, wait).await.expect("a replayed event");
        if note["seq"] == close["seq"] {
            assert_eq!(note["event"], close["event"]);
            return note["event"].clone();
        }
    }
}

async fn close_by(w: &W, c: &mut Client, chat: &str, method: &str) {
    let r = c.call(method, json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{method}: {r}");
    w.quiet().await;
}

/// T-M3-95 (DV1, DV3, RC2): the accepted declarations in order with their titles, and nothing of what was only opened or refused, nor the note.
#[tokio::test(flavor = "multi_thread")]
async fn t95_golden() {
    let w = W::holding("divider", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let turns: [&[Value]; 5] = [
        &[mo(A1)],
        &[mo(A3)],
        &[mo(A1)],
        &[noted(&[A1, A4, "n0n0n0n0"], "NOTE-TEXT")],
        &[ma(&[A4, U1])],
    ];
    calls_and_fin(&w, &mut c, &chat, &turns).await;
    let event = served(&w, &chat).await;
    assert_eq!(
        event["memories"],
        json!([
            { "id": "0d4vh8tr", "scope": "project", "title": "Snapshot tests need a flag" },
            { "id": "7k2m9qxa", "scope": "user", "title": "Prefers small commits" },
        ])
    );
    assert_eq!(event.get("memoriesMore"), None);
    assert_eq!(closed(&w, &chat)["memories"], event["memories"]);
    assert!(!event.to_string().contains("NOTE-TEXT"));
    for item in fm(&w, &chat)["declared"].as_array().expect("declared") {
        assert_eq!(item.get("title"), None, "{item}");
    }
    nothing_stored_is_sent(&w, &mut c, &chat).await;
    w.stop().await;
}

/// T-M3-95 (DV1, DV3, M3-A19): a task that declared nothing has neither key, whatever else it did with memory.
#[tokio::test(flavor = "multi_thread")]
async fn t95_nothing_declared() {
    let w = W::holding("undeclared", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let opened = [mo(A1)];
    let refused = [ma(&[A4, "n0n0n0n0"])];
    let tasks: [&[&[Value]]; 3] = [&[], &[&opened], &[&refused]];
    for turns in tasks {
        calls_and_fin(&w, &mut c, &chat, turns).await;
        has_neither(&served(&w, &chat).await);
    }
    lose(&w);
    let got = calls_and_fin(&w, &mut c, &chat, &[&[ma(&[A1])]]).await;
    assert_eq!(got[0].answer(), ("ok", OUT));
    assert_eq!(fm(&w, &chat)["state"], "unavailable");
    has_neither(&served(&w, &chat).await);
    assert_eq!(finished(&w, &chat).len(), 4);
    w.stop().await;
}

/// T-M3-95 (DV1): fifty are named, in the order they were declared, and the rest counted.
#[tokio::test(flavor = "multi_thread")]
async fn t95_the_most() {
    let tree = sized(&[], &[100; 51]);
    let u = Arc::new(U::of("many", &tree));
    let mut ids: Vec<String> = (0..51).map(|n| nth('h', n)).collect();
    let start: StartMemory = serde_json::from_value(json!({
        "state": "ok", "commit": u.lab.mem.commit.to_string(),
        "shown": { "user": [], "project": ids }, "cut": false, "offered": true,
    }))
    .expect("a start record");
    ids.reverse();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let want: Vec<Value> = ids[..50]
        .iter()
        .map(|id| {
            let title = tree.node(&format!("PA/nodes/{id}")).title;
            json!({ "id": id, "scope": "project", "title": title })
        })
        .collect();
    for over in [false, true] {
        let r = R::with(Some(lends(&u)), PA, &start);
        let turns: [&[Value]; 2] = [&[ma(&ids[..50])], &[ma(&ids[50..])]];
        let turns = if over { &turns[..] } else { &turns[..1] };
        let got = r.calls(turns).await;
        assert!(got.iter().all(|g| g.outcome == "ok"), "{got:#?}");
        let event = r.finish().await;
        assert_eq!(event["memories"], json!(want), "{over}");
        let more = over.then(|| json!(1));
        assert_eq!(event.get("memoriesMore"), more.as_ref());
    }
}

/// T-M3-96, 95 (DV2, M3-A19): when memory is gone, started again or held at the close, each kind of close names the declared memories with their titles, and reads nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t96_no_close_reads_memory() {
    fn away(w: &W, how: &str) {
        match how {
            "lost" => lose(w),
            "fresh" => {
                lose(w);
                w.repo().start_fresh().expect("a fresh start");
            }
            _ => {
                for step in ["check", "tree", "user/root", "PA/root"] {
                    w.steps.hold(step);
                }
                for step in ["PA/0d4vh8tr", "user/7k2m9qxa"] {
                    w.steps.hold(step);
                }
            }
        }
        w.steps.taken();
    }
    for how in ["lost", "fresh", "held"] {
        for method in CLOSES {
            let what = format!("{how} {method}");
            let w = W::holding("away", &mem(), &Opts::default()).await;
            let mut c = w.client().await;
            let chat = w.chat(&mut c, "pa").await;
            let declare = [ma(&[A1, U1])];
            if method.is_empty() {
                let turns: [&[Value]; 2] = [&declare, &[finish()]];
                staged_to(&w, &mut c, &chat, &turns, "finished", |n| {
                    if n == 1 {
                        away(&w, how);
                    }
                })
                .await;
            } else {
                calls(&w, &mut c, &chat, &[&declare]).await;
                away(&w, how);
                close_by(&w, &mut c, &chat, method).await;
            }
            assert_eq!(w.steps.taken(), Vec::<String>::new(), "{what}");
            let event = served(&w, &chat).await;
            assert_eq!(event["memories"], named(&[A1, U1]), "{what}");
            assert_eq!(finished(&w, &chat).len(), 1, "{what}");
            w.stop().await;
        }
    }
}

/// T-M3-96 (DV2, RC1, MN7): the title is the pinned commit's whenever the memory is edited, is sent as it is stored, and is nowhere but in its call's record and the close.
#[tokio::test(flavor = "multi_thread")]
async fn t96_the_pinned_title() {
    let titled = |title: &str| {
        mem().with(|t| {
            t.edit("PA/nodes/0d4vh8tr", |n| n.title = title.to_owned());
        })
    };
    let versions = ["a < b & c", "Second", "Third", "Fourth"].map(titled);
    let w = W::holding("titles", &versions[0], &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let turns: [&[Value]; 2] = [&[ma(&[A1])], &[ma(&[U1, A1])]];
    let got = staged(&w, &mut c, &chat, &turns, |n| {
        w.edit(&versions[n], &versions[n + 1]);
    })
    .await;
    let kept = |id: &str, scope: &str, title: &str| json!([{ "id": id, "scope": scope, "inRoot": true, "opened": false, "title": title }]);
    assert_eq!(
        got[0].memory["applied"],
        kept(A1, "project", "a < b & c"),
        "declared after the edit"
    );
    assert_eq!(
        got[1].memory["applied"],
        kept(U1, "user", "Prefers small commits")
    );
    assert_eq!(got[0].text, format!("{A1}: recorded"));
    assert_eq!(got[0].display, "memory_applied: 1 recorded");
    calls_and_fin(&w, &mut c, &chat, &[]).await;
    let want = json!([
        { "id": A1, "scope": "project", "title": "a < b & c" },
        { "id": U1, "scope": "user", "title": "Prefers small commits" },
    ]);
    assert_eq!(served(&w, &chat).await["memories"], want);
    w.edit(&versions[2], &versions[3]);
    w.task(&mut c, &chat).await;

    let nowhere = |text: &str| {
        for title in ["b & c", "u0026 c", "Prefers small commits"] {
            assert!(!text.contains(title), "{title} in {text}");
        }
    };
    for req in w.tt.model_requests() {
        nowhere(&req.body["contents"].to_string());
    }
    for record in w.d().tasks(&chat) {
        nowhere(&record.to_string());
    }
    let is_applied = |r: &Value| r["type"] == "toolResult" && r["name"] == "memory_applied";
    for mut record in w.d().messages(&chat) {
        if is_applied(&record) {
            record.as_object_mut().expect("a record").remove("memory");
        } else if record["type"] == "taskFinished" {
            record.as_object_mut().expect("a record").remove("memories");
        }
        nowhere(&record.to_string());
    }
    let w = w.restart(&Opts::default()).await;
    let first = w.d().messages(&chat);
    let first = first.iter().find(|r| r["type"] == "taskFinished");
    assert_eq!(first.expect("the close")["memories"], want);
    w.stop().await;
}

/// T-M3-96 (MA2, MA3, MA4, DV2): a title held past the bound or gone from the disk is left out, and the call is otherwise the one that read it; what was read before it stays, and it isn't read later.
#[tokio::test(flavor = "multi_thread")]
async fn t96_a_title_that_cannot_be_read() {
    for held in [true, false] {
        let w = W::holding("unread", &mem(), &Opts::default()).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, "pa").await;
        let object = {
            let lab = w.lab();
            lab.loose(lab.id_at(w.head(), "user/nodes/7k2m9qxa.md"))
        };
        assert!(object.exists());
        let turns: [&[Value]; 3] = [&[ma(&[A3, U1])], &[ma(&[U1])], &[finish()]];
        let mut asked = Instant::now();
        let mut took = Duration::ZERO;
        let got = staged_to(&w, &mut c, &chat, &turns, "finished", |n| match n {
            0 if held => {
                w.steps.hold("user/7k2m9qxa");
                asked = Instant::now();
            }
            0 => {
                let object = object.clone();
                w.steps.before("user/7k2m9qxa", move || {
                    std::fs::remove_file(&object).expect("the object");
                });
                asked = Instant::now();
            }
            1 => {
                took = asked.elapsed();
                w.steps.release();
                w.steps.taken();
            }
            _ => assert_eq!(w.steps.count("user/7k2m9qxa"), 0, "{held}"),
        })
        .await;
        assert!(took < Duration::from_secs(20), "{held}: {took:?}");
        let recorded = format!("{A3}: recorded\n{U1}: recorded");
        assert_eq!(got[0].answer(), ("ok", recorded.as_str()), "{held}");
        assert_eq!(got[0].display, "memory_applied: 2 recorded", "{held}");
        assert_eq!(got[0].memory["refused"], json!([]), "{held}");
        let applied = json!([
            { "id": A3, "scope": "project", "inRoot": true, "opened": false, "title": title(A3) },
            { "id": U1, "scope": "user", "inRoot": true, "opened": false },
        ]);
        assert_eq!(got[0].memory["applied"], applied, "{held}");
        if held {
            assert_eq!(got[1].text, format!("{U1}: recorded"));
        }
        assert_eq!(got[1].memory["applied"], json!([]), "{held}");
        let mut want = named(&[A3, U1]);
        want[1].as_object_mut().expect("an item").remove("title");
        assert_eq!(served(&w, &chat).await["memories"], want, "{held}");
        w.stop().await;
    }
}

/// T-M3-96, 78 (MA2, PN4, P1.5 S2): a Stop while the ids are being judged leaves the call not run and nothing recorded; one while a title is being read leaves the title out, and the call ends as it would have. Either way the run stops at once.
#[tokio::test(flavor = "multi_thread")]
async fn t96_a_stop_while_a_title_is_held() {
    let w = W::holding("title-stop", &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    for (held, judged) in [("tree", false), ("PA/0d4vh8tr", true)] {
        let mut quickest = Duration::MAX;
        for _ in 0..3 {
            let chat = w.chat(&mut a, "pa").await;
            w.run(&mut a, &chat).await;
            let open = crate::support::gate();
            let step = crate::support::Step::Gate(Arc::clone(&open));
            let asked = w.tt.model_requests().len();
            w.tt.push(turn(&[ma(&[A1])], "STOP").with_step(0, step));
            let mut c = w.c().await;
            let sent = c.say(&chat, "go").await;
            c.answer(sent).await;
            until("the request", || w.tt.model_requests().len() > asked).await;
            w.steps.hold(held);
            open.add_permits(1);
            w.steps.held(held).await;
            let began = Instant::now();
            assert_eq!(c.on("chat.cancel", &chat).await["result"], json!({}));
            w.quiet().await;
            quickest = quickest.min(began.elapsed());
            w.steps.release();
            assert_eq!(w.tt.model_requests().len(), asked + 1, "{held}");
            let records = w.d().messages(&chat);
            let state = records.iter().rfind(|r| r["type"] == "taskState");
            assert_eq!(state.expect("a state")["state"], "stopped", "{held}");
            let got = results(&w, &chat);
            assert_eq!(got.len(), 1);
            if judged {
                let recorded = format!("{A1}: recorded");
                assert_eq!(got[0].answer(), ("ok", recorded.as_str()));
                assert_eq!(got[0].display, "memory_applied: 1 recorded");
                let applied =
                    json!([{ "id": A1, "scope": "project", "inRoot": true, "opened": false }]);
                assert_eq!(got[0].memory["applied"], applied);
            } else {
                assert_eq!(got[0].outcome, "notRun");
                assert_eq!((&got[0].memory, &got[0].at), (&Value::Null, &Value::Null));
            }
            a = w.client().await;
            calls_and_fin(&w, &mut a, &chat, &[]).await;
            let want = judged.then(|| json!([{ "id": A1, "scope": "project" }]));
            assert_eq!(closed(&w, &chat).get("memories"), want.as_ref(), "{held}");
        }
        assert!(quickest < Duration::from_secs(4), "{held}: {quickest:?}");
    }
    w.stop().await;
}

/// T-M3-96 (DV2, M2 TX6): a title the app couldn't show as a line is left out of the record and the event, and the memory is still named.
#[tokio::test(flavor = "multi_thread")]
async fn t96_a_title_that_is_no_line() {
    let tree = mem().with(|t| {
        t.edit("PA/nodes/0d4vh8tr", |n| {
            n.title = "turned\u{202E}round".to_owned();
        });
    });
    let u = Arc::new(U::of("no-line", &tree));
    let r = R::on(&u, PA).await;
    let got = r.call(ma(&[A1, U1])).await;
    assert_eq!(got.text, format!("{A1}: recorded\n{U1}: recorded"));
    let first = json!({ "id": A1, "scope": "project", "inRoot": true, "opened": false });
    assert_eq!(got.memory["applied"][0], first);
    assert_eq!(got.memory["applied"][1]["title"], title(U1));
    let mut want = named(&[A1, U1]);
    want[0].as_object_mut().expect("an item").remove("title");
    let event = r.finish().await;
    assert_eq!(event["memories"], want);
    assert!(!event.to_string().contains("turned"));
}

/// T-M3-97 (DV4): a close stored before the field was there is replayed without it, and nothing is written for it.
#[tokio::test(flavor = "multi_thread")]
async fn t97_older_events() {
    let w = W::holding("older", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    calls_and_fin(&w, &mut c, &chat, &[&[ma(&[A1])]]).await;
    let stopped = w.stop().await;
    let home = stopped.lab.home.clone();
    rewrite(&home, &chat, "messages.jsonl", |mut all| {
        for record in &mut all {
            if record["type"] == "taskFinished" {
                let gone = record.as_object_mut().expect("a record").remove("memories");
                assert!(gone.is_some());
            }
            if record["name"] == "memory_applied" && record["type"] == "toolResult" {
                let first = record["memory"]["applied"][0].as_object_mut();
                first.expect("an item").remove("title").expect("a title");
            }
        }
        all
    });
    let file = home.join("chats").join(&chat).join("messages.jsonl");
    let before = jsonl(&file);
    let w = stopped.on(&Opts::default()).await;
    has_neither(&served(&w, &chat).await);
    assert_eq!(w.d().messages(&chat), before);
    w.stop().await;
}

/// T-AO-26 (P2.5 AO2, DV1): a task that only answered names and stores the memories it declared as a `finish_task` close does.
#[tokio::test(flavor = "multi_thread")]
async fn ao26_a_silent_close() {
    let w = W::holding("silent", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let mut kept = Vec::new();
    for by in ["harness", "agent"] {
        let chat = w.chat(&mut c, "pa").await;
        let turns: [&[Value]; 2] = [&[mo(A1)], &[ma(&[A1, U1])]];
        if by == "agent" {
            calls_and_fin(&w, &mut c, &chat, &turns).await;
        } else {
            for parts in turns {
                w.tt.push(turn(parts, "STOP"));
            }
            w.tt.push(crate::support::say("Like this."));
            ended(&w, &mut c, &chat, "finished").await;
        }
        let event = served(&w, &chat).await;
        assert_eq!(event["by"], by);
        assert_eq!(event["memories"], named(&[A1, U1]));
        assert_eq!(finished(&w, &chat).len(), 1);
        kept.push(fm(&w, &chat));
    }
    let bare = |v: &Value| {
        let mut v = v.clone();
        for list in ["declared", "opened"] {
            for d in v[list].as_array_mut().expect(list) {
                d.as_object_mut().expect("one").remove("at");
            }
        }
        v
    };
    assert_eq!(bare(&kept[0]), bare(&kept[1]));
    w.stop().await;
}
