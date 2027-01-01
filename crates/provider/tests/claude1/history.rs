//! What another provider left in a stored history never reaches Gemini (T-C1-09 to 11).

use serde_json::{Value, json};
use svapna_provider::gemini::request::{count_tokens_body, request_body};
use svapna_provider::{CallRequest, Message, Part, Role, ToolOutcome};

use crate::p13::{request, user};

fn text(text: &str, provider: Option<Value>) -> Part {
    Part::Text {
        text: text.to_owned(),
        provider,
    }
}

fn call(id: &str, provider: Option<Value>) -> Part {
    let Value::Object(args) = json!({ "path": "a.txt" }) else {
        unreachable!("an object")
    };
    Part::ToolCall {
        call_id: id.to_owned(),
        name: "read_file".to_owned(),
        args,
        provider,
    }
}

fn result(id: &str, outcome: ToolOutcome) -> Message {
    of(
        Role::Tool,
        vec![Part::ToolResult {
            call_id: id.to_owned(),
            name: "read_file".to_owned(),
            outcome,
            provider: None,
        }],
    )
}

fn ok(output: &str) -> ToolOutcome {
    ToolOutcome::Ok {
        output: json!(output),
    }
}

fn of(role: Role, parts: Vec<Part>) -> Message {
    Message { role, parts }
}

fn model(parts: Vec<Part>) -> Message {
    of(Role::Model, parts)
}

/// Claude's own data beside a part, with Gemini's field names inside it.
fn claudes(n: usize) -> Value {
    json!({
        "claude": {
            "thoughtSignature": format!("CLSIG-{n}"),
            "thought": true,
            "functionCall": { "id": format!("toolu_{n}"), "name": "CLNAME" },
            "blocks": [{ "type": "thinking", "thinking": "CLTHINK", "signature": "CLSIG" }],
        }
    })
}

fn gemini_signed(n: usize) -> Value {
    json!({ "thoughtSignature": format!("GMSIG-{n}") })
}

fn body(messages: &[Message]) -> String {
    request_body(&request(messages.to_vec())).to_string()
}

fn contents(messages: Vec<Message>) -> Value {
    request_body(&request(messages))["contents"].take()
}

/// H, and H' written by hand without what Claude left.
fn histories() -> [Vec<Message>; 2] {
    let gemini_call = Some(json!({
        "thoughtSignature": "GMSIG-2", "functionCall": { "id": "gfc-1" }
    }));
    let before = || {
        vec![
            user("Read a.txt."),
            model(vec![
                text("", Some(gemini_signed(1))),
                text("Reading.", None),
                call("call_g", gemini_call.clone()),
            ]),
            result("call_g", ok("A")),
            model(vec![text("It holds A.", Some(gemini_signed(3)))]),
            user("Again."),
        ]
    };
    let after = || vec![result("call_c", ok("B")), user("Thanks.")];
    let own_id = Some(json!({ "functionCall": { "id": "call_c" } }));
    let mixed = vec![model(vec![
        text("", Some(claudes(1))),
        text("I read it again.", Some(claudes(2))),
        call("call_c", Some(claudes(3))),
    ])];
    let clean = vec![model(vec![
        text("I read it again.", None),
        call("call_c", own_id),
    ])];
    [
        [before(), mixed, after()].concat(),
        [before(), clean, after()].concat(),
    ]
}

#[test]
fn t09_a_mixed_history_gives_the_request_of_a_clean_one() {
    let [mixed, clean] = histories();
    let sent = body(&mixed);
    assert_eq!(sent, body(&clean));
    let counted = |messages: &[Message]| {
        let whole = request_body(&request(messages.to_vec()));
        count_tokens_body("gemini-helium", &whole).to_string()
    };
    assert_eq!(counted(&mixed), counted(&clean));
    for word in ["claude", "CLSIG", "CLTHINK", "CLNAME", "toolu_", "blocks"] {
        assert!(!sent.contains(word), "{word}: {sent}");
    }
    let sent: Value = serde_json::from_str(&sent).expect("json");
    let first = &sent["contents"][1]["parts"];
    assert_eq!(
        first[0],
        json!({ "thoughtSignature": "GMSIG-1", "text": "" })
    );
    assert_eq!(first[2]["thoughtSignature"], "GMSIG-2");
    assert_eq!(first[2]["functionCall"]["id"], "gfc-1");
    let last = &sent["contents"][3]["parts"][0];
    assert_eq!(last["thoughtSignature"], "GMSIG-3");
}

#[test]
fn t09_the_data_on_disk_is_the_same_before_and_after() {
    let [mixed, _] = histories();
    let copy = mixed.clone();
    body(&mixed);
    assert_eq!(mixed, copy);
    let stored = serde_json::to_string(&mixed).expect("json");
    let read: Vec<Message> = serde_json::from_str(&stored).expect("messages");
    assert_eq!(read, copy);
}

