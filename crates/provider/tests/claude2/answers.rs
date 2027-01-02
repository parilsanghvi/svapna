//! What an answer becomes (T-C2-22 to 26, 29, 30, 32).

use serde_json::{Value, json};
use svapna_provider::{Event, FinishKind, Part, Provider as _, ProviderError, Usage};

use crate::cl::{
    OPUS, Reply, Step, answer, block, call, ending, events, line, ping, read, redacted, says,
    start, stop, stream, text, thinking, usage, wire,
};
use crate::p13::{Capture, last, pass, text_of, tool_calls};
use crate::rig::{Chat, R, call_ids, notes, simple, stored, until_quiet, user, with_notes};

const CUT_NOTE: &str = "This part of the response was interrupted before it finished.";

fn delta(part_index: usize, text: &str) -> Event {
    Event::TextDelta {
        part_index,
        text: text.to_owned(),
    }
}

/// The end of a part, with the reasoning block it keeps.
fn end(part_index: usize, block: Option<&Value>) -> Event {
    Event::PartEnd {
        part_index,
        provider: block.map(|block| json!({ "claude": block })),
    }
}

fn finished(reason: &str, kind: FinishKind) -> Event {
    Event::Finished {
        reason: reason.to_owned(),
        kind,
    }
}

#[tokio::test(start_paused = true)]
async fn t22_a_full_answer_becomes_events_in_order() {
    let first = thinking("", "CLSIG-1");
    let second = redacted("CLSIG-2");
    let shell = call("toolu_1", "run_shell", &json!({ "command": "dir /b" }));
    let r = R::new([answer(
        &[
            first.clone(),
            text("12345abcdeABCDE12345abcde"),
            second.clone(),
            shell.clone(),
            read("toolu_2", "\u{928}.txt"),
        ],
        "tool_use",
    )]);
    let (events, usage) = r.run_simple().await;
    let ids = call_ids(&events);
    let made = |part_index: usize, n: usize, name: &str, args: Value, block: &Value| {
        let mut own = block.clone();
        own.as_object_mut().expect("a block").remove("input");
        Event::ToolCall {
            part_index,
            call_id: ids[n].clone(),
            name: name.to_owned(),
            args: args.as_object().expect("an object").clone(),
            provider: Some(json!({ "claude": own })),
        }
    };
    let want = [
        end(0, Some(&first)),
        delta(1, "12345"),
        delta(1, "abcde"),
        delta(1, "ABCDE"),
        delta(1, "12345"),
        delta(1, "abcde"),
        end(1, None),
        end(2, Some(&second)),
        made(3, 0, "run_shell", json!({ "command": "dir /b" }), &shell),
        made(
            4,
            1,
            "read_file",
            json!({ "path": "\u{928}.txt" }),
            &read("toolu_2", ""),
        ),
        Event::Usage(usage),
        finished("tool_use", FinishKind::ToolCalls),
    ];
    assert_eq!(events, want);
    assert_ne!(ids[0], ids[1]);
    for id in ids {
        assert!(id.starts_with("call_") && id.len() == 41, "{id}");
    }
}

/// A call is held back to the end, and its number still says where it stood.
#[tokio::test(start_paused = true)]
async fn t22_a_text_after_a_call_keeps_its_place() {
    let blocks = [
        read("toolu_1", "a.txt"),
        text("And."),
        read("toolu_2", "b.txt"),
    ];
    let r = R::new([answer(&blocks, "tool_use"), says("Done.")]);
    let mut chat = Chat::new();
    chat.say("Go.");
    let events = chat.step(&r, "A").await;
    let places: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            Event::ToolCall { part_index, .. } | Event::TextDelta { part_index, .. } => {
                Some(*part_index)
            }
            _ => None,
        })
        .collect();
    assert_eq!(places, [1, 0, 2]);
    chat.turn(&r).await;
    let body = r.cl.seen()[1].json();
    let sent = body["messages"][1]["content"].as_array().expect("blocks");
    assert_eq!(sent[..], blocks);
}

/// The events with svapna's new ids left out, since each run draws its own.
fn plain(events: &[Event]) -> Vec<Event> {
    let events = events.iter().cloned().map(|mut event| {
        if let Event::ToolCall { call_id, .. } = &mut event {
            call_id.clear();
        }
        event
    });
    events.collect()
}

