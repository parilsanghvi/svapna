//! What a summary is asked with, and what of the answer is taken (T-B5-19 and 23).

use serde_json::{Value, json};
use svapna_agent::RunOutcome;
use svapna_agent::summary::REQUEST_NOTE;

use crate::cl::{self, MESSAGES, OPUS, SONNET, answer, thinking};
use crate::gm;
use crate::long::{
    FIRST, HEAD, Long, asks, first_text, is_claude, level, parts, reasoning, without,
};
use crate::rig::HELIUM;
use crate::turns::{down, refusal};

const DONE: RunOutcome = RunOutcome::Finished;

/// A chat that is nearly full after this run's files, or never with a large budget.
async fn filled(label: &str, model: &str, pick: Option<&str>, is_long: bool) -> Long {
    let mut long = Long::new(label, model);
    if !is_long {
        long.rig.budgets.history = 400_000;
    }
    long.rig.menu(&long.chat).level(pick);
    long.reads(model, FIRST);
    if is_long {
        long.says(model, "SUMMARY-1");
    }
    long.says(model, "Done.");
    assert_eq!(long.say("go").await.outcome, DONE);
    long.done();
    long
}

fn bodies(long: &Long, model: &str) -> Vec<Value> {
    if is_claude(model) {
        long.rig.bodies()
    } else {
        long.to_gemini()
    }
}

/// T-B5-19 (SU5, TL8): the chat's next request with one note more, so the provider's cache serves it.
#[tokio::test]
async fn t19_the_next_request_and_a_note() {
    for (model, pick, want) in [
        (HELIUM, Some("low"), "low"),
        (SONNET, None, "medium"),
        (OPUS, Some("xhigh"), "xhigh"),
    ] {
        let long = filled("b5t19", model, pick, true).await;
        let other = filled("b5t19o", model, pick, false).await;
        let (sent, plain) = (bodies(&long, model), bodies(&other, model));
        let (asked, next) = (&sent[FIRST], &plain[FIRST]);
        assert!(asks(asked), "{model}");
        assert_eq!(sent.iter().filter(|body| asks(body)).count(), 1, "{model}");
        assert!(!plain.iter().any(asks), "{model}");
        assert_eq!(level(asked), want, "{model}");

        let mut expected = parts(next);
        let note = if is_claude(model) {
            json!({ "type": "text", "text": REQUEST_NOTE })
        } else {
            json!({ "text": REQUEST_NOTE })
        };
        expected.push(("user".to_owned(), note));
        assert_eq!(parts(asked), expected, "{model}");
        if is_claude(model) {
            assert_eq!(
                (&asked["max_tokens"], &next["max_tokens"]),
                (&json!(32_000), &json!(128_000))
            );
            let moving = ["messages", "max_tokens"];
            assert_eq!(without(asked, &moving), without(next, &moving));
            let seen = long.rig.cl.seen();
            assert_eq!(seen[FIRST].path, MESSAGES);
            assert!(
                seen[FIRST].read > seen[FIRST - 1].read,
                "the cache serves it"
            );
        } else {
            let mut config = asked["generationConfig"].clone();
            let limit = config
                .as_object_mut()
                .expect("it")
                .remove("maxOutputTokens");
            assert_eq!(limit, Some(json!(32_000)));
            assert_eq!(config, next["generationConfig"]);
            let moving = ["contents", "generationConfig"];
            assert_eq!(without(asked, &moving), without(next, &moving));
        }
        let last = sent.last().expect("the last");
        assert!(first_text(last).contains(HEAD) && first_text(last).contains("SUMMARY-1"));
        assert!(!last.to_string().contains("This chat is getting long"));
    }
}

/// T-B5-19 (SU6): the note asks for every point, and for no call.
#[test]
fn t19_what_it_asks_for() {
    for words in [
        "What the user wants",
        "every rule they gave",
        "which files were changed and why",
        "tried and failed",
        "last result",
        "very next step",
        "accepted a plan",
        "1,500 words",
        "memories by their ids",
        "call no tool",
    ] {
        assert!(REQUEST_NOTE.contains(words), "{words}");
    }
}

