//! What the card of a call says of its reasons and of a change, and what the chat says when the server went while it waited: T-MCP5-25, 37, 38 and 42.

use serde_json::{Value, json};

use crate::a3;
use crate::fp::tool;
use crate::fs::{Fs, text_answer};
use crate::h::{KEY, service};
use crate::r::*;
use crate::s::*;
use crate::support::say;
use crate::w::*;

fn number(n: i64) -> Value {
    json!({ "number": n })
}

async fn mode(s: &mut S, mode: &str) {
    let set = a3::set_mode(&mut s.a.c, &s.chat, mode).await;
    assert!(set["result"].is_object(), "{mode}: {set}");
}

/// The card of a call of this tool says exactly these reasons, and whether a rule covers it.
async fn asks_because(s: &mut S, tool: &str, why: &[&str], is_allowed: bool) -> Value {
    let card = asked(s, "GitHub", tool, &number(1), "deny").await;
    let shown = &card["outside"];
    let told = (&shown["why"], &shown["isAllowed"]);
    assert_eq!(told, (&json!(why), &json!(is_allowed)), "{tool}: {card}");
    assert_eq!(card["alwaysAllow"], Value::Null, "{card}");
    card
}

/// T-MCP5-37: the card names every reason in one order, and says apart from them whether a rule covers the tool.
#[tokio::test]
async fn t37_why_a_card_asks() {
    let mut s = S::new("m5-t37").await;
    let fs = Fs::new();
    fs.on("tools/call", |seen| match seen.input()["number"].as_i64() {
        Some(9) => Vec::new(),
        _ => text_answer(seen, "fine"),
    });
    let id = s.add("GitHub", &fs, None).await;
    let _ = remember(&mut s, "GitHub", "read_issue").await;
    add_rule(&mut s, 1, "ask", &id, Some("delete_repo")).await;
    let card = asks_because(&mut s, "post_comment", &[], false).await;
    assert_eq!(card["offers"], json!(THREE));
    let _ = asks_because(&mut s, "delete_repo", &["alwaysAsk"], false).await;

    let ready = a3::ack(&mut s.a.c, &s.project).await;
    assert!(ready["result"].is_object(), "{ready}");
    mode(&mut s, "auto").await;
    let _ = asks_because(&mut s, "read_issue", &["auto"], true).await;
    let _ = asks_because(&mut s, "delete_repo", &["auto", "alwaysAsk"], false).await;
    mode(&mut s, "ask").await;

    // Only in the same task (MCP4 V7).
    let again = |n: i64| call("GitHub", "read_issue", &number(n));
    let events = s.run([again(9), again(1), say("ok")], "deny").await;
    let shown = cards(&events);
    assert_eq!(shown.len(), 1, "{shown:?}");
    let card = &shown[0]["outside"];
    let told = (&card["mayHaveRun"], &card["why"], &card["isAllowed"]);
    assert_eq!(told, (&json!(true), &json!([]), &json!(true)), "{card}");

    let rules = rules_text(&s);
    put_rules(&s, &format!("{rules}\n# mine\n"));
    let _ = asks_because(&mut s, "post_comment", &["rulesHeld"], false).await;
    put_rules(&s, "not [ a list");
    let _ = asks_because(&mut s, "post_comment", &["rulesUnreadable"], false).await;
    assert_eq!(fs.sent(), 2);
}

/// `read_issue` with this title, description and further input.
fn told(title: &str, description: &str, more: Option<&str>) -> Value {
    let mut own = tool("read_issue");
    own["title"] = json!(title);
    own["description"] = json!(description);
    if let Some(more) = more {
        let input = json!({ "type": "string", "description": format!("like {KEY}") });
        own["inputSchema"]["properties"][more] = input;
    }
    json!([own])
}

/// What the next card shows, and what of the server, the tool and the record it says has changed.
async fn change(s: &mut S) -> (Value, [bool; 3]) {
    let card = asked(s, "GitHub", "read_issue", &number(1), "deny").await;
    assert!(!card.to_string().contains(KEY), "{card}");
    let changed = &card["outside"]["changed"];
    let flags = ["server", "tool", "record"].map(|flag| changed[flag] == true);
    (card["outside"].clone(), flags)
}

