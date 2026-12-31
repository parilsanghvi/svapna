//! Which of Claude's reasoning goes back, and what happens when Claude refuses it (T-C3-24, 26, 27, 29, 30).

use serde_json::json;
use svapna_agent::RunOutcome;
use svapna_protocol::StopReason;

use crate::cl::{self, NOTES_BETA, answer, read, text, thinking};
use crate::rig::{HELIUM, Rig, lines, stop_at};
use crate::turns::{cut, down, reads, seals};
use crate::{gm, rig::Ran};

const REJECTED: &str = "messages.1.content.0: Invalid `signature` in `thinking` block.";
const NO_DISPLAY: &str = "thinking.adaptive.display: Input should be 'summarized', 'omitted'";
const DROPPED: &str = "earlier reasoning was refused";

pub fn bad(message: &str) -> cl::Reply {
    cl::error(400, "invalid_request_error", message)
}

fn thinks(seal: &str, words: &str) -> cl::Reply {
    answer(&[thinking("", seal), text(words)], "end_turn")
}

#[tokio::test]
async fn t24_reasoning_of_the_current_task_only() {
    let rig = Rig::new("c3t24", []);
    let chat = rig.chat();
    rig.push([
        reads("sig-1", "toolu_1", "long.txt"),
        thinks("sig-2", "Read."),
    ]);
    let one = rig.say(&chat, "first").await;
    rig.push([
        reads("sig-3", "toolu_3", "long.txt"),
        thinks("sig-4", "Again."),
    ]);
    let two = rig.say(&chat, "second").await;
    assert_eq!(
        (one.outcome, two.outcome),
        (RunOutcome::Finished, RunOutcome::Finished)
    );
    rig.push([
        reads("sig-5", "toolu_5", "long.txt"),
        cut(&[thinking("", "sig-6"), text("Half a")]),
    ]);
    let three = rig.run(&chat, Some("third"), stop_at("textDelta")).await;
    rig.push([
        reads("sig-7", "toolu_7", "a.txt"),
        cut(&[thinking("", "sig-8"), text("And a")]),
    ]);
    let four = rig.run(&chat, Some("go on"), stop_at("textDelta")).await;
    rig.push([thinks("sig-9", "Done.")]);
    let five = rig.say(&chat, "and now?").await;
    rig.done();
    assert_eq!((&three.task, &four.task), (&four.task, &five.task));

    let bodies = rig.bodies();
    let sent: Vec<Vec<String>> = bodies.iter().map(seals).collect();
    let all = ["sig-5", "sig-6", "sig-7", "sig-8"];
    let want: [&[&str]; 9] = [
        &[],
        &["sig-1"],
        &[],
        &["sig-3"],
        &[],
        &all[..1],
        &all[..2],
        &all[..3],
        &all,
    ];
    assert_eq!(sent, want);
    let shortened = |n: usize| {
        bodies[n]
            .to_string()
            .matches("[shortened by svapna:")
            .count()
    };
    assert_eq!((shortened(1), shortened(3), shortened(8)), (0, 1, 2));
    seen_by_nobody(&rig, &chat, &[one, two, three, four, five], "sig-");
}

/// No window, log or diagnostics line of these runs holds the word.
fn seen_by_nobody(rig: &Rig, chat: &crate::rig::Chat, runs: &[Ran], word: &str) {
    for ran in runs {
        for event in &ran.sent {
            assert!(!event.to_string().contains(word), "{event}");
        }
        for line in lines(&ran.task) {
            assert!(!line.contains(word), "{line}");
        }
    }
    let log = rig.store.read_log(&chat.id).expect("the log");
    let log = serde_json::to_string(&log).expect("JSON");
    assert!(!log.contains(word), "{log}");
}

/// The lines that tell of a rejection, each with the number of the message.
fn told(ran: &Ran) -> Vec<String> {
    let all = lines(&ran.task).into_iter();
    all.filter(|line| line.contains(DROPPED)).collect()
}