/// T-B5-23 a, d and e (SU6, SU8): no summary of it, nothing runs, the task goes on, and the next step tries once more.
#[tokio::test]
async fn t23_answers_that_are_no_summary() {
    let call = |name: &str, args: Value| json!({ "functionCall": { "name": name, "args": args } });
    let writes = || call("write_file", json!({ "path": "new.txt", "content": "x" }));
    let text = |text: &str| json!({ "text": text });
    let rows = [
        ("empty", gm::turn(&[], "STOP")),
        ("only spaces", gm::say(" \n ")),
        ("cut off", gm::turn(&[text("Half a summary")], "MAX_TOKENS")),
        ("too long", gm::say(&"x".repeat(24_001))),
        ("too long in bytes", gm::say(&"\u{939}".repeat(8_001))),
        (
            "with a call",
            gm::turn(&[text("A summary."), writes()], "STOP"),
        ),
        (
            "only a call",
            gm::turn(
                &[call("run_shell", json!({ "command": "echo hi" }))],
                "STOP",
            ),
        ),
    ];
    for (row, bad) in rows {
        let long = Long::new("b5t23", HELIUM);
        long.reads(HELIUM, FIRST);
        long.rig.gm.push([bad.clone()]);
        long.reads(HELIUM, 1);
        long.rig.gm.push([bad]);
        long.says(HELIUM, "Done.");
        let ran = long.say("go").await;
        assert_eq!(ran.outcome, DONE, "{row}");
        long.done();
        let sent = long.to_gemini();
        let places: Vec<usize> = (0..sent.len()).filter(|at| asks(&sent[*at])).collect();
        assert_eq!(places, [FIRST, FIRST + 2], "{row}");
        let modes = [FIRST, FIRST + 2].map(|at| forbids_calls(&sent[at]));
        assert_eq!(modes, [false, row.ends_with("a call")], "{row}");
        assert!(long.made().is_empty(), "{row}");
        let failed = long.stored("summaryFailed");
        assert_eq!(failed.len(), 2, "{row}");
        assert!(failed.iter().all(|f| f["declined"] == false), "{row}");
        assert_eq!(long.stored("toolCall").len(), FIRST + 1, "{row}");
        assert!(ran.of("permissionAsked").is_empty(), "{row}");
        assert!(!long.rig.root.path.join("work/new.txt").exists(), "{row}");
    }
}

/// Whether a request lets Gemini call no tool.
fn forbids_calls(body: &Value) -> bool {
    body["toolConfig"]["functionCallingConfig"]["mode"] == "NONE"
}

/// T-B5-23 d (SU8): only the second try forbids calls, and not the first one after a stop.
#[tokio::test]
async fn t23_calls_are_forbidden_once() {
    let call = json!({ "functionCall": { "name": "list", "args": { "path": "." } } });
    let long = Long::new("b5t23d", HELIUM);
    long.reads(HELIUM, FIRST);
    long.rig.gm.push([gm::turn(&[call], "STOP")]);
    long.rig.gm.push([gm::day_limit()]);
    let ran = long.say("go").await;
    assert!(matches!(ran.outcome, RunOutcome::Stopped(_)));
    long.says(HELIUM, "SUMMARY-1");
    long.says(HELIUM, "Done.");
    assert_eq!(long.say("go on").await.outcome, DONE);
    long.done();
    let sent = long.to_gemini();
    let asked: Vec<bool> = sent.iter().filter(|b| asks(b)).map(forbids_calls).collect();
    assert_eq!(asked, [false, false], "the cache is kept");
}

