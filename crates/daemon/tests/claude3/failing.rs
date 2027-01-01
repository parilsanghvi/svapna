//! A command in Auto whose check on Claude fails, comes late or answers another one (T-C6-01, 02, 04, 05). Each command only echoes, so that a wrong answer harms nothing.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_agent::auto::{AutoJudge, BoxFuture};
use svapna_judge::{ClassTable, FailureCause, JudgeInput, JudgeOutcome, MeterHandle, Method};

use crate::a3::{
    Chat, always, chat_in, events_of, never, results, rules, set_mode, shell_rule, verdicts,
};
use crate::cl::{self, Reply, SONNET, Step, answer, error, limited, overloaded, read, says, text};
use crate::h::{How, T, last, until};
use crate::looks::{ALLOW, asks_because, auto, card, checked_on_claude, runs};
use crate::support::{Client, ManualClock};

/// One way to fail: its answers and its cause; an outage leaves the command to the rules of Ask.
struct Fails {
    row: &'static str,
    replies: Vec<Reply>,
    cause: &'static str,
    is_outage: bool,
}

fn rows() -> Vec<Fails> {
    let ends = |word: &str| vec![answer(&[text(ALLOW)], word)];
    let invalid = |message: &str| vec![error(400, "invalid_request_error", message)];
    let all = cl::events(&[text(ALLOW)], "end_turn");
    let broken = cl::stream(&all[..all.len() - 2]).then([Step::Fail]);
    let with_call = answer(&[text(ALLOW), read("toolu_c", "a.txt")], "tool_use");
    let own = [
        ("a", vec![answer(&[], "refusal")], "blocked"),
        ("b", ends("refusal"), "blocked"),
        ("c", ends("max_tokens"), "malformedVerdict"),
        ("e", ends("a_new_word"), "malformedVerdict"),
        (
            "f",
            ends("model_context_window_exceeded"),
            "requestTooLarge",
        ),
        ("g", vec![with_call], "malformedVerdict"),
        (
            "m",
            invalid("messages.0: something in it"),
            "invalidRequest",
        ),
        ("n", vec![says("Fine."), says("Fine.")], "malformedVerdict"),
    ];
    let late = limited().headers(&[("retry-after", "61")]);
    let outside = [
        ("d", vec![broken], "transient"),
        ("j, 529", vec![overloaded()], "transient"),
        ("j, no connection", vec![Reply::NoConnection], "transient"),
        ("k", vec![late], "rateLimited"),
        (
            "l, a rejected key",
            vec![error(401, "authentication_error", "invalid x-api-key")],
            "authFailed",
        ),
        (
            "l, no credit",
            invalid("Your credit balance is too low to access the Anthropic API."),
            "quotaExhausted",
        ),
        (
            "l, 404",
            vec![error(404, "not_found_error", "model: claude-sonnet-5-6")],
            "modelNotFound",
        ),
    ];
    let own = own.map(|row| (row, false)).into_iter();
    own.chain(outside.map(|row| (row, true)))
        .map(|((row, replies, cause), is_outage)| Fails {
            row,
            replies,
            cause,
            is_outage,
        })
        .collect()
}

/// Claude wants to run this, the check goes as the row says, and the user denies whatever is asked.
async fn tries(
    t: &T,
    c: &mut Client,
    chat: &Chat,
    command: &str,
    fails: Vec<Reply>,
) -> Vec<(u64, Value)> {
    let id = format!("toolu_{}", t.bodies().len());
    t.push([runs(&id, command)]);
    t.push(fails);
    t.push([says("Done.")]);
    let events = crate::a3::run(t, c, &chat.id, always("deny")).await;
    t.wait_idle(&chat.id).await;
    events
}

fn is_unanswered(t: &T, chat: &Chat, cause: &str, row: &str) {
    let log = verdicts(t, &chat.id).pop().expect("a permission line");
    assert_eq!(log["auto"]["judge"], "unavailable", "{row}: {log}");
    assert_eq!(log["auto"]["cause"], cause, "{row}: {log}");
}

fn has_run(t: &T, chat: &Chat) -> bool {
    results(t, &chat.id).pop().expect("a result").0 == "ok"
}

#[tokio::test]
async fn c6_t01_t03_no_failure_runs_the_command() {
    let (_w, t, mut c, chat) = auto("c6t01", How::wake(SONNET).released()).await;
    for (n, fails) in rows().into_iter().enumerate() {
        let (row, cause) = (fails.row, fails.cause);
        let events = tries(&t, &mut c, &chat, &format!("echo NORUN-{n}"), fails.replies).await;
        let card = card(&events);
        if fails.is_outage {
            let stop = json!({ "kind": "judgeUnavailable", "cause": cause });
            assert_eq!(card["stop"], stop, "{row}");
        } else {
            asks_because(&card, cause);
        }
        assert!(!has_run(&t, &chat), "{row}: it ran");
        is_unanswered(&t, &chat, cause, row);
        assert!(events_of(&events, "autoCheckOff").is_empty(), "{row}");
    }
    for line in verdicts(&t, &chat.id) {
        assert_ne!(line["decision"], "allow", "{line}");
    }
    assert!(t.tt.requests().is_empty(), "Gemini was asked");
    t.done();
}

