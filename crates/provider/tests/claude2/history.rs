//! What a task's next request holds of the one before, and how reasoning goes back (T-C2-06, 15, 16).

use serde_json::{Value, json};
use svapna_provider::claude::request::body;
use svapna_provider::{CallRequest, Event, Message, Provider as _, ToolDeclaration};

use crate::cl::{
    Seen, Step, answer, bare, blocks, call, events, read, redacted, says, seal, stream, text,
    thinking,
};
use crate::p13::pass;
use crate::rig::{Chat, R, call_ids, failed, grammar, ok, result, shape, until_quiet, user};

/// The bytes without cache marks, up to the end of the last message's last block, and the rest.
fn halves(seen: &Seen) -> (String, String) {
    let mark = r#""cache_control":{"type":"ephemeral"}"#;
    let text = seen
        .text()
        .replace(&format!("{mark},"), "")
        .replace(&format!(",{mark}"), "");
    assert!(!text.contains("cache_control"), "{text}");
    let end = text.rfind("]}],\"thinking\"").expect("what follows");
    (text[..end].to_owned(), text[end..].to_owned())
}

#[tokio::test(start_paused = true)]
async fn t06_a_tasks_requests_only_grow() {
    let r = R::new([
        answer(
            &[thinking("", "CLSIG-1"), read("toolu_1", "a.txt")],
            "tool_use",
        ),
        answer(
            &[
                thinking("I look at both.", "CLSIG-2"),
                text("Both next."),
                read("toolu_2", "b.txt"),
                read("toolu_3", "c.txt"),
            ],
            "tool_use",
        ),
        answer(&[read("toolu_4", "d.txt")], "tool_use"),
        answer(
            &[redacted("CLSIG-3"), text("Hm."), read("toolu_5", "e.txt")],
            "tool_use",
        ),
        answer(&[thinking("", "CLSIG-4")], "max_tokens"),
        stream(&events(&[thinking("", "CLSIG-5"), text("I was sayi")], "end_turn")[..7])
            .then([Step::Stall]),
        answer(
            &[
                thinking("One more.", "CLSIG-6"),
                call("toolu_6", "run_shell", &json!({ "command": "dir" })),
            ],
            "tool_use",
        ),
        says("Nearly."),
        answer(&[read("toolu_7", "f.txt")], "tool_use"),
        answer(
            &[thinking("", "CLSIG-7"), read("toolu_8", "g.txt")],
            "tool_use",
        ),
        answer(&[thinking("", "CLSIG-8"), text("Done.")], "end_turn"),
        says("Really done."),
    ]);
    let mut chat = Chat::new();
    chat.request.options.notes = true;
    chat.say("Fix it.");
    chat.step(&r, "A").await;
    let ids = call_ids(&chat.turn(&r).await);
    chat.add(result(&ids[1], ok("C")));
    chat.add(result(&ids[0], failed("no such file")));
    chat.step(&r, "D").await;
    chat.add(user("Also this."));
    chat.step(&r, "").await;
    chat.turn(&r).await;
    chat.add(user("[svapna harness note] The answer had no text. Go on."));
    let mut stopped = r.provider.call(chat.request.clone(), pass());
    let heard = until_quiet(&mut stopped).await;
    drop(stopped);
    chat.keep(&heard);
    chat.add(user("Go on, but quietly."));
    chat.step(&r, "x").await;
    chat.turn(&r).await;
    chat.add(user("[svapna harness note] A reminder."));
    chat.step(&r, "F").await;
    chat.step(&r, "G").await;
    chat.turn(&r).await;
    chat.add(user("Sure?"));
    chat.turn(&r).await;
    r.check();

    let seen = r.cl.seen();
    assert_eq!((seen.len(), r.cl.left()), (12, 0));
    for (n, two) in seen.windows(2).enumerate() {
        let ((before, rest), (after, same)) = (halves(&two[0]), halves(&two[1]));
        assert!(after.starts_with(&before), "{n}:\n{before}\n{after}");
        assert!(after.len() > before.len(), "{n}");
        assert!(after[before.len()..].starts_with([',', ']']), "{n}");
        assert_eq!(rest, same, "{n}: the settings");
    }
    let kept = r.cl.seen()[6].text();
    assert!(kept.contains("CLSIG-5") && kept.contains("I was"), "{kept}");
}

#[tokio::test(start_paused = true)]
async fn t06_one_request_has_one_form() {
    let r = R::new([says("a"), says("b")]);
    let mut chat = Chat::new();
    chat.request.options.notes = true;
    chat.say("Go.");
    let asking = chat.request.clone();
    let once = serde_json::to_vec(&body(&asking)).expect("json");
    assert_eq!(serde_json::to_vec(&body(&asking)).expect("json"), once);
    for _ in 0..2 {
        r.run(asking.clone()).await;
    }
    for seen in r.cl.seen() {
        assert_eq!(seen.body, once);
    }
}

/// Every block of the messages with the reasoning named, in order.
fn flat(body: &Value) -> Vec<String> {
    let messages = shape(body).into_iter();
    messages.flat_map(|(_, blocks)| blocks).collect()
}

