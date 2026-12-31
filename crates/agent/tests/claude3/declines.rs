//! What Claude declined, what stands in its place, and who may go on (T-C3-34 to 38, 47, 48).

use serde_json::{Value, json};
use svapna_agent::RunOutcome;
use svapna_protocol::{ProviderId, StopReason};

use crate::cl::{self, OPUS, SONNET, answer, read, says, text, thinking};
use crate::gm;
use crate::rig::{Chat, HELIUM, Ran, Rig, With, stop_at};
use crate::turns::{broken, down, reads, refusal, seals, shape};

const MESSAGE: &str = "[left out: Claude declined this message]";
const RESULT: &str = "[left out: Claude declined to read this]";

const DECLINED: RunOutcome = RunOutcome::Stopped(StopReason::Declined);

/// The user's side of a request: its texts and results.
fn users(body: &Value) -> Vec<String> {
    let all = shape(body).into_iter();
    all.filter_map(|block| block.strip_prefix("user ").map(str::to_owned))
        .collect()
}

/// Who may go on without a new message, as the stored records say.
fn may_go_on(rig: &Rig, chat: &Chat) -> [bool; 3] {
    let history = rig.history(chat);
    [SONNET, OPUS, HELIUM].map(|model| history.declines().may_go_on(model))
}

fn no_mark(rig: &Rig, from: usize, mark: &str) {
    for body in &rig.bodies()[from..] {
        assert!(!body.to_string().contains(mark), "{:?}", shape(body));
    }
}

fn queues(rig: &Rig, text: &'static str) -> With {
    let kept = std::sync::Arc::clone(&rig.kept);
    let told = std::sync::atomic::AtomicBool::new(false);
    With {
        hook: Some(Box::new(move |event, _| {
            let is_first = event["type"] == "toolResult"
                && !told.swap(true, std::sync::atomic::Ordering::SeqCst);
            if is_first {
                kept.queue(text);
            }
        })),
        stops_in_tool: false,
    }
}

#[tokio::test]
async fn t34_a_declined_message() {
    const WHY: &str = "This looks like something I can't help with.";
    let half = [
        thinking("A note that ends before it says no.", "sig-1"),
        text("I was going to"),
        read("toolu_1", "a.txt"),
    ];
    let said = "Claude declined this request: This looks like something I can't help with.";
    let rows = [
        (
            Some(WHY),
            true,
            format!("{said} Write a new message, or switch to Gemini and press Continue."),
        ),
        (
            Some(WHY),
            false,
            format!("{said} Write a new message to go on."),
        ),
        (
            None,
            true,
            "Claude declined this request. Write a new message, or switch to Gemini and press Continue."
                .to_owned(),
        ),
    ];
    for (why, has_gemini, want) in rows {
        let mut rig = Rig::new("c3t34", [refusal(&half, why)]);
        let chat = rig.chat();
        if !has_gemini {
            rig.remove_key(ProviderId::Gemini);
        }
        let ran = rig.say(&chat, "do MARK-1").await;
        rig.done();
        assert_eq!(ran.outcome, DECLINED);
        assert_eq!(ran.stop(), ("declined".to_owned(), want));
        assert!(rig.stored(&chat, "toolCall").is_empty());
        let shown: String = ran
            .of("textDelta")
            .iter()
            .filter_map(|delta| delta["text"].as_str())
            .collect();
        assert_eq!(shown, "I was going to");
        assert_eq!(ran.of("messageEnded")[0]["finishReason"], "declined");
        let rows = rig.rows(&chat);
        assert_eq!((rows.len(), &rows[0]["outputTokens"]), (1, &json!(5)));

        rig.restart(&chat);
        assert_eq!(may_go_on(&rig, &chat), [false, false, true]);
        rig.push([says("Done.")]);
        let next = rig.say(&chat, "do MARK-2").await;
        assert_eq!(
            (next.outcome, &next.task),
            (RunOutcome::Finished, &ran.task)
        );
        assert_eq!(users(&rig.last_body()), [MESSAGE, "do MARK-2"]);
        rig.push([says("Hello.")]);
        rig.say(&chat, "another task").await;
        rig.done();
        let last = shape(&rig.last_body());
        assert_eq!(
            last[..2],
            [format!("user {MESSAGE}"), "user do MARK-2".to_owned()]
        );
        no_mark(&rig, 1, "MARK-1");
        no_mark(&rig, 1, "I was going to");
    }
}