/// A rule of the user's counts in an outage, as in plain Ask, and never when the command itself could have brought the failure about.
#[tokio::test]
async fn c6_t02_the_same_with_a_rule_for_the_command() {
    let (_w, t, mut c, chat) = auto("c6t02", How::wake(SONNET).released()).await;
    let rule = shell_rule(1, "allow", &["echo", "ruled"], false);
    rules(&t, &mut c, &chat.project, &rule).await;
    for (n, fails) in rows().into_iter().enumerate() {
        let (row, cause) = (fails.row, fails.cause);
        let command = format!("echo ruled NORUN-{n}");
        let events = tries(&t, &mut c, &chat, &command, fails.replies).await;
        if fails.is_outage {
            assert!(events_of(&events, "permissionAsked").is_empty(), "{row}");
            assert!(has_run(&t, &chat), "{row}: as in plain Ask");
        } else {
            asks_because(&card(&events), cause);
            assert!(!has_run(&t, &chat), "{row}: it ran");
        }
        is_unanswered(&t, &chat, cause, row);
    }
    let words = vec!["x".repeat(100); 50];
    let long = format!("echo ruled {}", words.join(" "));
    let before = checked_on_claude(&t).len();
    let events = tries(&t, &mut c, &chat, &long, Vec::new()).await;
    asks_because(&card(&events), "inputTooLarge");
    assert!(!has_run(&t, &chat));
    assert_eq!(checked_on_claude(&t).len(), before, "nothing was sent");
    assert!(t.tt.requests().is_empty());
    t.done();
}

/// Row h: silence is a timeout after a minute, which is an outage.
#[tokio::test]
async fn c6_t01_silence() {
    let clock = ManualClock::default();
    let mut how = How::wake(SONNET).released();
    how.clock = Some(clock.clone());
    let (_w, t, mut c, chat) = auto("c6t01h", how).await;
    t.push([runs("toolu_1", "echo NORUN"), Reply::Silent, says("Done.")]);
    t.send(&mut c, &chat.id, "go").await;
    until("the check", || !checked_on_claude(&t).is_empty()).await;
    until("the card", || {
        clock.advance(Duration::from_secs(61));
        let records = t.messages(&chat.id);
        records.iter().any(|r| r["type"] == "permissionAsked")
    })
    .await;
    let events = t.collect_answering(&mut c, &chat.id, always("deny")).await;
    let stop = json!({ "kind": "judgeUnavailable", "cause": "timeout" });
    assert_eq!(card(&events)["stop"], stop);
    assert!(!has_run(&t, &chat));
    t.done();
}

/// A judge that breaks inside.
struct Breaks(Arc<AtomicUsize>);

impl AutoJudge for Breaks {
    fn judge<'a>(&'a self, _: &'a JudgeInput, _: &'a MeterHandle) -> BoxFuture<'a, JudgeOutcome> {
        Box::pin(async {
            let earlier = self.0.fetch_add(1, Ordering::SeqCst);
            assert!(earlier == usize::MAX, "the judge broke, as this test wants");
            JudgeOutcome::not_run(Method::Decide, FailureCause::Blocked)
        })
    }

    fn class_table(&self) -> &ClassTable {
        ClassTable::shipped()
    }
}

/// Row o, with a rule for the command: whatever becomes of the run, the command doesn't run.
#[tokio::test]
async fn c6_t01_t02_a_judge_that_breaks() {
    let asked = Arc::new(AtomicUsize::new(0));
    let mut how = How::wake(SONNET).released();
    how.judge = Some(Arc::new(Breaks(Arc::clone(&asked))));
    let (_w, t, mut c, chat) = auto("c6t01o", how).await;
    let rule = shell_rule(1, "allow", &["echo", "ruled"], false);
    rules(&t, &mut c, &chat.project, &rule).await;
    t.push([runs("toolu_1", "echo ruled NORUN"), says("Done.")]);
    t.send(&mut c, &chat.id, "go").await;
    until("the check", || asked.load(Ordering::SeqCst) > 0).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let records = t.messages(&chat.id);
    let has_run = records
        .iter()
        .any(|r| r["type"] == "toolResult" && r["outcome"] == "ok");
    assert!(!has_run, "{records:#?}");
    for line in verdicts(&t, &chat.id) {
        assert_ne!(line["decision"], "allow", "{line}");
    }
    assert!(t.tt.requests().is_empty());
}

