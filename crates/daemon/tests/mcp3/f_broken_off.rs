//! Calls that broke off: sent once, and told as "may have run" when they may have: T-MCP3-25 to 27, 29 and 31.

use std::path::Path;

use serde_json::{Value, json};

use crate::fs::{Flag, Fs, Reply as Page, Seen, Step, answer, text_answer, text_page};
use crate::h24::{Opts, crash_image, model_copy, start_image, start_on};
use crate::marks::inside_and_outside;
use crate::rewrite::{MARK, rewrite, without_marks, without_the_stop};
use crate::s::*;
use crate::support::{Step as Then, Tt, gate, jsonl, say};

/// FS keeps every call until the flag is set.
fn holds_calls(fs: &Fs) -> Flag {
    let flag = Flag::default();
    let held = flag.clone();
    fs.on("tools/call", move |seen| {
        let mut reply = vec![Step::Until(held.clone())];
        reply.extend(text_answer(seen, "too late"));
        reply
    });
    flag
}

fn one_call() -> crate::support::Reply {
    call("GitHub", "read_issue", &json!({ "number": 1 }))
}

/// T-MCP3-25 and 29: a call that fails is never sent again; whether it may have run is said, and the next call works with a card of its own.
#[tokio::test]
async fn t25_sent_once() {
    let mut s = S::new("t25").await;
    let asks = |seen: &Seen| {
        let form = json!({ "mode": "form", "message": "MARK-1 your name?",
            "requestedSchema": { "type": "object", "properties": {} } });
        let question = json!({ "method": "elicitation/create", "params": form });
        let result = json!({ "resultType": "input_required", "requestState": "s1",
            "inputRequests": { "q1": question } });
        answer(seen, result)
    };
    let rows: [(&str, bool, fn(&Seen) -> Page); 5] = [
        ("hangs up", true, |_| Vec::new()),
        ("503", true, |_| text_page(503, "")),
        ("401", false, |_| text_page(401, "")),
        ("429", false, |_| text_page(429, "")),
        ("asks something", true, asks),
    ];
    for (row, may_have_run, reply) in rows {
        let fs = Fs::new();
        fs.on("tools/call", reply);
        let id = s.add(row, &fs, None).await;
        let one = || call(row, "read_issue", &json!({ "number": 1 }));
        let events = s.run([one(), say("ok")], "allowOnce").await;
        assert_eq!(cards(&events).len(), 1, "{row}");
        let text = s.last("error");
        let (_, outside) = inside_and_outside(&text);
        assert_eq!(
            outside.contains(MAY_HAVE_RUN),
            may_have_run,
            "{row}: {text}"
        );
        assert!(
            outside.contains(row) && !outside.contains("MARK-1"),
            "{row}: {text}"
        );
        assert_eq!(fs.sent(), 1, "{row}");
        fs.as_usual();
        let events = s.run([one(), say("ok")], "allowOnce").await;
        assert_eq!(cards(&events).len(), 1, "{row}");
        assert!(s.last("ok").contains("issue 1"), "{row}");
        assert_eq!(fs.sent(), 2, "{row}");
        s.set_on(&id, false).await;
    }
}

/// T-MCP3-26: Stop and turning the server off end a call at once, though the server still holds it, and the agent hears that it may have run.
#[tokio::test]
async fn t26_stop_and_off() {
    let mut s = S::new("t26").await;
    let fs = Fs::new();
    let flag = holds_calls(&fs);
    let id = s.add("GitHub", &fs, None).await;
    s.start([one_call()]).await;
    let card = s.card().await;
    s.answer(&card, "allowOnce").await;
    until("the service has the call", || fs.sent() == 1).await;
    s.stop().await;
    let events = s.end().await;
    assert_eq!(events.last().expect("an end")["state"], "stopped");
    let stopped = s.last("error");
    assert!(stopped.contains(MAY_HAVE_RUN), "{stopped}");

    s.start([one_call(), say("ok")]).await;
    let card = s.card().await;
    s.answer(&card, "allowOnce").await;
    until("the service has the second call", || fs.sent() == 2).await;
    s.set_on(&id, false).await;
    let _ = s.end().await;
    let off = s.last("error");
    assert!(
        off.contains(MAY_HAVE_RUN) && off.contains("turned off"),
        "{off}"
    );
    assert!(!flag.is_set());
    let requests = s.requests();
    let told = told(requests.last().expect("a request"));
    assert_eq!(told, [stopped.as_str(), off.as_str()]);
    assert_eq!(fs.sent(), 2, "nothing was sent again");
    flag.set();
}

