//! What is sent, and what never is (T-C2-01, 02, 04, 05, 07 to 14).

use std::time::Duration;

use serde_json::{Value, json};
use svapna_provider::claude::ENDPOINT;
use svapna_provider::claude::request::body;
use svapna_provider::{
    CacheUse, CallRequest, DecideQuestion, DecideRequest, Event, Message, Part, Provider as _,
    ProviderError, RetryPolicy, Role, ToolDeclaration, ToolOutcome,
};

use crate::cl::{
    self, COUNT, FABLE, HAIKU, MESSAGES, NOTES_BETA, OPUS, SONNET, UNLISTED, answer, counted, read,
    says, thinking,
};
use crate::p13::{Capture, pass};
use crate::rig::{
    Chat, R, Shape, asked, call_ids, failed, model, of, ok, reasoning, request, result, shape,
    shaped, simple, tools, user, with_notes, words,
};

const LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

fn sent(asking: &CallRequest) -> Value {
    serde_json::to_value(body(asking)).expect("json")
}

/// What is sent, once CL has nothing against it.
fn accepted(asking: &CallRequest) -> Value {
    let body = sent(asking);
    let beta = body["thinking"].get("display").map(|_| NOTES_BETA);
    assert_eq!(cl::check(MESSAGES, beta, &body), Ok(()), "{body}");
    body
}

fn to(name: &str, asking: CallRequest) -> CallRequest {
    CallRequest {
        model: name.to_owned(),
        ..asking
    }
}

fn with_tools() -> CallRequest {
    CallRequest {
        tools: tools(),
        ..simple()
    }
}

