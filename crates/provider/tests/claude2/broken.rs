//! Answers that never come, fall silent, break off or carry an error, and the user's stop (T-C2-03, 28, 31, 37, 43).

use std::time::Duration;

use serde_json::Value;
use svapna_provider::{
    AuthCause, CreditCause, Event, FinishKind, Part, Provider as _, ProviderError, RetryReason,
};

use crate::cl::{
    OPUS, Reply, Step, answer, block, call, ending, error_event, events, line, overloaded, ping,
    read, redacted, says, start, stop, stream, text, thinking, usage, whole_blocks, wire,
};
use crate::p13::{close, last, pass, retries, text_of};
use crate::rig::{Chat, R, notes, reasoning, simple, stored, until_quiet, user, with_notes, words};

const TRANSIENT: Event = Event::Error(ProviderError::Transient);

/// The events with so many seconds of silence before the one at `at`.
fn silent(said: &[Value], at: usize, seconds: u64) -> Reply {
    let bytes = |events: &[Value]| {
        let events = events.iter().map(|event| Step::Bytes(line(event).into()));
        events.collect::<Vec<_>>()
    };
    let Reply::Http {
        status,
        headers,
        blocks,
        ..
    } = stream(said)
    else {
        unreachable!("a stream is an answer")
    };
    let wait = vec![Step::Wait(seconds)];
    Reply::Http {
        status,
        headers,
        body: [bytes(&said[..at]), wait, bytes(&said[at..])].concat(),
        blocks,
    }
}

fn hello() -> Vec<Value> {
    events(&[text("Hello there.")], "end_turn")
}

#[tokio::test(start_paused = true)]
async fn t03_before_the_first_byte_a_timeout_is_tried_again() {
    for (what, first, gap) in [
        (
            "no connection",
            Reply::After(30, Box::new(Reply::NoConnection)),
            31.0,
        ),
        (
            "no answer in time",
            Reply::After(301, Box::new(says("late"))),
            301.0,
        ),
        ("no event in time", silent(&hello(), 0, 301), 301.0),
        ("never an answer", Reply::Silent, 301.0),
    ] {
        let r = R::new([first, says("Here.")]);
        let (events, usage) = r.run_simple().await;
        assert_eq!(text_of(&events), "Here.", "{what}");
        assert_eq!(usage.attempts, 2, "{what}");
        let (gaps, again) = (r.gaps(), retries(&events));
        assert!(close(gaps[0], gap), "{what}: {gaps:?}");
        assert_eq!(again.len(), 1, "{what}");
        assert_eq!(again[0].2, RetryReason::Transient, "{what}");
    }
    for (what, slow) in [
        ("an answer", Reply::After(299, Box::new(says("Here.")))),
        ("an event", silent(&hello(), 0, 299)),
    ] {
        let r = R::new([slow]);
        let (events, usage) = r.run_simple().await;
        assert!(matches!(last(&events), Event::Finished { .. }), "{what}");
        assert_eq!(usage.attempts, 1, "{what}");
    }
}

/// Four times silence is enough, since each costs five minutes (pol1 `TA1a`).
#[tokio::test(start_paused = true)]
async fn t03_an_answer_that_never_begins_is_asked_for_four_times() {
    let r = R::new(vec![Reply::Silent; 4]);
    let (events, usage) = r.run_simple().await;
    assert_eq!(last(&events), &TRANSIENT);
    assert_eq!((usage.attempts, r.cl.seen().len()), (4, 4));

    // The latest failure decides.
    let r = R::new([overloaded(), overloaded(), overloaded(), Reply::Silent]);
    let (events, usage) = r.run_simple().await;
    assert_eq!(last(&events), &TRANSIENT);
    assert_eq!(usage.attempts, 4);
}

#[tokio::test(start_paused = true)]
async fn t03_a_stream_that_falls_silent_is_never_tried_again() {
    let said = hello();
    // Before the first block, and after its first five letters.
    for (at, heard) in [(1, ""), (3, "Hello")] {
        let r = R::new([silent(&said, at, 119)]);
        let (events, _) = r.run_simple().await;
        assert_eq!(text_of(&events), "Hello there.", "{at}");

        let r = R::new([silent(&said, at, 121)]);
        let (events, usage) = r.run_simple().await;
        assert_eq!(last(&events), &TRANSIENT, "{at}");
        assert_eq!(text_of(&events), heard, "{at}");
        assert_eq!((usage.attempts, usage.complete), (1, false), "{at}");
        assert_eq!(r.cl.seen().len(), 1, "{at}: no new request");
    }
}

