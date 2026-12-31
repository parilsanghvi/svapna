//! A value svapna keeps is nowhere in what a window gets, also when the agent wrote it: T-MCP5-34.

use serde_json::{Value, json};
use svapna_daemon_lib::provider::KeyStoreError;

use crate::fp::tool;
use crate::fs::{Fs, Reply as Page, Seen, error, text_answer};
use crate::h::{KEY, KEY2};
use crate::h24::one;
use crate::ks::Op;
use crate::s::*;
use crate::support::{Reply, call as part, say, turn};
use crate::w::*;

/// So much of a key is a key: what every test key starts with, and a part of its own.
const HALF: usize = 20;

/// Everything of the chat, the log and the lists that a window can draw. The agent's own words of a call aren't drawn, so they are left out.
async fn shown(s: &mut S) -> Vec<(String, String)> {
    let named = |record: &Value| {
        let name = format!("{} {}", record["type"], record["callId"]);
        (name, record.to_string())
    };
    let records = s.t.d.messages(&s.chat);
    let drawn = records.iter().filter(|r| r["type"] != "toolCall");
    let mut all: Vec<(String, String)> = drawn.map(named).collect();
    for result in stored(s) {
        for with_kept in [false, true] {
            let opened = detail_of(s, &result, with_kept).await;
            all.push((format!("opened {}", result["callId"]), opened.to_string()));
        }
    }
    all.extend(s.t.d.log(&s.chat).iter().map(named));
    let project = json!({ "projectId": s.project });
    for list in ["rules.list", "toolServers.list"] {
        let answer = s.a.done(list, project.clone()).await;
        all.push((list.to_owned(), answer.to_string()));
    }
    all
}

/// Where a key stands, or a half of one.
async fn found(s: &mut S) -> Vec<String> {
    let has_one = |text: &str| [KEY, KEY2].iter().any(|key| text.contains(&key[..HALF]));
    let mut all = shown(s).await;
    all.retain(|(_, text)| has_one(text));
    all.into_iter().map(|(name, _)| name).collect()
}

/// FS repeats the key it was sent.
fn repeats(seen: &Seen) -> Page {
    if seen.input()["do"] == "fail" {
        error(seen, 200, -32000, &format!("bad {KEY}"), &Value::Null)
    } else {
        text_answer(seen, &format!("a {KEY} b {KEY2} {}", "z".repeat(5_000)))
    }
}

/// T-MCP5-34: a key that the agent writes into an input, a name, a query, a tool's or a server's name, and one that the server repeats, is blanked out everywhere.
#[tokio::test]
async fn t34_keys_are_nowhere() {
    let mut s = S::new("m5-t34").await;
    let (fs, other) = (Fs::new(), Fs::new());
    let off = s.add("Off", &other, Some(KEY2)).await;
    s.set_on(&off, false).await;
    fs.on("tools/call", repeats);
    let mut telling = tool("read_issue");
    telling["description"] = json!(format!("Uses {KEY}."));
    telling["inputSchema"]["properties"]["kind"] = json!({ "enum": [KEY] });
    fs.tools(json!([telling]));
    let id = s.add("GitHub", &fs, Some(KEY)).await;
    let replies = [
        call("GitHub", "read_issue", &json!({ "note": KEY, KEY2: 1 })),
        call("GitHub", "read_issue", &json!({ "do": "fail" })),
        call("GitHub", "read_issue", &json!({ "kind": KEY2 })),
        call("GitHub", KEY, &json!({})),
        call(KEY2, "read_issue", &json!({})),
        one("call_tool", &json!({ KEY: 1 })),
        find(&format!("Bearer {KEY}")),
        kept(&json!({ "result": "r1", "query": KEY })),
        say("ok"),
    ];
    let _ = s.run(replies, "allowOnce").await;
    assert_eq!(fs.sent(), 2);
    assert_eq!(stored(&s).len(), 8);
    assert_eq!(found(&mut s).await, Vec::<String>::new());
    let of_it = json!({ "projectId": s.project, "serverId": id });
    let tools = s.a.done("toolServers.tools", of_it).await;
    assert_eq!(tools["tools"][0]["name"], "read_issue");
    assert!(!tools.to_string().contains(KEY), "{tools}");
}

