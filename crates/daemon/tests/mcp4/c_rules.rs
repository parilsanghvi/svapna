//! Blocks, "always ask", Undo, and what changes while a card waits: T-MCP4-03, 16 and 26.

use serde_json::{Value, json};

use crate::fs::Fs;
use crate::h::service;
use crate::h24;
use crate::r::*;
use crate::s::*;
use crate::support::say;

fn one() -> Value {
    json!({ "number": 1 })
}

/// T-MCP4-03: a block beats a remembered tool, whatever the server becomes; "always ask" asks with two answers; a lookup says what is blocked, and a server that is blocked whole isn't started.
#[tokio::test]
async fn t03_block_beats_ask_beats_allow() {
    let mut s = S::new("m4-t03").await;
    let fs = Fs::new();
    let id = s.add("GitHub", &fs, None).await;
    let _ = remember(&mut s, "GitHub", "read_issue").await;
    let _ = remember(&mut s, "GitHub", "post_comment").await;
    let reports = s.reports("Tickets", &json!({}));
    let tickets = s.add_program("Tickets", &reports, &json!([])).await;
    add_rule(&mut s, 1, "deny", &id, Some("read_issue")).await;
    add_rule(&mut s, 2, "ask", &id, Some("post_comment")).await;
    add_rule(&mut s, 3, "deny", &tickets, None).await;
    for name in ["GitHub", "Renamed"] {
        let replies = [
            call(name, "read_issue", &one()),
            call("Tickets", "read_issue", &one()),
            find("read issue"),
            say("ok"),
        ];
        let _ = s.quiet(replies).await;
        let results = s.results();
        let [tool, server, found] = &results[results.len() - 3..] else {
            panic!("three results");
        };
        for refused in [tool, server] {
            assert_eq!(refused.0, "error", "{refused:?}");
            assert!(refused.1.contains("blocked by a rule"), "{refused:?}");
            assert!(!refused.1.contains(MAY_HAVE_RUN), "{refused:?}");
        }
        assert!(
            found.1.contains("\"blocked\":\"by a rule of the user\""),
            "{found:?}"
        );
        assert!(found.1.contains("\"Tickets\" is blocked"), "{found:?}");
        let card = asked(&mut s, name, "post_comment", &one(), "deny").await;
        assert_eq!(card["offers"], json!(TWO), "{card}");
        if name == "GitHub" {
            s.edit(&id, &service("Renamed", &fs.url(), None)).await;
        }
    }
    assert_eq!((fs.sent(), reports.runs().len()), (2, 0));
    s.close().await;
}

/// T-MCP4-03: a block that the user accepts while a remembered tool's program waits at its start card still blocks the call.
#[tokio::test]
async fn t03_a_block_during_the_start_card() {
    let mut s = S::new("m4-t03b").await;
    let reports = s.reports("Tickets", &json!({}));
    let args = json!([{ "text": "src/a.txt" }]);
    let id = s.add_program("Tickets", &reports, &args).await;
    let _ = remember(&mut s, "Tickets", "read_issue").await;
    s.set_on(&id, false).await;
    ended(&reports).await;
    s.set_on(&id, true).await;
    s.put("src/a.txt", "changed");
    s.start([call("Tickets", "read_issue", &one()), say("ok")])
        .await;
    let card = s.card().await;
    assert_eq!(card["outside"]["kind"], "start");
    assert_eq!(card["offers"], json!(TWO));
    add_rule(&mut s, 1, "deny", &id, Some("read_issue")).await;
    s.answer(&card, "allowOnce").await;
    let _ = s.end().await;
    assert_eq!(reports.sent(), 1, "a blocked call was sent");
    assert!(s.last("error").contains("blocked by a rule"));
    s.close().await;
}

/// T-MCP4-26: "allow and remember" is checked again at the answer; when it can't be saved any more nothing is written, and the call runs once unless it is blocked now.
#[tokio::test]
async fn t26_the_answer_is_checked_again() {
    let mut s = S::new("m4-t26").await;
    let fs = Fs::new();
    let id = s.add("GitHub", &fs, None).await;
    add_rule(&mut s, 1, "ask", &id, Some("delete_repo")).await;
    for (row, runs) in [("changed outside", 1), ("always ask", 2), ("blocked", 2)] {
        s.start([call("GitHub", "read_issue", &one()), say("ok")])
            .await;
        let card = s.card().await;
        assert_eq!(card["offers"], json!(THREE), "{row}");
        let before = rules_text(&s);
        match row {
            "changed outside" => put_rules(&s, &format!("{before}\n# mine\n")),
            "always ask" => add_rule(&mut s, 2, "ask", &id, Some("read_issue")).await,
            _ => add_rule(&mut s, 3, "deny", &id, Some("read_issue")).await,
        }
        let changed = rules_text(&s);
        assert_eq!(
            always(&mut s, &card).await,
            json!({ "ruleSaved": false }),
            "{row}"
        );
        let events = s.end().await;
        let answered = events.iter().find(|e| e["type"] == "permissionAnswered");
        assert_eq!(answered.expect("an answer")["ruleId"], Value::Null, "{row}");
        assert_eq!(fs.sent(), runs, "{row}");
        assert_eq!(
            (rules_text(&s), records(&s)),
            (changed, Vec::new()),
            "{row}"
        );
        let logged = s.logged("toolCall").pop().expect("a record");
        // A block that decided is logged (U5); an allowance that couldn't be saved has no id.
        let decided = match row {
            "blocked" => json!("0193a1b2-c3d4-7e5f-8a9b-000000000003"),
            _ => Value::Null,
        };
        assert_eq!(logged["outside"]["rule"], decided, "{row}");
        // The next card may offer it again.
        put_rules(&s, &before);
        accept_rules(&mut s).await;
    }
}

/// T-MCP4-16: Undo on the chat's line takes the rule with its record, and the next call asks.
#[tokio::test]
async fn t16_undo() {
    let mut s = S::new("m4-t16").await;
    let fs = Fs::new();
    let _ = s.add("GitHub", &fs, None).await;
    let rule = remember(&mut s, "GitHub", "read_issue").await;
    let kept = remember(&mut s, "GitHub", "post_comment").await;
    assert_eq!(records(&s).len(), 2);
    let messages = s.t.d.messages(&s.chat);
    let answered = messages.iter().find(|m| m["ruleId"] == rule);
    let ask = &answered.expect("the answer")["askId"];
    let undo = json!({ "projectId": s.project, "ruleId": rule, "chatId": s.chat, "askId": ask });
    let _ = s.a.done("rules.remove", undo).await;
    let left: Vec<String> = records(&s).into_iter().map(|(name, _)| name).collect();
    assert_eq!(left, [format!("{kept}.json")]);
    let undone = h24::until(&mut s.a.c, &s.chat, "permissionRuleUndone").await;
    assert_eq!(undone.last().expect("a note")["ruleId"], rule);
    let card = asked(&mut s, "GitHub", "read_issue", &one(), "deny").await;
    assert_eq!(card["outside"].get("changed"), None, "it isn't remembered");
    runs(&mut s, "GitHub", "post_comment", &one()).await;
}