/// T-B5-19 (SU5): the answer may take 32,000 tokens, or 8,000 where the model has no room for more, or there is no summary.
#[tokio::test]
async fn t19_the_room_for_the_answer() {
    const SIZE: u64 = 1_048_576;
    for (tokens, want) in [
        (SIZE - 32_000, Some(32_000)),
        (SIZE - 31_999, Some(8_000)),
        (SIZE - 8_000, Some(8_000)),
        (SIZE - 7_999, None),
    ] {
        let mut long = Long::new("b5t19r", HELIUM);
        long.rig.budgets.history = 2_000_000;
        long.rig.gm.push([gm::counted(900_000)]);
        long.says(HELIUM, "Done.");
        let text = "x".repeat(2_700_000);
        assert_eq!(long.say(&text).await.outcome, DONE);
        let counts = if want == Some(32_000) { 1 } else { 2 };
        long.rig.gm.push((0..counts).map(|_| gm::counted(tokens)));
        if want.is_some() {
            long.says(HELIUM, "SUMMARY-1");
        } else {
            long.rig.gm.push([gm::counted(900_000)]);
        }
        long.says(HELIUM, "Done.");
        assert_eq!(long.say("go on").await.outcome, DONE, "{tokens}");
        long.done();
        let sent = long.to_gemini();
        let asked = sent.iter().find(|body| asks(body));
        let most = asked.map(|body| body["generationConfig"]["maxOutputTokens"].as_u64());
        assert_eq!(most.flatten(), want, "{tokens}");
    }
}

/// T-B5-23 b (SU6): 24,000 bytes are a summary, whatever the script.
#[tokio::test]
async fn t23_the_longest_summary() {
    for text in ["x".repeat(24_000), "\u{939}".repeat(8_000)] {
        let long = Long::new("b5t23b", HELIUM);
        long.reads(HELIUM, FIRST);
        long.says(HELIUM, &text);
        long.reads(HELIUM, 1);
        long.says(HELIUM, "Done.");
        assert_eq!(long.say("go").await.outcome, DONE);
        long.done();
        assert_eq!(long.asked(), 1, "none follows at once");
        assert_eq!(long.stored("historySummarised")[0]["text"], text);
    }
}

/// T-B5-23 c and T-B5-24 d, e (SU8): declined once, no other try before the chat's model changes, whatever the user says and whenever svapna starts.
#[tokio::test]
async fn t23_a_declined_summary() {
    for (model, other) in [(HELIUM, SONNET), (SONNET, HELIUM)] {
        let mut long = Long::new("b5t23c", model);
        let stops = |long: &Long| {
            if is_claude(model) {
                long.rig.push([down()]);
            } else {
                long.rig.gm.push([gm::day_limit()]);
            }
        };
        long.reads(model, FIRST);
        if is_claude(model) {
            long.rig.push([refusal(&[], None)]);
        } else {
            long.rig.gm.push([gm::turn(&[], "SAFETY")]);
        }
        for text in ["go", "go on", "and on"] {
            stops(&long);
            let ran = long.say(text).await;
            assert!(matches!(ran.outcome, RunOutcome::Stopped(_)), "{model}");
            assert_eq!(long.asked(), 1, "{model}: {text}");
            long.rig.restart(&long.chat);
        }
        assert_eq!(long.stored("summaryFailed")[0]["declined"], true);

        long.rig.switch(&long.chat, other);
        long.says(other, "SUMMARY-1");
        long.says(other, "Done.");
        assert_eq!(long.rig.resume(&long.chat).await.outcome, DONE, "{other}");
        long.rig.used();
        assert_eq!(long.made(), [other]);
    }
}

/// T-B5-23 f (SU5): the reasoning of a summary is never sent again.
#[tokio::test]
async fn t23_the_reasoning_of_a_summary() {
    let long = Long::new("b5t23f", SONNET);
    long.reads(SONNET, FIRST);
    let blocks = [thinking("", "CLSIG-sum"), cl::text("SUMMARY-1")];
    long.rig.push([answer(&blocks, "end_turn")]);
    long.reads(SONNET, 1);
    long.says(SONNET, "Done.");
    assert_eq!(long.say("go").await.outcome, DONE);
    long.done();
    assert_eq!(long.made(), [SONNET]);
    for body in long.rig.bodies() {
        assert!(!reasoning(&body).contains(&"CLSIG-sum".to_owned()));
    }
    let last = long.rig.last_body();
    let after = format!("CLSIG-{}", FIRST + 1);
    assert_eq!(reasoning(&last), [after], "the step after it");
    assert!(first_text(&last).contains("SUMMARY-1"));
}
