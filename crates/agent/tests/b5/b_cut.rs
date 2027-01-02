//! Where a summary cuts, whether it is worth it, and how full a chat is (T-B5-16 and 32), on messages of exact sizes.

use serde_json::json;
use svapna_agent::context::{Slots, estimate_text, history_budget};
use svapna_agent::summary::{Room, percent_full, room_of, will_help};
use svapna_provider::sizes::message_tokens;
use svapna_provider::{Message, Part, ProviderId, Role};
use svapna_store::ContextBudgets;

use crate::book::Book;

/// A message of exactly this many estimated tokens.
fn sized(role: Role, tokens: u64) -> Message {
    let of = |length: usize| Message {
        role,
        parts: vec![Part::Text {
            text: "x".repeat(length),
            provider: None,
        }],
    };
    let mut length = usize::try_from(tokens).expect("small") * 3;
    while message_tokens(&[of(length)])[0] > tokens {
        length -= 1;
    }
    let message = of(length);
    assert_eq!(message_tokens(std::slice::from_ref(&message)), [tokens]);
    message
}

/// Steps of one message each.
fn steps(count: usize, tokens: u64) -> Vec<Message> {
    vec![sized(Role::User, tokens); count]
}

fn with(mut before: Vec<Message>, last: &[(Role, u64)]) -> Vec<Message> {
    before.extend(last.iter().map(|(role, tokens)| sized(*role, *tokens)));
    before
}

/// T-B5-16 (SU1 to SU3).
#[test]
fn t16_where_and_whether() {
    const BIG: u64 = 200_000;
    let user = Role::User;
    let step = |result: u64| {
        let called = with(
            steps(55, 2_000),
            &[(Role::Model, 1_000), (Role::Tool, result)],
        );
        [called, steps(18, 2_000)].concat()
    };
    let rows = [
        (
            "a: under",
            BIG,
            with(steps(74, 2_000), &[(user, 1_999)]),
            Room::Enough,
        ),
        ("a: at 75%", BIG, steps(75, 2_000), Room::Cut(55)),
        (
            "b: just a quarter",
            BIG,
            with(steps(34, 2_000), &[(user, 82_000)]),
            Room::Cut(34),
        ),
        (
            "b: one less",
            BIG,
            with(steps(33, 2_000), &[(user, 1_999), (user, 82_001)]),
            Room::NoHelp,
        ),
        (
            "c: just 65%",
            BIG,
            with(steps(35, 2_000), &[(user, 112_000)]),
            Room::Cut(35),
        ),
        (
            "c: one more",
            BIG,
            with(steps(35, 2_000), &[(user, 112_001)]),
            Room::NoHelp,
        ),
        ("d: one message", BIG, steps(1, 190_000), Room::NoHelp),
        ("e: Haiku", 65_000, steps(65, 750), Room::Cut(48)),
        (
            "e: the smallest that helps",
            32_000,
            steps(60, 400),
            Room::Cut(44),
        ),
        ("f: too small at 75%", 16_000, steps(30, 400), Room::NoHelp),
        (
            "f: too small when full",
            16_000,
            steps(40, 400),
            Room::NoHelp,
        ),
        ("g: the whole step fits", BIG, step(3_000), Room::Cut(55)),
        ("g: only its results fit", BIG, step(3_500), Room::Cut(57)),
        ("g: no part of it fits", BIG, step(6_000), Room::Cut(57)),
    ];
    for (row, budget, messages, want) in rows {
        assert_eq!(room_of(&messages, budget), want, "{row}");
    }
}

/// T-B5-16 i (SU13): only what is left of earlier tasks once they are shortened counts.
#[test]
fn t16_earlier_tasks_are_shortened_first() {
    let mut book = Book::default();
    book.user(&[("the first task", true)]);
    for i in 0..6 {
        let id = format!("call_{i}");
        book.push(json!({ "type": "messageStarted", "messageId": "m", "role": "model" }));
        book.push(json!({ "type": "toolCall", "messageId": "m", "partIndex": 0, "callId": id, "name": "read_file", "args": { "path": "a.txt" } }));
        book.push(json!({ "type": "messageEnded", "messageId": "m", "finishReason": "STOP" }));
        let copy = json!({ "type": "ok", "output": "x".repeat(15_000) });
        book.push(json!({ "type": "toolResult", "callId": id, "name": "read_file", "outcome": "ok", "modelCopy": copy, "display": "read a.txt" }));
    }
    book.finish("t1");
    let start = book.user(&[("the second task", true)]);
    let history = book.history();
    let sent = |start| history.messages_for(ProviderId::Gemini, start);
    assert!(matches!(room_of(&sent(None), 40_000), Room::Cut(_)));
    assert_eq!(room_of(&sent(Some(start)), 40_000), Room::Enough);
}

/// T-B5-32 a, c and d (FL1, FL3): whole percents rounded down and at most 100; under 75% only the budget's size decides, from there on SU3.
#[test]
fn t32_how_full() {
    for (tokens, want) in [(119_999, 59), (120_000, 60), (200_000, 100), (208_000, 100)] {
        let messages = [sized(Role::User, tokens)];
        assert_eq!(percent_full(&messages, 200_000), want, "{tokens}");
    }
    let large = |last| with(steps(20, 2_000), &[(Role::User, last)]);
    let rows = [
        ("Haiku at 60%", 65_000, steps(52, 750), true),
        ("Haiku at 75%", 65_000, steps(65, 750), true),
        ("the smallest that helps", 32_000, steps(1, 400), true),
        ("one that is a little smaller", 31_900, steps(1, 400), false),
        ("too small a budget", 16_000, steps(24, 400), false),
        ("a large last step at 70%", 200_000, large(100_000), true),
        (
            "a last step that stays at 75%",
            200_000,
            large(115_000),
            false,
        ),
    ];
    for (row, budget, messages, want) in rows {
        assert_eq!(will_help(&messages, budget), want, "{row}");
    }
}

/// T-B5-11 (BM3): the budget is held to what the model's size leaves, to the token.
#[test]
fn t11_held_to_the_models_size() {
    let prompt = "You are svapna.";
    let left = 1_048_576 - estimate_text(prompt) - 8_000;
    let held = |history: u64, size: Option<u64>| {
        let budgets = ContextBudgets {
            history,
            ..ContextBudgets::default()
        };
        history_budget(prompt, &Slots::default(), &budgets, size)
    };
    for (history, want) in [
        (200_000, 200_000),
        (left, left),
        (left + 1, left),
        (2_000_000, left),
    ] {
        assert_eq!(held(history, Some(1_048_576)), want);
        assert_eq!(held(history, None), history);
    }
}
