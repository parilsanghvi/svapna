//! What Gemini's end words mean (T-C1-12); the blocked and malformed words are P1.3's `errors`.

use serde_json::json;
use svapna_provider::gemini::response::{FINISH_REASONS, FinishClass, finish_class, finish_kind};
use svapna_provider::{Event, FinishKind};

use crate::p13::{H, chunk, last, sse};

#[tokio::test(start_paused = true)]
async fn t12_the_word_is_kept_and_its_kind_told() {
    let text = || json!({ "text": "x" });
    let call = || json!({ "functionCall": { "name": "read_file", "args": {} } });
    let rows = [
        ("STOP", vec![text()], FinishKind::Answered),
        ("STOP", vec![], FinishKind::Answered),
        ("STOP", vec![call()], FinishKind::ToolCalls),
        ("STOP", vec![text(), call()], FinishKind::ToolCalls),
        ("STOP", vec![call(), text()], FinishKind::ToolCalls),
        ("MAX_TOKENS", vec![text()], FinishKind::CutOff),
        ("MAX_TOKENS", vec![call()], FinishKind::CutOff),
        ("OTHER", vec![text()], FinishKind::Other),
        ("CONTINUATION", vec![text()], FinishKind::Other),
        ("FINISH_REASON_UNSPECIFIED", vec![text()], FinishKind::Other),
        ("SOMETHING_NEW", vec![call()], FinishKind::Other),
        ("stop", vec![text()], FinishKind::Other),
        ("end_turn", vec![text()], FinishKind::Other),
    ];
    for (word, parts, kind) in rows {
        for is_apart in [false, true] {
            let answer = if is_apart {
                vec![
                    chunk(&json!(parts), None, None),
                    chunk(&json!([]), Some(word), None),
                ]
            } else {
                vec![chunk(&json!(parts), Some(word), None)]
            };
            let h = H::new(vec![sse(&answer)]);
            let (events, _) = h.run_simple().await;
            assert_eq!(
                last(&events),
                &Event::Finished {
                    reason: word.to_owned(),
                    kind
                },
                "{word} {parts:?}"
            );
        }
    }
}

#[test]
fn t12_only_two_words_mean_more_than_other() {
    for (word, class) in FINISH_REASONS {
        if finish_class(word) != FinishClass::Finished {
            continue;
        }
        assert_eq!(*class, FinishClass::Finished);
        let is_plain = matches!(*word, "STOP" | "MAX_TOKENS");
        assert_eq!(
            finish_kind(word, false) == FinishKind::Other,
            !is_plain,
            "{word}"
        );
        assert_eq!(
            finish_kind(word, true) == FinishKind::Other,
            !is_plain,
            "{word}"
        );
    }
}

#[test]
fn t12_a_kinds_name_is_the_same_everywhere() {
    for (kind, name) in [
        (FinishKind::Answered, "answered"),
        (FinishKind::ToolCalls, "toolCalls"),
        (FinishKind::CutOff, "cutOff"),
        (FinishKind::Other, "other"),
    ] {
        assert_eq!(kind.as_str(), name);
        assert_eq!(serde_json::to_value(kind).expect("json"), json!(name));
    }
}