#[tokio::test(start_paused = true)]
async fn t01_one_address_and_one_key_header() {
    let r = R::new([says("one"), says("two"), counted(7)]);
    r.run(with_tools()).await;
    r.run_simple().await;
    assert_eq!(r.count(with_tools()).await, Ok(7));
    let seen = r.cl.seen();
    let paths: Vec<&str> = seen.iter().map(|one| &*one.path).collect();
    assert_eq!(paths, [MESSAGES, MESSAGES, COUNT]);
    assert_eq!(ENDPOINT.origin, "https://api.anthropic.com");
    for one in &seen {
        let headers: Vec<(&str, &str)> = one.headers.iter().map(|(n, v)| (&**n, &**v)).collect();
        let version = ("anthropic-version", "2026-10-21");
        assert_eq!(headers, [version, ("x-api-key", &*r.key)]);
        let body = one.json();
        if one.path == COUNT {
            assert!(body.get("stream").is_none() && body.get("max_tokens").is_none());
        } else {
            assert_eq!(body["stream"], true);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t02_a_beta_only_with_the_notes_it_is_for() {
    let judge = || {
        let mut asking = simple();
        asking.options.cache = CacheUse::FixedInstructions;
        asking.retry = RetryPolicy::Judge;
        asking
    };
    let dream = || {
        let mut asking = simple();
        asking.options.answer_schema = Some(r#"{"type":"object","properties":{}}"#);
        asking.options.max_output_tokens = Some(8_000);
        asking.retry = RetryPolicy::None;
        asking
    };
    let without_reasoning = || {
        let mut asking = with_tools();
        asking.options.reasoning_from = usize::MAX;
        asking
    };
    for (what, asking, has_beta) in [
        ("notes", with_notes(), true),
        ("notes to Sonnet", to(SONNET, with_notes()), true),
        ("notes to Fable", to(FABLE, with_notes()), true),
        ("notes to Haiku", to(HAIKU, with_notes()), false),
        (
            "notes to an unlisted one",
            to(UNLISTED, with_notes()),
            false,
        ),
        ("no notes", simple(), false),
        ("a check", judge(), false),
        ("a dream", dream(), false),
        ("the repeat without reasoning", without_reasoning(), false),
    ] {
        let r = R::new([says("fine"), counted(7)]);
        r.run(asking.clone()).await;
        assert_eq!(r.count(asking).await, Ok(7), "{what}");
        for seen in r.cl.seen() {
            let want = has_beta.then_some(NOTES_BETA);
            assert_eq!(seen.header("anthropic-beta"), want, "{what} {}", seen.path);
            let display = seen.json()["thinking"].get("display").cloned();
            assert_eq!(display, has_beta.then(|| json!("updates")), "{what}");
        }
    }
}

#[test]
fn t04_what_each_model_can() {
    let r = R::new([]);
    for (name, level) in [
        (OPUS, "medium"),
        (SONNET, "medium"),
        (HAIKU, "medium"),
        (FABLE, "high"),
    ] {
        let can = r.provider.capabilities(name);
        assert_eq!(can.context_tokens, Some(1_000_000), "{name}");
        assert_eq!(can.max_output_tokens, Some(128_000), "{name}");
        assert_eq!(can.thinking_levels, LEVELS, "{name}");
        assert_eq!(can.default_thinking_level, Some(level), "{name}");
        assert!(can.tools && can.chat, "{name}");
        assert_eq!(accepted(&to(name, simple()))["max_tokens"], 128_000);
    }
    let unlisted = r.provider.capabilities(UNLISTED);
    assert!(unlisted.tools && unlisted.chat);
    assert_eq!(
        (unlisted.context_tokens, unlisted.max_output_tokens),
        (None, None)
    );
    assert!(unlisted.thinking_levels.is_empty());
    assert_eq!(unlisted.default_thinking_level, None);
    for name in [OPUS, SONNET, HAIKU, FABLE, UNLISTED] {
        let can = r.provider.capabilities(name);
        assert!(
            !can.decide && !can.flex && can.input_tpm.is_none(),
            "{name}"
        );
        let mut asking = to(name, simple());
        asking.options.max_output_tokens = Some(1_234);
        assert_eq!(accepted(&asking)["max_tokens"], 1_234, "{name}");
    }
    let mut asking = to(UNLISTED, with_notes());
    asking.thinking_level = Some("high".to_owned());
    let body = accepted(&asking);
    assert_eq!(body["max_tokens"], 64_000);
    assert!(body.get("thinking").is_none(), "{body}");
    assert!(body["output_config"].get("effort").is_none(), "{body}");
}

#[tokio::test(start_paused = true)]
async fn t04_a_long_request_to_haiku_goes_out_like_any_other() {
    let r = R::new([says("read")]);
    let long = request(vec![user(&"word ".repeat(90_000))]);
    let (_, usage) = r.run(to(HAIKU, long)).await;
    assert_eq!((usage.attempts, r.cl.seen().len()), (1, 1));
    assert!(r.cl.seen()[0].body.len() > 450_000);
}

#[tokio::test(start_paused = true)]
async fn t05_no_decision_is_asked_of_claude() {
    let r = R::new([]);
    for name in [SONNET, UNLISTED] {
        let decide = r.provider.decide(
            DecideRequest {
                model: name.to_owned(),
                input: "git push".to_owned(),
                questions: vec![DecideQuestion {
                    id: "publishing".to_owned(),
                    text: "Does it publish?".to_owned(),
                }],
                retry: RetryPolicy::Judge,
                deadline: Duration::from_secs(5),
            },
            pass(),
        );
        let refused = decide.future.await;
        assert!(
            matches!(refused, Err(ProviderError::InvalidRequest { .. })),
            "{refused:?}"
        );
        assert_eq!(decide.usage.get().attempts, 0, "no meter row");
    }
    assert!(r.cl.seen().is_empty());
}

#[test]
fn t07_system_and_tools_as_declared_or_not_at_all() {
    let tool = |name: &str, description: &str| ToolDeclaration {
        name: name.to_owned(),
        description: description.to_owned(),
        parameters: json!({
            "type": "object",
            "properties": { "z": { "type": "string" }, "a": { "type": "integer", "minimum": 3 } },
            "required": ["z"],
        }),
    };
    let unusual = vec![tool("zeta", "Last."), tool("alpha", ""), tool("mid", "M.")];
    for (system, declared) in [
        ("You are svapna.", unusual.clone()),
        ("", unusual),
        ("You are svapna.", Vec::new()),
        ("", Vec::new()),
    ] {
        let asking = CallRequest {
            system: system.to_owned(),
            tools: declared.clone(),
            ..simple()
        };
        let body = accepted(&asking);
        let want = (!system.is_empty()).then(|| json!([{ "type": "text", "text": system }]));
        assert_eq!(body.get("system"), want.as_ref());
        let want: Vec<Value> = declared
            .iter()
            .map(|tool| {
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": tool.parameters,
                })
            })
            .collect();
        let want = (!want.is_empty()).then(|| json!(want));
        assert_eq!(body.get("tools"), want.as_ref());
        assert!(body.get("tool_choice").is_none(), "{body}");
    }
}

#[tokio::test(start_paused = true)]
async fn t08_text_only_keeps_the_tools_and_the_reasoning() {
    let r = R::new([
        answer(
            &[thinking("", "CLSIG-1"), read("toolu_1", "a.txt")],
            "tool_use",
        ),
        says("So far so good."),
        says("Done."),
    ]);
    let mut chat = Chat::new();
    chat.say("Look at a.txt.");
    chat.step(&r, "A").await;
    chat.request.no_tool_calls = true;
    chat.turn(&r).await;
    chat.request.no_tool_calls = false;
    chat.add(user("Go on."));
    chat.turn(&r).await;
    let sent: Vec<Value> = r.cl.seen().iter().map(cl::Seen::json).collect();
    assert_eq!(sent[1]["tool_choice"], json!({ "type": "none" }));
    for one in [&sent[0], &sent[2]] {
        assert!(one.get("tool_choice").is_none(), "{one}");
        assert_eq!(one["tools"], sent[1]["tools"]);
    }
    for one in &sent[1..] {
        assert_eq!(shape(one)[1].1, ["reasoning CLSIG-1", "call toolu_1"]);
    }
}

#[test]
fn t09_messages_stand_in_the_order_claude_demands() {
    let two_calls = || model(vec![asked("call_1"), asked("call_2")]);
    let done = |id: &str| result(id, ok("done"));
    let said = |text: &str| model(vec![words(text)]);
    let rows: [(&str, Vec<Message>, Shape); 5] = [
        (
            "results, a queued message, a note",
            vec![
                user("Go."),
                two_calls(),
                done("call_1"),
                done("call_2"),
                user("Also this."),
                user("[note]"),
            ],
            &[
                ("user", &["text Go."]),
                ("assistant", &["call call_1", "call call_2"]),
                (
                    "user",
                    &[
                        "result call_1",
                        "result call_2",
                        "text Also this.",
                        "text [note]",
                    ],
                ),
            ],
        ),
        (
            "a stop before any answer",
            vec![user("One."), user("Two.")],
            &[("user", &["text One.", "text Two."])],
        ),
        (
            "a note stored before the last result",
            vec![
                user("Go."),
                two_calls(),
                done("call_1"),
                user("[note]"),
                done("call_2"),
            ],
            &[
                ("user", &["text Go."]),
                ("assistant", &["call call_1", "call call_2"]),
                ("user", &["result call_1", "result call_2", "text [note]"]),
            ],
        ),
        (
            "a model's message left out as empty",
            vec![user("One."), model(vec![words("")]), user("Two.")],
            &[("user", &["text One.", "text Two."])],
        ),
        (
            "a cut answer, then a new one",
            vec![
                user("Go."),
                said("I beg"),
                model(vec![words("I begin."), asked("call_1")]),
                done("call_1"),
            ],
            &[
                ("user", &["text Go."]),
                ("assistant", &["text I beg", "text I begin.", "call call_1"]),
                ("user", &["result call_1"]),
            ],
        ),
    ];
    for (what, messages, want) in rows {
        let body = accepted(&request(messages));
        assert_eq!(shape(&body), shaped(want), "{what}");
    }
}

fn from(id: &str, provider: Value) -> Part {
    let mut call = asked(id);
    if let Part::ToolCall { provider: own, .. } = &mut call {
        *own = Some(provider);
    }
    call
}

#[test]
fn t10_a_calls_id_goes_back_as_it_came() {
    let own = |id: &str| {
        json!({ "claude": {
            "type": "tool_use", "id": id, "name": "read_file",
            "caller": { "type": "direct" }, "later": [1, { "x": null }],
        } })
    };
    let gemini = json!({ "functionCall": { "id": "gfc-1" }, "thoughtSignature": "GMSIG-1" });
    let done = |id: &str| result(id, ok("done"));
    let body = accepted(&request(vec![
        user("Go."),
        model(vec![
            from("call_a", own("toolu_01A")),
            from("call_b", gemini),
        ]),
        done("call_b"),
        done("call_a"),
        model(vec![
            from("call_c", json!({ "thoughtSignature": "GMSIG-2" })),
            asked("call_old"),
        ]),
        done("call_old"),
        done("call_c"),
        user("And now?"),
    ]));
    let want = shaped(&[
        ("user", &["text Go."]),
        ("assistant", &["call toolu_01A", "call call_b"]),
        ("user", &["result call_b", "result toolu_01A"]),
        ("assistant", &["call call_c", "call call_old"]),
        (
            "user",
            &["result call_old", "result call_c", "text And now?"],
        ),
    ]);
    assert_eq!(shape(&body), want);
    let calls = &body["messages"][1]["content"];
    assert_eq!(
        calls[0],
        json!({
            "type": "tool_use", "id": "toolu_01A", "name": "read_file",
            "input": { "path": "a.txt" },
            "caller": { "type": "direct" }, "later": [1, { "x": null }],
        })
    );
    assert_eq!(
        calls[1],
        json!({
            "type": "tool_use", "id": "call_b", "name": "read_file",
            "input": { "path": "a.txt" },
        })
    );
    for word in ["gfc-1", "GMSIG", "call_a", "functionCall"] {
        assert!(!body.to_string().contains(word), "{word}");
    }
}

#[test]
fn t11_a_result_is_a_text() {
    let hindi = "\u{928}\u{92e}\u{938}\u{94d}\u{924}\u{947} \u{1f44b}\n";
    for (outcome, want, is_error) in [
        (ok("two\nlines"), "two\nlines", false),
        (
            ok(json!({ "at": [1, null, "x"] })),
            r#"{"at":[1,null,"x"]}"#,
            false,
        ),
        (ok(42), "42", false),
        (ok(Value::Null), "null", false),
        (ok(false), "false", false),
        (ok(json!([])), "[]", false),
        (ok(hindi), hindi, false),
        (ok(" \n"), " \n", false),
        (ok(""), "(no output)", false),
        (failed("no such file"), "no such file", true),
        (failed("not run: stopped"), "not run: stopped", true),
    ] {
        let block = result_block(outcome.clone());
        let mut whole = json!({
            "type": "tool_result", "tool_use_id": "call_1", "content": want,
        });
        if is_error {
            whole["is_error"] = json!(true);
        }
        assert_eq!(block, whole, "{outcome:?}");
    }
    let block = result_block(failed(""));
    assert_eq!(block["is_error"], true);
    assert_ne!(block["content"], "");
}

fn result_block(outcome: ToolOutcome) -> Value {
    let body = accepted(&request(vec![
        user("Go."),
        model(vec![asked("call_1")]),
        result("call_1", outcome),
    ]));
    body["messages"][2]["content"][0].clone()
}

#[tokio::test(start_paused = true)]
async fn t12_nothing_empty_goes_out_and_nothing_else_is_left_out() {
    let signed = || Part::Text {
        text: String::new(),
        provider: Some(json!({ "thoughtSignature": "GMSIG-1" })),
    };
    let thought = || reasoning(&thinking("", "CLSIG-1"));
    let blank = "  \n\n\t";
    let rows: [(&str, Vec<Message>, usize, Shape); 8] = [
        (
            "empty text parts",
            vec![
                user("One."),
                model(vec![signed(), words("Yes."), words("")]),
                user("Two."),
            ],
            0,
            &[
                ("user", &["text One."]),
                ("assistant", &["text Yes."]),
                ("user", &["text Two."]),
            ],
        ),
        (
            "an empty message of the user",
            vec![
                user("One."),
                model(vec![words("Yes.")]),
                user(""),
                user("Two."),
            ],
            0,
            &[
                ("user", &["text One."]),
                ("assistant", &["text Yes."]),
                ("user", &["text Two."]),
            ],
        ),
        (
            "an empty message between two of the model",
            vec![
                user("One."),
                model(vec![words("Yes.")]),
                user(""),
                model(vec![words("No.")]),
                user("Two."),
            ],
            0,
            &[
                ("user", &["text One."]),
                ("assistant", &["text Yes.", "text No."]),
                ("user", &["text Two."]),
            ],
        ),
        (
            "only reasoning of an earlier task",
            vec![user("One."), model(vec![thought()]), user("Two.")],
            2,
            &[("user", &["text One.", "text Two."])],
        ),
        (
            "white space left by a stop",
            vec![user("One."), model(vec![words(blank)]), user("Two.")],
            0,
            &[
                ("user", &["text One."]),
                ("assistant", &["text   \n\n\t"]),
                ("user", &["text Two."]),
            ],
        ),
        (
            "a pasted span of white space",
            vec![of(Role::User, vec![words(blank), words(" typed ")])],
            0,
            &[("user", &["text   \n\n\t", "text  typed "])],
        ),
        (
            "only reasoning of this task",
            vec![user("One."), model(vec![thought()]), user("Two.")],
            0,
            &[
                ("user", &["text One."]),
                ("assistant", &["reasoning CLSIG-1"]),
                ("user", &["text Two."]),
            ],
        ),
        (
            "the model first",
            vec![model(vec![words("Welcome.")]), user("One.")],
            0,
            &[("assistant", &["text Welcome."]), ("user", &["text One."])],
        ),
    ];
    for (what, messages, reasoning_from, want) in rows {
        let r = R::new([says("fine")]);
        r.cl.trust();
        let mut asking = request(messages);
        asking.options.reasoning_from = reasoning_from;
        r.run(asking).await;
        assert_eq!(shape(&r.cl.seen()[0].json()), shaped(want), "{what}");
    }
}

#[tokio::test(start_paused = true)]
async fn t13_an_open_call_is_never_sent() {
    let secret_args = |id: &str| {
        let mut call = asked(id);
        if let Part::ToolCall { args, .. } = &mut call {
            args.insert("path".to_owned(), json!("MARK-1"));
        }
        call
    };
    let done = |id: &str| result(id, ok("MARK-2"));
    for (what, messages, id) in [
        (
            "no result",
            vec![user("Go."), model(vec![secret_args("call_1")])],
            "call_1",
        ),
        (
            "no result, then a message",
            vec![
                user("Go."),
                model(vec![secret_args("call_1")]),
                user("And?"),
            ],
            "call_1",
        ),
        (
            "one of two results",
            vec![
                user("Go."),
                model(vec![secret_args("call_1"), secret_args("call_2")]),
                done("call_1"),
            ],
            "call_2",
        ),
        (
            "a result only after the model spoke again",
            vec![
                user("Go."),
                model(vec![secret_args("call_1")]),
                user("And?"),
                model(vec![words("Yes.")]),
                done("call_1"),
            ],
            "call_1",
        ),
        (
            "a result without a call",
            vec![user("Go."), done("call_9")],
            "call_9",
        ),
    ] {
        let r = R::new([]);
        let capture = Capture::install();
        let (events, usage) = r.run(request(messages.clone())).await;
        let refused = matches!(
            &*events,
            [Event::Error(ProviderError::InvalidRequest { .. })]
        );
        assert!(refused, "{what}: {events:?}");
        assert_eq!(usage.attempts, 0, "{what}: no meter row");
        let log = capture.text();
        let faults: Vec<&str> = log.lines().filter(|l| l.starts_with("ERROR")).collect();
        assert_eq!(faults.len(), 1, "{what}: {log}");
        assert!(faults[0].contains(id), "{what}: {log}");
        assert!(!log.contains("MARK-"), "{what}: {log}");
        let counted = r.count(request(messages)).await;
        assert!(
            matches!(counted, Err(ProviderError::InvalidRequest { .. })),
            "{what}: {counted:?}"
        );
        assert!(r.cl.seen().is_empty(), "{what}");
    }
}

/// The other half of the third row: a result of the same turn moves before the message (Q4).
#[test]
fn t13_a_result_of_the_same_turn_moves_to_its_front() {
    let body = accepted(&request(vec![
        user("Go."),
        model(vec![asked("call_1")]),
        user("And?"),
        result("call_1", ok("done")),
    ]));
    let want = shaped(&[
        ("user", &["text Go."]),
        ("assistant", &["call call_1"]),
        ("user", &["result call_1", "text And?"]),
    ]);
    assert_eq!(shape(&body), want);
}

#[tokio::test(start_paused = true)]
async fn t14_a_request_that_ends_with_the_model_is_never_sent() {
    let r = R::new([]);
    for messages in [
        vec![user("Go."), model(vec![words("I start with")])],
        vec![user("")],
        Vec::new(),
    ] {
        let (events, usage) = r.run(request(messages)).await;
        assert!(
            matches!(
                &*events,
                [Event::Error(ProviderError::InvalidRequest { .. })]
            ),
            "{events:?}"
        );
        assert_eq!(usage.attempts, 0);
    }
}

#[test]
fn t14_settings_that_claude_refuses_are_never_sent() {
    let schema = r#"{"type":"object","properties":{"answer":{"type":"string"}}}"#;
    let mut check = simple();
    check.options.cache = CacheUse::FixedInstructions;
    let mut dream = simple();
    dream.options.answer_schema = Some(schema);
    let mut text_only = with_tools();
    text_only.no_tool_calls = true;
    let jobs = [
        with_tools(),
        with_notes(),
        check,
        dream,
        text_only,
        simple(),
    ];
    let mut levels: Vec<Option<&str>> = LEVELS.into_iter().map(Some).collect();
    levels.extend([None, Some("minimal"), Some("MEDIUM"), Some("")]);
    for (name, default, has_notes) in [
        (OPUS, "medium", true),
        (SONNET, "medium", true),
        (HAIKU, "medium", false),
        (FABLE, "high", true),
        (UNLISTED, "", false),
    ] {
        for asking in &jobs {
            for level in &levels {
                let mut asking = to(name, asking.clone());
                asking.thinking_level = level.map(str::to_owned);
                let body = accepted(&asking);
                if name == UNLISTED {
                    assert!(body.get("thinking").is_none(), "{body}");
                    assert!(body["output_config"].get("effort").is_none(), "{body}");
                    continue;
                }
                let mut thinking = json!({ "type": "adaptive" });
                if has_notes && asking.options.notes {
                    thinking["display"] = json!("updates");
                }
                assert_eq!(body["thinking"], thinking, "{name}");
                let known = level.filter(|level| LEVELS.contains(level));
                let effort = &body["output_config"]["effort"];
                assert_eq!(effort, known.unwrap_or(default), "{name} {level:?}");
            }
        }
    }
}

/// A call and its result keep their ids once the answer went through the client.
#[tokio::test(start_paused = true)]
async fn t10_the_answer_to_a_real_call_names_claudes_id() {
    let r = R::new([
        answer(
            &[read("toolu_1", "a.txt"), read("toolu_2", "b.txt")],
            "tool_use",
        ),
        says("Done."),
    ]);
    let mut chat = Chat::new();
    chat.say("Read both.");
    let events = chat.turn(&r).await;
    let ids = call_ids(&events);
    for id in ids.iter().rev() {
        chat.add(result(id, ok("text")));
    }
    chat.turn(&r).await;
    let body = r.cl.seen()[1].json();
    assert_eq!(shape(&body)[2].1, ["result toolu_2", "result toolu_1"]);
    for id in ids {
        assert!(!body.to_string().contains(&id), "{id}");
    }
}