/// T-MCP3-26 and 31: Stop ends a program that ignores it, and deleting the chat leaves neither its program nor its copy.
#[tokio::test]
async fn t26_a_program() {
    let mut s = S::new("t26b").await;
    let reports = s.reports("Tickets", &json!({}));
    let _ = s.add_program("Tickets", &reports, &json!([])).await;
    let sleep = json!({ "do": "sleep", "ms": 100_000 });
    s.start([call("Tickets", "read_issue", &sleep)]).await;
    let card = s.card().await;
    s.answer(&card, "allowOnce").await;
    until("the program has the call", || reports.sent() == 1).await;
    s.stop().await;
    let _ = s.end().await;
    assert!(s.last("error").contains(MAY_HAVE_RUN));
    let first = reports.one_run();
    until("the program is gone", || !first.is_running()).await;

    let next = call("Tickets", "read_issue", &json!({ "number": 2 }));
    let _ = s.run([next, say("ok")], "allowOnce").await;
    assert!(s.last("ok").contains("issue 2"));
    assert_eq!((reports.runs().len(), reports.sent()), (2, 2));
    let second = reports.runs().pop().expect("a start");
    assert!(second.is_running(), "it waits for its next use");
    let _ = s.a.done("chat.delete", json!({ "chatId": s.chat })).await;
    assert!(!second.is_running(), "it outlives its chat");
    assert!(!s.clone.exists(), "the copy is still there");
    s.close().await;
}

/// Takes the note that a call began out of a crash image, as if svapna had ended just before it.
fn without_the_note(home: &Path, chat: &str) {
    let path = home.join("chats").join(chat).join("log.jsonl");
    let mut records = jsonl(&path);
    let all = records.len();
    records.retain(|r| r["type"] != "started");
    assert_eq!(records.len(), all - 1, "one call began");
    let text: Vec<String> = records.iter().map(|r| format!("{r}\n")).collect();
    std::fs::write(path, text.concat()).expect("the log");
}

/// T-MCP3-27: after a restart a call with the note that it began may have run, and one without it did not; neither is sent again.
#[tokio::test]
async fn t27_a_restart() {
    let mut s = S::new("t27").await;
    let fs = Fs::new();
    let flag = holds_calls(&fs);
    let _ = s.add("GitHub", &fs, None).await;
    s.start([one_call(), say("never")]).await;
    let card = s.card().await;
    let waiting = crash_image(&s.t.d, "m3-t27a");
    s.answer(&card, "allowOnce").await;
    until("the service has the call", || fs.sent() == 1).await;
    let answered = crash_image(&s.t.d, "m3-t27b");
    without_the_note(&answered.path, &s.chat);
    let begun = crash_image(&s.t.d, "m3-t27c");
    let call_id = card["callId"].as_str().expect("a call");
    let opts = Opts {
        config: Some("[tasks]\nresume_after_restart = false\n".to_owned()),
        ..Opts::default()
    };
    for (row, image, may_have_run) in [
        ("a card waits", waiting, false),
        ("before the note", answered, false),
        ("after the note", begun, true),
    ] {
        let d = start_image(&s.t.w, image, &s.t.d, &opts);
        let mut c = d.client().await;
        let (outcome, text) = model_copy(&d, &s.chat, call_id);
        let want = if may_have_run { "error" } else { "notRun" };
        assert_eq!(outcome, want, "{row}: {text}");
        assert_eq!(text.contains(MAY_HAVE_RUN), may_have_run, "{row}: {text}");
        assert_eq!(text.contains("not run"), !may_have_run, "{row}: {text}");
        d.tt.push(say("ok"));
        let _ = d.run(&mut c, &s.chat, "go on").await;
        let sent = d.tt.model_requests().pop().expect("a request").body;
        assert_eq!(
            told(&sent),
            [text.as_str()],
            "{row}: the agent hears the same"
        );
        assert_eq!(fs.sent(), 1, "{row}: it was sent again");
        let _ = d.daemon.stop().await.expect("stop");
    }
    flag.set();
    let _ = s.end().await;
}

