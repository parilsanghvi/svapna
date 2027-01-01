//! The line of a call in the chat: T-MCP5-25 to 28 and 43.

use serde_json::{Value, json};

use crate::fs::{Flag, Fs, Reply as Page, Seen, Step, answer, error, text_answer, text_page};
use crate::h::Window;
use crate::h24::{one, rid};
use crate::r::*;
use crate::s::*;
use crate::support::{Reply, say};
use crate::w::*;

fn get(number: i64) -> Reply {
    call("GitHub", "read_issue", &json!({ "number": number }))
}

/// FS answers as the input's number says; from 6 on it is fine.
fn by_number(seen: &Seen) -> Page {
    let content = json!([{ "type": "text", "text": "MARK-1 no such issue" }]);
    match seen.input()["number"].as_i64() {
        Some(2) => answer(seen, json!({ "content": content, "isError": true })),
        Some(3) => error(seen, 200, -32000, "MARK-1 wrong", &Value::Null),
        Some(4) => Vec::new(),
        Some(5) => text_page(401, ""),
        _ => text_answer(seen, "fine"),
    }
}

/// T-MCP5-25 and 43: a call that was answered at its card has a line with exactly what is known of it; it is stored, and a window that opens later gets the same.
#[tokio::test]
async fn t25_after_the_card() {
    let mut s = S::new("m5-t25").await;
    let fs = Fs::new();
    fs.on("tools/call", by_number);
    let _ = s.add("GitHub", &fs, None).await;
    let rows = [
        (1, "allowOnce", "done"),
        (2, "allowOnce", "failed"),
        (3, "allowOnce", "failed"),
        (5, "allowOnce", "failed"),
        (4, "allowOnce", "brokeOff"),
        (1, "deny", "denied"),
    ];
    let mut told = Vec::new();
    for (number, answer, how) in rows {
        let before = fs.sent();
        let line = line_of(&mut s, get(number), answer).await;
        let want = json!({
            "how": how, "server": "GitHub", "tool": "read_issue",
            "sent": answer != "deny", "byRule": false, "isEmpty": false,
        });
        assert_eq!(line, want, "{number} {answer}");
        let sent = usize::from(answer != "deny");
        assert_eq!(fs.sent(), before + sent, "{number} {answer}");
        told.push(line);
    }
    assert_eq!(lines(&s.t.d.messages(&s.chat)), told);
    let s = s.restart().await;
    let mut later = Window::open(&s.t.d).await;
    assert_eq!(lines(&replayed(&s.t.d, &s.chat, &mut later).await), told);
}

/// T-MCP5-25: Stop and a switch in the middle of a call are told apart, and a Stop at the card is no call that was sent.
#[tokio::test]
async fn t25_in_the_middle() {
    let mut s = S::new("m5-t25b").await;
    let (fs, flag) = (Fs::new(), Flag::default());
    let held = flag.clone();
    fs.on("tools/call", move |_| vec![Step::Until(held.clone())]);
    let id = s.add("GitHub", &fs, None).await;

    s.start([get(1)]).await;
    let card = s.card().await;
    s.answer(&card, "allowOnce").await;
    until("the service has the call", || fs.sent() == 1).await;
    s.stop().await;
    let events = s.end().await;
    assert_eq!(went(&lines(&events)[0]), ("stopped", true));

    s.start([get(2), say("ok")]).await;
    let card = s.card().await;
    s.answer(&card, "allowOnce").await;
    until("the service has the second call", || fs.sent() == 2).await;
    s.set_on(&id, false).await;
    let events = s.end().await;
    assert_eq!(went(&lines(&events)[0]), ("brokeOff", true));
    flag.set();

    s.set_on(&id, true).await;
    s.start([get(3)]).await;
    let _ = s.card().await;
    s.stop().await;
    let events = s.end().await;
    let line = &lines(&events)[0];
    assert!(!matches!(went(line), (_, true) | ("done", _)), "{line}");
    assert_eq!(fs.sent(), 2);
}

