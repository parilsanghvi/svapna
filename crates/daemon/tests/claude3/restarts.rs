//! What a restart of the daemon keeps and loses on Claude (T-C3-28, 31, 32, T-C2-16).

use serde_json::{Value, json};

use crate::cl::{self, NOTES_BETA, OPUS, SONNET, answer, read, says, text, thinking};
use crate::h::{BOTH, How, T, last, resume, until};
use crate::support::{Client, F0};
use crate::turns::{cut, down, reads, seals};

const REJECTED: &str = "messages.1.content.0: Invalid `signature` in `thinking` block.";
const NO_DISPLAY: &str = "thinking.adaptive.display: Input should be 'summarized', 'omitted'";

fn bad(message: &str) -> cl::Reply {
    cl::error(400, "invalid_request_error", message)
}

/// Sends a message, or Continue, and presses Stop once some text is there.
async fn stopped(t: &T, c: &mut Client, chat: &str, message: Option<&str>) {
    let texts = || {
        let records = t.messages(chat);
        records.iter().filter(|r| r["type"] == "textDelta").count()
    };
    let before = texts();
    let taken = match message {
        Some(message) => t.send(c, chat, message).await,
        None => c.call("chat.resume", json!({ "chatId": chat })).await,
    };
    assert!(taken.get("result").is_some(), "{taken}");
    until("some text", || texts() > before).await;
    let cancelled = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(cancelled.get("result").is_some(), "{cancelled}");
    let events = t.collect(c, chat).await;
    assert_eq!(last(&events, "taskState")["state"], "stopped");
    t.wait_idle(chat).await;
}

fn sent_seals(t: &T, from: usize) -> Vec<Vec<String>> {
    t.bodies()[from..].iter().map(seals).collect()
}

#[tokio::test]
async fn t28_the_point_is_kept_through_a_stop_and_lost_at_a_restart() {
    let f = F0::new("c3t28");
    let how = How::wake(SONNET);
    let t = T::start("c3t28", &BOTH, &how);
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    let other = t.create(&mut c, &f.repo).await;
    t.push([
        reads("sig-1", "toolu_1", "README.md"),
        bad(REJECTED),
        reads("sig-2", "toolu_2", "README.md"),
        down(),
    ]);
    t.say(&mut c, &chat, "read it").await;
    assert_eq!(
        sent_seals(&t, 0),
        [vec![], vec!["sig-1"], vec![], vec!["sig-2"]]
    );

    t.push([reads("sig-21", "toolu_21", "README.md"), down()]);
    t.say(&mut c, &other, "you too").await;
    let from = t.bodies().len();
    t.push([
        reads("sig-3", "toolu_3", "README.md"),
        cut(&[thinking("", "sig-4"), text("Half a")]),
    ]);
    stopped(&t, &mut c, &chat, None).await;
    t.push([cut(&[thinking("", "sig-5"), text("And a")])]);
    stopped(&t, &mut c, &chat, Some("and now")).await;
    t.push([down()]);
    t.say(&mut c, &chat, "go on").await;
    t.push([cl::answer(
        &[thinking("", "sig-22"), text("Done.")],
        "end_turn",
    )]);
    resume(&t, &mut c, &other).await;
    let newer = ["sig-2", "sig-3", "sig-4", "sig-5"];
    let want: [&[&str]; 5] = [&newer[..1], &newer[..2], &newer[..3], &newer, &["sig-21"]];
    assert_eq!(sent_seals(&t, from), want);
    assert!(t.cl.refused().is_empty(), "{:?}", t.cl.refused());
    drop(c);

    let t = t.restart(&how).await;
    let mut c = t.window(&chat).await;
    let from = t.bodies().len();
    t.push([reads("sig-6", "toolu_6", "README.md"), says("Done.")]);
    resume(&t, &mut c, &chat).await;
    assert_eq!(t.cl.refused().len(), 1, "once more: {:?}", t.cl.refused());
    let after = sent_seals(&t, from);
    assert_eq!(after.len(), 3, "{after:?}");
    assert_eq!(after[1..], [vec![], vec!["sig-6"]]);
    t.push([says("Hello.")]);
    t.say(&mut c, &chat, "another task").await;
    assert_eq!(t.cl.refused().len(), 1, "a new task starts without one");
    assert_eq!(seals(&t.last_body()), [""; 0]);
    assert_eq!(t.cl.left(), 0);
}