#[tokio::test]
async fn t26_rules_and_tools_changed_in_the_middle_of_a_task() {
    let mut rig = Rig::new("c3t26", []);
    let chat = rig.chat();
    let four = |from: usize| {
        let turn = move |n: usize| reads(&format!("sig-{n}"), &format!("toolu_{n}"), "a.txt");
        (from..from + 4).map(turn).chain([down()])
    };
    rig.push(four(1));
    let first = rig.say(&chat, "read it").await;
    assert_eq!(first.stop().0, "transient");
    for (n, from) in [(1, 5), (2, 9), (3, 13)] {
        match n {
            1 => rig.rules = "\nNew rules of the project.\n".to_owned(),
            2 => rig.rules.clear(),
            _ => rig.shell_timeout = 90,
        }
        rig.push(four(from));
        let ran = rig.resume(&chat).await;
        rig.used();
        assert_eq!(rig.cl.refused().len(), n, "one refusal a change");
        assert_eq!(told(&ran).len(), n, "one line a change");
        assert_eq!(ran.of("error").len(), 1, "only the outage: {:?}", ran.sent);
    }
    let bodies = rig.bodies();
    let held: Vec<usize> = bodies.iter().map(|body| seals(body).len()).collect();
    let want = [0, 1, 2, 3, 4]
        .into_iter()
        .chain([4, 0, 1, 2, 3, 4].repeat(3));
    assert_eq!(held, want.collect::<Vec<_>>());
    let (refused, again) = (&bodies[5], &bodies[6]);
    let calls = |body: &serde_json::Value| {
        let blocks = cl::blocks(body);
        let calls = blocks.filter(|(_, block)| block["type"] == "tool_use");
        calls.count()
    };
    assert_eq!((calls(refused), calls(again)), (4, 4));
    assert_eq!(seals(&bodies[8]), ["sig-5", "sig-6"]);

    let (records, rows) = (rig.calls(&chat), rig.rows(&chat));
    assert_eq!((records.len(), rows.len()), (bodies.len(), bodies.len()));
    for at in [5, 11, 17] {
        assert_eq!(records[at]["endedWith"], "reasoningRejected", "{at}");
        assert_eq!(records[at]["attempts"], 1, "{at}");
        assert_eq!(rows[at]["inputTokens"], json!(null), "{at}");
        assert_eq!(records[at]["messageId"], records[at + 1]["messageId"]);
    }
}

#[tokio::test]
async fn t26_the_line_names_the_message() {
    let rig = Rig::new("c3t26l", []);
    let chat = rig.chat();
    rig.push([
        reads("sig-1", "toolu_1", "a.txt"),
        reads("sig-2", "toolu_2", "a.txt"),
        bad("messages.3.content.0: Invalid `signature` in `thinking` block."),
        thinks("sig-3", "Done."),
    ]);
    let ran = rig.say(&chat, "read it").await;
    rig.done();
    assert_eq!(ran.outcome, RunOutcome::Finished);
    let told = told(&ran);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains(chat.id.as_str()), "{told:?}");
    assert!(told[0].contains("=3"), "{told:?}");
    let texts = told[0].matches(" message=").count();
    assert_eq!(
        texts, 1,
        "daemon.log keeps the last value of a name: {told:?}"
    );
    assert!(!told[0].contains("signature"), "{told:?}");
    let kinds: Vec<&str> = ran
        .sent
        .iter()
        .filter_map(|event| event["type"].as_str())
        .collect();
    for kind in ["error", "retrying", "harnessNote"] {
        assert!(!kinds.contains(&kind), "{kinds:?}");
    }
}

#[tokio::test]
async fn t27_a_second_rejection_ends_the_run_not_the_chat() {
    for row in ["continue", "message", "restart"] {
        let mut rig = Rig::new("c3t27", []);
        let chat = rig.chat();
        rig.push([
            reads("sig-1", "toolu_1", "a.txt"),
            bad(REJECTED),
            bad(REJECTED),
        ]);
        let ran = rig.say(&chat, "read it").await;
        rig.used();
        assert_eq!(
            ran.outcome,
            RunOutcome::Stopped(StopReason::InvalidRequest),
            "{row}"
        );
        assert_eq!(rig.attempts(&chat), [1, 1, 1], "{row}: no third");
        assert_eq!(seals(&rig.last_body()), [""; 0], "{row}");
        if row == "restart" {
            rig.restart(&chat);
            rig.push([bad(REJECTED)]);
        }
        rig.push([thinks("sig-2", "Done.")]);
        let after = if row == "continue" {
            rig.resume(&chat).await
        } else {
            rig.say(&chat, "go on").await
        };
        rig.done();
        assert_eq!(after.outcome, RunOutcome::Finished, "{row}");
        assert_eq!(after.task, ran.task, "{row}");
        assert_eq!(seals(&rig.last_body()), [""; 0], "{row}");
    }
}

