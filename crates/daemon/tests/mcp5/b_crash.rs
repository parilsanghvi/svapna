//! What stands in the chat after svapna ended in the middle of a call, and in a chat from before the lines: T-MCP5-30 and 31.

use std::path::Path;

use serde_json::{Value, json};

use crate::fs::{Flag, Fs, Step, text_answer};
use crate::h::{KEY, Root, Window};
use crate::h24::{self, Opts, crash_image, one, start_image};
use crate::r::*;
use crate::s::*;
use crate::support::{D, jsonl, say};
use crate::w::*;

fn stays_stopped() -> Opts {
    Opts {
        config: Some("[tasks]\nresume_after_restart = false\n".to_owned()),
        ..Opts::default()
    }
}

/// FS keeps every call until the flag is set.
fn holds_calls(fs: &Fs, flag: &Flag) {
    let held = flag.clone();
    fs.on("tools/call", move |seen| {
        let mut reply = vec![Step::Until(held.clone())];
        reply.extend(text_answer(seen, "too late"));
        reply
    });
}

/// Changes one of a chat's files in a copy of the home.
fn change(home: &Path, chat: &str, file: &str, with: impl FnOnce(&mut Vec<Value>)) {
    let path = home.join("chats").join(chat).join(file);
    let mut records = jsonl(&path);
    with(&mut records);
    let text: Vec<String> = records.iter().map(|r| format!("{r}\n")).collect();
    std::fs::write(path, text.concat()).expect("the records");
}

/// A Stop that was noted just before svapna ended.
fn with_a_stop(home: &Path, chat: &str) {
    change(home, chat, "messages.jsonl", |records| {
        let last = records.last().expect("a record").clone();
        let tasks = records.iter().rev().filter(|r| r["type"] == "taskState");
        let task = tasks.map(|r| r["taskId"].clone()).next();
        records.push(json!({
            "v": last["v"], "seq": last["seq"].as_u64().expect("a seq") + 1,
            "type": "cancelRequested", "taskId": task.expect("a task"),
        }));
    });
}

/// The result that a start of svapna gave this call, and what the window hears when it opens the line.
async fn repaired(d: &D, chat: &str, call_id: &Value) -> (Value, Value) {
    // The repair is over once svapna takes a window.
    let mut window = Window::open(d).await;
    let mut records = d.messages(chat).into_iter();
    let result = records.find(|r| r["type"] == "toolResult" && r["callId"] == *call_id);
    let result = result.expect("the repair's result");
    let params = json!({ "chatId": chat, "seq": result["seq"] });
    let opened = window.done("chat.toolResult", params).await;
    (result, opened["outside"].clone())
}

/// T-MCP5-30: a call that a crash cut off has its line from the note that it began, with its server, its tool and its input without keys; one that hadn't begun was not sent; a second start changes nothing.
#[tokio::test]
async fn t30_a_crash_in_the_middle() {
    let mut s = S::new("m5-t30").await;
    let (fs, flag) = (Fs::new(), Flag::default());
    let _ = s.add("GitHub", &fs, Some(KEY)).await;
    holds_calls(&fs, &flag);
    let input = json!({ "number": 2, "note": format!("with {KEY}") });
    s.start([call("GitHub", "post_comment", &input), say("ok")])
        .await;
    let card = s.card().await;
    let waiting = crash_image(&s.t.d, "m5-t30a");
    s.answer(&card, "allowOnce").await;
    until("the service has the call", || fs.sent() == 1).await;
    let asked = crash_image(&s.t.d, "m5-t30b");
    let stopped = crash_image(&s.t.d, "m5-t30c");
    with_a_stop(&stopped.path, &s.chat);
    let unnoted = crash_image(&s.t.d, "m5-t30d");
    change(&unnoted.path, &s.chat, "log.jsonl", |records| {
        records.retain(|r| r["type"] != "started" || r["callId"] != card["callId"]);
    });

    let rows = [
        ("a card waits", waiting, None),
        ("before the note", unnoted, None),
        ("after the note", asked, Some("cutByRestart")),
        ("after a Stop", stopped, Some("stopped")),
    ];
    for (row, image, how) in rows {
        let line = cut_off_line(&s, image, &card["callId"], row).await;
        let Some(how) = how else {
            assert!(!went(&line).1, "{row}: {line}");
            continue;
        };
        let want = json!({
            "how": how, "server": "GitHub", "tool": "post_comment",
            "sent": true, "byRule": false, "isEmpty": false,
        });
        assert_eq!(line, want, "{row}");
    }
    flag.set();
    let _ = s.end().await;
}