#[tokio::test(start_paused = true)]
async fn t23_the_stream_cut_into_any_pieces() {
    let said = events(
        &[
            thinking("", "CLSIG-1"),
            text("Hi \u{1f44b}\n\u{928}"),
            read("toolu_1", "\u{1f4c4}.txt"),
        ],
        "tool_use",
    );
    let whole: String = said.iter().map(line).collect();
    let pinged: String = said.iter().map(|e| line(e) + &line(&ping())).collect();
    let bytes = whole.clone().into_bytes();
    let crlf = whole.replace('\n', "\r\n").into_bytes();
    let singly = |bytes: &[u8]| -> Vec<Vec<u8>> { bytes.iter().map(|b| vec![*b]).collect() };
    let mut ways: Vec<Vec<Vec<u8>>> = vec![
        said.iter().map(|e| line(e).into_bytes()).collect(),
        vec![bytes.clone()],
        singly(&bytes),
        vec![crlf.clone()],
        singly(&crlf),
        vec![pinged.into_bytes()],
        vec![format!(": hello\n\n{}", whole.replace("event: ", ": x\nevent: ")).into_bytes()],
    ];
    for at in 1..bytes.len() {
        ways.push(vec![bytes[..at].to_vec(), bytes[at..].to_vec()]);
    }
    let r = R::new([]);
    let mut first = None;
    for (n, way) in ways.into_iter().enumerate() {
        r.cl.push(wire(&said, way));
        let call = r.provider.call(simple(), pass());
        let events = plain(&call.events.collect().await);
        let want = first.get_or_insert_with(|| events.clone());
        assert_eq!(&events, want, "way {n}");
    }
    let first = first.expect("an answer");
    assert_eq!(text_of(&first), "Hi \u{1f44b}\n\u{928}");
    assert_eq!(last(&first), &finished("tool_use", FinishKind::ToolCalls));
    r.check();
}

#[tokio::test(start_paused = true)]
async fn t24_things_svapna_does_not_know_yet() {
    let strange = |n: usize| {
        let piece = || json!({ "type": "hologram_delta", "beam": "MARK-1" });
        let start = json!({ "type": "hologram", "beam": "MARK-1" });
        let mut all = vec![json!({
            "type": "content_block_start", "index": n, "content_block": start
        })];
        all.extend(
            (0..3).map(|_| json!({ "type": "content_block_delta", "index": n, "delta": piece() })),
        );
        all.push(json!({ "type": "content_block_stop", "index": n }));
        all
    };
    let news = || json!({ "type": "weather", "is": "MARK-1" });
    let mut used = usage(10, 0, 0, 5);
    used["moon_tokens"] = json!({ "MARK-1": 3 });
    let mut middle = block(2, &text("known"));
    let odd = json!({ "type": "smell_delta", "smell": "MARK-1" });
    middle.insert(
        1,
        json!({ "type": "content_block_delta", "index": 2, "delta": odd }),
    );
    let said = [
        vec![start(OPUS, &used), news()],
        block(0, &thinking("", "CLSIG-1")),
        strange(1),
        middle,
        vec![news()],
        strange(3),
        block(4, &text("too")),
        vec![ending("pause_turn", &Value::Null, &used), stop()],
    ]
    .concat();
    let r = R::new([stream(&said), says("fine")]);
    let capture = Capture::install();
    let mut chat = Chat::new();
    chat.say("Go.");
    let events = chat.turn(&r).await;
    let log = capture.text();
    let block = thinking("", "CLSIG-1");
    let want = [
        end(0, Some(&block)),
        delta(1, "known"),
        end(1, None),
        delta(2, "too"),
        end(2, None),
    ];
    assert_eq!(events[..5], want);
    assert_eq!(last(&events), &finished("pause_turn", FinishKind::Other));
    let warned: Vec<&str> = log.lines().filter(|l| l.starts_with("WARN")).collect();
    assert_eq!(warned.len(), 3, "{log}");
    for kind in ["hologram", "weather", "smell_delta"] {
        let lines = warned.iter().filter(|line| line.contains(kind));
        assert_eq!(lines.count(), 1, "{kind}: {log}");
    }
    assert!(!log.contains("MARK-1"), "{log}");
    assert!(!format!("{events:?}").contains("MARK-1"));
    chat.add(user("And?"));
    chat.turn(&r).await;
}