#[test]
fn t10_which_empty_parts_go() {
    let parts = vec![
        text("", Some(claudes(1))),
        text("", Some(gemini_signed(1))),
        text("", None),
        text("null", Some(Value::Null)),
        text("none", Some(json!({}))),
        text("other", Some(json!({ "future": 1 }))),
        text("last", Some(claudes(2))),
    ];
    let sent = contents(vec![user("go"), model(parts)]);
    assert_eq!(
        sent[1],
        json!({ "role": "model", "parts": [
            { "thoughtSignature": "GMSIG-1", "text": "" },
            { "text": "" },
            { "text": "null" },
            { "text": "none" },
            { "future": 1, "text": "other" },
            { "text": "last" }
        ] })
    );
}

fn roles(contents: &Value) -> Vec<(&str, usize)> {
    let all = contents.as_array().expect("contents").iter();
    all.map(|content| {
        let role = content["role"].as_str().expect("a role");
        (role, content["parts"].as_array().expect("parts").len())
    })
    .collect()
}

#[test]
fn t10_a_message_with_nothing_left_is_left_out() {
    let thinking = || model(vec![text("", Some(claudes(1))), text("", Some(claudes(2)))]);
    let calls = model(vec![call("call_a", None), call("call_b", None)]);
    let sent = contents(vec![
        user("go"),
        calls,
        result("call_a", ok("1")),
        thinking(),
        result("call_b", ok("2")),
        thinking(),
    ]);
    assert_eq!(
        roles(&sent),
        [("user", 1), ("model", 2), ("user", 2)],
        "two tool messages that became neighbours are one content"
    );
    let sent = contents(vec![
        user("one"),
        thinking(),
        user("[svapna harness note] two"),
    ]);
    assert_eq!(
        roles(&sent),
        [("user", 1), ("user", 1)],
        "a message of the user never merges with a note (P1.5 W5)"
    );
    let sent = contents(vec![user("one"), of(Role::User, Vec::new()), thinking()]);
    assert_eq!(roles(&sent), [("user", 1)]);
}

fn ids(contents: &Value, kind: &str) -> Vec<Option<String>> {
    let all = contents.as_array().expect("contents").iter();
    all.flat_map(|content| content["parts"].as_array().expect("parts"))
        .filter_map(|part| part.get(kind))
        .map(|call| {
            call.get("id")
                .map(|id| id.as_str().expect("text").to_owned())
        })
        .collect()
}

#[test]
fn t11_another_providers_call_goes_under_svapnas_id() {
    let own = Some(json!({ "functionCall": { "id": "gfc-7" }, "thoughtSignature": "GMSIG-7" }));
    let failed = ToolOutcome::Error {
        message: "no such file".to_owned(),
    };
    let messages = vec![
        user("go"),
        model(vec![
            call("call_1", Some(claudes(1))),
            call("call_2", Some(claudes(2))),
        ]),
        result("call_1", ok("1")),
        result("call_2", failed),
        model(vec![call("call_3", own), call("call_4", None)]),
        result("call_3", ok("3")),
        result("call_4", ok("4")),
    ];
    let asked: CallRequest = request(messages);
    let sent = request_body(&asked);
    assert!(!sent.to_string().contains("toolu_"), "{sent}");
    let want = [Some("call_1"), Some("call_2"), Some("gfc-7"), None];
    let want = want.map(|id| id.map(str::to_owned));
    assert_eq!(ids(&sent["contents"], "functionCall"), want);
    assert_eq!(ids(&sent["contents"], "functionResponse"), want);
    let first = &sent["contents"][1]["parts"][0];
    assert_eq!(
        first,
        &json!({ "functionCall": { "id": "call_1", "name": "read_file", "args": { "path": "a.txt" } } })
    );
    let error = &sent["contents"][2]["parts"][1]["functionResponse"]["response"];
    assert_eq!(error, &json!({ "error": "no such file" }));
}

/// A result's own value from another provider is left out too, and its id still fits its call.
#[test]
fn t11_a_results_own_value_is_left_out() {
    let mut answer = result("call_1", ok("1"));
    if let Part::ToolResult { provider, .. } = &mut answer.parts[0] {
        *provider = Some(claudes(9));
    }
    let sent = contents(vec![
        user("go"),
        model(vec![call("call_1", Some(claudes(1)))]),
        answer,
    ]);
    let clean = contents(vec![
        user("go"),
        model(vec![call("call_1", Some(claudes(1)))]),
        result("call_1", ok("1")),
    ]);
    assert_eq!(sent, clean);
    let part = sent[2]["parts"][0].as_object().expect("a part");
    assert_eq!(part.len(), 1);
}
