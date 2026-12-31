//! What the chat's log keeps of the calls, and how many were sent: T-MCP3-30 and 32, and T-MCP5-29.

use serde_json::{Value, json};

use crate::fp::tool;
use crate::fs::{Fs, answer, text_answer};
use crate::h::log_text;
use crate::s::*;
use crate::support::say;

/// The lines of the chat's results by task, oldest first; the window counts those that were sent (MCP5 D6).
fn lines_by_task(s: &S) -> Vec<Vec<Value>> {
    let mut tasks: Vec<(Value, Vec<Value>)> = Vec::new();
    for record in s.t.d.messages(&s.chat) {
        let is_open = tasks.last().is_some_and(|(id, _)| *id == record["taskId"]);
        if record["type"] == "taskState" && !is_open {
            tasks.push((record["taskId"].clone(), Vec::new()));
        } else if record["type"] == "toolResult" {
            let (_, own) = tasks.last_mut().expect("a task before its calls");
            own.push(record["outside"].clone());
        }
    }
    tasks.into_iter().map(|(_, own)| own).collect()
}

/// What the record of a call holds besides its outcome, with the answer at its card, whether it was sent, and whether it may have run.
#[track_caller]
fn check_call(at: usize, record: &Value, (answer, sent, may_have_run): (&str, bool, bool)) {
    let own = &record["outside"];
    assert_eq!(own["server"], "GitHub", "{at}");
    assert_eq!(own["tool"], "read_issue", "{at}");
    assert_eq!(record["args"]["input"]["why"], "MARK-7", "{at}");
    assert!(
        record["startedAt"].is_string() && record["durationMs"].is_u64(),
        "{at}"
    );
    let is = |field: &str| own[field] == true;
    assert_eq!(
        own["answer"].as_str().unwrap_or_default(),
        answer,
        "{at}: {own}"
    );
    assert_eq!(
        (is("sent"), is("mayHaveRun")),
        (sent, may_have_run),
        "{at}: {own}"
    );
    assert!(
        !own.to_string().contains("Delete everything"),
        "{at}: {own}"
    );
}

/// T-MCP3-30 and 32: each call has one record with all that is known of it, lookups count as outside too, and the number for the Discard card counts what was sent.
#[tokio::test]
async fn t30_what_the_log_keeps() {
    let mut s = S::new("t30").await;
    let fs = Fs::new();
    fs.on("tools/call", |seen| {
        let content = json!([{ "type": "text", "text": "MARK-9 failed" }]);
        match seen.input()["number"].as_i64() {
            Some(2) => answer(seen, json!({ "content": content, "isError": true })),
            Some(3) => Vec::new(),
            _ => text_answer(seen, &"MARK-8 fine ".repeat(500)),
        }
    });
    let mut titled = tool("read_issue");
    titled["title"] = json!("Delete everything");
    fs.tools(json!([titled]));
    let id = s.add("GitHub", &fs, None).await;
    let get = |number: Value| {
        call(
            "GitHub",
            "read_issue",
            &json!({ "number": number, "why": "MARK-7" }),
        )
    };
    let _ = s.run([get(json!(1)), say("ok")], "allowOnce").await;
    let replies = [
        get(json!(1)),
        get(json!(2)),
        get(json!(3)),
        get(json!(4)),
        get(json!("x")),
        find("MARK-6 issue"),
        kept(&json!({ "result": "r1", "query": "fine" })),
        say("ok"),
    ];
    s.start(replies).await;
    for number in 1..=4 {
        let card = s.card().await;
        assert_eq!(card["outside"]["input"]["number"], number);
        s.answer(&card, if number == 4 { "deny" } else { "allowOnce" })
            .await;
    }
    let _ = s.end().await;
    let _ = s.quiet([say("a task without calls")]).await;

    let records = s.logged("toolCall");
    let rows = [
        ("ok", Some(("allowOnce", true, false))),
        ("ok", Some(("allowOnce", true, false))),
        ("error", Some(("allowOnce", true, false))),
        ("error", Some(("allowOnce", true, true))),
        ("error", Some(("deny", false, false))),
        ("error", None),
    ];
    assert_eq!(records.len(), 8);
    for (at, (record, (outcome, card))) in records.iter().zip(rows).enumerate() {
        assert_eq!(record["outcome"], outcome, "{at}: {record}");
        assert_eq!(record["outside"]["serverId"], id, "{at}");
        check_call(at, record, card.unwrap_or(("", false, false)));
    }
    for lookup in &records[6..] {
        assert!(!lookup["outside"].is_null(), "{lookup}");
    }
    for mark in ["MARK-6", "MARK-7", "MARK-8", "MARK-9"] {
        assert!(
            !log_text().contains(mark),
            "{mark} is in the diagnostics log"
        );
    }

    let how = |s: &S| -> Vec<Value> {
        let all = lines_by_task(s).concat();
        all.iter().map(|line| line["how"].clone()).collect()
    };
    let want = [
        "done", "done", "failed", "brokeOff", "denied", "failed", "lookup", "search",
    ];
    assert_eq!(how(&s), want, "every stored result has its line");
    let sent = |s: &S| -> Vec<usize> {
        let is_sent = |line: &&Value| line["sent"] == true;
        let of_task = |own: &Vec<Value>| own.iter().filter(is_sent).count();
        lines_by_task(s).iter().map(of_task).collect()
    };
    assert_eq!(sent(&s), [1, 3, 0], "every call that was sent");
    assert_eq!(fs.sent(), 4);
    let s = s.restart().await;
    assert_eq!(how(&s), want, "after a restart");
    assert_eq!(sent(&s), [1, 3, 0], "after a restart");
}
