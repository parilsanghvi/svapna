//! How a chat's records become a request (T-C3-12, and the gap in the part numbers that step 2 left).

use serde_json::{Map, Value, json};
use svapna_agent::{ChatHistory, RunOutcome};

use crate::cl::{OPUS, SONNET, answer, call, read, says, text, thinking};
use crate::gm;
use crate::rig::{HELIUM, Rig};
use crate::turns::{seals, shape};

/// A call that can't be used is left out, and the parts around it stay in their order.
#[tokio::test]
async fn a_dropped_call_leaves_a_gap_that_does_no_harm() {
    let mut rig = Rig::new("c3gap", []);
    let chat = rig.chat();
    let half = call("toolu_1", "read_file", &json!("{\"path\": \"a.t"));
    rig.push([
        answer(
            &[thinking("", "sig-1"), text("First."), half, text("Second.")],
            "tool_use",
        ),
        says("Done."),
    ]);
    let ran = rig.say(&chat, "read it").await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    let parts = rig.stored(&chat, "partEnd");
    let places: Vec<&Value> = parts.iter().map(|part| &part["partIndex"]).collect();
    assert_eq!(places, [0, 1, 3, 0]);
    let want = [
        "user read it",
        "assistant reasoning sig-1",
        "assistant First.",
        "assistant Second.",
    ];
    assert_eq!(shape(&rig.last_body())[..4], want);

    rig.restart(&chat);
    rig.push([says("Hello.")]);
    rig.say(&chat, "next").await;
    rig.done();
    let again: Vec<&str> = want.into_iter().filter(|w| !w.contains("sig-1")).collect();
    assert_eq!(shape(&rig.last_body())[..3], again);
}

/// A call's record comes after the text that followed it; the request has them as Claude wrote them.
#[tokio::test]
async fn a_text_after_a_call_keeps_its_place() {
    let rig = Rig::new("c3order", []);
    let chat = rig.chat();
    rig.push([
        answer(
            &[
                text("Before."),
                read("toolu_1", "a.txt"),
                thinking("", "sig-1"),
                read("toolu_2", "b.txt"),
            ],
            "tool_use",
        ),
        says("Done."),
    ]);
    rig.say(&chat, "read them").await;
    rig.done();
    let want = [
        "user read them",
        "assistant Before.",
        "assistant call toolu_1",
        "assistant reasoning sig-1",
        "assistant call toolu_2",
    ];
    assert_eq!(shape(&rig.last_body())[..5], want);
}

/// The records of a change of model are no part of a request, and the latest one wins.
#[tokio::test]
async fn t12_a_change_of_model_is_no_message() {
    let rig = Rig::new("c3t12", [says("One."), says("Two.")]);
    let mut chat = rig.chat();
    rig.say(&chat, "first").await;
    rig.switch(&mut chat, OPUS);
    rig.switch(&mut chat, HELIUM);
    rig.gm.push([gm::say("Three.")]);
    rig.say(&chat, "second").await;
    rig.switch(&mut chat, SONNET);
    let records = rig.records(&chat);
    let is_change = |r: &&Map<String, Value>| r["type"] == "modelChanged";
    assert_eq!(records.iter().filter(is_change).count(), 3);
    let history = ChatHistory::from_records(&records);
    assert_eq!(history.tail().model.as_deref(), Some(SONNET));
    let others: Vec<Map<String, Value>> = records
        .iter()
        .filter(|record| !is_change(record))
        .cloned()
        .collect();
    let without = ChatHistory::from_records(&others);
    assert_eq!(history.messages(), without.messages());

    rig.say(&chat, "third").await;
    rig.done();
    for request in rig.bodies().iter().chain(&rig.gm.requests()) {
        let request = request.to_string();
        assert!(!request.contains("modelChanged"), "{request}");
        assert!(!request.contains(OPUS), "{request}");
    }
    let last = shape(&rig.last_body());
    assert_eq!(
        last,
        [
            "user first",
            "assistant One.",
            "user second",
            "assistant Three.",
            "user third"
        ]
    );
    assert_eq!(seals(&rig.last_body()), [""; 0]);
}
