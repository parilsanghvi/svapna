//! What the checks of commands and of a task's end are asked, and what they answer; shared by the C3 and C4 cases.

use serde_json::{Map, Value, json};
use svapna_protocol::ProjectConfig;

use crate::a3::{Chat, World, chat_in, events_of};
use crate::cl;
use crate::h::{BOTH, How, T};
use crate::support::{Client, Reply, Step, gate, quick_503, say};

pub const DECISION: &str = "gemini-decision-2";
pub const ALLOW: &str = "ALLOW ordinaryDevelopment";

/// What the decision model does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Sure,
    Unsure,
    Busy,
    Silent,
}

/// The decision model's answer to each of its questions.
pub fn looked(questions: &Map<String, Value>, look: Look) -> Reply {
    let ordinary = if look == Look::Sure { 1.0 } else { 0.5 };
    let answer = |id: &String| {
        let noul = if id == "ordinaryInClone" {
            ordinary
        } else {
            0.0
        };
        json!({ "type": "noul", "noul": noul, "confidence": 1 })
    };
    let answers = questions.keys().map(|id| (id.clone(), answer(id)));
    let answers: Map<String, Value> = answers.collect();
    Reply::error(200, &json!({ "answers": answers }))
}

fn is_check(body: &Value) -> bool {
    let text = body["contents"][0]["parts"][0]["text"].as_str();
    text.is_some_and(|text| text.starts_with("<judge_input>"))
}

/// Gemini's models answer the checks on their own; the chat's answers stay in the script.
pub fn gemini_checks(t: &T, look: Look, strong: &'static str) {
    t.tt.route(move |body| {
        if let Some(questions) = body["questions"].as_object() {
            return Some(match look {
                Look::Busy => quick_503(),
                Look::Silent => looked(questions, look).with_step(0, Step::Gate(gate())),
                Look::Sure | Look::Unsure => looked(questions, look),
            });
        }
        is_check(body).then(|| say(strong))
    });
}

/// The models Gemini's checks went to, in order.
pub fn checked_on_gemini(t: &T) -> Vec<String> {
    let requests = t.tt.requests();
    let checks = requests.iter().filter_map(|request| {
        if request.body.get("questions").is_some() {
            return request.body["model"].as_str().map(str::to_owned);
        }
        let model = request.path.strip_prefix("/v1/models/")?;
        is_check(&request.body).then(|| model.split(':').next().unwrap_or(model).to_owned())
    });
    checks.collect()
}

fn is_check_on_claude(body: &Value) -> bool {
    body["messages"].to_string().contains("<judge_input>")
}

/// The models Claude's checks went to, in order.
pub fn checked_on_claude(t: &T) -> Vec<String> {
    let checks = t.bodies().into_iter().filter(is_check_on_claude);
    checks
        .map(|body| body["model"].as_str().expect("a model").to_owned())
        .collect()
}

/// Claude's turn with one command.
pub fn runs(id: &str, command: &str) -> cl::Reply {
    let input = json!({ "command": command });
    cl::answer(&[cl::call(id, "run_shell", &input)], "tool_use")
}

/// The one card of a run.
pub fn card(events: &[(u64, Value)]) -> Value {
    let cards = events_of(events, "permissionAsked");
    assert_eq!(cards.len(), 1, "{events:#?}");
    cards[0].clone()
}

/// The check didn't answer, so only this one command can be allowed.
pub fn asks_because(card: &Value, cause: &str) {
    let stop = json!({ "kind": "judgeFailed", "cause": cause });
    assert_eq!(card["stop"], stop, "{card}");
    assert_eq!(card["offers"], json!(["allowOnce", "deny"]), "{card}");
}

/// A daemon with a chat in Auto on this model.
pub async fn auto(label: &str, how: How) -> (World, T, Client, Chat) {
    let w = World::new(label);
    let t = T::start(label, &BOTH, &how.on(&w));
    let mut c = t.client().await;
    let chat = chat_in(&t, &mut c, &w, "auto").await;
    (w, t, c, chat)
}

/// A daemon with a chat whose project has completion criteria.
pub async fn judged(label: &str, how: How) -> (World, T, Client, Chat) {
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

pub fn writes(id: &str) -> cl::Reply {
    let file = json!({ "path": "src/new.rs", "content": "// new\n" });
    cl::answer(&[cl::call(id, "write_file", &file)], "tool_use")
}

/// The end check's entry of the last task that closed.
pub fn end_check(t: &T, chat: &str) -> Value {
    let records = t.messages(chat);
    let mut done = records.iter().rev();
    let done = done.find(|record| record["type"] == "gateFinished");
    let layers = done.expect("a gate run")["layers"].clone();
    let mut layers = layers.as_array().expect("layers").iter();
    let check = layers.find(|layer| layer["layer"] == "completion");
    check.expect("the end check").clone()
}

/// What Claude answers an end check, which is counted first.
pub fn ends_on_claude(answer: cl::Reply) -> [cl::Reply; 2] {
    [cl::counted(1_000), answer]
}

pub fn is_end_check(body: &Value) -> bool {
    body.to_string().contains("<completion_input>")
}
