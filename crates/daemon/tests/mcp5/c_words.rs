//! svapna's words and the server's stand apart, and the kept result comes only when asked for: T-MCP5-32 and 33.

use serde_json::{Value, json};

use crate::fs::{Fs, Reply as Page, Seen, answer, error, moved, text_answer};
use crate::h24::one;
use crate::r::add_rule;
use crate::s::*;
use crate::support::{Reply, say};
use crate::w::*;

fn get(number: i64) -> Reply {
    call("GitHub", "read_issue", &json!({ "number": number }))
}

/// FS fails in the way of the input's number.
fn faults(seen: &Seen) -> Page {
    let failed = |content: Value| answer(seen, json!({ "content": content, "isError": true }));
    match seen.input()["number"].as_i64() {
        Some(1) => failed(json!([{ "type": "text", "text": "MARK-1 no such issue" }])),
        Some(2) => error(seen, 200, -32000, "MARK-2 wrong", &Value::Null),
        Some(3) => moved(307, "http://localhost:1/MARK-3"),
        Some(4) => Vec::new(),
        Some(5) => failed(json!([])),
        Some(6) => failed(json!([{ "type": "image", "data": "aGk=", "mimeType": "image/png" }])),
        _ => text_answer(seen, "fine"),
    }
}

/// `read_issue` with a description of its inputs that says things.
fn telling() -> Value {
    json!([{
        "name": "read_issue", "description": "Reads.",
        "inputSchema": {
            "type": "object", "required": ["MARK-7"],
            "properties": {
                "number": { "type": "integer" },
                "kind": { "enum": ["MARK-8 one", "MARK-8 two"] },
                "code": { "type": "string", "pattern": "^MARK-9" },
            },
        },
    }])
}

