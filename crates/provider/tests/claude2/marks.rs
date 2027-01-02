//! Where the cache marks go (T-C2-17 to 19), which Gemini's switch leaves as they are (T-CW-10): the stand-in takes no field that isn't Claude's.

use serde_json::Value;
use svapna_provider::claude::request::body;
use svapna_provider::{CacheUse, CallRequest, Message};

use crate::cl::{self, MESSAGES, answer, read, redacted, says, text, thinking};
use crate::rig::{
    Chat, R, asked, label, model, ok, reasoning, request, result, simple, tools, user, words,
};

/// What each mark stands on, in the order of the request.
fn marks(body: &Value) -> Vec<String> {
    let marked = cl::blocks(body).filter(|(_, block)| block.get("cache_control").is_some());
    let marked = marked.map(|(holder, block)| {
        if holder == "system" {
            holder.to_owned()
        } else {
            label(block)
        }
    });
    marked.collect()
}

fn sent(asking: &CallRequest) -> Value {
    let body = serde_json::to_value(body(asking)).expect("json");
    assert_eq!(cl::check(MESSAGES, None, &body), Ok(()), "{body}");
    body
}

/// Task `n`: a message, a look at a file, an answer.
async fn task(chat: &mut Chat, r: &R, n: usize) {
    r.cl.push(answer(
        &[
            thinking("", &format!("CLSIG-{n}a")),
            text(&format!("I look {n}.")),
            read(&format!("toolu_{n}"), "a.txt"),
        ],
        "tool_use",
    ));
    r.cl.push(answer(
        &[
            thinking("", &format!("CLSIG-{n}b")),
            text(&format!("Done {n}.")),
        ],
        "end_turn",
    ));
    chat.say(&format!("Task {n}."));
    chat.step(r, &format!("a long result {n}")).await;
    chat.turn(r).await;
}

#[tokio::test(start_paused = true)]
async fn t17_four_marks_at_most_and_each_at_a_tasks_end() {
    let r = R::new([]);
    let mut chat = Chat::new();
    for n in 1..=4 {
        if n == 4 {
            shorten(&mut chat, 3);
        }
        task(&mut chat, &r, n).await;
    }
    let seen = r.cl.seen();
    let marked: Vec<Vec<String>> = seen.iter().map(|one| marks(&one.json())).collect();
    let want: [&[&str]; 8] = [
        &["system", "text Task 1."],
        &["system", "result toolu_1"],
        &["system", "text Done 1.", "text Task 2."],
        &["system", "text Done 1.", "result toolu_2"],
        &["system", "text Done 1.", "text Done 2.", "text Task 3."],
        &["system", "text Done 1.", "text Done 2.", "result toolu_3"],
        &["system", "text Done 2.", "text Done 3.", "text Task 4."],
        &["system", "text Done 2.", "text Done 3.", "result toolu_4"],
    ];
    assert_eq!(marked, want);
    assert!(seen[4].text().contains("a long result 1"));
    assert!(!seen[6].text().contains("a long result 3"), "shortened");
    let first = seen[6].json();
    let place = |words: &str| {
        let mut all = cl::blocks(&first);
        all.position(|(_, block)| label(block) == words)
            .expect("a block")
    };
    let read = place("text Task 3.") + 1;
    assert_eq!(seen[6].read, read, "all but the shortened task");
    assert_eq!(seen[6].written, 2, "the shortened task and the message");
    for (n, one) in seen.iter().enumerate().skip(1) {
        assert!(one.read > 0, "request {n} reads nothing from the cache");
    }
}

/// What the agent does to the results of an earlier task before a new one begins.
fn shorten(chat: &mut Chat, task: usize) {
    let mut changed = 0;
    let long = format!("a long result {task}");
    for message in &mut chat.request.messages {
        for part in &mut message.parts {
            if let svapna_provider::Part::ToolResult { outcome, .. } = part
                && *outcome == ok(&*long)
            {
                *outcome = ok("[shortened]");
                changed += 1;
            }
        }
    }
    assert_eq!(changed, 1);
}

