//! The argument check of `finish_task` (3a, O6 I3, P1.4 V1): T-O0P-11 and 12.

use serde_json::{Value, json};
use svapna_agent::tools::finish_task::{AskedReview, FinishTaskArgs, ReviewArgs};
use svapna_agent::tools::validate;

/// The check of a call whose arguments are `args`.
fn check(args: &Value) -> Result<(), String> {
    validate("finish_task", args.as_object().expect("an object"))
}

fn with(review: &Value) -> Value {
    json!({ "summary": "Did it.", "review": review })
}

/// One character of each UTF-8 length.
const CHARS: [&str; 3] = ["\u{e9}", "\u{20ac}", "\u{1f9ea}"];

/// T-O0P-11 (3a, I3): what passes, and how it reads.
#[test]
fn t11_passes() {
    for args in [json!({ "summary": "Did it." }), with(&Value::Null)] {
        assert_eq!(check(&args), Ok(()), "{args}");
        let read: FinishTaskArgs = serde_json::from_value(args).expect("reads");
        assert_eq!(read.review, None);
    }
    let mut reasons = vec![
        "x".to_owned(),
        "It could lose data.".to_owned(),
        "  spaced out \n".to_owned(),
        "x".repeat(500),
    ];
    reasons.extend(CHARS.map(|c| c.repeat(500)));
    for (level, want) in [
        ("approve", AskedReview::Approve),
        ("inspect", AskedReview::Inspect),
    ] {
        for reason in &reasons {
            let args = with(&json!({ "level": level, "reason": reason }));
            assert_eq!(check(&args), Ok(()), "{level} {reason:?}");
            let read: FinishTaskArgs = serde_json::from_value(args).expect("reads");
            assert_eq!(
                read.review,
                Some(ReviewArgs {
                    level: want,
                    reason: reason.clone()
                })
            );
        }
    }
}

/// T-O0P-12 (3a, I3, V1): what is refused, each error naming the place.
#[test]
fn t12_refused() {
    let ok = "It could lose data.";
    let mut rows: Vec<(Value, &str)> = vec![
        (json!({ "reason": ok }), "level"),
        (json!({ "level": "approve" }), "reason"),
        (json!({}), "level"),
        (
            json!({ "level": "approve", "reason": ok, "why": "x" }),
            "why",
        ),
        (json!("approve"), "at /review:"),
        (json!(["approve", ok]), "at /review:"),
        (json!(1), "at /review:"),
        (json!(false), "at /review:"),
    ];
    for level in [
        json!("auto"),
        json!("Approve"),
        json!(""),
        Value::Null,
        json!(1),
    ] {
        rows.push((json!({ "level": level, "reason": ok }), "at /review/level:"));
    }
    let mut reasons = vec![
        Value::Null,
        json!(""),
        json!(7),
        json!(" "),
        json!(" \t\r\n  \n"),
        json!("\u{a0}\u{3000}"),
        json!(format!("{}x", " ".repeat(500))),
        json!("x".repeat(501)),
    ];
    reasons.extend(CHARS.map(|c| json!(c.repeat(501))));
    for reason in reasons {
        rows.push((
            json!({ "level": "inspect", "reason": reason }),
            "at /review/reason:",
        ));
    }
    for (review, place) in rows {
        let error = check(&with(&review)).expect_err(&review.to_string());
        assert!(
            error.starts_with("invalid arguments for finish_task: ") && error.contains(place),
            "{review}: {error}"
        );
    }
    let beside = json!({ "summary": "Did it.", "level": "approve" });
    assert!(check(&beside).expect_err("unknown key").contains("level"));
    let review = json!({ "level": "approve", "reason": ok });
    for args in [
        json!({ "review": review }),
        json!({ "summary": "", "review": review }),
    ] {
        assert!(check(&args).expect_err("summary").contains("summary"));
    }
}

/// T-O0P-12 (3a, V2): the whole text the model gets for a blank reason, which no schema error covers.
#[test]
fn t12_blank_reason_text() {
    let error = check(&with(&json!({ "level": "approve", "reason": "  \n" })));
    assert_eq!(
        error.expect_err("blank"),
        "invalid arguments for finish_task: at /review/reason: the reason is only whitespace"
    );
}