/// Starts svapna on the image twice, and gives the line of the call that was cut off.
async fn cut_off_line(s: &S, image: Root, call_id: &Value, row: &str) -> Value {
    let opts = stays_stopped();
    let d = start_image(&s.t.w, image, &s.t.d, &opts);
    let (result, opened) = repaired(&d, &s.chat, call_id).await;
    let line = result["outside"].clone();
    if went(&line).1 {
        assert_eq!(opened["input"]["number"], 2, "{row}: {opened}");
        let note = opened["input"]["note"].as_str().expect("the note");
        assert!(note.starts_with("with ") && !note.contains(KEY), "{row}");
        assert!(!result.to_string().contains(KEY), "{row}");
    }
    let before = d.messages(&s.chat);
    let d = h24::restart(&s.t.w, d, &opts).await;
    assert_eq!(d.messages(&s.chat), before, "{row}: a second start");
    let _ = d.daemon.stop().await.expect("stop");
    line
}

/// T-MCP5-30: a remembered call that a crash cut off ran without a card, and its line says so.
#[tokio::test]
async fn t30_a_remembered_call() {
    let mut s = S::new("m5-t30b").await;
    let (fs, flag) = (Fs::new(), Flag::default());
    let _ = s.add("GitHub", &fs, None).await;
    let _ = remember(&mut s, "GitHub", "read_issue").await;
    holds_calls(&fs, &flag);
    let input = json!({ "number": 2, "note": "with nothing" });
    s.start([call("GitHub", "read_issue", &input), say("ok")])
        .await;
    until("the service has the call", || fs.sent() == 2).await;
    let image = crash_image(&s.t.d, "m5-t30e");
    let began = s.logged("started").pop().expect("a note");
    let line = cut_off_line(&s, image, &began["callId"], "by a rule").await;
    flag.set();
    let _ = s.end().await;
    assert_eq!(went(&line), ("cutByRestart", true));
    assert_eq!(line["byRule"], true, "nobody was asked: {line}");
}