#[tokio::test(start_paused = true)]
async fn t25_odd_tool_inputs() {
    let good = Some(json!({ "path": "a.txt", "n": 2 }));
    let huge = format!("{{\"path\":\"{}\"}}", "x".repeat(5 * 1024 * 1024));
    let rows: [(&str, String, Option<Value>); 11] = [
        ("nothing", String::new(), Some(json!({}))),
        ("{}", "{}".to_owned(), Some(json!({}))),
        ("whole", r#"{"path": "a.txt", "n": 2}"#.to_owned(), good),
        ("a list", "[1]".to_owned(), None),
        ("a text", "\"MARK-1\"".to_owned(), None),
        ("null", "null".to_owned(), None),
        ("cut", r#"{"path": "MARK-1"#.to_owned(), None),
        (
            "cut before its brace",
            r#"{"path": "MARK-1""#.to_owned(),
            None,
        ),
        ("two", r#"{"path": "MARK-1"}{"path": "b"}"#.to_owned(), None),
        (
            "twice",
            r#"{"path": "MARK-1", "path": "b"}"#.to_owned(),
            None,
        ),
        ("five megabytes", huge, None),
    ];
    for (what, input, args) in rows {
        let odd = call("toolu_1", "read_file", &json!(input));
        // One piece, so that the longest row stays quick.
        let pieces = if input.len() > 1_000 {
            let mut all = block(0, &call("toolu_1", "read_file", &json!("")));
            let whole = json!({ "type": "input_json_delta", "partial_json": input });
            all.insert(
                1,
                json!({ "type": "content_block_delta", "index": 0, "delta": whole }),
            );
            all
        } else {
            block(0, &odd)
        };
        let said = [
            vec![start(OPUS, &usage(10, 0, 0, 1))],
            pieces,
            block(1, &read("toolu_2", "fine.txt")),
            vec![
                ending("tool_use", &Value::Null, &usage(10, 0, 0, 5)),
                stop(),
            ],
        ]
        .concat();
        let r = R::new([stream(&said)]);
        let capture = Capture::install();
        let (events, usage) = r.run_simple().await;
        let calls = tool_calls(&events);
        if let Some(args) = args {
            assert_eq!(calls.len(), 2, "{what}");
            assert_eq!(calls[0].2, args, "{what}");
            continue;
        }
        assert!(calls.is_empty(), "{what}: the good one runs neither");
        let malformed = Event::Error(ProviderError::MalformedToolCall);
        assert_eq!(last(&events), &malformed, "{what}");
        assert_eq!(usage.attempts, 1, "{what}");
        let shown = format!("{events:?} {usage:?} {}", capture.text());
        assert!(
            !shown.contains("MARK-1") && !shown.contains("xxxx"),
            "{what}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn t25_a_call_without_a_name_is_no_call() {
    let r = R::new([answer(&[call("toolu_1", "", &json!({}))], "tool_use")]);
    let (events, _) = r.run_simple().await;
    assert!(tool_calls(&events).is_empty());
    assert_eq!(
        last(&events),
        &Event::Error(ProviderError::MalformedToolCall)
    );
}

#[tokio::test(start_paused = true)]
async fn t26_notes_come_out_as_notes() {
    let long = "CLNOTE-2 goes on. ".repeat(167);
    assert!(long.len() > 3_000);
    let blocks = [
        thinking("CLNOTE-1: I check the tests.", "CLSIG-1"),
        thinking("", "CLSIG-2"),
        thinking(&long, "CLSIG-3"),
        text("CLSAY-1"),
        read("toolu_1", "a.txt"),
    ];
    let r = R::new([answer(&blocks, "tool_use"), says("Done.")]);
    let mut chat = Chat::new();
    chat.request.options.notes = true;
    chat.say("Go.");
    let heard = chat.step(&r, "A").await;
    let want = [
        (0, "CLNOTE-1: I check the tests.".to_owned()),
        (2, long.clone()),
    ];
    assert_eq!(notes(&heard), want);
    assert_eq!(text_of(&heard), "CLSAY-1");
    chat.turn(&r).await;
    let body = r.cl.seen()[1].json();
    let sent = body["messages"][1]["content"].as_array().expect("blocks");
    assert_eq!(sent[..], blocks);
}

#[tokio::test(start_paused = true)]
async fn t26_the_sentence_for_a_cut_note_is_no_note() {
    let spaced = format!("{CUT_NOTE} ");
    let longer = format!("I read a. {CUT_NOTE}");
    let blocks = [
        thinking(CUT_NOTE, "CLSIG-1"),
        thinking(&spaced, "CLSIG-2"),
        thinking(&longer, "CLSIG-3"),
        text(CUT_NOTE),
    ];
    let said = events(&blocks, "end_turn");
    let mut at_once = said.clone();
    let is_first =
        |event: &Value| event["index"] == 0 && event["delta"]["type"] == "thinking_delta";
    at_once.retain(|event| !is_first(event));
    let whole = json!({ "type": "thinking_delta", "thinking": CUT_NOTE });
    at_once.insert(
        2,
        json!({ "type": "content_block_delta", "index": 0, "delta": whole }),
    );
    for said in [said, at_once] {
        let r = R::new([stream(&said), says("fine")]);
        let mut chat = Chat::new();
        chat.request.options.notes = true;
        chat.say("Go.");
        let heard = chat.turn(&r).await;
        assert_eq!(notes(&heard), [(1, spaced.clone()), (2, longer.clone())]);
        assert_eq!(text_of(&heard), CUT_NOTE);
        chat.add(user("And?"));
        chat.turn(&r).await;
        let body = r.cl.seen()[1].json();
        let sent = body["messages"][1]["content"].as_array().expect("blocks");
        assert_eq!(sent[..], blocks);
    }
}

/// A note goes out whole and at once when its block ends, and never while it is open.
#[tokio::test(start_paused = true)]
async fn t26_when_a_note_goes_out() {
    let note = thinking("CLNOTE-1: I check the tests.", "CLSIG-1");
    let said = events(&[note], "end_turn");
    let is_stop = |event: &Value| event["type"] == "content_block_stop";
    let whole = said.iter().position(is_stop).expect("its end") + 1;
    for (upto, count) in [(whole, 1), (whole - 1, 0), (4, 0)] {
        for step in [Step::Stall, Step::Fail] {
            let r = R::new([stream(&said[..upto]).then([step.clone()])]);
            let mut call = r.provider.call(with_notes(), pass());
            let heard = until_quiet(&mut call).await;
            assert_eq!(notes(&heard).len(), count, "{upto} {step:?}");
            assert_eq!(text_of(&heard), "", "{upto} {step:?}");
            let shown = format!("{heard:?}");
            assert_eq!(shown.contains("CLNOTE"), count == 1, "{upto} {step:?}");
        }
    }
}

fn ends(blocks: &[Value], stop_reason: &str, details: &Value) -> Reply {
    let mut said = events(blocks, stop_reason);
    let at = said.len() - 2;
    said[at]["delta"]["stop_details"] = details.clone();
    stream(&said)
}

#[tokio::test(start_paused = true)]
async fn t29_how_an_answer_ended() {
    for (word, kind) in [
        ("end_turn", FinishKind::Answered),
        ("stop_sequence", FinishKind::Answered),
        ("max_tokens", FinishKind::CutOff),
        ("other_new", FinishKind::Other),
        ("END_TURN", FinishKind::Other),
    ] {
        let r = R::new([answer(&[text("Some words.")], word)]);
        let (events, usage) = r.run_simple().await;
        assert_eq!(last(&events), &finished(word, kind));
        assert_eq!(text_of(&events), "Some words.");
        assert!(usage.complete, "{word}");
    }
    let details = |category: Value, explanation: Value| json!({ "type": "refusal", "category": category, "explanation": explanation });
    let declined = |category: Option<&str>, explanation: Option<&str>| ProviderError::Declined {
        category: category.map(str::to_owned),
        explanation: explanation.map(str::to_owned),
    };
    let null = || Value::Null;
    let some = [text("Some words.")];
    for (word, details, error) in [
        (
            "refusal",
            details(json!("cyber"), json!("It looks harmful.")),
            declined(Some("cyber"), Some("It looks harmful.")),
        ),
        (
            "refusal",
            details(json!("bio"), null()),
            declined(Some("bio"), None),
        ),
        ("refusal", null(), declined(None, None)),
        (
            "model_context_window_exceeded",
            null(),
            ProviderError::ChatTooLong,
        ),
        (
            "schema_enforcement_failed",
            null(),
            ProviderError::MalformedAnswer,
        ),
    ] {
        for blocks in [&some[..0], &some[..]] {
            let r = R::new([ends(blocks, word, &details)]);
            let (events, usage) = r.run_simple().await;
            assert_eq!(last(&events), &Event::Error(error.clone()), "{word}");
            assert_eq!(usage.attempts, 1, "{word} is never tried again");
            assert_eq!(usage.output_tokens, Some(5), "{word}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t30_a_whole_call_in_an_answer_that_did_not_end_well() {
    let malformed = ProviderError::MalformedToolCall;
    let whole = || call("toolu_1", "run_shell", &json!({ "command": "del x" }));
    let cut = || call("toolu_1", "run_shell", &json!("{\"command\": \"del"));
    for (word, error) in [
        ("max_tokens", malformed.clone()),
        ("end_turn", malformed.clone()),
        ("other_new", malformed),
        (
            "refusal",
            ProviderError::Declined {
                category: None,
                explanation: None,
            },
        ),
        ("model_context_window_exceeded", ProviderError::ChatTooLong),
        ("schema_enforcement_failed", ProviderError::MalformedAnswer),
    ] {
        let mut open = events(&[text("I run it."), cut()], word);
        open.retain(|e| e["type"] != "content_block_stop" || e["index"] != 1);
        for (what, said) in [
            ("whole", events(&[text("I run it."), whole()], word)),
            ("cut", events(&[text("I run it."), cut()], word)),
            ("still open", open),
        ] {
            let r = R::new([stream(&said)]);
            let (events, usage) = r.run_simple().await;
            assert!(tool_calls(&events).is_empty(), "{word} {what}");
            let end = Event::Error(error.clone());
            assert_eq!(last(&events), &end, "{word} {what}");
            assert_eq!(text_of(&events), "I run it.", "{word} {what}");
            assert_eq!(usage.attempts, 1, "{word} {what}");
        }
    }
}

fn used(input: u64, cached: u64, written: u64, output: u64) -> Usage {
    Usage {
        input_tokens: Some(input),
        output_tokens: Some(output),
        total_tokens: Some(input + output),
        cached_input_tokens: Some(cached),
        cache_write_tokens: Some(written),
        ..Usage::default()
    }
}

#[tokio::test(start_paused = true)]
async fn t32_counting_what_was_used() {
    let only = |output: u64| json!({ "output_tokens": output });
    let nulls = json!({
        "input_tokens": 10, "cache_creation_input_tokens": null,
        "cache_read_input_tokens": null, "output_tokens": 1,
    });
    let output_null = json!({ "input_tokens": null, "output_tokens": 9 });
    let lacking = json!({ "input_tokens": 10, "output_tokens": 1 });
    for (what, first, last, want) in [
        (
            "written and read",
            usage(10, 2_000, 5_000, 1),
            only(300),
            used(7_010, 5_000, 2_000, 300),
        ),
        (
            "repeated and higher",
            usage(10, 2_000, 5_000, 1),
            usage(12, 2_000, 6_000, 300),
            used(8_012, 6_000, 2_000, 300),
        ),
        (
            "no cache fields",
            lacking.clone(),
            only(9),
            used(10, 0, 0, 9),
        ),
        ("nulls", nulls, only(9), used(10, 0, 0, 9)),
        ("null at the end", lacking, output_null, used(10, 0, 0, 9)),
    ] {
        let said = [
            vec![start("claude-opus-5-6-20261001", &first)],
            block(0, &text("Yes.")),
            vec![ending("end_turn", &Value::Null, &last), stop()],
        ]
        .concat();
        let r = R::new([stream(&said)]);
        let (_, got) = r.run_simple().await;
        let want = Usage {
            attempts: 1,
            complete: true,
            model_version: Some("claude-opus-5-6-20261001".to_owned()),
            ..want
        };
        assert_eq!(got, want, "{what}");
    }
}

#[tokio::test(start_paused = true)]
async fn t32_without_any_usage_there_is_none() {
    let mut first = start(OPUS, &Value::Null);
    let message = first["message"].as_object_mut().expect("a message");
    message.remove("usage");
    let r = R::new([stream(&[first]).then([Step::Fail])]);
    let (events, usage) = r.run_simple().await;
    let none = [
        usage.input_tokens,
        usage.output_tokens,
        usage.total_tokens,
        usage.cached_input_tokens,
        usage.cache_write_tokens,
    ];
    assert_eq!(none, [None; 5]);
    assert!(!usage.complete);
    assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
}

/// A text that was opened and stayed empty takes no part and no number.
#[tokio::test(start_paused = true)]
async fn t22_an_empty_text_leaves_nothing() {
    let r = R::new([answer(
        &[text(""), text("one"), text(""), text("two")],
        "end_turn",
    )]);
    let (events, _) = r.run_simple().await;
    let parts = stored(&events).parts;
    let texts: Vec<&str> = parts
        .iter()
        .map(|part| match part {
            Part::Text { text, .. } => text.as_str(),
            _ => "?",
        })
        .collect();
    assert_eq!(texts, ["one", "two"]);
}