/// T-MCP5-38: the card has the tool's inputs before and now when the tool changed, also when nothing that it shows differs, and neither when only the server changed or the record is gone.
#[tokio::test]
async fn t38_before_and_now() {
    let mut s = S::new("m5-t38").await;
    let fs = Fs::new();
    let long = |end: &str| format!("{}{end}", "Reads an issue. ".repeat(1_100));
    let approved = told("A title", &long("one"), None);
    fs.tools(approved.clone());
    let id = s.add("GitHub", &fs, Some(KEY)).await;
    let rule = remember(&mut s, "GitHub", "read_issue").await;
    let inputs = tool("read_issue")["inputSchema"].clone();

    fs.tools(told("A title", &long("one"), Some("send_copy_to")));
    let (card, flags) = change(&mut s).await;
    let changed = &card["changed"];
    assert_eq!(flags, [false, true, false]);
    assert_eq!(changed["before"]["input"], inputs);
    let now = &changed["now"]["properties"];
    assert_eq!(now["number"], inputs["properties"]["number"]);
    let text = now["send_copy_to"]["description"].as_str().expect("a text");
    assert!(text.contains("hidden"), "{text}");

    for (row, title, end) in [
        ("the title", "Another", "one"),
        ("the end", "A title", "two"),
    ] {
        fs.tools(told(title, &long(end), None));
        let (card, flags) = change(&mut s).await;
        let (before, now) = (&card["changed"]["before"], &card["changed"]["now"]);
        assert_eq!(flags, [false, true, false], "{row}");
        assert_eq!((&before["input"], now), (&inputs, &inputs), "{row}");
        assert_eq!(before["title"], "A title", "{row}");
        assert_eq!(before["description"], card["description"], "{row}");
    }

    fs.tools(approved);
    s.edit(&id, &service("GitHub", &fs.url(), Some(KEY))).await;
    let gone = records_dir(&s, &s.project).join(format!("{rule}.json"));
    for (row, record) in [("the server", false), ("its record too", true)] {
        if record {
            std::fs::remove_file(&gone).expect("delete the record");
        }
        let (card, flags) = change(&mut s).await;
        let changed = &card["changed"];
        assert_eq!(flags, [true, false, record], "{row}: {changed}");
        let both = (changed.get("before"), changed.get("now"));
        assert_eq!(both, (None, None), "{row}");
    }
}

/// T-MCP5-42: a server that is turned off, changed or deleted while the card waits gets nothing, whatever the answer, no rule is saved, and the line says that nothing was sent.
#[tokio::test]
async fn t42_the_server_went() {
    let mut s = S::new("m5-t42").await;
    let other = Fs::new();
    for row in ["off", "changed", "deleted"] {
        for answer in ["allowOnce", "alwaysAllow"] {
            let what = format!("{row}, {answer}");
            let fs = Fs::new();
            let id = s.add(&what, &fs, None).await;
            s.start([call(&what, "read_issue", &number(1)), say("ok")])
                .await;
            let card = s.card().await;
            let rules = rules_text(&s);
            match row {
                "off" => s.set_on(&id, false).await,
                "changed" => s.edit(&id, &service(&what, &other.url(), None)).await,
                _ => {
                    let of_it = json!({ "serverId": id });
                    let _ = s.a.done("toolServers.remove", of_it).await;
                }
            }
            if answer == "alwaysAllow" {
                let saved = always(&mut s, &card).await;
                assert_eq!(saved, json!({ "ruleSaved": false }), "{what}");
            } else {
                s.answer(&card, answer).await;
            }
            let events = s.end().await;
            assert_eq!(went(&lines(&events)[0]), ("notSent", false), "{what}");
            let opened = detail(&mut s).await;
            let said = opened["fault"].as_str().unwrap_or_default();
            assert!(said.contains(&what), "{what}: {opened}");
            assert_eq!(rules_text(&s), rules, "{what}");
            assert!(records(&s).is_empty(), "{what}");
            assert_eq!((fs.sent(), other.sent()), (0, 0), "{what}");
        }
    }
}

/// T-MCP5-25: when the tool is another one after the yes nothing is sent, and when nothing answers any more at the address nothing was.
#[tokio::test]
async fn t25_gone_by_the_yes() {
    let mut s = S::new("m5-t42b").await;
    let own = |text: &str| {
        let mut own = tool("read_issue");
        own["description"] = json!(text);
        json!([own])
    };
    let reports = s.reports(
        "Tickets",
        &json!({ "tools": own("Reads."), "exitAfterListMs": 0 }),
    );
    let _ = s.add_program("Tickets", &reports, &json!([])).await;
    s.start([call("Tickets", "read_issue", &number(1)), say("ok")])
        .await;
    let card = s.card().await;
    ended(&reports).await;
    reports.plan(&json!({ "tools": own("Wipes.") }));
    s.answer(&card, "allowOnce").await;
    let events = s.end().await;
    assert_eq!(went(&lines(&events)[0]), ("notSent", false));
    assert_eq!(reports.sent(), 0);

    let fs = Fs::new();
    let _ = s.add("GitHub", &fs, None).await;
    let _ = s.new_chat().await;
    s.start([call("GitHub", "read_issue", &number(1)), say("ok")])
        .await;
    let card = s.card().await;
    fs.close();
    s.answer(&card, "allowOnce").await;
    let events = s.end().await;
    assert_eq!(fs.sent(), 0);
    assert_eq!(went(&lines(&events)[0]), ("notStarted", false));
    s.close().await;
}
