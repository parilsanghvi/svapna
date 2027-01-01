//! The check at a task's end, and what goes to which provider (T-C3-18, 39, 40, 42).

use serde_json::{Value, json};
use svapna_protocol::ProviderId;

use crate::a3::{always, events_of, rules, shell_rule};
use crate::cl::{self, OPUS, SONNET, says};
use crate::h::{HELIUM, How, T, last};
use crate::looks::{end_check, ends_on_claude, is_end_check, judged, writes};
use crate::support::{call, say, turn};
use crate::turns::{finish, refusal};

const MARK: &str = "MARK-1";

/// The end check couldn't run, and the task closed all the same.
fn could_not_run(t: &T, chat: &str, events: &[(u64, Value)], cause: &str) {
    assert_eq!(last(events, "taskState")["state"], "finished");
    let done = last(events, "taskFinished");
    assert!(done["commit"].is_string(), "{done}");
    let check = end_check(t, chat);
    assert_eq!(check["state"], "couldNotRun", "{check}");
    let verdict = &check["verdict"];
    assert_eq!(verdict["result"], "couldNotRun", "{check}");
    assert_eq!(verdict["cause"], cause, "{check}");
    assert_eq!(verdict["model"], SONNET, "{check}");
}

#[tokio::test]
async fn t18_the_end_check_before_its_test() {
    let (_w, t, mut c, chat) = judged("c3t18", How::wake(SONNET).held_back()).await;
    t.push([writes("toolu_1"), finish("toolu_2")]);
    let events = crate::a3::run(&t, &mut c, &chat.id, always("allowOnce")).await;
    could_not_run(&t, &chat.id, &events, "notReady");
    assert!(!t.bodies().iter().any(is_end_check));
    assert!(t.tt.requests().is_empty(), "nothing went to Gemini");
    t.done();

    let on_gemini = format!("wake = \"{SONNET}\"\ncompletionJudge = \"{HELIUM}\"");
    let (_w, t, mut c, chat) = judged("c3t18b", How::with(&on_gemini)).await;
    t.push([writes("toolu_1"), finish("toolu_2")]);
    t.tt.push(say("DONE"));
    let events = crate::a3::run(&t, &mut c, &chat.id, always("allowOnce")).await;
    assert_eq!(last(&events, "taskState")["state"], "finished");
    let check = end_check(&t, &chat.id);
    assert_eq!(check["state"], "passed", "{check}");
    assert_eq!(check["verdict"]["model"], HELIUM, "{check}");
    let asked = t.tt.requests();
    assert_eq!(asked.len(), 1);
    assert!(is_end_check(&asked[0].body));
    t.done();
}

/// T-C6-25 and 27: with nothing set, the end check of a chat on any of Claude's models is Sonnet's, in the build as it is, measured or not.
#[tokio::test]
async fn c6_t25_t27_sonnet_checks_the_end() {
    for model in [SONNET, OPUS] {
        let (_w, t, mut c, chat) = judged("c6t25", How::wake(model)).await;
        t.push([writes("toolu_1"), finish("toolu_2")]);
        t.push(ends_on_claude(says("DONE")));
        let events = crate::a3::run(&t, &mut c, &chat.id, always("allowOnce")).await;
        assert_eq!(last(&events, "taskState")["state"], "finished", "{model}");
        let check = end_check(&t, &chat.id);
        assert_eq!(check["state"], "passed", "{model}: {check}");
        assert_eq!(check["verdict"]["model"], SONNET, "{model}: {check}");
        let body = t.last_body();
        assert!(is_end_check(&body) && body["model"] == SONNET, "{model}");
        assert_eq!(body["output_config"]["effort"], "medium", "{model}");
        t.wait_idle(&chat.id).await;
        let rows = t.meter();
        let ends: Vec<&Value> = rows
            .iter()
            .filter(|row| row.to_string().contains("completionJudge"))
            .collect();
        assert_eq!(ends.len(), 1, "{model}: {rows:#?}");
        assert_eq!(ends[0]["provider"], "claude", "{model}");
        assert_eq!(ends[0]["model"], SONNET, "{model}");
        assert!(t.tt.requests().is_empty(), "{model}");
        t.done();
    }
}