#[tokio::test(start_paused = true)]
async fn t03_pings_keep_a_stream_alive() {
    let said = hello();
    let mut reply = stream(&said[..1]);
    for _ in 0..12 {
        let ping = Step::Bytes(line(&ping()).into());
        reply = reply.then([Step::Wait(100), ping]);
    }
    let rest = said[1..].iter().map(|e| Step::Bytes(line(e).into()));
    let r = R::new([reply.then([Step::Wait(100)]).then(rest)]);
    let (events, usage) = r.run_simple().await;
    assert_eq!(text_of(&events), "Hello there.");
    assert_eq!(usage.attempts, 1);
}

/// The answer of T-C2-22.
fn full() -> Vec<Value> {
    events(
        &[
            thinking("", "CLSIG-1"),
            text("12345abcdeABCDE"),
            redacted("CLSIG-2"),
            read("toolu_1", "a.txt"),
            call(
                "toolu_2",
                "run_shell",
                &serde_json::json!({ "command": "dir" }),
            ),
        ],
        "tool_use",
    )
}

/// What may be kept of these events, worked out from the events alone: whole reasoning and any text.
fn worth_keeping(said: &[Value]) -> Vec<Part> {
    let mut kept: Vec<Part> = Vec::new();
    for block in whole_blocks(said) {
        match block["type"].as_str() {
            Some("text") => kept.push(words(block["text"].as_str().expect("a text"))),
            Some("tool_use") => {}
            _ => kept.push(reasoning(&block)),
        }
    }
    let begun = said
        .iter()
        .rposition(|e| e["type"] == "content_block_start");
    let open = begun.map_or(&said[..0], |at| &said[at..]);
    if open.iter().all(|e| e["type"] != "content_block_stop") {
        let pieces = open.iter().filter_map(|e| e["delta"]["text"].as_str());
        let text: String = pieces.collect();
        if !text.is_empty() {
            kept.push(words(&text));
        }
    }
    kept
}

#[tokio::test(start_paused = true)]
async fn t28_a_stream_cut_at_every_event() {
    let said = full();
    for at in 1..said.len() {
        let kept = worth_keeping(&said[..at]);
        for how in ["breaks", "ends", "is dropped"] {
            let step = match how {
                "breaks" => vec![Step::Fail],
                "ends" => vec![],
                _ => vec![Step::Stall],
            };
            let r = R::new([stream(&said[..at]).then(step), says("Going on.")]);
            let mut chat = Chat::new();
            chat.say("Go.");
            let events = if how == "is dropped" {
                let mut call = r.provider.call(chat.request.clone(), pass());
                let events = until_quiet(&mut call).await;
                let usage = call.usage.clone();
                drop(call);
                assert!(!usage.get().complete, "{at} {how}");
                assert_eq!(r.cl.open(), 0, "{at} {how}");
                chat.keep(&events);
                events
            } else {
                let events = chat.turn(&r).await;
                assert_eq!(last(&events), &TRANSIENT, "{at} {how}");
                let Some(Event::Usage(usage)) = events.iter().rev().nth(1) else {
                    panic!("{at} {how}: no usage in {events:?}")
                };
                assert_eq!((usage.attempts, usage.complete), (1, false));
                assert_eq!(usage.input_tokens, Some(10), "{at} {how}");
                events
            };
            assert_eq!(stored(&events).parts, kept, "{at} {how}");
            assert_eq!(r.cl.seen().len(), 1, "{at} {how}: no second request");
            chat.add(user("Go on."));
            chat.turn(&r).await;
        }
    }
}

/// Before any byte of a body nothing was answered, so this one is tried again.
#[tokio::test(start_paused = true)]
async fn t28_an_answer_without_a_byte_is_tried_again() {
    for step in [Some(Step::Fail), None] {
        let r = R::new([wire(&[], []).then(step), says("Here.")]);
        let (events, usage) = r.run_simple().await;
        assert_eq!((text_of(&events), usage.attempts), ("Here.".to_owned(), 2));
    }
}

#[tokio::test(start_paused = true)]
async fn t31_the_last_events_are_missing() {
    let asks = [text("I look."), read("toolu_1", "a.txt")];
    for (blocks, word) in [(&asks[..], "tool_use"), (&asks[..1], "end_turn")] {
        let said = [
            vec![start(OPUS, &usage(10, 20, 30, 1))],
            blocks
                .iter()
                .enumerate()
                .flat_map(|(n, whole)| block(n, whole))
                .collect(),
            vec![ending(word, &Value::Null, &usage(10, 20, 30, 77))],
        ]
        .concat();
        for step in [None, Some(Step::Fail)] {
            let r = R::new([stream(&said).then(step)]);
            let (events, used) = r.run_simple().await;
            assert_eq!(last(&events), &TRANSIENT, "{word}");
            assert_eq!(stored(&events).parts, [words("I look.")], "{word}");
            assert_eq!((used.attempts, used.complete), (1, false), "{word}");
            assert_eq!(
                (used.input_tokens, used.output_tokens),
                (Some(60), Some(77)),
                "{word}"
            );
        }
    }
}