fn is_user_stop(record: &Value) -> bool {
    record["kind"] == "userStopped" || record["reason"] == "userStopped"
}

/// T-431-01 e and f (i426-repairs-tests.md): a tool's own error that reads as svapna's Stop, or that names svapna's mark, is none: the cut run goes on.
#[tokio::test]
async fn t431_01_a_tool_that_says_so() {
    let mut s = S::new("t431").await;
    let rows: [(&str, fn(&Seen) -> Page); 3] = [
        ("the words", |seen| says(seen, "interrupted by the user")),
        ("not run", |seen| {
            says(seen, "not run: interrupted by the user")
        }),
        ("the mark", |seen| {
            let content = json!([{ "type": "text", "text": "it failed" }]);
            let fields = json!({ "content": content, "isError": true, MARK: true,
                "structuredContent": { MARK: true }, "_meta": { MARK: true } });
            answer(seen, fields)
        }),
    ];
    let opts = Opts::default();
    for (row, reply) in rows {
        let fs = Fs::new();
        fs.on("tools/call", reply);
        let _ = s.add(row, &fs, None).await;
        let open = gate();
        let asked = s.requests().len();
        let held = say("x").with_step(0, Then::Gate(open.clone()));
        let one = call(row, "read_issue", &json!({ "number": 1 }));
        s.start([one, held]).await;
        let card = s.card().await;
        s.answer(&card, "allowOnce").await;
        until("its next call", || s.requests().len() == asked + 2).await;
        let _ = s.last("error");
        for is_older in [false, true] {
            let at = format!("{row}, older: {is_older}");
            let image = crash_image(&s.t.d, "m3-t431");
            if is_older {
                rewrite(&image.path, &s.chat, |all| {
                    without_marks(all);
                });
            }
            let tt = Tt::default();
            tt.push(say("Done."));
            let (keys, key) = (s.t.d.keys.clone(), s.t.d.key.clone());
            let d = start_on(&s.t.w, image, tt, keys, key, &opts);
            until(&at, || {
                d.tt.model_requests().len() == 1 && d.daemon.running_tasks() == 0
            })
            .await;
            let all = d.messages(&s.chat);
            assert!(all.iter().any(|one| one["type"] == "resumed"), "{at}");
            assert!(!all.iter().any(is_user_stop), "{at}: {all:#?}");
            let _ = d.daemon.stop().await.expect("stop");
        }
        open.add_permits(1);
        let _ = s.end().await;
    }
}

fn says(seen: &Seen, text: &str) -> Page {
    let content = json!([{ "type": "text", "text": text }]);
    answer(seen, json!({ "content": content, "isError": true }))
}

/// T-431-03 h (i426-repairs-tests.md): a stopped call whose text only says that it may have run is the user's Stop, with no other trace of it.
#[tokio::test]
async fn t431_03_a_stopped_call() {
    let mut s = S::new("t431h").await;
    let fs = Fs::new();
    let flag = holds_calls(&fs);
    let _ = s.add("GitHub", &fs, None).await;
    s.start([one_call()]).await;
    let card = s.card().await;
    s.answer(&card, "allowOnce").await;
    until("the service has the call", || fs.sent() == 1).await;
    s.stop().await;
    let _ = s.end().await;
    assert!(s.last("error").contains(MAY_HAVE_RUN));
    let image = crash_image(&s.t.d, "m3-t431h");
    rewrite(&image.path, &s.chat, |all| {
        let result = all.iter().position(|one| one["type"] == "toolResult");
        all.truncate(result.expect("a result") + 1);
        without_the_stop(all);
    });
    let d = start_image(&s.t.w, image, &s.t.d, &Opts::default());
    let _ = d.client().await;
    let all = d.messages(&s.chat);
    let [.., error, state] = all.as_slice() else {
        panic!("{all:#?}");
    };
    assert!(is_user_stop(error) && is_user_stop(state), "{all:#?}");
    assert!(!all.iter().any(|one| one["type"] == "resumed"));
    assert_eq!(d.tt.model_requests().len(), 0);
    flag.set();
}