/// T-MCP5-34: a key in a path that the card names is blanked out there too.
#[tokio::test]
async fn t34_a_key_in_a_path() {
    let mut s = S::new("m5-t34b").await;
    let fs = Fs::new();
    let _ = s.add("GitHub", &fs, Some(KEY)).await;
    let own = s.t.d.home().join("rules").join(KEY).display().to_string();
    let replies = [
        call("GitHub", "read_issue", &json!({ "path": own })),
        call(
            "GitHub",
            "read_issue",
            &json!({ "path": format!("{KEY}/.env") }),
        ),
        say("ok"),
    ];
    let events = s.run(replies, "deny").await;
    let cards = cards(&events);
    assert_eq!(cards.len(), 1);
    let paths = cards[0]["outside"]["paths"].as_array().map(Vec::len);
    assert_eq!(paths, Some(1), "the card names it");
    assert_eq!(found(&mut s).await, Vec::<String>::new());
}

/// T-MCP5-34: while svapna can't read its keys it can't blank them out, so nothing that the agent wrote is kept, of a lookup either.
#[tokio::test]
async fn t34_keys_that_cannot_be_read() {
    let mut s = S::new("m5-t34c").await;
    let fs = Fs::new();
    let _ = s.add("GitHub", &fs, Some(KEY)).await;
    let asks = args("GitHub", "read_issue", &json!({ "number": 1 }));
    let written = args(KEY, "read_issue", &json!({ "note": KEY }));
    let both = [
        part("call_tool", &asks),
        part("call_tool", &written),
        part("find_tool", &json!({ "query": KEY })),
    ];
    s.start([turn(&both, "STOP"), say("ok")]).await;
    let card = s.card().await;
    let ks = s.t.ks.clone();
    ks.fail_from(Op::Read, 1, KeyStoreError::Unavailable);
    s.answer(&card, "deny").await;
    let _ = s.end().await;
    ks.heal();
    let results = stored(&s);
    assert_eq!(results.len(), 3);
    assert_eq!(went(&results[1]["outside"]), ("failed", false));
    assert_eq!(found(&mut s).await, Vec::<String>::new());
}

/// T-MCP5-34: where a text is cut, no half of a key is left at the cut (MCP3 S2).
#[tokio::test]
async fn t34_no_half_of_a_key() {
    let mut s = S::new("m5-t34d").await;
    let fs = Fs::new();
    let _ = s.add("GitHub", &fs, Some(KEY)).await;
    // Each cut leaves 20 or 25 characters of the key.
    let before = |cut: usize| format!("{}{KEY}", "y".repeat(cut - 25));
    let field = before(80);
    let unknown = json!({ "server": "GitHub", "tool": "x", "input": {}, field: 1 });
    let rows: [(&str, Reply); 6] = [
        ("a query", find(&before(60))),
        ("a result's id", kept(&json!({ "result": KEY }))),
        ("a server", call(&before(100), "read_issue", &json!({}))),
        ("a tool", call("GitHub", &before(128), &json!({}))),
        ("a field", one("call_tool", &unknown)),
        (
            "a path",
            call(
                "GitHub",
                "read_issue",
                &json!({ "text": format!("cat .env {}", &before(200)[9..]) }),
            ),
        ),
    ];
    let mut wrong = Vec::new();
    for (row, used) in rows {
        let _ = s.new_chat().await;
        let _ = line_of(&mut s, used, "deny").await;
        let places = found(&mut s).await;
        if !places.is_empty() {
            wrong.push(format!("{row}: {places:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
