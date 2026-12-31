//! Servers that speak an older version of MCP over the usual transports: T-MCP2-17, rows of 31 December.

use serde_json::{Value, json};
use svapna_protocol::ToolServerFaultKind as Kind;

use crate::fs::{Era, Fs};
use crate::h::*;
use crate::h1::{KEY, program, service};

const OLDER: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// A version of MCP from before the first one anybody uses.
const UNKNOWN: &str = "2024-10-07";

fn fp_path() -> String {
    fp_exe().display().to_string()
}

/// T-MCP2-17: a service that only knows the old first question works, and svapna goes on in the service's own version; so does one that refuses the new version and lists an older one.
#[tokio::test]
async fn t17_a_service_of_each_older_version() {
    let w = World::new("t17d");
    let old = OLDER.map(|version| (version, Era::Old(version)));
    let listed = OLDER.map(|version| (version, Era::Lists(version)));
    for (n, (version, era)) in old.into_iter().chain(listed).enumerate() {
        let fs = Fs::of(era);
        let id = w.add(&service(&format!("S{n}"), &fs.url(), Some(KEY)));
        let chat = w.chat(&format!("ch{n}"), &json!({}));
        let names = w.names(&chat, &id).await;
        let names = names.unwrap_or_else(|e| panic!("{era:?}: {e:?}"));
        assert_eq!(names.len(), 3, "{era:?}: {names:?}");
        let answer = w.call(&chat, &id, json!({ "number": 3 })).await;
        assert_eq!(text(answer), "issue 3", "{era:?}");
        assert_eq!(fs.sent(), 1, "{era:?}");
        for request in fs.seen() {
            if matches!(request.method(), "tools/list" | "tools/call") {
                let said = request.header("mcp-protocol-version");
                assert_eq!(said, Some(version), "{era:?}: {}", request.method());
            }
        }
    }
}

/// T-MCP2-17: the same for programs.
#[tokio::test]
async fn t17_a_program_of_each_older_version() {
    let w = World::new("t17e");
    let old = OLDER.map(|version| (version, "old"));
    let listed = OLDER.map(|version| (version, "listsOld"));
    for (n, (version, era)) in old.into_iter().chain(listed).enumerate() {
        let row = format!("{era} {version}");
        let id = w.add(&program(&format!("P{n}"), &fp_path(), vec![], &[]));
        let chat = w.chat(
            &format!("ch{n}"),
            &json!({ "era": era, "version": version }),
        );
        let answer = w.call(&chat, &id, json!({ "number": 3 })).await;
        assert_eq!(text(answer), "issue 3", "{row}");
        assert_eq!(chat.sent(), 1, "{row}");
        let names = w.names(&chat, &id).await;
        let names = names.unwrap_or_else(|e| panic!("{row}: {e:?}"));
        assert_eq!(names.len(), 3, "{row}: {names:?}");
    }
}

/// The versions the old first question asked for, in order.
fn asked_for<'a>(messages: impl Iterator<Item = &'a Value>) -> Vec<&'a str> {
    messages
        .filter(|message| message["method"] == "initialize")
        .filter_map(|message| message["params"]["protocolVersion"].as_str())
        .collect()
}

/// T-MCP2-17: the old first question asks for 2025-11-25, never again for the version that was just refused.
#[tokio::test]
async fn t17_what_the_old_question_asks_for() {
    let w = World::new("t17f");
    let mut wrong = Vec::new();
    for (n, (era, name)) in [
        (Era::Old("2025-06-18"), "old"),
        (Era::Lists("2025-06-18"), "listsOld"),
    ]
    .into_iter()
    .enumerate()
    {
        let fs = Fs::of(era);
        let id = w.add(&service(&format!("S{n}"), &fs.url(), Some(KEY)));
        let chat = w.chat(&format!("s{n}"), &json!({}));
        let _ = text(w.call(&chat, &id, json!({})).await);
        let seen = fs.seen();
        let asked = asked_for(seen.iter().map(|request| &request.body));
        if asked != ["2025-11-25"] {
            wrong.push(format!("a service, {name}: {asked:?}"));
        }

        let id = w.add(&program(&format!("P{n}"), &fp_path(), vec![], &[]));
        let chat = w.chat(
            &format!("p{n}"),
            &json!({ "era": name, "version": "2025-06-18" }),
        );
        let _ = text(w.call(&chat, &id, json!({})).await);
        let messages = chat.messages();
        let asked = asked_for(messages.iter());
        if asked != ["2025-11-25"] {
            wrong.push(format!("a program, {name}: {asked:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// T-MCP2-17: a version nobody knows is too old, answered or listed, and is named.
#[tokio::test]
async fn t17_a_version_nobody_knows() {
    let w = World::new("t17g");
    let chat = w.chat("ch1", &json!({}));
    for (n, era) in [Era::Old(UNKNOWN), Era::Lists(UNKNOWN)]
        .into_iter()
        .enumerate()
    {
        let fs = Fs::of(era);
        let id = w.add(&service(&format!("S{n}"), &fs.url(), Some(KEY)));
        let e = w.call(&chat, &id, json!({})).await.expect_err("too old");
        let sentence = e.fault.sentence("GitHub");
        assert_eq!(e.fault.kind(), Kind::TooOld, "{era:?}: {sentence}");
        assert!(sentence.contains(UNKNOWN), "{era:?}: {sentence}");
        assert_eq!(fs.sent(), 0, "{era:?}");
    }
}