/// Two parallel reads, of which Claude declines to read what they gave.
async fn declined_results(rig: &Rig, chat: &Chat) -> Ran {
    rig.root.write("work/marked.txt", "MARK-3 in a file\n");
    let two = [
        thinking("", "sig-1"),
        read("toolu_1", "a.txt"),
        read("toolu_2", "marked.txt"),
    ];
    rig.push([answer(&two, "tool_use"), refusal(&[], None)]);
    let ran = rig.say(chat, "read both").await;
    assert_eq!(ran.outcome, DECLINED);
    ran
}

#[tokio::test]
async fn t35_a_declined_tool_result() {
    for has_gemini in [true, false] {
        let rig = Rig::new("c3t35", []);
        let chat = rig.chat();
        if !has_gemini {
            rig.remove_key(ProviderId::Gemini);
        }
        let ran = declined_results(&rig, &chat).await;
        assert_eq!(
            ran.stop().1,
            "Claude declined this request. Write a new message, or switch to another model and press Continue."
        );
        assert_eq!(may_go_on(&rig, &chat), [false, true, true]);
        rig.push([answer(&[thinking("", "sig-2"), text("Done.")], "end_turn")]);
        rig.say(&chat, "without them").await;
        let body = rig.last_body();
        assert_eq!(seals(&body), ["sig-1"], "the turn's reasoning stays");
        let want = [
            "user read both".to_owned(),
            "assistant reasoning sig-1".to_owned(),
            "assistant call toolu_1".to_owned(),
            "assistant call toolu_2".to_owned(),
            format!("user toolu_1: {RESULT}"),
            format!("user toolu_2: {RESULT}"),
            "user without them".to_owned(),
        ];
        assert_eq!(shape(&body), want);
        let results = rig.stored(&chat, "toolResult");
        assert_eq!(results.len(), 2, "each call ran once");
        assert!(results[1]["modelCopy"].to_string().contains("MARK-3"));

        rig.push([says("Hello.")]);
        rig.say(&chat, "another task").await;
        rig.done();
        let next = users(&rig.last_body());
        let short = [format!("toolu_1: {RESULT}"), format!("toolu_2: {RESULT}")];
        assert_eq!(next[1..3], short, "not shortened further");
        no_mark(&rig, 2, "MARK-3");
    }
}

#[tokio::test]
async fn t36_the_declined_message_was_the_chats_first() {
    for before in [false, true] {
        let rig = Rig::new("c3t36", []);
        let mut chat = rig.chat();
        if before {
            rig.push([says("Hello.")]);
            rig.say(&chat, "an accepted task").await;
        }
        rig.push([refusal(&[], None)]);
        rig.say(&chat, "do MARK-1").await;
        let from = rig.bodies().len();
        rig.switch(&mut chat, HELIUM);
        rig.gm.push([
            gm::calls([gm::rf("a.txt"), gm::rf("b.txt")]),
            gm::say("Gemini did it."),
        ]);
        let ran = rig.resume(&chat).await;
        assert_eq!(ran.outcome, RunOutcome::Finished);
        assert!(rig.gm.requests()[0].to_string().contains("do MARK-1"));
        rig.switch(&mut chat, SONNET);
        rig.push([says("Done.")]);
        rig.say(&chat, "thank you").await;
        rig.done();
        let last = shape(&rig.last_body());
        let at = if before { 2 } else { 0 };
        assert_eq!(last[at], format!("user {MESSAGE}"));
        assert!(last.contains(&"assistant Gemini did it.".to_owned()));
        let calls = last.iter().filter(|b| b.starts_with("assistant call "));
        assert_eq!(calls.count(), 2, "{last:?}");
        no_mark(&rig, from, "MARK-1");
    }
}