#[tokio::test]
async fn t29_a_rejection_and_another_error_in_one_call() {
    let busy = cl::overloaded;
    let rows: [(&str, Vec<cl::Reply>, &[u64], bool); 3] = [
        ("529 first", vec![busy(), bad(REJECTED)], &[1, 2, 1], true),
        (
            "529 on the repeat",
            vec![bad(REJECTED), busy(), busy()],
            &[1, 1, 3],
            true,
        ),
        (
            "the setting too",
            vec![bad(NO_DISPLAY), bad(REJECTED)],
            &[1, 1, 1, 1],
            false,
        ),
    ];
    for (label, script, attempts, has_notes) in rows {
        let rig = Rig::new("c3t29", []);
        let chat = rig.chat();
        rig.push([reads("sig-1", "toolu_1", "a.txt")]);
        rig.push(script);
        rig.push([thinks("sig-2", "Done.")]);
        let ran = rig.say(&chat, "read it").await;
        rig.done();
        assert_eq!(ran.outcome, RunOutcome::Finished, "{label}");
        assert_eq!(rig.attempts(&chat), attempts, "{label}");
        assert_eq!(rig.rows(&chat).len(), attempts.len(), "{label}");
        for kind in ["messageStarted", "messageEnded"] {
            assert_eq!(rig.stored(&chat, kind).len(), 2, "{label}: one answer");
        }
        let last = rig.last_body();
        assert_eq!(seals(&last), [""; 0], "{label}");
        let asks = last["thinking"].get("display").is_some();
        assert_eq!(asks, has_notes, "{label}");
    }
}

/// Claude's text about a block may name the beta; the setting that asks for notes stays on (T-C3-32's last row).
#[tokio::test]
async fn t32_a_rejection_that_names_the_beta_leaves_the_notes_on() {
    let rig = Rig::new("c3t32b", []);
    let chat = rig.chat();
    rig.push([
        reads("sig-1", "toolu_1", "a.txt"),
        bad(&format!("{REJECTED} Remove it, or send {NOTES_BETA}.")),
        thinks("sig-2", "Done."),
    ]);
    let ran = rig.say(&chat, "read it").await;
    rig.done();
    assert_eq!(ran.outcome, RunOutcome::Finished);
    let last = rig.last_body();
    assert_eq!(last["thinking"]["display"], "updates");
    assert_eq!(seals(&last), [""; 0]);
}

/// A 400 about anything else is no reason to ask again.
#[tokio::test]
async fn t32_another_refusal_is_not_repeated() {
    let rig = Rig::new("c3t32c", [bad("max_tokens: too many")]);
    let chat = rig.chat();
    let ran = rig.say(&chat, "hello").await;
    rig.done();
    assert_eq!(rig.attempts(&chat), [1]);
    let (kind, message) = ran.stop();
    assert_eq!(kind, "invalidRequest");
    assert_eq!(
        message,
        "Claude rejected the request: max_tokens: too many."
    );
}

/// The agent's part of T-C3-30: what a window, the log and the other provider get of a task's reasoning.
#[tokio::test]
async fn t30_reasoning_goes_nowhere_else() {
    let rig = Rig::new("c3t30", []);
    let mut chat = rig.chat();
    let secret = "CLTHINK I weigh whether to say this aloud";
    rig.push([
        answer(
            &[thinking(secret, "CLSIG-1"), read("toolu_1", "a.txt")],
            "tool_use",
        ),
        cut(&[cl::redacted("CLSIG-2"), text("Half a")]),
    ]);
    let one = rig.run(&chat, Some("read it"), stop_at("textDelta")).await;
    rig.switch(&mut chat, HELIUM);
    rig.gm.push([gm::say("Gemini goes on.")]);
    let two = rig.say(&chat, "go on").await;
    rig.done();
    let requests = rig.gm.requests();
    assert_eq!(requests.len(), 1);
    let request = requests[0].to_string();
    assert!(request.contains("Half a"), "{request}");
    for word in ["CLTHINK", "CLSIG"] {
        assert!(!request.contains(word), "{word} went to Gemini: {request}");
    }
    let is_note = |event: &serde_json::Value| event["type"] == "agentNote";
    let notes = one.sent.iter().filter(|event| is_note(event)).count();
    assert_eq!(notes, 1, "the one exception of AN3");
    let mut runs = [one, two];
    seen_by_nobody(&rig, &chat, &runs, "CLSIG");
    for ran in &mut runs {
        ran.sent.retain(|event| !is_note(event));
    }
    seen_by_nobody(&rig, &chat, &runs, "CLTHINK");
}
