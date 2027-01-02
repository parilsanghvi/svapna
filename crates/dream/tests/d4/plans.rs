//! A chat in Plan as a dream reads it (b7 PL1), written from b7-plan-mode-tests.md: T-B7-12.

use serde_json::{Value, json};
use svapna_dream::reading::{Said, Span};

use crate::rec::Pc;
use crate::stored::THIS;
use crate::talk::*;

const ZEBRA: &str = "ZEBRA-7f3e: change a and b.";

/// Neither svapna's notes nor a plan nor its acceptance is taken as the user's words.
#[test]
fn t12_only_the_users_words() {
    let note = |kind: &str| json!({ "type": "harnessNote", "taskId": THIS, "kind": kind, "text": "[svapna harness note, not from the user] Plan." });
    let planned: Value = json!({ "type": "planProposed", "taskId": THIS, "planId": "p1", "text": ZEBRA, "callId": "c1" });
    let script = Script::new()
        .typed("Make it retry.")
        .raw(note("planBegan"))
        .agent("I read the client.")
        .raw(planned)
        .raw(json!({ "type": "planAccepted", "planId": "p1", "mode": "ask" }))
        .raw(note("planEnded"))
        .typed("And the tests.")
        .agent("Done.")
        .close();
    let pc = Pc::new("b7t12");
    let id = script.write(&pc);
    let chat = script.read(&pc, &id).expect("a chat as svapna writes it");
    let typed = |text: &str| {
        vec![Span {
            text: text.to_owned(),
            typed: true,
        }]
    };
    let said = chat.messages.iter().filter_map(|m| match &m.said {
        Said::User(spans) => Some(spans.clone()),
        Said::Agent(_) => None,
    });
    let want = [typed("Make it retry."), typed("And the tests.")];
    assert_eq!(said.collect::<Vec<_>>(), want);
}