#[tokio::test]
async fn t37_a_result_and_a_queued_message() {
    let rig = Rig::new("c3t37a", [reads("sig-1", "toolu_1", "a.txt")]);
    let chat = rig.chat();
    rig.push([refusal(&[], None)]);
    let ran = rig
        .run(&chat, Some("read it"), queues(&rig, "and MARK-2"))
        .await;
    assert_eq!(ran.outcome, DECLINED);
    assert_eq!(may_go_on(&rig, &chat), [false, false, true]);
    assert!(
        users(&rig.last_body()).contains(&"and MARK-2".to_owned()),
        "both were in it"
    );
    rig.push([says("Done.")]);
    rig.say(&chat, "go on").await;
    rig.done();
    let result = format!("toolu_1: {RESULT}");
    assert_eq!(
        users(&rig.last_body()),
        ["read it", result.as_str(), MESSAGE, "go on"]
    );
}

#[tokio::test]
async fn t37_two_messages_no_model_had_answered() {
    let rig = Rig::new("c3t37b", [cl::Reply::Silent]);
    let chat = rig.chat();
    rig.run(&chat, Some("do MARK-1"), stop_at("messageStarted"))
        .await;
    rig.push([refusal(&[], None)]);
    rig.say(&chat, "do MARK-2").await;
    rig.push([says("Done.")]);
    rig.say(&chat, "go on").await;
    rig.done();
    assert_eq!(users(&rig.last_body()), [MESSAGE, MESSAGE, "go on"]);
}

/// Rows c and d: svapna's own note is the newest entry.
#[tokio::test]
async fn t37_an_accepted_message_stays() {
    let rig = Rig::new("c3t37c", []);
    let chat = rig.chat();
    let wrong = cl::call("toolu_1", "read_file", &json!({ "wrong": 1 }));
    rig.push([
        answer(&[thinking("", "sig-1"), wrong], "tool_use"),
        refusal(&[], None),
    ]);
    rig.say(&chat, "the accepted message").await;
    rig.push([says("Done.")]);
    rig.say(&chat, "go on").await;
    rig.done();
    let last = users(&rig.last_body());
    assert_eq!(last[0], "the accepted message");
    assert_eq!(last[1], format!("toolu_1: {RESULT}"));
    assert!(last[2].starts_with("[svapna harness note"), "{last:?}");
    assert_eq!(last[3..], ["go on"]);
    assert_eq!(seals(&rig.last_body()), ["sig-1"]);

    let mut rig = Rig::new("c3t37d", []);
    let chat = rig.chat();
    rig.push([
        reads("sig-1", "toolu_1", "a.txt"),
        reads("sig-2", "toolu_2", "b.txt"),
    ]);
    let results = std::sync::atomic::AtomicUsize::new(0);
    let hook: crate::rig::Hook = Box::new(move |event, cancel| {
        let is_result = event["type"] == "toolResult";
        let before = results.fetch_add(usize::from(is_result), std::sync::atomic::Ordering::SeqCst);
        if is_result && before == 1 {
            cancel.cancel();
        }
    });
    let with = With {
        hook: Some(hook),
        stops_in_tool: false,
    };
    rig.run(&chat, Some("the accepted message"), with).await;
    rig.push([refusal(&[], None)]);
    rig.say(&chat, "do MARK-1").await;
    rig.restart(&chat);
    rig.push([says("Done.")]);
    rig.say(&chat, "go on").await;
    rig.done();
    let last = users(&rig.last_body());
    assert_eq!(last[0], "the accepted message");
    assert!(last[1].starts_with("toolu_1: ") && last[1].contains("alpha"));
    assert_eq!(last[2], format!("toolu_2: {RESULT}"));
    assert_eq!(last[3..], [MESSAGE, "go on"]);
}

#[tokio::test]
async fn t37_the_note_of_an_automatic_resume() {
    let mut rig = Rig::new("c3t37e", [reads("sig-1", "toolu_1", "a.txt")]);
    let chat = rig.chat();
    rig.killed(&chat, Some("the accepted message"), "toolResult")
        .await;
    rig.push([refusal(&[], None)]);
    let ran = rig.resume(&chat).await;
    assert_eq!(ran.outcome, DECLINED);
    assert_eq!(may_go_on(&rig, &chat), [false, true, true]);
    rig.push([says("Done.")]);
    rig.say(&chat, "go on").await;
    rig.done();
    let last = users(&rig.last_body());
    assert_eq!(last[0], "the accepted message");
    assert_eq!(last[1], format!("toolu_1: {RESULT}"));
    assert_eq!(last[2], svapna_agent::RESUME_NOTE);
    assert_eq!(last[3..], ["go on"]);
}

