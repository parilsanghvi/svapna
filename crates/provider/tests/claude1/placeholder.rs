//! What stands beside a call Gemini didn't make (T-C4-18, SN3).

use serde_json::{Value, json};
use svapna_provider::gemini::request::{count_tokens_body, request_body};
use svapna_provider::{CallRequest, Message, Part, Role, ToolOutcome};

use crate::p13::{request, user};

const PLACEHOLDER: &str = "skip_thought_signature_validator";

/// Who made a call, and with what beside it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum By {
    Claude,
    Gemini(&'static str),
    /// Gemini's without a signature, as its second one in a step.
    Bare,
}

fn step(calls: &[By], from: usize) -> [Message; 2] {
    let id = |at: usize| format!("call_{}", from + at);
    let asked = |(at, by): (usize, &By)| Part::ToolCall {
        call_id: id(at),
        name: "read_file".to_owned(),
        args: serde_json::Map::new(),
        provider: match by {
            By::Claude => Some(json!({ "claude": { "caller": { "type": "direct" } } })),
            By::Gemini(seal) => Some(json!({ "thoughtSignature": seal })),
            By::Bare => None,
        },
    };
    let done = |at: usize| Part::ToolResult {
        call_id: id(at),
        name: "read_file".to_owned(),
        outcome: ToolOutcome::Ok {
            output: json!("held"),
        },
        provider: None,
    };
    let text = Part::Text {
        text: "I look.".to_owned(),
        provider: None,
    };
    let calls = calls.iter().enumerate().map(asked);
    let calls: Vec<Part> = [text].into_iter().chain(calls).collect();
    let results = (0..calls.len() - 1).map(done).collect();
    [
        Message {
            role: Role::Model,
            parts: calls,
        },
        Message {
            role: Role::Tool,
            parts: results,
        },
    ]
}

/// Two tasks, the second from the fourth message on: Claude's step; Claude's three calls, Gemini's two, and Claude's one after a message.
fn history() -> Vec<Message> {
    let mut all = vec![user("first")];
    all.extend(step(&[By::Claude], 0));
    all.push(user("second"));
    all.extend(step(&[By::Claude; 3], 10));
    all.extend(step(&[By::Gemini("GMSIG-1"), By::Bare], 20));
    all.push(user("and this"));
    all.extend(step(&[By::Claude], 30));
    all
}

fn from(place: Option<usize>) -> CallRequest {
    let mut request = request(history());
    request.options.signed_from = place;
    request
}

/// Everything that has a signature in a body, the calls by their place among all calls.
fn signatures(body: &Value) -> Vec<Option<String>> {
    let contents = body["contents"].as_array().expect("contents");
    let parts = contents.iter().flat_map(|content| {
        let parts = content["parts"].as_array().expect("parts");
        parts.iter()
    });
    let mut all = Vec::new();
    for part in parts {
        let signature = part["thoughtSignature"].as_str().map(str::to_owned);
        if part.get("functionCall").is_some() {
            all.push(signature);
        } else {
            assert_eq!(signature, None, "{part}");
        }
    }
    all
}

#[test]
fn t18_only_the_first_call_of_each_foreign_step_of_the_task() {
    let place = Some(PLACEHOLDER);
    let own = Some("GMSIG-1");
    for (from_message, want) in [
        (None, [None, None, None, None, own, None, None]),
        (Some(3), [None, place, None, None, own, None, place]),
        (Some(0), [place, place, None, None, own, None, place]),
        (Some(8), [None, None, None, None, own, None, place]),
        (Some(99), [None, None, None, None, own, None, None]),
    ] {
        let request = from(from_message);
        let body = request_body(&request);
        let want = want.map(|signature| signature.map(str::to_owned));
        assert_eq!(signatures(&body), want, "{from_message:?}");
        let counted = count_tokens_body("gemini-helium", &body).to_string();
        let count = body.to_string().matches(PLACEHOLDER).count();
        assert_eq!(counted.matches(PLACEHOLDER).count(), count);
        let kept = format!("{:?}", request.messages);
        assert!(!kept.contains(PLACEHOLDER), "it is never kept");
    }
}

/// Apart from the placeholders the request is the one without the option.
#[test]
fn t18_nothing_else_changes() {
    let mut with = request_body(&from(Some(0)));
    let contents = with["contents"].as_array_mut().expect("contents");
    for content in contents {
        for part in content["parts"].as_array_mut().expect("parts") {
            if part["thoughtSignature"] == PLACEHOLDER {
                part.as_object_mut()
                    .expect("a part")
                    .remove("thoughtSignature");
            }
        }
    }
    assert_eq!(with, request_body(&from(None)));
}
