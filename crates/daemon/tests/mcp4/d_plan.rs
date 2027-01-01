//! A tool server's tools in Plan (b7 MD3, MD4, PL2), written from b7-plan-mode-tests.md: T-B7-03 d and e, 04, 07 d and 14.

use serde_json::{Value, json};
use svapna_agent::plan::{NOT_RUN, SHOWN};

use crate::b_modes::mode;
use crate::fs::Fs;
use crate::h24;
use crate::r::*;
use crate::s::*;
use crate::support::{call as part, reason, say, turn};

async fn not_offered(s: &mut S, card: &Value) {
    for more in ["alwaysAllow", "allowForTask"] {
        let said = h24::answer(&mut s.a.c, &s.chat, card, more).await;
        assert_eq!(reason(&said), Some("notOffered"), "{more}: {said}");
    }
}

/// A remembered tool asks in Plan with two answers, a forbidden one is refused without a card, a card from before loses its third answer, and beside a plan no tool is called.
#[tokio::test]
async fn t03_outside_tools_in_plan() {
    let mut s = S::new("b7-out").await;
    let fs = Fs::new();
    let id = s.add("GitHub", &fs, None).await;
    let _ = remember(&mut s, "GitHub", "read_issue").await;
    add_rule(&mut s, 7, "deny", &id, Some("delete_repo")).await;
    let rules = rules_text(&s);
    let input = json!({ "number": 1 });
    let once = |tool: &str| [call("GitHub", tool, &json!({ "number": 1 })), say("ok")];

    mode(&mut s, "plan").await;
    s.start(once("read_issue")).await;
    let card = s.card().await;
    assert_eq!(card["offers"], json!(TWO), "{card}");
    let shown = &card["outside"];
    let told = (&shown["why"], &shown["isAllowed"]);
    assert_eq!(told, (&json!(["plan"]), &json!(true)), "{card}");
    not_offered(&mut s, &card).await;
    mode(&mut s, "ask").await;
    not_offered(&mut s, &card).await;
    assert_eq!(fs.sent(), 1, "nothing ran yet");
    s.answer(&card, "allowOnce").await;
    let _ = s.end().await;
    assert_eq!(fs.sent(), 2);

    mode(&mut s, "plan").await;
    let _ = s.quiet(once("delete_repo")).await;
    let _ = s.last("error");
    assert_eq!(fs.sent(), 2);

    mode(&mut s, "ask").await;
    s.start(once("post_comment")).await;
    let card = s.card().await;
    assert_eq!(card["offers"], json!(THREE), "{card}");
    mode(&mut s, "plan").await;
    not_offered(&mut s, &card).await;
    s.answer(&card, "allowOnce").await;
    let _ = s.end().await;
    assert_eq!(fs.sent(), 3, "it runs once");

    let parts = [
        part("call_tool", &args("GitHub", "read_issue", &input)),
        part("propose_plan", &json!({ "plan": "Close the issue." })),
    ];
    let _ = s.quiet([turn(&parts, "STOP")]).await;
    let results = s.results();
    let want = [("notRun", NOT_RUN), ("ok", SHOWN)];
    let want = want.map(|(outcome, text)| (outcome.to_owned(), text.to_owned()));
    assert_eq!(results[results.len() - 2..], want);
    assert_eq!(fs.sent(), 3);
    assert_eq!(rules_text(&s), rules);
}
