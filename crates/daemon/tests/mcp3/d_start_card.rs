//! The card before a program starts with files that differ from the chat's starting copy: T-MCP3-38 and 42.

use serde_json::{Value, json};

use crate::fp::Reports;
use crate::h::KEY;
use crate::s::*;
use crate::support::{Reply, say};

/// `src/a.txt` as the repo has it.
const AS_COPIED: &str = "a1\na2\na3\n";

fn look() -> [Reply; 2] {
    [find("read an issue"), say("ok")]
}

fn kinds(events: &[Value]) -> Vec<String> {
    let kind = |card: &Value| card["outside"]["kind"].as_str().expect("a kind").to_owned();
    cards(events).iter().map(kind).collect()
}

/// A lookup that must start the program with no card.
async fn starts_quietly(s: &mut S, reports: &Reports, what: &str) {
    let runs = reports.runs().len();
    // On a slow machine svapna may not have heard of the last program's end yet, and then it answers from that program's list.
    for _ in 0..20 {
        let _ = s.quiet(look()).await;
        assert!(s.last("ok").contains("read_issue"), "{what}");
        if reports.runs().len() > runs {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    assert_eq!(reports.runs().len(), runs + 1, "{what}");
    ended(reports).await;
}

/// T-MCP3-42: a lookup shows the start card before anything starts; a no starts nothing, and a yes holds for this content in this chat, also after a restart.
#[tokio::test]
async fn t42_the_same_content_asks_once() {
    let mut s = S::new("t42").await;
    // It ends after its list, so every lookup without a saved list starts it again.
    let reports = s.reports("Tickets", &json!({ "exitAfterListMs": 0 }));
    let secret = json!({ "secret": { "value": format!("--token={KEY}") } });
    let args = json!([{ "text": "src/a.txt" }, secret]);
    let _ = s.add_program("Tickets", &reports, &args).await;
    s.put("src/a.txt", "two");
    s.put("src/b.txt", "changed too, and no argument names it");

    s.start(look()).await;
    let card = s.card().await;
    let shown = &card["outside"];
    assert_eq!(
        (&shown["kind"], &shown["server"]),
        (&json!("start"), &json!("Tickets"))
    );
    let file = &shown["files"][0];
    assert_eq!(shown["files"].as_array().map(Vec::len), Some(1), "{shown}");
    assert_eq!(
        (&file["path"], &file["diffAgainst"]),
        (&json!("src/a.txt"), &json!("baseline"))
    );
    let command = shown["command"].as_str().expect("its command");
    assert!(
        command.contains("src/a.txt") && command.contains("hidden"),
        "{command}"
    );
    assert!(!card.to_string().contains(KEY));
    assert_eq!(card["offers"], json!(["allowOnce", "deny"]));
    assert_eq!(reports.runs().len(), 0, "before the answer");
    s.answer(&card, "deny").await;
    let _ = s.end().await;
    let text = s.last("ok");
    assert!(
        text.contains("Tickets") && !text.contains("read_issue"),
        "{text}"
    );
    assert_eq!(reports.runs().len(), 0, "after a no");

    let events = s.run(look(), "allowOnce").await;
    assert_eq!(kinds(&events), ["start"]);
    assert!(s.last("ok").contains("read_issue"));
    ended(&reports).await;
    starts_quietly(&mut s, &reports, "the same content").await;
    let mut s = s.restart().await;
    starts_quietly(&mut s, &reports, "after a restart").await;
    s.put("src/a.txt", "three");
    let events = s.run(look(), "allowOnce").await;
    assert_eq!(kinds(&events), ["start"], "other content");
    ended(&reports).await;
    s.put("src/a.txt", "two");
    starts_quietly(&mut s, &reports, "the first content again").await;
    s.put("src/a.txt", AS_COPIED);
    starts_quietly(&mut s, &reports, "as it was copied").await;
    s.close().await;
}

/// T-MCP3-42: a call asks at the start card first; another server and another chat ask for themselves, and a new file is named.
#[tokio::test]
async fn t42_others_ask_for_themselves() {
    let mut s = S::new("t42b").await;
    let (one, two) = (s.reports("One", &json!({})), s.reports("Two", &json!({})));
    let _ = s
        .add_program("One", &one, &json!([{ "text": "src/a.txt" }]))
        .await;
    let args = json!([{ "text": "src/a.txt" }, { "text": "--config=src/new.txt" }]);
    let _ = s.add_program("Two", &two, &args).await;
    let use_it = |name: &str| [call(name, "read_issue", &json!({ "number": 1 })), say("ok")];
    s.put("src/a.txt", "two");
    let events = s.run(use_it("One"), "allowOnce").await;
    assert_eq!(kinds(&events), ["start", "call"]);
    assert_eq!(one.sent(), 1);

    let events = s.run(use_it("Two"), "deny").await;
    assert_eq!(kinds(&events), ["start"], "the yes was for One");
    s.put("src/a.txt", AS_COPIED);
    s.put("src/new.txt", "made by the agent");
    let events = s.run(use_it("Two"), "deny").await;
    let files = cards(&events)[0]["outside"]["files"].clone();
    assert_eq!(files.as_array().map(Vec::len), Some(1), "{files}");
    assert_eq!(
        (&files[0]["path"], &files[0]["content"]),
        (&json!("src/new.txt"), &json!("made by the agent"))
    );
    let text = s.last("error");
    assert!(
        text.contains("Two") && !text.contains(MAY_HAVE_RUN),
        "{text}"
    );
    assert_eq!((two.runs().len(), two.sent()), (0, 0));

    let _ = s.new_chat().await;
    s.put("src/a.txt", "two");
    let events = s.run(use_it("One"), "deny").await;
    assert_eq!(kinds(&events), ["start"], "the yes was for the other chat");
    assert_eq!((one.runs().len(), one.sent()), (1, 1));
    s.close().await;
}

/// T-MCP3-38: a wrong server and a secret path are refused before the start card, and an unknown tool only after the start.
#[tokio::test]
async fn t38_the_order_of_the_checks() {
    let mut s = S::new("t38").await;
    let reports = s.reports("Tickets", &json!({}));
    let _ = s
        .add_program("Tickets", &reports, &json!([{ "text": "src/a.txt" }]))
        .await;
    s.put("src/a.txt", "two");
    let secret = json!({ "deep": [{ "path": "src/../.env" }] });
    let replies = [
        call("Ticket", "read_issue", &json!({})),
        call("Tickets", "read_issue", &secret),
        say("ok"),
    ];
    let _ = s.quiet(replies).await;
    assert!(s.last("error").contains("secret file"));
    assert_eq!(reports.runs().len(), 0, "it was started for nothing");

    let replies = [call("Tickets", "no_such", &json!({})), say("ok")];
    let events = s.run(replies, "allowOnce").await;
    assert_eq!(kinds(&events), ["start"]);
    assert!(s.last("error").contains("no_such"));
    assert_eq!((reports.runs().len(), reports.sent()), (1, 0));
    s.close().await;
}
