//! Chats from before the update, and one with everything in it, moved to the other provider and back (T-C4-20 and 21).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Map, Value, json};
use svapna_agent::RunOutcome;
use svapna_protocol::ResumeCause;

use crate::cl::{self, SONNET, answer, blocks, read, text, thinking};
use crate::gemini;
use crate::gm;
use crate::play::{Answer, Play};
use crate::rig::{Chat, HELIUM, Rig, With};

/// A record as the version before stored it: without the model of a message and what its end means.
fn old(mut record: Map<String, Value>) -> Value {
    for field in ["v", "seq", "storedAt", "model", "finishKind"] {
        record.remove(field);
    }
    Value::Object(record)
}

/// A new chat with the old records of `from`, up to the last one of this type.
fn copied(rig: &Rig, from: &Chat, until: &str) -> Chat {
    let chat = rig.chat_on(HELIUM);
    let records = rig.records(from);
    let is_last = |record: &Map<String, Value>| record.get("type") == Some(&json!(until));
    let last = records.iter().rposition(is_last).expect("the last record");
    for record in records.into_iter().take(last + 1) {
        rig.put(&chat, &old(record));
    }
    chat
}

/// Gemini's turn as it often is: a signed empty text, a text, and a signed call with an id of Gemini's.
fn signed(n: usize) -> gm::Reply {
    let call =
        json!({ "name": "read_file", "args": { "path": "a.txt" }, "id": format!("gfc-{n}") });
    let parts = [
        json!({ "text": "", "thoughtSignature": format!("GMSIG-t{n}") }),
        json!({ "text": format!("SAID-{n}.") }),
        json!({ "functionCall": call, "thoughtSignature": format!("GMSIG-c{n}") }),
    ];
    gm::turn(&parts, "STOP")
}

/// Goes on with the old chat on Claude and then on Gemini, which finds its own parts as they were in `before`.
async fn moves(rig: Rig, chat: Chat, before: &Value) {
    let mut play = Play::of(rig, chat);
    play.switch(SONNET);
    let history = play.rig.history(&play.chat);
    let may_go_on = history.tail().resume_cause(Some(HELIUM)).is_some();
    let plan = [(SONNET, Answer::Reads(1)), (SONNET, Answer::Down)];
    if may_go_on {
        play.goes_on(&plan).await;
    } else {
        play.say(&plan).await;
    }
    play.switch(HELIUM);
    let last = play.goes_on(&[(HELIUM, Answer::Says)]).await;
    assert_eq!(last, RunOutcome::Finished);
    let after = play.last_request();
    let (was, is) = (&before["contents"], &after["contents"]);
    let was = was.as_array().expect("contents");
    assert_eq!(is.as_array().expect("contents")[..was.len()], was[..]);
    play.rig.done();
}

#[tokio::test]
async fn t21_a_chat_from_before_moves_to_claude_and_back() {
    for until in ["taskState", "toolCall"] {
        let mut rig = Rig::new("c4t21", []);
        let new = rig.chat_on(HELIUM);
        rig.gm.push([signed(1), signed(2), gm::day_limit()]);
        rig.say(&new, "MSG-1.").await;
        let requests = rig.gm.requests();
        let chat = copied(&rig, &new, until);
        let is_cut = until == "toolCall";
        if is_cut {
            rig.restart(&chat);
            let history = rig.history(&chat);
            let cause = history.tail().resume_cause(Some(&chat.first));
            assert_eq!(cause, Some(ResumeCause::Restart));
        }
        let before = &requests[if is_cut { 1 } else { 2 }];
        moves(rig, chat, before).await;
    }
}

#[tokio::test]
async fn t21_a_finished_chat_from_before() {
    let rig = Rig::new("c4t21f", []);
    let new = rig.chat_on(HELIUM);
    rig.gm.push([signed(1), gm::say("SAID-2.")]);
    rig.say(&new, "MSG-1.").await;
    let requests = rig.gm.requests();
    let chat = copied(&rig, &new, "taskState");
    moves(rig, chat, &requests[1]).await;
}

/// The entries of a request to Claude in the words both providers get.
fn on_claude(body: &Value) -> Vec<String> {
    let mut names = HashMap::new();
    let entries = blocks(body).filter(|(holder, _)| ["user", "assistant"].contains(holder));
    let mut all = Vec::new();
    for (role, block) in entries {
        let role = role.replace("assistant", "model");
        match block["type"].as_str() {
            Some("text") => all.push(format!("{role} {}", block["text"])),
            Some("tool_use") => {
                names.insert(block["id"].to_string(), block["name"].clone());
                all.push(format!("call {} {}", block["name"], block["input"]));
            }
            Some("tool_result") => {
                let name = &names[&block["tool_use_id"].to_string()];
                all.push(format!("result {name} {}", block["content"]));
            }
            _ => {}
        }
    }
    all
}

