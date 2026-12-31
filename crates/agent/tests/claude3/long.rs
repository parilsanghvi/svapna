//! T-C3-25: one chat on Claude through everything that can cut a task short.

use std::sync::Arc;

use serde_json::json;
use svapna_agent::RunOutcome;
use svapna_protocol::{StopReason, TaskRunState};

use crate::cl::{self, answer, call, read, says, text, thinking};
use crate::rig::{Chat, Rig, With, stop_at};
use crate::turns::{broken, cut, finish, reads, shape};

const STOPPED: RunOutcome = RunOutcome::Stopped(StopReason::UserStopped);

/// Parallel calls, a failed edit, a queued message, a re-ask for a bad call, and `finish_task`.
async fn first_task(rig: &Rig, chat: &Chat) {
    let edit = call(
        "toolu_3",
        "write_file",
        &json!({ "path": "a.txt", "content": "new" }),
    );
    let wrong = call("toolu_4", "read_file", &json!({ "wrong": 1 }));
    rig.push([
        answer(
            &[
                thinking("", "sig-1"),
                read("toolu_1", "a.txt"),
                read("toolu_2", "b.txt"),
            ],
            "tool_use",
        ),
        answer(&[thinking("", "sig-2"), edit], "tool_use"),
        answer(&[thinking("", "sig-3"), wrong], "tool_use"),
        broken("toolu_5"),
        finish("toolu_6"),
    ]);
    let kept = Arc::clone(&rig.kept);
    let with = With {
        hook: Some(Box::new(move |event, _| {
            if event["type"] == "toolResult" && event["display"].as_str().is_some_and(is_of_b) {
                kept.queue("QUEUED and this too");
            }
        })),
        stops_in_tool: false,
    };
    let ran = rig.run(chat, Some("first"), with).await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    let bodies = rig.bodies();
    let queued = bodies.iter().filter(|body| {
        let all = shape(body);
        all.iter()
            .filter(|b| b.contains("QUEUED and this too"))
            .count()
            == 1
    });
    assert_eq!(
        queued.count(),
        4,
        "once in every request from the second on"
    );
}

fn is_of_b(display: &str) -> bool {
    display.contains("b.txt")
}

/// Stops at five moments, each followed by a new message.
async fn stopped_task(rig: &Rig, chat: &Chat) {
    let unfinished = [thinking("", "sig-10"), thinking("", "sig-11")];
    let mut events = cl::events(&unfinished, "end_turn");
    events.truncate(events.len() - 4);
    let in_reasoning = cl::stream(&events).then([cl::Step::Stall]);
    let in_text = cut(&[thinking("", "sig-12"), text("Half a")]);
    let after_a_call = cut(&[text("I read"), read("toolu_10", "a.txt")]);
    for (reply, kind) in [
        (in_reasoning, "partEnd"),
        (in_text, "textDelta"),
        (after_a_call, "textDelta"),
        (
            cl::overloaded().headers(&[("retry-after", "30")]),
            "retrying",
        ),
    ] {
        rig.push([reply]);
        let ran = rig.run(chat, Some("go on"), stop_at(kind)).await;
        assert_eq!(ran.outcome, STOPPED, "{kind}");
    }
    assert!(
        rig.stored(chat, "toolCall").len() == 5,
        "none of the cut one"
    );
    rig.push([answer(
        &[
            thinking("", "sig-13"),
            read("toolu_11", "a.txt"),
            read("toolu_12", "b.txt"),
        ],
        "tool_use",
    )]);
    let with = With {
        hook: None,
        stops_in_tool: true,
    };
    let ran = rig.run(chat, Some("go on"), with).await;
    assert_eq!(ran.outcome, STOPPED);
    rig.push([finish("toolu_13")]);
    assert_eq!(rig.say(chat, "go on").await.outcome, RunOutcome::Finished);
}

/// Kills at three moments, each followed by the automatic resume.
async fn killed_task(rig: &mut Rig, chat: &Chat) {
    rig.push([reads("sig-20", "toolu_20", "a.txt")]);
    rig.killed(chat, Some("third"), "toolCall").await;
    rig.push([cut(&[thinking("", "sig-21"), thinking("", "sig-22")])]);
    rig.killed(chat, None, "partEnd").await;
    rig.push([cut(&[text("Half a")])]);
    rig.killed(chat, None, "textDelta").await;
    rig.push([says("Done.")]);
    assert_eq!(rig.resume(chat).await.outcome, RunOutcome::Finished);
}

#[tokio::test]
async fn t25_the_long_way_through_one_chat() {
    let mut rig = Rig::new("c3t25", []);
    let chat = rig.chat();
    first_task(&rig, &chat).await;
    stopped_task(&rig, &chat).await;
    killed_task(&mut rig, &chat).await;
    rig.done();

    let calls = rig.stored(&chat, "toolCall");
    let results = rig.stored(&chat, "toolResult");
    let id = |record: &serde_json::Value| record["callId"].as_str().expect("an id").to_owned();
    let mut called: Vec<String> = calls.iter().map(id).collect();
    let mut answered: Vec<String> = results.iter().map(id).collect();
    called.sort();
    answered.sort();
    assert_eq!(called, answered, "each call has one result");

    let ends = rig.stored(&chat, "taskState");
    let finished = ends
        .iter()
        .filter(|r| r["state"] == json!(TaskRunState::Finished));
    let mut tasks: Vec<String> = finished
        .map(|r| r["taskId"].as_str().expect("an id").to_owned())
        .collect();
    assert_eq!(tasks.len(), 3);
    tasks.dedup();
    assert_eq!(tasks.len(), 3, "each task closed once");
}