/// T-B2-84 and 86 (B2 CB10a): find in a call that svapna's end cut off: nothing while it runs, then its input from the note on disk, as the opened line shows it, and never the kept key that the agent wrote into it.
#[tokio::test]
async fn t_b2_86_find_in_a_cut_off_call() {
    let mut s = S::new("m5-b2-86").await;
    let (fs, flag) = (Fs::new(), Flag::default());
    let _ = s.add("GitHub", &fs, Some(KEY)).await;
    holds_calls(&fs, &flag);
    let input = json!({ "number": 4711, "note": format!("quagga {KEY} okapi") });
    s.start([call("GitHub", "post_comment", &input), say("ok")])
        .await;
    let card = s.card().await;
    s.answer(&card, "allowOnce").await;
    until("the service has the call", || fs.sent() == 1).await;
    let params = json!({ "chatId": s.chat, "query": "quagga" });
    let found = s.a.done("chat.find", params).await;
    assert_eq!(found["hits"], json!([]), "a call that still runs");

    let image = crash_image(&s.t.d, "m5-b2-86");
    let d = start_image(&s.t.w, image, &s.t.d, &stays_stopped());
    let (result, _) = repaired(&d, &s.chat, &card["callId"]).await;
    let mut own = d.log(&s.chat);
    own.retain(|record| record["callId"] == card["callId"]);
    let kinds: Vec<&Value> = own.iter().map(|record| &record["type"]).collect();
    assert_eq!(kinds, ["started"], "only the note that it began");
    assert!(!own[0].to_string().contains(KEY), "the note on disk");

    let mut window = Window::open(&d).await;
    let params = json!({ "chatId": s.chat, "seq": result["seq"], "withKept": true });
    let opened = window.done("chat.toolResult", params).await["outside"].clone();
    for field in ["fault", "serverText", "kept"] {
        assert!(opened[field].is_null(), "{field}: {opened}");
    }
    let shown = serde_json::to_string_pretty(&opened["input"]).expect("the input");
    let rows = [
        (KEY, 0),
        (&KEY[..20], 0),
        ("quagga", 1),
        ("okapi", 1),
        ("4711", 1),
        ("may have run", 0),
    ];
    for (query, count) in rows {
        let in_shown = shown.matches(query).count();
        assert_eq!(in_shown, count, "{query} in the opened line");
        let params = json!({ "chatId": s.chat, "query": query });
        let found = window.done("chat.find", params).await;
        let want = if count == 0 {
            json!([])
        } else {
            json!([{ "seq": result["seq"], "count": count }])
        };
        assert_eq!(found["hits"], want, "{query}");
        assert!(!found.to_string().contains(KEY), "{query}");
    }
    let _ = d.daemon.stop().await.expect("stop");
    flag.set();
    let _ = s.end().await;
}

/// T-MCP5-31: a chat whose results have no lines opens, comes in order and goes on; the agent hears of the old results what it heard before.
#[tokio::test]
async fn t31_a_chat_from_before() {
    let mut s = S::new("m5-t31").await;
    let fs = Fs::new();
    let _ = s.add("GitHub", &fs, None).await;
    let replies = [
        find("read an issue"),
        call("GitHub", "read_issue", &json!({ "number": 1 })),
        one("list", &json!({})),
        say("ok"),
    ];
    let events = s.run(replies, "allowOnce").await;
    let now = lines(&events);
    assert_eq!(now.len(), 3);
    assert_eq!(now[2], Value::Null, "only outside tools have a line");
    let heard = s.results();

    let image = crash_image(&s.t.d, "m5-t31");
    change(&image.path, &s.chat, "messages.jsonl", |records| {
        let results = records.iter_mut().filter(|r| r["type"] == "toolResult");
        for result in results.filter_map(Value::as_object_mut) {
            result.remove("outside");
        }
    });
    let d = start_image(&s.t.w, image, &s.t.d, &stays_stopped());
    let old = d.messages(&s.chat);
    let mut window = Window::open(&d).await;
    let events = replayed(&d, &s.chat, &mut window).await;
    assert_eq!(events.len(), old.len(), "every record is sent");
    let results = events.iter().filter(|e| e["type"] == "toolResult");
    let names: Vec<&Value> = results
        .inspect(|e| assert_eq!(e.get("outside"), None, "{e}"))
        .map(|e| &e["name"])
        .collect();
    assert_eq!(names, ["find_tool", "call_tool", "list"]);
    for result in old.iter().filter(|r| r["type"] == "toolResult") {
        let params = json!({ "chatId": s.chat, "seq": result["seq"], "withKept": true });
        let opened = window.done("chat.toolResult", params).await;
        assert_eq!(opened, json!({ "modelCopy": result["modelCopy"] }));
    }
    d.tt.push(say("ok"));
    let _ = d.run(&mut window.c, &s.chat, "go on").await;
    let request = d.tt.model_requests().pop().expect("a request").body;
    let texts: Vec<&str> = heard.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(told(&request), texts);
    let _ = d.daemon.stop().await.expect("stop");
}