/// T-MCP5-25: what svapna refuses, what a rule blocks and what doesn't start are told apart, and none of it was sent.
#[tokio::test]
async fn t25_nothing_was_sent() {
    let mut s = S::new("m5-t25c").await;
    let (fs, dead) = (Fs::new(), Fs::new());
    let id = s.add("GitHub", &fs, None).await;
    let _ = s.add("Dead", &dead, None).await;
    dead.close();
    let reports = s.reports("Tickets", &json!({ "exit": 3 }));
    let _ = s.add_program("Tickets", &reports, &json!([])).await;
    let open = json!([{ "text": "<your-id>" }]);
    let _ = s.add_program("Open", &reports, &open).await;
    let blocked = s.add_program("Blocked", &reports, &json!([])).await;
    add_rule(&mut s, 1, "deny", &id, Some("delete_repo")).await;
    add_rule(&mut s, 2, "deny", &blocked, None).await;

    let input = json!({ "number": 1 });
    let secret = json!({ "path": ".env" });
    let rows = [
        (call("GitHub", "read_issue", &secret), "GitHub", "failed"),
        (
            call("GitHub", "read_issue", &json!({ "number": "x" })),
            "GitHub",
            "failed",
        ),
        (call("GitHub", "no_such", &input), "GitHub", "failed"),
        (call("Open", "read_issue", &input), "Open", "failed"),
        (call("Nobody", "read_issue", &input), "", "failed"),
        (
            one("call_tool", &json!({ "tool": "x", "input": {} })),
            "",
            "failed",
        ),
        (call("GitHub", "delete_repo", &input), "GitHub", "blocked"),
        (call("Blocked", "read_issue", &input), "Blocked", "blocked"),
        (
            call("Tickets", "read_issue", &input),
            "Tickets",
            "notStarted",
        ),
        (call("Dead", "read_issue", &input), "Dead", "notStarted"),
    ];
    let mut wrong = Vec::new();
    for (row, (used, server, how)) in rows.into_iter().enumerate() {
        let line = line_of(&mut s, used, "deny").await;
        let names_it = server.is_empty() || line["server"] == server;
        if went(&line) != (how, false) || !names_it {
            wrong.push(format!("{row}, {server}, {how}: {line}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!((fs.sent(), dead.sent()), (0, 0));
    assert_eq!(reports.runs().len(), 1, "only Tickets was started");
    s.close().await;
}

/// T-MCP5-26: "by a rule" is what ran without a card, however it ended, and "blocked" only what a rule stopped.
#[tokio::test]
async fn t26_who_decided() {
    let mut s = S::new("m5-t26").await;
    let fs = Fs::new();
    fs.on("tools/call", by_number);
    let id = s.add("GitHub", &fs, None).await;
    let _ = remember(&mut s, "GitHub", "read_issue").await;
    let own = s.t.d.home().join("rules").display().to_string();
    let into_svapna = call("GitHub", "read_issue", &json!({ "path": own }));
    // After the one that broke off the tool asks again in the same task (MCP4 V7).
    let used = [get(1), get(2), get(4), get(1), into_svapna, say("ok")];
    let events = s.run(used, "allowOnce").await;
    assert_eq!(cards(&events).len(), 2);
    add_rule(&mut s, 1, "ask", &id, Some("delete_repo")).await;
    add_rule(&mut s, 2, "deny", &id, Some("post_comment")).await;
    let refused = [
        call("GitHub", "delete_repo", &json!({ "path": ".env" })),
        call("GitHub", "post_comment", &json!({ "number": 1 })),
        say("ok"),
    ];
    let _ = s.quiet(refused).await;

    let all = lines(&s.t.d.messages(&s.chat));
    let told: Vec<(&str, bool)> = all
        .iter()
        .map(|line| (went(line).0, line["byRule"] == true))
        .collect();
    let want = [
        ("done", false),
        ("done", true),
        ("failed", true),
        ("brokeOff", true),
        ("done", false),
        ("done", false),
        ("failed", false),
        ("blocked", false),
    ];
    assert_eq!(told, want);
    let record = s.logged("toolCall").pop().expect("a record");
    assert_eq!(record["outside"]["rule"], rid(2), "the rule that blocks it");
}

/// What FS gives back for a number: the content of its answer.
fn content(number: i64) -> Value {
    let text = |text: &str| json!({ "type": "text", "text": text });
    let picture = json!({ "type": "image", "data": "aGk=", "mimeType": "image/png" });
    let sound = json!({ "type": "audio", "data": "aGk=", "mimeType": "audio/wav" });
    let zip = json!({ "uri": "file:///a.bin", "mimeType": "application/zip", "blob": "aGk=" });
    let file = json!({ "type": "resource", "resource": zip });
    match number {
        1 => json!([text(&"x".repeat(4_000))]),
        2 => json!([text(&"x".repeat(4_001))]),
        3 => json!([text(&"0123456789abcde\n".repeat(65_537))]),
        4 => json!([picture]),
        5 => json!([text("first"), picture, picture, sound, file]),
        6 => json!([]),
        7 => json!([text("")]),
        _ => json!([text(&"x".repeat(5_000))]),
    }
}

/// T-MCP5-27: what the agent didn't get of a result stands in the line: shortened, lost, left out by kind, or nothing at all.
#[tokio::test]
async fn t27_what_is_missing() {
    let mut s = S::new("m5-t27").await;
    let fs = Fs::new();
    fs.on("tools/call", |seen| {
        let number = seen.input()["number"].as_i64().unwrap_or_default();
        let result = json!({ "content": content(number), "isError": number == 8 });
        answer(seen, result)
    });
    let _ = s.add("GitHub", &fs, None).await;
    let calls = (1..=8).map(get).chain([say("ok")]);
    let events = s.run(calls, "allowOnce").await;
    let none = Value::Null;
    let want = [
        (none.clone(), none.clone(), false),
        (json!("shortened"), none.clone(), false),
        (json!("lost"), none.clone(), false),
        (
            none.clone(),
            json!({ "pictures": 1, "sounds": 0, "files": 0 }),
            false,
        ),
        (
            none.clone(),
            json!({ "pictures": 2, "sounds": 1, "files": 1 }),
            false,
        ),
        (none.clone(), none.clone(), true),
        (none.clone(), none.clone(), true),
        (none.clone(), none, false),
    ];
    let told: Vec<(Value, Value, bool)> = lines(&events)
        .iter()
        .map(|line| {
            let is_empty = line["isEmpty"] == true;
            (line["cut"].clone(), line["leftOut"].clone(), is_empty)
        })
        .collect();
    assert_eq!(told, want);
}

/// T-MCP5-28: lookups, searches and reads have lines of their own, never sent; a wrong question keeps its kind, and svapna's sentence is there when the line is opened.
#[tokio::test]
async fn t28_lookups_searches_and_reads() {
    let mut s = S::new("m5-t28").await;
    let fs = Fs::new();
    fs.on("tools/call", |seen| {
        text_answer(seen, &"MARK-2 ".repeat(1_000))
    });
    let _ = s.add("GitHub", &fs, None).await;
    let _ = s.run([get(1), say("ok")], "allowOnce").await;
    let rows = [
        (json!({ "query": "read issue" }), "lookup", true),
        (json!({ "query": "" }), "lookup", true),
        (json!({ "query": "zebraquill" }), "lookup", true),
        (json!({ "result": "r1", "query": "MARK-2" }), "search", true),
        (json!({ "result": "r1", "position": 10 }), "read", true),
        (json!({ "result": "r1", "query": "ZEBRA" }), "search", false),
        (
            json!({ "result": "r1", "position": 9_000_000 }),
            "read",
            false,
        ),
        (json!({ "result": "r99" }), "read", false),
        (
            json!({ "result": "r1", "query": "x", "position": 1 }),
            "",
            false,
        ),
    ];
    let mut wrong = Vec::new();
    for (question, how, is_good) in rows {
        let events = s.quiet([kept(&question), say("ok")]).await;
        let line = lines(&events).remove(0);
        let (told, sent) = went(&line);
        let fits = if how.is_empty() {
            matches!(told, "lookup" | "search" | "read")
        } else {
            let query = |of: &Value| of["query"].as_str().unwrap_or_default().to_owned();
            told == how && query(&line) == query(&question)
        };
        if !fits || sent || line["byRule"] == true {
            wrong.push(format!("{question}: {line}"));
        }
        let fault = detail(&mut s).await["fault"].clone();
        let has_words = fault.as_str().is_some_and(|text| !text.is_empty());
        if has_words == is_good {
            wrong.push(format!("{question}: svapna's sentence is {fault}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(fs.sent(), 1);
}