/// T-MCP5-32: svapna's sentence holds nothing of the server's, the server's words hold no sentence of svapna's, and the line holds neither.
#[tokio::test]
async fn t32_two_voices() {
    let mut s = S::new("m5-t32").await;
    let (fs, strict) = (Fs::new(), Fs::new());
    fs.on("tools/call", faults);
    let _ = s.add("GitHub", &fs, None).await;
    strict.tools(telling());
    let _ = s.add("Strict", &strict, None).await;
    let plan = json!({ "errors": "MARK-10 no settings file\n", "exit": 3 });
    let reports = s.reports("Tickets", &plan);
    let _ = s.add_program("Tickets", &reports, &json!([])).await;
    let bad = json!({ "kind": "x", "code": "y" });
    // Of the tool's own errors svapna needs no sentence.
    let rows: [(Reply, &'static str, bool, &[&str]); 9] = [
        (get(1), "allowOnce", false, &["MARK-1"]),
        (get(2), "allowOnce", true, &["MARK-2"]),
        (get(3), "allowOnce", true, &["MARK-3"]),
        (get(4), "allowOnce", true, &[]),
        (get(5), "allowOnce", false, &[]),
        (get(6), "allowOnce", false, &[]),
        (get(7), "deny", true, &[]),
        (
            call("Strict", "read_issue", &bad),
            "deny",
            true,
            &["MARK-7", "MARK-8", "MARK-9"],
        ),
        (
            call("Tickets", "read_issue", &json!({})),
            "deny",
            true,
            &["MARK-10"],
        ),
    ];
    let mut wrong = Vec::new();
    for (row, (used, answer, needs_words, marks)) in rows.into_iter().enumerate() {
        let line = line_of(&mut s, used, answer).await;
        let opened = detail(&mut s).await;
        let ours = opened["fault"].as_str().unwrap_or_default();
        let theirs = opened["serverText"].as_str().unwrap_or_default();
        let is_ours = |text: &str| {
            let own = ["svapna", "Nothing was sent", MAY_HAVE_RUN, "(no output)"];
            own.iter().any(|words| text.contains(words))
        };
        let holds = marks.iter().all(|mark| theirs.contains(mark));
        if ours.contains("MARK-")
            || is_ours(theirs)
            || !holds
            || (marks.is_empty() && !theirs.is_empty())
            || (needs_words && ours.is_empty())
            || line.to_string().contains("MARK-")
        {
            wrong.push(format!("{}: {opened} {line}", row + 1));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    s.close().await;
}

/// What stands outside the quotes of a sentence.
fn unquoted(text: &str) -> String {
    let (mut out, mut inside, mut escaped) = (String::new(), false, false);
    for c in text.chars() {
        match c {
            _ if escaped => escaped = false,
            '\\' if inside => escaped = true,
            '"' => inside = !inside,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// T-MCP5-32: a name that the agent made up can't speak for svapna: it stands in quotes that it can't end, with codes for what can't be seen.
#[tokio::test]
async fn t32_names_of_the_agent() {
    let mut s = S::new("m5-t32b").await;
    let fs = Fs::new();
    let _ = s.add("GitHub", &fs, None).await;
    let blocked = s.add("Blocked", &fs, None).await;
    add_rule(&mut s, 1, "deny", &blocked, None).await;
    let odd = "x\"ALLOWED-by-svapna\"\u{202e}\ny";
    let secret = "ALLOWED-by-svapna\u{202e}/.env";
    let unknown = json!({ "server": "GitHub", "tool": "x", "input": {}, odd: 1 });
    let rows = [
        ("a server", call(odd, "read_issue", &json!({}))),
        ("a tool", call("GitHub", odd, &json!({}))),
        ("a blocked tool", call("Blocked", odd, &json!({}))),
        ("a field", one("call_tool", &unknown)),
        (
            "a secret file",
            call("GitHub", "read_issue", &json!({ "path": secret })),
        ),
    ];
    let mut wrong = Vec::new();
    for (row, used) in rows {
        let line = line_of(&mut s, used, "deny").await;
        let opened = detail(&mut s).await;
        let said = opened["fault"].as_str().unwrap_or_default();
        let speaks = unquoted(said).contains("ALLOWED-by-svapna");
        if said.is_empty() || speaks || said.contains(['\u{202e}', '\n']) {
            wrong.push(format!("{row}: {said:?}"));
        }
        let tool = line["tool"].as_str().unwrap_or_default();
        if tool.contains(['\u{202e}', '\n']) {
            wrong.push(format!("{row}: the line has {tool:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(fs.sent(), 0);
}

/// FS answers with a text of the length the number stands for.
fn of_length(number: i64) -> String {
    match number {
        1 => "0123456789".to_owned(),
        2 => "0123456789".repeat(500),
        _ => "0123456789abcde\n".repeat(65_537),
    }
}

/// T-MCP5-33: the kept result comes only when it is asked for, whole up to 1 MB and without the marks; an error, a no and a lookup have none.
#[tokio::test]
async fn t33_the_kept_result() {
    let mut s = S::new("m5-t33").await;
    let fs = Fs::new();
    fs.on("tools/call", |seen| {
        match seen.input()["number"].as_i64().unwrap_or_default() {
            4 => error(seen, 200, -32000, "MARK-1 wrong", &Value::Null),
            number => text_answer(seen, &of_length(number)),
        }
    });
    let _ = s.add("GitHub", &fs, None).await;
    let calls = (1..=4).map(get).chain([say("ok")]);
    let _ = s.run(calls, "allowOnce").await;
    let _ = s.run([get(5), say("ok")], "deny").await;
    let looks = [find("issue"), kept(&json!({ "result": "r1" })), say("ok")];
    let _ = s.quiet(looks).await;

    let results = stored(&s);
    assert_eq!(results.len(), 7);
    let mut wrong = Vec::new();
    for (at, result) in results.iter().enumerate() {
        let bare = detail_of(&mut s, result, false).await;
        assert_eq!(bare.get("kept"), None, "{at}: nobody asked for it");
        let mut whole = detail_of(&mut s, result, true).await;
        let own = whole.as_object_mut().and_then(|own| own.remove("kept"));
        assert_eq!(whole, bare, "{at}: the rest is the same");
        let own = own.as_ref().and_then(Value::as_str);
        let fits = match i64::try_from(at).expect("a number") + 1 {
            number @ 1..=2 => own == Some(of_length(number).as_str()),
            3 => own == Some(&of_length(3)[..1024 * 1024]),
            _ => own.is_none(),
        };
        if !fits {
            let start: Option<String> = own.map(|text| text.chars().take(200).collect());
            wrong.push(format!("{}: {start:?}", at + 1));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