/// The same of a request to Gemini; its signed empty texts say nothing.
fn on_gemini(body: &Value) -> Vec<String> {
    let mut all = Vec::new();
    for content in body["contents"].as_array().expect("contents") {
        let role = content["role"].as_str().expect("a role");
        for part in content["parts"].as_array().expect("parts") {
            if let Some(call) = part.get("functionCall") {
                all.push(format!("call {} {}", call["name"], call["args"]));
            } else if let Some(result) = part.get("functionResponse") {
                let given = &result["response"];
                let given = given.get("output").or_else(|| given.get("error"));
                let given = given.expect("an outcome");
                let words = given
                    .as_str()
                    .map_or_else(|| given.to_string(), str::to_owned);
                all.push(format!("result {} {}", result["name"], json!(words)));
            } else if part["text"] != "" {
                all.push(format!("{role} {}", part["text"]));
            }
        }
    }
    all
}

/// The system text and the names and texts of the tools.
fn setting(body: &Value) -> (String, Vec<(Value, Value)>) {
    let is_claude = body.get("messages").is_some();
    let list = |value: &Value| value.as_array().expect("a list").clone();
    let (system, tools) = if is_claude {
        (list(&body["system"]), list(&body["tools"]))
    } else {
        let tools = &body["tools"][0]["functionDeclarations"];
        (list(&body["systemInstruction"]["parts"]), list(tools))
    };
    let system = system.iter().filter_map(|part| part["text"].as_str());
    let tools = tools.iter();
    let tools = tools.map(|tool| (tool["name"].clone(), tool["description"].clone()));
    (system.collect(), tools.collect())
}

/// T-C4-20: the other provider gets the same story, apart from what is no word of it.
#[tokio::test]
async fn t20_the_whole_story() {
    let mut play = Play::new("c4t20", HELIUM);
    let long = "one line of a long file\n".repeat(400);
    play.rig.root.write("work/long.txt", long);
    play.rig.gm.push([
        gemini::calls("GMSIG-l", &[gm::rf("long.txt"), gm::rf("b.txt")]),
        gm::say("The first task's answer."),
    ]);
    play.run(true, With::default()).await;

    let long_note = "CLNOTE-1 First I read the file to see what it holds, then the other one.";
    play.rig.push([
        answer(
            &[
                thinking(long_note, "CLSIG-a"),
                text("CLSAY-1 A short remark."),
                read("toolu_a", "a.txt"),
                read("toolu_b", "missing.txt"),
            ],
            "tool_use",
        ),
        cl::answer(
            &[cl::call("toolu_c", "read_file", &json!({ "wrong": 1 }))],
            "tool_use",
        ),
    ]);
    play.switch(SONNET);
    play.answers(SONNET, Answer::Hangs);
    let asked_again = AtomicBool::new(false);
    let with = With {
        hook: Some(Box::new(move |event, cancel| {
            if event["type"] == "layer1Reask" {
                asked_again.store(true, Ordering::SeqCst);
            } else if event["type"] == "textDelta" && asked_again.load(Ordering::SeqCst) {
                cancel.cancel();
            }
        })),
        stops_in_tool: false,
    };
    play.run(true, with).await;
    let plan = [(SONNET, Answer::Reads(2)), (SONNET, Answer::Down)];
    play.say(&plan).await;
    let body = play.rig.last_body();
    let told = on_claude(&body);
    assert!(told.iter().any(|entry| entry.contains("CLSAY-1")));
    assert!(told.iter().any(|entry| entry.contains("harness note")));
    assert!(
        told.iter()
            .any(|entry| entry.contains("shortened by svapna"))
    );

    play.switch(HELIUM);
    let plan = [(HELIUM, Answer::Reads(1)), (HELIUM, Answer::Down)];
    play.goes_on(&plan).await;
    let requests = play.rig.gm.requests();
    let first = &requests[requests.len() - 2];
    let here = on_gemini(first);
    assert_eq!(here[..told.len()], told);
    assert_eq!(here.len(), told.len() + 1, "and svapna's note: {here:?}");
    assert_eq!(setting(first), setting(&body));

    let told = on_gemini(&play.last_request());
    play.switch(SONNET);
    play.goes_on(&[(SONNET, Answer::Says)]).await;
    play.rig.done();
    let here = on_claude(&play.rig.last_body());
    assert_eq!(here[..told.len()], told, "and back");
}