/// Reasoning comes back from the disk as it was received: empty text, a field svapna doesn't know, other scripts, redacted blocks, and `caller` on the calls.
#[tokio::test]
async fn c2_t16_reasoning_after_a_restart() {
    let f = F0::new("c2t16");
    let how = How::wake(SONNET);
    let t = T::start("c2t16", &BOTH, &how);
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    let mut novel = thinking("", "sig-1");
    novel["novel"] = json!({ "deep": [1, null, "\u{0928}\u{092e}"] });
    let long = format!("sig-2-{}", "Aa0+/=".repeat(200));
    t.push([
        answer(&[novel, read("toolu_1", "README.md")], "tool_use"),
        answer(
            &[
                thinking("", &long),
                text("\u{1f41f} \u{0939}\u{093e}\u{0901}"),
                cl::redacted("sig-3"),
                read("toolu_2", "README.md"),
            ],
            "tool_use",
        ),
        answer(
            &[
                thinking("First CLNOTE, long enough to be a note.", "sig-4"),
                read("toolu_3", "README.md"),
                read("toolu_4", "README.md"),
            ],
            "tool_use",
        ),
        down(),
    ]);
    t.say(&mut c, &chat, "read it").await;
    drop(c);
    let t = t.restart(&how).await;
    let mut c = t.window(&chat).await;
    t.push([
        answer(
            &[
                thinking("Second CLNOTE, long enough too.", "sig-5"),
                read("toolu_5", "README.md"),
            ],
            "tool_use",
        ),
        says("Done."),
    ]);
    resume(&t, &mut c, &chat).await;
    t.done();
    let want = ["sig-1", long.as_str(), "sig-3", "sig-4", "sig-5"];
    assert_eq!(seals(&t.last_body()), want);

    drop(c);
    let t = t.restart(&how).await;
    let mut c = t.client().await;
    let got = c.call("chat.get", json!({ "chatId": chat })).await;
    let events = got["result"]["events"].as_array().expect("events");
    let notes: Vec<&Value> = events
        .iter()
        .map(|stored| &stored["event"])
        .filter(|event| event["type"] == "agentNote")
        .collect();
    assert_eq!(notes.len(), 2, "T-C3-31: {notes:?}");
    assert!(notes[0]["text"].to_string().contains("First CLNOTE"));
    assert!(notes[1]["text"].to_string().contains("Second CLNOTE"));
    let got = got.to_string();
    assert!(!got.contains("sig-1") && !got.contains("sig-3"), "{got}");
}

/// Whether the newest request asks Claude for notes; the setting and the header go together.
fn asks_for_notes(t: &T) -> bool {
    let seen = t.cl.seen().pop().expect("a request");
    let has_header = seen.header("anthropic-beta") == Some(NOTES_BETA);
    let is_set = seen.json()["thinking"]["display"] == "updates";
    assert_eq!(is_set, has_header);
    is_set
}

#[tokio::test]
async fn t32_a_model_that_refuses_the_notes_setting() {
    let f = F0::new("c3t32");
    let how = How::wake(SONNET);
    let t = T::start("c3t32", &BOTH, &how);
    let mut c = t.client().await;
    let mut chats = Vec::new();
    for _ in 0..3 {
        chats.push(t.create(&mut c, &f.repo).await);
    }
    t.pick(&chats[2], OPUS);
    drop(c);
    let t = t.restart(&how).await;
    let mut c = t.client().await;
    t.push([
        reads("sig-1", "toolu_1", "README.md"),
        bad(NO_DISPLAY),
        says("Done."),
    ]);
    t.say(&mut c, &chats[0], "read it").await;
    assert_eq!(t.bodies().len(), 3, "one repeat");
    assert!(!asks_for_notes(&t));
    assert_eq!(seals(&t.last_body()), ["sig-1"], "the reasoning stays");
    for (chat, asks) in [(1, false), (2, true), (0, false)] {
        t.push([says("Hello.")]);
        t.say(&mut c, &chats[chat], "hello").await;
        assert_eq!(asks_for_notes(&t), asks, "chat {chat}");
    }
    t.done();
    drop(c);
    let t = t.restart(&how).await;
    let mut c = t.client().await;
    t.push([says("Hello.")]);
    t.say(&mut c, &chats[1], "hello").await;
    assert!(asks_for_notes(&t), "it is tried again");
    t.done();
}
