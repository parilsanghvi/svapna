//! What the mcp4 tests add to the mcp3 harness: a remembered tool, rules typed by hand, and the records of approvals.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::h24;
use crate::s::*;
use crate::support::say;

/// The answers of a card with which a tool can be remembered, and of one without.
pub const THREE: [&str; 3] = ["allowOnce", "alwaysAllow", "deny"];
pub const TWO: [&str; 2] = ["allowOnce", "deny"];

/// Answers "allow and remember" and gives svapna's answer to it.
pub async fn always(s: &mut S, card: &Value) -> Value {
    let done = h24::answer(&mut s.a.c, &s.chat, card, "alwaysAllow").await;
    assert!(done["result"].is_object(), "allow and remember: {done}");
    done["result"].clone()
}

/// Calls a tool, remembers it at its card, and gives the rule's id.
pub async fn remember(s: &mut S, server: &str, tool: &str) -> String {
    let input = json!({ "number": 1 });
    s.start([call(server, tool, &input), say("ok")]).await;
    let card = s.card().await;
    assert_eq!(card["offers"], json!(THREE), "{card}");
    assert_eq!(always(s, &card).await, json!({ "ruleSaved": true }));
    let events = s.end().await;
    let _ = s.last("ok");
    let answered = events.iter().find(|e| e["type"] == "permissionAnswered");
    let rule = &answered.expect("an answer")["ruleId"];
    rule.as_str().expect("a rule").to_owned()
}

/// A run of one call that must show a card, answered so; gives the card.
pub async fn asked(
    s: &mut S,
    server: &str,
    tool: &str,
    input: &Value,
    answer: &'static str,
) -> Value {
    let events = s.run([call(server, tool, input), say("ok")], answer).await;
    let mut cards = cards(&events);
    assert_eq!(cards.len(), 1, "{tool}: {cards:?}");
    cards.remove(0)
}

/// A run of one call that must work without a card.
pub async fn runs(s: &mut S, server: &str, tool: &str, input: &Value) {
    let _ = s.quiet([call(server, tool, input), say("ok")]).await;
    let _ = s.last("ok");
}

pub fn rules_text(s: &S) -> String {
    h24::rules_text(&s.t.d, &s.project)
}

/// Writes the project's rules as an editor would.
pub fn put_rules(s: &S, text: &str) {
    h24::write_rules(s.t.d.home(), &s.project, text);
}

pub async fn accept_rules(s: &mut S) {
    h24::acknowledge(&s.t.d, &mut s.a.c, &s.project).await;
}

/// Adds a rule by hand at the end of the file, and the user accepts it.
pub async fn add_rule(s: &mut S, n: u32, verdict: &str, server: &str, tool: Option<&str>) {
    let tool = tool.map_or_else(String::new, |tool| format!("tool = \"{tool}\"\n"));
    let id = h24::rid(n);
    let rule = format!(
        "\n[[rule]]\nid = \"{id}\"\nclass = \"outside\"\nverdict = \"{verdict}\"\nserver = \"{server}\"\n{tool}"
    );
    let text = std::fs::read_to_string(h24::rules_file(&s.t.d, &s.project));
    let text = text.unwrap_or_else(|_| "v = 1\n".to_owned());
    put_rules(s, &format!("{text}{rule}"));
    accept_rules(s).await;
}

pub fn records_dir(s: &S, project: &str) -> PathBuf {
    s.t.d.home().join("tools-approved").join(project)
}

/// The records of the project's approvals, by file name.
pub fn records(s: &S) -> Vec<(String, Value)> {
    let entries = std::fs::read_dir(records_dir(s, &s.project)).into_iter();
    let mut records: Vec<(String, Value)> = entries
        .flatten()
        .map(|entry| {
            let entry = entry.expect("an entry");
            let bytes = std::fs::read(entry.path()).expect("a record");
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, serde_json::from_slice(&bytes).expect("JSON"))
        })
        .collect();
    records.sort_by(|a, b| a.0.cmp(&b.0));
    records
}