#[tokio::test(start_paused = true)]
async fn t15_reasoning_goes_from_one_message_on() {
    let mut script = Vec::new();
    for n in 1..=3 {
        script.push(answer(
            &[
                thinking("", &format!("CLSIG-{n}a")),
                text(&format!("I look {n}.")),
                read(&format!("toolu_{n}"), "a.txt"),
            ],
            "tool_use",
        ));
        let end = match n {
            1 => vec![redacted("CLSIG-1b"), text("Done 1.")],
            2 => vec![thinking("Only a note.", "CLSIG-2b")],
            _ => vec![
                redacted("CLSIG-3b"),
                text("Between."),
                thinking("A note.", "CLSIG-3c"),
                read("toolu_4", "b.txt"),
            ],
        };
        let stop = ["end_turn", "max_tokens", "tool_use"][n - 1];
        script.push(answer(&end, stop));
    }
    let r = R::new(script);
    let mut chat = Chat::new();
    chat.request.options.notes = true;
    for n in 1..=3 {
        chat.say(&format!("Task {n}."));
        chat.step(&r, "A").await;
        chat.step(&r, "B").await;
    }
    let third = chat.current;
    let whole = |from: usize| -> CallRequest {
        let mut asking = chat.request.clone();
        asking.options.reasoning_from = from;
        asking
    };
    let every = serde_json::to_value(body(&whole(0))).expect("json");
    let in_order = [
        "CLSIG-1a", "CLSIG-1b", "CLSIG-2a", "CLSIG-2b", "CLSIG-3a", "CLSIG-3b", "CLSIG-3c",
    ];
    let seals = |body: &Value| -> Vec<String> {
        let all = blocks(body).filter_map(|(_, block)| seal(block));
        all.map(str::to_owned).collect()
    };
    assert_eq!(seals(&every), in_order);
    for (what, from, first) in [
        ("the first message of task 3", third, 4),
        ("the model's first of task 3", third + 1, 4),
        ("the model's second of task 3", third + 2, 5),
        ("no message", chat.request.messages.len(), 7),
    ] {
        r.cl.push(says("fine"));
        r.run(whole(from)).await;
        let sent = r.cl.seen().pop().expect("a request").json();
        assert_eq!(seals(&sent), in_order[first..], "{what}");
        let mut want = flat(&every);
        want.retain(|block| {
            let left_out = &in_order[..first];
            !left_out.iter().any(|seal| block.ends_with(seal))
        });
        assert_eq!(flat(&sent), want, "{what}: all in its place");
    }
}

/// Every block of the model's messages.
fn models(body: &Value) -> Vec<Value> {
    let all = blocks(body).filter(|(role, _)| *role == "assistant");
    all.map(|(_, block)| bare(block)).collect()
}

#[tokio::test(start_paused = true)]
async fn t16_reasoning_goes_back_exactly_as_received() {
    let long = "s1G/".repeat(50);
    let mut answers = Vec::new();
    for n in 1..=5 {
        let mut first = thinking("", &format!("CLSIG-{n}{long}"));
        first["later"] = json!({ "b": [1, null], "a": "\u{928}\u{92e}" });
        let second = thinking("na\u{ef}ve \u{1f44b} \"q\"\n", &format!("CLSIG-{n}x{long}"));
        let mut asks = call(
            &format!("toolu_{n}"),
            "read_file",
            &json!({ "path": "\u{928}.txt", "at": { "z": 1, "a": 2.5 } }),
        );
        asks["later"] = json!([n]);
        answers.push(vec![first, text("Between."), second, asks]);
    }
    let r = R::new(answers.iter().map(|blocks| answer(blocks, "tool_use")));
    let mut chat = Chat::new();
    chat.say("Read five files.");
    for n in 1..=5 {
        let events = chat.step(&r, "text").await;
        grammar(&events);
        if n == 3 {
            restart(&mut chat);
        }
    }
    r.cl.push(says("Done."));
    chat.turn(&r).await;
    for (n, seen) in r.cl.seen().iter().enumerate() {
        assert_eq!(models(&seen.json()), answers[..n].concat(), "request {n}");
    }
}

/// The messages as they come back from the disk.
fn restart(chat: &mut Chat) {
    let stored = serde_json::to_string(&chat.request.messages).expect("json");
    let read: Vec<Message> = serde_json::from_str(&stored).expect("messages");
    assert_eq!(read, chat.request.messages);
    chat.request.messages = read;
}

/// A changed system text or tool would be refused, so CL's rule is known to work.
#[tokio::test(start_paused = true)]
async fn t16_the_stand_in_refuses_what_claude_refuses() {
    let changes: [fn(&mut Chat); 3] = [
        |chat| chat.request.system.push('!'),
        |chat| {
            chat.request.tools.push(ToolDeclaration {
                name: "new".to_owned(),
                description: String::new(),
                parameters: json!({ "type": "object" }),
            });
        },
        |chat| chat.request.messages[0] = user("Something else."),
    ];
    for change in changes {
        let first = answer(
            &[thinking("", "CLSIG-1"), read("toolu_1", "a.txt")],
            "tool_use",
        );
        let r = R::new([first]);
        let mut chat = Chat::new();
        chat.say("Go.");
        chat.step(&r, "A").await;
        change(&mut chat);
        let events = r
            .provider
            .call(chat.request.clone(), pass())
            .events
            .collect()
            .await;
        let error = svapna_provider::ProviderError::ReasoningRejected { message: Some(1) };
        assert_eq!(events.last(), Some(&Event::Error(error)));
        assert_eq!(r.cl.refused().len(), 1);
    }
}
