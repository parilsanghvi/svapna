//! The check at a task's end, and what goes to which provider (T-C3-18, 39, 40, 42).

use serde_json::{Value, json};
use svapna_protocol::{ProjectConfig, ProviderId};

use crate::a3::{Chat, World, always, chat_in, events_of, rules, shell_rule};
use crate::cl::{self, SONNET, says};
use crate::h::{BOTH, HELIUM, How, T, last};
use crate::support::{Client, call, say, turn};
use crate::turns::{finish, refusal};

const MARK: &str = "MARK-1";

/// A daemon with a chat whose project has completion criteria.
async fn judged(label: &str, how: How) -> (World, T, Client, Chat) {
    let w = World::new(label);
    let t = T::start(label, &BOTH, &how.on(&w));
    let mut c = t.client().await;
    let chat = chat_in(&t, &mut c, &w, "ask").await;
    let config = ProjectConfig {
        criteria: "The new file is there.".to_owned(),
        ..ProjectConfig::default()
    };
    let params = json!({ "projectId": chat.project, "baseHash": null, "config": config });
    let set = c.call("projectConfig.set", params).await;
    assert!(set.get("result").is_some(), "projectConfig.set: {set}");
    (w, t, c, chat)
}

fn writes(id: &str) -> cl::Reply {
    let file = json!({ "path": "src/new.rs", "content": "// new\n" });
    cl::answer(&[cl::call(id, "write_file", &file)], "tool_use")
}

/// The end check's entry of the last task that closed.
fn end_check(t: &T, chat: &str) -> Value {
    let records = t.messages(chat);
    let mut done = records.iter().rev();
    let done = done.find(|record| record["type"] == "gateFinished");
    let layers = done.expect("a gate run")["layers"].clone();
    let mut layers = layers.as_array().expect("layers").iter();
    let check = layers.find(|layer| layer["layer"] == "completion");
    check.expect("the end check").clone()
}

fn is_end_check(body: &Value) -> bool {
    body.to_string().contains("<completion_input>")
}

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
    let (_w, t, mut c, chat) = judged("c3t18", How::wake(SONNET)).await;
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
            t.push([says("DONE")]);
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
    t.push([writes("toolu_1"), finish("toolu_2"), refusal(&[], None)]);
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
        assert!(!rows.is_empty());
        for row in rows {
            assert_eq!(row["provider"], provider.as_str(), "{row}");
        }
        t.done();
    }
}
