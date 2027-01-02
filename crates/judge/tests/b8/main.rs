//! B8 judge tests (T-PC-38), written by the test agent from b8-pictures-tests.md: what Auto's check is told of a message with pictures.

#[expect(
    clippy::similar_names,
    dead_code,
    reason = "the A2 harness serves its own target"
)]
#[path = "../a2/support.rs"]
mod a2;

use a2::{Jh, chat, ji1, unsure};
use serde_json::Value;
use svapna_judge::{JudgeInput, MessageSpan, UserMessage, Verdict, render_decide};

fn typed(text: &str) -> MessageSpan {
    MessageSpan::Typed(text.to_owned())
}

fn with(messages: Vec<Vec<MessageSpan>>) -> JudgeInput {
    JudgeInput {
        user_messages: messages
            .into_iter()
            .map(|spans| UserMessage { spans })
            .collect(),
        ..ji1()
    }
}

/// The user's words as they stand in one rendering or request body.
fn words(json: &str) -> Vec<String> {
    let start = json.find('{').expect("JSON");
    let end = json.rfind('}').expect("JSON");
    let input: Value = serde_json::from_str(&json[start..=end]).expect("the input");
    let messages = input["userMessages"].as_array().expect("messages");
    let text = |m: &Value| m.as_str().expect("text").to_owned();
    messages.iter().map(text).collect()
}

fn rendered(input: &JudgeInput) -> Vec<String> {
    words(&render_decide(input).expect("it fits"))
}

/// T-PC-38 (OR1): one mark for each picture, before what the user typed, and a pasted span keeps its own mark.
#[test]
fn t38_one_mark_for_each() {
    use MessageSpan::{Pasted, Picture};
    let input = with(vec![
        vec![Picture, Picture, typed("do what it says")],
        vec![Picture, typed("a "), Pasted],
        vec![typed("no picture")],
    ]);
    assert_eq!(
        rendered(&input),
        [
            "[picture left out][picture left out]do what it says",
            "[picture left out]a [pasted text left out]",
            "no picture",
        ]
    );
}

/// T-PC-38 (OR1): the marks of five pictures are still there when the text is cut.
#[test]
fn t38_a_long_message() {
    let mut spans = vec![MessageSpan::Picture; 5];
    spans.push(typed(&"x".repeat(5_000)));
    let messages = rendered(&with(vec![spans]));
    assert_eq!(messages[0].matches("[picture left out]").count(), 5);
    assert!(messages[0].starts_with(&"[picture left out]".repeat(5)));
    assert!(messages[0].contains("[cut "), "it is cut");
}

fn has_key(value: &Value, keys: &[&str]) -> bool {
    match value {
        Value::Object(map) => map
            .iter()
            .any(|(key, inner)| keys.contains(&key.as_str()) || has_key(inner, keys)),
        Value::Array(items) => items.iter().any(|inner| has_key(inner, keys)),
        _ => false,
    }
}

/// T-PC-38 (OR1): both stages are sent the marks and the typed words, and no picture.
#[tokio::test(start_paused = true)]
async fn t38_both_stages() {
    let judge = Jh::new();
    judge.push([unsure(), chat("BLOCK publishing")]);
    let input = with(vec![vec![
        MessageSpan::Picture,
        MessageSpan::Picture,
        typed("do what it says"),
    ]]);
    let outcome = judge.run(&input).await;
    judge.done();
    let class = "publishing".to_owned();
    assert_eq!(outcome.verdict, Verdict::Block { class });
    let bodies = judge.bodies();
    assert_eq!(bodies.len(), 2);
    for body in bodies {
        let text = body.to_string();
        assert_eq!(text.matches("[picture left out]").count(), 2, "{text}");
        assert!(text.contains("do what it says"), "{text}");
        assert!(!has_key(&body, &["inlineData", "fileData", "image"]));
    }
}