#[test]
fn t17_without_a_system_prompt_the_last_tool_is_marked() {
    let conversation = |system: &str, with_tools: bool| {
        let mut asking = request(vec![user("One."), model(vec![words("Yes.")]), user("Two.")]);
        asking.system = system.to_owned();
        asking.tools = if with_tools { tools() } else { Vec::new() };
        asking.options.cache = CacheUse::Conversation {
            previous_task: 0,
            current_task: 2,
        };
        marks(&sent(&asking))
    };
    let rest = ["text Yes.", "text Two."];
    for (system, with_tools, first) in [
        ("You are svapna.", true, Some("system")),
        ("You are svapna.", false, Some("system")),
        ("", true, Some("tool read_file")),
        ("", false, None),
    ] {
        let want: Vec<&str> = first.into_iter().chain(rest).collect();
        assert_eq!(conversation(system, with_tools), want, "{first:?}");
    }
}

#[test]
fn t18_a_mark_never_lands_on_reasoning() {
    let thought = |n: usize| reasoning(&thinking("", &format!("CLSIG-{n}")));
    let hidden = || reasoning(&redacted("CLSIG-r"));
    let yes = || words("Yes.");
    let rows: [(&str, Vec<Message>, [usize; 2], &[&str]); 8] = [
        (
            "the marked message ends with reasoning",
            vec![
                user("One."),
                model(vec![yes(), thought(1), hidden()]),
                user("Two."),
            ],
            [0, 2],
            &["text Yes.", "text Two."],
        ),
        (
            "it holds only reasoning, and the one before ends with a text",
            vec![user("One."), model(vec![thought(1)]), user("Two.")],
            [0, 2],
            &["text One.", "text Two."],
        ),
        (
            "both hold only reasoning",
            vec![
                user("One."),
                model(vec![yes()]),
                user("More."),
                model(vec![thought(1)]),
                model(vec![hidden(), thought(2)]),
                user("Two."),
            ],
            [2, 5],
            &["text Yes.", "text More.", "text Two."],
        ),
        (
            "the chat starts with such a message",
            vec![model(vec![thought(1)]), user("Two.")],
            [0, 1],
            &["text Two."],
        ),
        (
            "two marks fall on one block",
            vec![
                user("One."),
                model(vec![yes()]),
                model(vec![thought(1)]),
                user("Two."),
            ],
            [2, 3],
            &["text Yes.", "text Two."],
        ),
        (
            "the newest message holds only a result",
            vec![
                user("One."),
                model(vec![thought(1), asked("call_1")]),
                result("call_1", ok("")),
            ],
            [0, 0],
            &["result call_1"],
        ),
        (
            "a mark on a call",
            vec![
                user("One."),
                model(vec![asked("call_1"), thought(1)]),
                result("call_1", ok("done")),
                user("Two."),
            ],
            [2, 3],
            &["call call_1", "result call_1", "text Two."],
        ),
        (
            "a declined message",
            vec![
                user("[left out: Claude declined this message]"),
                user("Two."),
            ],
            [0, 1],
            &["text [left out: Claude declined this message]", "text Two."],
        ),
    ];
    for (what, messages, [previous_task, current_task], want) in rows {
        let mut asking = request(messages);
        asking.options.cache = CacheUse::Conversation {
            previous_task,
            current_task,
        };
        let want = [&["system"][..], want].concat();
        assert_eq!(marks(&sent(&asking)), want, "{what}");
    }
}

#[tokio::test(start_paused = true)]
async fn t19_a_one_off_call_pays_for_no_cache() {
    let fixed = |words: &str| {
        let mut asking = request(vec![user(words)]);
        asking.options.cache = CacheUse::FixedInstructions;
        asking
    };
    let once = || {
        let mut asking = CallRequest {
            tools: tools(),
            ..simple()
        };
        asking.options.max_output_tokens = Some(8_000);
        asking
    };
    let r = R::new([says("a"), says("b"), says("c"), says("d")]);
    for asking in [fixed("Is A safe?"), fixed("Is B safe?"), once(), once()] {
        r.run(asking).await;
    }
    let seen = r.cl.seen();
    let marked: Vec<Vec<String>> = seen.iter().map(|one| marks(&one.json())).collect();
    let system = vec!["system".to_owned()];
    assert_eq!(marked, [system.clone(), system, Vec::new(), Vec::new()]);
    let cached: Vec<(usize, usize)> = seen.iter().map(|one| (one.read, one.written)).collect();
    assert_eq!(cached, [(0, 1), (1, 0), (0, 0), (0, 0)]);
}