#[tokio::test]
async fn t38_declined_twice_and_on_both_claude_models() {
    let rig = Rig::new("c3t38", []);
    let mut chat = rig.chat_on(OPUS);
    declined_results(&rig, &chat).await;
    for mark in ["do MARK-1", "do MARK-2"] {
        rig.push([refusal(&[], None)]);
        assert_eq!(rig.say(&chat, mark).await.outcome, DECLINED);
    }
    let from = rig.bodies().len();
    rig.push([says("Done.")]);
    rig.say(&chat, "then FINALLY").await;
    rig.switch(&mut chat, SONNET);
    rig.push([says("Hello.")]);
    rig.say(&chat, "on the other one").await;
    for mark in ["MARK-1", "MARK-2", "MARK-3"] {
        no_mark(&rig, from, mark);
    }
    let bodies = rig.bodies();
    assert!(!bodies[from - 1].to_string().contains("MARK-1"));
    assert_eq!(rig.last_body()["model"], SONNET);

    rig.switch(&mut chat, HELIUM);
    rig.gm.push([gm::say("Gemini here.")]);
    rig.say(&chat, "and you?").await;
    rig.done();
    let request = rig.gm.requests()[0].to_string();
    let place = |word: &str| request.find(word).unwrap_or_else(|| panic!("no {word}"));
    assert!(place("MARK-3 in a file") < place("do MARK-1"));
    assert!(place("do MARK-1") < place("do MARK-2"));
    assert!(place("do MARK-2") < place("then FINALLY"));
    assert!(!request.contains("left out: Claude"), "{request}");
}

/// Ten tasks on Gemini, each with a result.
async fn past(rig: &Rig) -> Chat {
    let chat = rig.chat_on(HELIUM);
    for n in 0..10 {
        rig.gm.push([
            gm::one(gm::rf("a.txt")),
            gm::say(&format!("Gemini's answer {n}.")),
        ]);
        let ran = rig.say(&chat, &format!("task {n}")).await;
        assert_eq!(ran.outcome, RunOutcome::Finished);
    }
    chat
}

fn left_out(body: &Value) -> usize {
    let all = shape(body);
    let is_left_out = |b: &&String| b.contains(MESSAGE) || b.contains(RESULT);
    all.iter().filter(is_left_out).count()
}

#[tokio::test]
async fn t47_declined_right_after_a_switch_from_gemini() {
    for older_cause in [false, true] {
        let rig = Rig::new("c3t47", []);
        let mut chat = past(&rig).await;
        rig.switch(&mut chat, SONNET);
        rig.push([refusal(&[], None)]);
        let first = rig.say(&chat, "do MARK-1").await;
        let mut declined = 1;
        if older_cause {
            rig.push([refusal(&[], None)]);
            let second = rig.say(&chat, "do MARK-2").await;
            assert_eq!(left_out(&rig.last_body()), 1, "only the first's own");
            assert_eq!(first.stop(), second.stop());
            declined = 2;
        }
        let offer = "switch to Gemini and press Continue.";
        assert!(first.stop().1.ends_with(offer), "{:?}", first.stop());
        rig.push([says("Done.")]);
        rig.say(&chat, "go on").await;
        let body = rig.last_body();
        assert_eq!(left_out(&body), declined);
        let all = shape(&body);
        let whole = |what: &str| all.iter().filter(|b| b.contains(what)).count();
        assert_eq!((whole("user task "), whole("Gemini's answer ")), (10, 10));
        assert_eq!(whole("alpha"), 10, "the results of the ten tasks");

        rig.switch(&mut chat, HELIUM);
        rig.gm.push([gm::say("Back again.")]);
        rig.say(&chat, "and now?").await;
        rig.done();
        let request = rig.gm.requests().pop().expect("a request").to_string();
        assert!(request.contains("do MARK-1"), "{request}");
        assert_eq!(request.contains("do MARK-2"), older_cause);
        assert!(!request.contains("left out: Claude"), "{request}");
    }
}

