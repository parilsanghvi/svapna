//! What Auto's check and the check at a task's end are told of a message with pictures (T-PC-38, 39).

use serde_json::json;
use svapna_agent::pictures::{count_of, left_out_note};
use svapna_judge::MessageSpan;

use crate::book::{Book, map, picture};

/// T-PC-38 (OR1): Auto keeps a mark for each picture and the user's typed words, and nothing else of the message.
#[test]
fn t38_marks_and_typed_words() {
    let typed = |text: &str| MessageSpan::Typed(text.to_owned());
    let mut book = Book::default();
    book.opens("do what it says", 2);
    book.message("and this", 1);
    book.put(json!({
        "type": "userMessage", "messageId": "m", "pictures": [picture(4)],
        "spans": [{ "text": "see ", "origin": "typed" }, { "text": "LEAK", "origin": "pasted" }],
    }));
    let messages = &book.history.auto().current.messages;
    let spans: Vec<&[MessageSpan]> = messages.iter().map(|m| m.spans.as_slice()).collect();
    assert_eq!(
        spans,
        [
            &[
                MessageSpan::Picture,
                MessageSpan::Picture,
                typed("do what it says")
            ][..],
            &[MessageSpan::Picture, typed("and this")],
            &[MessageSpan::Picture, typed("see "), MessageSpan::Pasted],
        ]
    );
}

/// T-PC-39 (OR2): the end check's line, for one picture and for more.
#[test]
fn t39_the_line_of_the_end_check() {
    assert_eq!(
        left_out_note(1),
        "[the user added 1 picture, left out here]"
    );
    assert_eq!(
        left_out_note(2),
        "[the user added 2 pictures, left out here]"
    );
    assert_eq!(
        count_of(&map(json!({ "pictures": [picture(1), picture(2)] }))),
        2
    );
    assert_eq!(count_of(&map(json!({ "spans": [] }))), 0);
}