/// An error's type, what svapna makes of it, and why it is asked again if nothing has come.
fn inside() -> [(&'static str, ProviderError, Option<RetryReason>); 6] {
    let again = Some(RetryReason::Transient);
    [
        ("overloaded_error", ProviderError::Transient, again),
        ("api_error", ProviderError::Transient, again),
        ("brand_new_error", ProviderError::Transient, again),
        (
            "rate_limit_error",
            ProviderError::RateLimited {
                retry_after_seconds: None,
            },
            Some(RetryReason::RateLimited),
        ),
        (
            "invalid_request_error",
            ProviderError::InvalidRequest {
                message: "It broke.".to_owned(),
            },
            None,
        ),
        (
            "authentication_error",
            ProviderError::AuthFailed {
                cause: AuthCause::KeyRejected,
            },
            None,
        ),
    ]
}

/// X1: any other known type counts as the row of its HTTP status.
#[tokio::test(start_paused = true)]
async fn t37_every_known_type_has_its_statuss_meaning() {
    let first = start(OPUS, &usage(10, 0, 0, 1));
    for (kind, error, requests) in [
        (
            "billing_error",
            ProviderError::CreditExhausted {
                cause: CreditCause::Balance,
            },
            1,
        ),
        (
            "permission_error",
            ProviderError::AuthFailed {
                cause: AuthCause::KeyRejected,
            },
            1,
        ),
        ("not_found_error", ProviderError::ModelNotFound, 1),
        ("request_too_large", ProviderError::ChatTooLong, 1),
        ("timeout_error", ProviderError::Transient, 5),
    ] {
        let said = [first.clone(), error_event(kind, "It broke.")];
        let r = R::new(vec![stream(&said); requests]);
        let (events, usage) = r.run_simple().await;
        assert_eq!(last(&events), &Event::Error(error), "{kind}");
        let attempts = usize::try_from(usage.attempts).expect("few");
        assert_eq!(attempts, requests, "{kind}");
    }
}

/// The points before the answer's first block.
fn before_the_answer() -> [Vec<Value>; 2] {
    let first = start(OPUS, &usage(99, 88, 77, 66));
    [vec![first.clone()], vec![first, ping()]]
}

#[tokio::test(start_paused = true)]
async fn t37_an_error_before_the_first_block_is_like_a_refusal() {
    for (point, before) in before_the_answer().into_iter().enumerate() {
        for (kind, error, again) in inside() {
            let what = format!("{kind} at {point}");
            let said = [before.clone(), vec![error_event(kind, "It broke.")]].concat();
            let Some(reason) = again else {
                let r = R::new([stream(&said)]);
                let (events, usage) = r.run_simple().await;
                assert_eq!(last(&events), &Event::Error(error), "{what}");
                assert_eq!(usage.attempts, 1, "{what}");
                continue;
            };
            let second = [thinking("", "CLSIG-1"), text("Here.")];
            let r = R::new([stream(&said), answer(&second, "end_turn")]);
            let (events, usage) = r.run_simple().await;
            let again = retries(&events);
            assert_eq!(again.len(), 1, "{what}");
            assert_eq!((again[0].0, again[0].2), (2, reason), "{what}");
            assert!(close(r.gaps()[0], 1.0), "{what}: half of two seconds");
            let kept = [reasoning(&second[0]), words("Here.")];
            assert_eq!(stored(&events).parts, kept, "{what}: numbers from 0");
            assert_eq!(
                (usage.input_tokens, usage.output_tokens, usage.complete),
                (Some(10), Some(5), true),
                "{what}: nothing of the broken one"
            );
            assert_eq!(usage.failures.len(), 1, "{what}");

            let r = R::new(vec![stream(&said); 5]);
            let (events, usage) = r.run_simple().await;
            assert_eq!(last(&events), &Event::Error(error), "{what}");
            assert_eq!(usage.attempts, 5, "{what}");
            assert_eq!(r.jitter.windows(), vec![2.0, 4.0, 8.0, 16.0], "{what}");
        }
        let r = R::new([stream(&before).then([Step::Fail])]);
        let (events, usage) = r.run_simple().await;
        assert_eq!(last(&events), &TRANSIENT, "{point}: a broken connection");
        assert_eq!(usage.attempts, 1, "{point}: is no overload");
    }
}

#[tokio::test(start_paused = true)]
async fn t37_once_the_answer_has_begun_nothing_is_tried_again() {
    let first = || vec![start(OPUS, &usage(10, 0, 0, 1))];
    let note = thinking("CLNOTE-1: I check.", "CLSIG-1");
    let quiet = thinking("", "CLSIG-1");
    let says_so = block(0, &text("Hello there."));
    let points: [(&str, Vec<Value>, Vec<Part>); 5] = [
        (
            "in a reasoning block",
            [first(), block(0, &quiet)[..1].to_vec()].concat(),
            vec![],
        ),
        (
            "in a note's text",
            [first(), block(0, &note)[..3].to_vec()].concat(),
            vec![],
        ),
        (
            "after a reasoning block",
            [first(), block(0, &quiet)].concat(),
            vec![reasoning(&quiet)],
        ),
        (
            "after a piece of text",
            [first(), says_so[..2].to_vec()].concat(),
            vec![words("Hello")],
        ),
        (
            "after a whole call",
            [first(), block(0, &read("toolu_1", "a.txt"))].concat(),
            vec![],
        ),
    ];
    for (point, before, kept) in &points {
        for (kind, error, _) in inside() {
            let said = [before.clone(), vec![error_event(kind, "It broke.")]].concat();
            let r = R::new([stream(&said)]);
            let (events, usage) = r.run(with_notes()).await;
            let what = format!("{kind} {point}");
            assert_eq!(last(&events), &Event::Error(error), "{what}");
            assert_eq!(&stored(&events).parts, kept, "{what}");
            assert!(notes(&events).is_empty(), "{what}");
            assert_eq!((usage.attempts, usage.complete), (1, false), "{what}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t37_after_a_notes_event_nothing_is_tried_again() {
    let note = thinking("CLNOTE-1: I check.", "CLSIG-1");
    for (kind, error, _) in inside() {
        let said = [
            vec![start(OPUS, &usage(10, 0, 0, 1))],
            block(0, &note),
            vec![error_event(kind, "It broke.")],
        ]
        .concat();
        let r = R::new([stream(&said)]);
        let (events, usage) = r.run(with_notes()).await;
        assert_eq!(notes(&events), [(0, "CLNOTE-1: I check.".to_owned())]);
        assert_eq!(last(&events), &Event::Error(error), "{kind}");
        assert_eq!(stored(&events).parts, [reasoning(&note)], "{kind}");
        assert_eq!(usage.attempts, 1, "{kind}");
    }
}

#[tokio::test(start_paused = true)]
async fn t43_a_stop_ends_the_request() {
    let said = full();
    for (what, upto) in [
        ("before the first event", 0),
        ("in reasoning", 2),
        ("in a text", 7),
        ("in a call", said.len() - 5),
    ] {
        let r = R::new([stream(&said[..upto]).then([Step::Stall])]);
        let mut call = r.provider.call(simple(), pass());
        until_quiet(&mut call).await;
        assert_eq!(r.cl.open(), 1, "{what}");
        let usage = call.usage.clone();
        drop(call);
        assert_eq!(r.cl.open(), 0, "{what}: closed at once");
        tokio::time::sleep(Duration::from_hours(1)).await;
        assert_eq!(r.cl.seen().len(), 1, "{what}");
        let usage = usage.get();
        assert_eq!((usage.attempts, usage.complete), (1, false), "{what}");
    }
}

#[tokio::test(start_paused = true)]
async fn t43_a_stop_while_a_retry_waits() {
    let r = R::new([overloaded()]);
    let mut call = r.provider.call(simple(), pass());
    let first = call.events.next().await;
    assert!(matches!(first, Some(Event::Retrying { .. })), "{first:?}");
    let usage = call.usage.clone();
    drop(call);
    tokio::time::sleep(Duration::from_hours(1)).await;
    assert_eq!((r.cl.seen().len(), r.cl.open()), (1, 0));
    assert_eq!((usage.get().attempts, usage.get().complete), (1, false));
}

/// The whole answer of the cut cases does end as it should.
#[tokio::test(start_paused = true)]
async fn t28_the_same_answer_uncut() {
    let said = full();
    let r = R::new([stream(&said)]);
    let (events, usage) = r.run_simple().await;
    let Event::Finished { kind, .. } = last(&events) else {
        panic!("{events:?}")
    };
    assert_eq!((*kind, usage.complete), (FinishKind::ToolCalls, true));
    assert_eq!(stored(&events).parts.len(), whole_blocks(&said).len());
    assert_eq!(stop(), said[said.len() - 1]);
}