#[tokio::test]
async fn t47_a_switch_between_a_result_and_the_next_request() {
    let rig = Rig::new("c3t47b", []);
    let mut chat = past(&rig).await;
    rig.root.write("work/marked.txt", "MARK-3 in a file\n");
    rig.gm.push([
        gm::one(gm::rf("marked.txt")),
        gm::refused(400, "INVALID_ARGUMENT"),
    ]);
    let stopped = rig.say(&chat, "one more").await;
    assert_eq!(stopped.stop().0, "invalidRequest");
    rig.switch(&mut chat, SONNET);
    rig.push([refusal(&[], None)]);
    assert_eq!(rig.resume(&chat).await.outcome, DECLINED);
    assert_eq!(may_go_on(&rig, &chat), [false, true, true]);
    rig.push([says("Done.")]);
    rig.say(&chat, "go on").await;
    let body = rig.last_body();
    assert_eq!(left_out(&body), 1);
    assert!(users(&body).contains(&"one more".to_owned()));
    no_mark(&rig, 1, "MARK-3");
    rig.switch(&mut chat, HELIUM);
    rig.gm.push([gm::say("Back again.")]);
    rig.say(&chat, "and now?").await;
    rig.done();
    let request = rig.gm.requests().pop().expect("a request").to_string();
    assert!(request.contains("MARK-3 in a file"), "{request}");
}

/// What each row of T-C3-48's table leaves, read from the disk by a new daemon, with the offer the text makes.
#[tokio::test]
async fn t48_which_models_may_go_on() {
    let rows: [(&str, [bool; 3], &str); 6] = [
        ("results", [false, true, true], "another model"),
        ("message", [false, false, true], "Gemini"),
        (
            "results and a queued message",
            [false, false, true],
            "Gemini",
        ),
        (
            "results, then on the other model",
            [false, false, true],
            "Gemini",
        ),
        ("a resume with only a note", [false, false, true], "Gemini"),
        (
            "results, answered, newer results",
            [true, false, true],
            "another model",
        ),
    ];
    for (row, want, offer) in rows {
        let mut rig = Rig::new("c3t48", []);
        let mut chat = rig.chat();
        let ran = match row {
            "message" => {
                rig.push([refusal(&[], None)]);
                rig.say(&chat, "do MARK-1").await
            }
            "results and a queued message" => {
                rig.push([reads("sig-1", "toolu_1", "a.txt"), refusal(&[], None)]);
                let with = queues(&rig, "and MARK-2");
                rig.run(&chat, Some("read it"), with).await
            }
            "a resume with only a note" => {
                rig.push([broken("toolu_1"), down(), refusal(&[], None)]);
                let stopped = rig.say(&chat, "read it").await;
                assert_eq!(stopped.stop().0, "transient", "{row}");
                rig.resume(&chat).await
            }
            _ => declined_results(&rig, &chat).await,
        };
        let ran = match row {
            "results, then on the other model" => {
                rig.switch(&mut chat, OPUS);
                rig.push([refusal(&[], None)]);
                rig.resume(&chat).await
            }
            "results, answered, newer results" => {
                rig.switch(&mut chat, OPUS);
                rig.push([reads("sig-5", "toolu_5", "b.txt"), refusal(&[], None)]);
                rig.resume(&chat).await
            }
            _ => ran,
        };
        assert_eq!(ran.outcome, DECLINED, "{row}");
        let text = ran.stop().1;
        assert!(
            text.ends_with(&format!("switch to {offer} and press Continue.")),
            "{row}: {text}"
        );
        rig.restart(&chat);
        assert_eq!(may_go_on(&rig, &chat), want, "{row}");
        for model in [SONNET, OPUS] {
            rig.switch(&mut chat, model);
            rig.push([says("Done.")]);
            let next = rig.say(&chat, "a new message").await;
            assert_eq!(next.outcome, RunOutcome::Finished, "{row} {model}");
        }
        rig.done();
    }
}