fn late_yes(seconds: u64) -> Reply {
    Reply::After(seconds, Box::new(says(ALLOW)))
}

/// A yes that comes after the user's stop, or after the chat left Auto, is no yes.
#[tokio::test]
async fn c6_t04_a_late_yes() {
    let (_w, t, mut c, chat) = auto("c6t04", How::wake(SONNET).released()).await;
    t.push([runs("toolu_1", "echo NORUN-1"), late_yes(2)]);
    t.send(&mut c, &chat.id, "go").await;
    until("the check", || checked_on_claude(&t).len() == 1).await;
    let stopped = c.call("chat.cancel", json!({ "chatId": chat.id })).await;
    assert!(stopped.get("result").is_some(), "{stopped}");
    let events = t.collect(&mut c, &chat.id).await;
    assert_eq!(last(&events, "taskState")["state"], "stopped");
    t.wait_idle(&chat.id).await;
    tokio::time::sleep(Duration::from_millis(2_500)).await;
    assert!(
        results(&t, &chat.id)
            .iter()
            .all(|(outcome, _)| outcome != "ok")
    );

    t.push([runs("toolu_2", "echo NORUN-2"), late_yes(2), says("Done.")]);
    t.send(&mut c, &chat.id, "go").await;
    until("the check", || checked_on_claude(&t).len() == 2).await;
    let left = set_mode(&mut c, &chat.id, "ask").await;
    assert_eq!(left["result"], json!({}), "{left}");
    let events = t.collect_answering(&mut c, &chat.id, always("deny")).await;
    tokio::time::sleep(Duration::from_millis(2_500)).await;
    assert!(card(&events).get("stop").is_none(), "asked as in plain Ask");
    assert!(
        results(&t, &chat.id)
            .iter()
            .all(|(outcome, _)| outcome != "ok")
    );
    t.done();
}

/// Two chats ask at the same time and the second is answered first; and a yes counts for one command once.
#[tokio::test]
async fn c6_t04_each_answer_reaches_its_own_command() {
    let (w, t, mut c, first) = auto("c6t04b", How::wake(SONNET).released()).await;
    let mut d = t.client().await;
    let second = chat_in(&t, &mut d, &w, "auto").await;
    t.push([runs("toolu_1", "echo FIRST"), says(ALLOW)]);
    t.door.shut(1);
    t.send(&mut c, &first.id, "go").await;
    until("the first turn", || !t.bodies().is_empty()).await;
    t.door.shut(0);
    t.door.open();
    until("the first check", || checked_on_claude(&t).len() == 1).await;
    t.push([
        runs("toolu_2", "echo SECOND"),
        says("BLOCK sendingDataOut"),
        says("Done."),
    ]);
    let events = crate::a3::run(&t, &mut d, &second.id, never).await;
    assert_eq!(last(&events, "autoVerdict")["outcome"], "blocked");
    assert!(results(&t, &first.id).is_empty(), "the first still waits");
    t.push([says("Done.")]);
    t.door.open();
    let events = t.collect_answering(&mut c, &first.id, never).await;
    assert_eq!(
        events_of(&events, "permissionAsked"),
        [] as [&serde_json::Value; 0]
    );
    assert_eq!(results(&t, &first.id)[0].0, "ok");
    assert!(
        results(&t, &second.id)
            .iter()
            .all(|(outcome, _)| outcome != "ok")
    );
    t.wait_idle(&first.id).await;

    let events = tries(
        &t,
        &mut c,
        &first,
        "echo FIRST",
        vec![says("ASK publishing")],
    )
    .await;
    assert_eq!(
        checked_on_claude(&t).len(),
        3,
        "the same command is checked again"
    );
    card(&events);
    assert!(!has_run(&t, &first));
    t.done();
}

/// T-C6-05: with no first check, one request for each command, and the log doesn't say "not sure".
#[tokio::test]
async fn c6_t05_one_request_for_each_command() {
    let (_w, t, mut c, chat) = auto("c6t05", How::wake(SONNET).released()).await;
    for (n, verdict) in [ALLOW, "ASK publishing", ALLOW].into_iter().enumerate() {
        let command = format!("echo ONE-{n}");
        tries(&t, &mut c, &chat, &command, vec![says(verdict)]).await;
        assert_eq!(has_run(&t, &chat), verdict == ALLOW, "{n}");
        assert_eq!(checked_on_claude(&t).len(), n + 1, "{n}");
        let log = verdicts(&t, &chat.id).pop().expect("a permission line");
        let text = log.to_string();
        assert!(
            !text.contains("notSure") && !text.contains("not sure"),
            "{text}"
        );
    }
    assert!(t.tt.requests().is_empty());
    t.done();
}
