//! Further headers on their way to a service, and what comes back of them: T-MCP1-56 and 61.

use serde_json::json;
use svapna_protocol::NewToolServer;

use crate::env;
use crate::fs::{Era, Fs, error, text_answer};
use crate::h::*;
use crate::h1::{KEY, KEY2, service, with_headers};

const TEAM: &str = "MARK-1-blue-herons";

/// X-Team in plain and X-Project-Token ticked with KEY2, beside `key`.
fn with_both(address: &str, key: Option<&str>) -> NewToolServer {
    let sent = vec![
        env::in_plain("X-Team", TEAM),
        env::entered("X-Project-Token", KEY2),
    ];
    with_headers(service("GitHub", address, key), sent)
}

/// T-MCP1-56: every request of a connection has the further headers once, with a key and without one, to a new service and an old one.
#[tokio::test]
async fn t56_in_every_request() {
    let bearer = format!("Bearer {KEY}");
    for (key, era) in [
        (Some(KEY), Era::New),
        (None, Era::New),
        (Some(KEY), Era::OldSession),
        (None, Era::ListsOld),
    ] {
        let w = World::new("t56");
        let fs = Fs::of(era);
        let id = w.add(&with_both(&fs.url(), key));
        let chat = w.chat("ch1", &json!({}));
        let answer = w.call(&chat, &id, json!({ "number": 1 })).await;
        assert_eq!(text(answer), "issue 1", "{era:?}");
        fs.assert_well_asked();
        let seen = fs.seen();
        for method in ["server/discover", "tools/list", "tools/call"] {
            assert!(seen.iter().any(|s| s.method() == method), "{method}");
        }
        for request in &seen {
            let row = format!("{era:?}: {} {}", request.verb, request.method());
            let own = |name: &str| -> Vec<&str> {
                let lines = request.head.lines().skip(1);
                lines
                    .filter_map(|line| line.split_once(':'))
                    .filter(|(own, _)| own.eq_ignore_ascii_case(name))
                    .map(|(_, value)| value.trim())
                    .collect()
            };
            assert_eq!(own("X-Team"), [TEAM], "{row}");
            assert!(own("X-Project-Token") == [KEY2], "{row}: the ticked one");
            let want: Vec<&str> = key.iter().map(|_| bearer.as_str()).collect();
            assert!(own("Authorization") == want, "{row}: the key");
        }
        w.swept(KEY2, &[]);
    }
}

/// T-MCP1-61: a ticked header's value is blanked out of all that the service says, like the key, and a plain one isn't.
#[tokio::test]
async fn t61_only_a_ticked_one_is_blanked_out() {
    let w = World::new("t61");
    let fs = Fs::new();
    let all = format!("{TEAM} and {KEY2} and {KEY} there");
    let mut telling = tool("read_issue");
    telling["description"] = json!(all);
    fs.tools(json!([telling]));
    let id = w.add(&with_both(&fs.url(), Some(KEY)));
    let chat = w.chat("ch1", &json!({}));
    let again = all.clone();
    fs.on("tools/call", move |seen| text_answer(seen, &again));
    let result = text(w.call(&chat, &id, json!({})).await);
    let again = all.clone();
    fs.on("tools/call", move |seen| {
        error(seen, 200, -32000, &again, &json!(null))
    });
    let failed = w.call(&chat, &id, json!({})).await.expect_err("an error");
    let error = words(&failed.fault);
    let who = chat.who("task-1");
    let found = w.con.ready(&who, &id).await.expect("a list");
    let found = found.list.find("read_issue").expect("read_issue");
    let description = found.description.clone().expect("a description");
    let start = format!("{TEAM} and [");
    for (place, said) in [
        ("a result", &result),
        ("an error", &error),
        ("a description", &description),
    ] {
        assert!(!said.contains(KEY), "{place} has the key");
        assert!(!said.contains(KEY2), "{place} has the ticked header");
        assert!(said.contains(&start) && said.contains("there"), "{place}");
        w.swept(KEY, &[said]);
        w.swept(KEY2, &[said]);
    }
}