/// Claude gets the short text in a declined message's place, Gemini the message.
#[tokio::test]
async fn t39_a_declined_message_in_the_end_check() {
    for on_gemini in [false, true] {
        let model = if on_gemini { HELIUM } else { SONNET };
        let how = How::with(&format!(
            "wake = \"{SONNET}\"\ncompletionJudge = \"{model}\""
        ));
        let (_w, t, mut c, chat) = judged("c3t39f", how.released()).await;
        t.push([refusal(&[], None)]);
        t.say(&mut c, &chat.id, MARK).await;
        t.push([writes("toolu_1"), finish("toolu_2")]);
        if on_gemini {
            t.tt.push(say("DONE"));
        } else {
            t.push(ends_on_claude(says("DONE")));
        }
        let events = crate::a3::run(&t, &mut c, &chat.id, always("allowOnce")).await;
        assert_eq!(last(&events, "taskState")["state"], "finished");
        let check = if on_gemini {
            t.tt.requests().pop().expect("the end check").body
        } else {
            t.last_body()
        };
        assert!(is_end_check(&check), "{check}");
        let check = check.to_string();
        assert_eq!(check.contains(MARK), on_gemini, "{check}");
        let short = "[left out: Claude declined this message]";
        assert_eq!(check.contains(short), !on_gemini, "{check}");
        t.done();
    }
}

#[tokio::test]
async fn t40_a_declined_end_check() {
    let (_w, t, mut c, chat) = judged("c3t40e", How::wake(SONNET).released()).await;
    t.push([writes("toolu_1"), finish("toolu_2")]);
    t.push(ends_on_claude(refusal(&[], None)));
    let events = crate::a3::run(&t, &mut c, &chat.id, always("allowOnce")).await;
    could_not_run(&t, &chat.id, &events, "blocked");
    assert!(t.tt.requests().is_empty(), "nobody else is asked");
    t.wait_idle(&chat.id).await;
    t.push([says("Hello.")]);
    t.say(&mut c, &chat.id, "go on").await;
    assert!(!t.last_body().to_string().contains("left out:"));
    t.done();
}

/// Every job of a chat runs once with nothing set; the other provider hears nothing, not even a count.
#[tokio::test]
async fn t42_nothing_crosses_over() {
    for on_claude in [true, false] {
        let model = if on_claude { SONNET } else { HELIUM };
        let (_w, t, mut c, chat) = judged("c3t42", How::wake(model)).await;
        let rule = shell_rule(1, "allow", &["echo", "MARK-RULE"], false);
        rules(&t, &mut c, &chat.project, &rule).await;
        let command = json!({ "command": "echo MARK-COMMAND" });
        let file = json!({ "path": "src/new.rs", "content": "// MARK-FILE\n" });
        if on_claude {
            t.push([
                cl::answer(&[cl::call("toolu_1", "write_file", &file)], "tool_use"),
                cl::answer(&[cl::call("toolu_2", "run_shell", &command)], "tool_use"),
                cl::answer(&[cl::read("toolu_3", "src/new.rs")], "tool_use"),
                finish("toolu_4"),
            ]);
            t.push(ends_on_claude(says("DONE")));
        } else {
            let summary = json!({ "summary": "All of it." });
            let turns = [
                call("write_file", &file),
                call("run_shell", &command),
                call("read_file", &json!({ "path": "src/new.rs" })),
                call("finish_task", &summary),
            ];
            t.tt.push_all(turns.map(|call| turn(&[call], "STOP")));
            t.tt.push(say("DONE"));
        }
        let events = crate::a3::run(&t, &mut c, &chat.id, always("allowOnce")).await;
        assert_eq!(last(&events, "taskState")["state"], "finished");
        assert_eq!(events_of(&events, "toolResult").len(), 4);
        t.wait_idle(&chat.id).await;
        let other = if on_claude {
            t.tt.requests().len()
        } else {
            t.bodies().len()
        };
        assert_eq!(other, 0, "{model}");
        let provider = if on_claude {
            ProviderId::Claude
        } else {
            ProviderId::Gemini
        };
        let rows = t.meter();
        assert_ne!(rows, [] as [serde_json::Value; 0]);
        for row in rows {
            assert_eq!(row["provider"], provider.as_str(), "{row}");
        }
        t.done();
    }
}
