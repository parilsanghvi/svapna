//! The review card on the wire (O6 P1 to P5, P7, D1, D4): T-O6-81 for PR2, from o6-review-floor-tests.md; the literal JSON is written from the spec.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use svapna_protocol::{
    ChatEvent, ChatStateChangedParams, InvalidParamsReason, ProjectConfig, ReviewAnswer,
    ReviewAnswerParams, ReviewDetail, ReviewDiffParams, ReviewDiffResult, ReviewLevel, ReviewRow,
    ReviewSectionKind, TaskBringBackResult, method,
};

/// Reads `golden` as a `T` and writes it back the same.
#[track_caller]
fn same<T: DeserializeOwned + Serialize>(golden: &Value) -> T {
    let read: T =
        serde_json::from_value(golden.clone()).unwrap_or_else(|e| panic!("{e}: {golden}"));
    assert_eq!(&serde_json::to_value(&read).expect("json"), golden);
    read
}

/// Every word of a wire enum, read and written.
#[track_caller]
fn words<T: DeserializeOwned + Serialize>(words: &[&str]) {
    for word in words {
        same::<T>(&json!(word));
    }
    for bad in ["", "auto ", "Approve", "other"] {
        assert!(
            serde_json::from_value::<T>(json!(bad)).is_err(),
            "{bad} is none of {words:?}"
        );
    }
}

fn reasons() -> Value {
    json!([
        { "row": "criticalPath", "level": "inspect", "paths": ["src/auth/login.rs"], "omitted": 0 },
        { "row": "copiedPathLeftOut", "level": "approve" },
        { "row": "judge", "level": "approve", "detail": "disputed" },
    ])
}

/// T-O6-81 (P1, D1): `taskFinished` with its review, and without one.
#[test]
fn t81_task_finished() {
    let mut golden = json!({
        "type": "taskFinished", "taskId": "t1", "commit": "c1",
        "by": "agent", "closedAs": "done", "filesChanged": 1, "checks": "noneRan",
        "flags": [], "review": { "level": "inspect", "reasons": reasons() },
    });
    let ChatEvent::TaskFinished { review, .. } = same(&golden) else {
        panic!("a taskFinished");
    };
    assert_eq!(review.expect("a review").level, ReviewLevel::Inspect);
    golden["review"] = json!({ "level": "auto", "reasons": [] });
    same::<ChatEvent>(&golden);
    golden.as_object_mut().expect("an object").remove("review");
    let ChatEvent::TaskFinished { review: None, .. } = same(&golden) else {
        panic!("no review");
    };
}

/// T-O6-81 (P2, K1, K2, D4): `reviewCard` with every field, and with the optional ones absent; its answer.
#[test]
fn t81_the_card() {
    let mut golden = json!({
        "type": "reviewCard", "cardId": "k1", "taskIds": ["t1", "t2"],
        "baseCommit": "b", "headCommit": "h", "mode": "auto", "level": "inspect",
        "reasons": reasons(),
        "tasks": [
            {
                "taskId": "t1", "level": "inspect", "summary": "did it",
                "agentReview": { "level": "approve", "reason": "look" },
            },
            { "taskId": "t2", "level": "auto" },
        ],
        "sections": [
            {
                "id": "criticalPaths", "kind": "criticalPaths", "flagged": true,
                "paths": [{ "path": "src/auth/login.rs", "status": "modified" }], "omitted": 0,
            },
            {
                "id": "rest", "kind": "rest", "flagged": false,
                "paths": [{ "path": "a", "status": "added" }, { "path": "b", "status": "deleted" }],
                "omitted": 3,
            },
        ],
    });
    same::<ChatEvent>(&golden);
    let card = golden.as_object_mut().expect("an object");
    card.remove("baseCommit");
    let ChatEvent::ReviewCard { base_commit, .. } = same(&golden) else {
        panic!("a card");
    };
    assert_eq!(base_commit, None);
    for (answer, word) in [
        (ReviewAnswer::BringBack, "bringBack"),
        (ReviewAnswer::Keep, "keep"),
    ] {
        let golden = json!({ "type": "reviewCardAnswered", "cardId": "k1", "answer": word });
        let ChatEvent::ReviewCardAnswered { answer: read, .. } = same(&golden) else {
            panic!("an answer");
        };
        assert_eq!(read, answer);
        let params = json!({ "chatId": "c", "cardId": "k1", "answer": word });
        assert_eq!(same::<ReviewAnswerParams>(&params).answer, answer);
    }
}

/// T-O6-81 (P3, P5): `review.answer`'s params, and `TaskBringBackResult` with each of its endings.
#[test]
fn t81_the_method() {
    assert_eq!(method::REVIEW_ANSWER, "review.answer");
    same::<ReviewAnswerParams>(&json!({
        "chatId": "c", "cardId": "k1", "answer": "bringBack", "opened": ["criticalPaths", "diff"],
    }));
    for bad in [
        json!({ "chatId": "c", "cardId": "k1" }),
        json!({ "chatId": "c", "cardId": "k1", "answer": "broughtBack" }),
        json!({ "chatId": "c", "cardId": "k1", "answer": "reject" }),
        json!({ "chatId": "c", "answer": "keep" }),
    ] {
        assert!(serde_json::from_value::<ReviewAnswerParams>(bad).is_err());
    }
    for golden in [
        json!({ "taskIds": ["t1"], "broughtBack": true }),
        json!({ "taskIds": ["t1"], "broughtBack": false, "reason": "riskyPath" }),
        json!({ "taskIds": ["t1"], "broughtBack": false, "reviewCardId": "k1" }),
    ] {
        same::<TaskBringBackResult>(&golden);
    }
}

/// T-O6-81 (P4, K4): `review.diff`'s params, and its result with a text, hidden and binary.
#[test]
fn t81_the_diff() {
    assert_eq!(method::REVIEW_DIFF, "review.diff");
    let mut params = json!({ "chatId": "c", "cardId": "k1", "path": "src/a.rs" });
    assert_eq!(same::<ReviewDiffParams>(&params).reveal, None);
    params["reveal"] = json!(true);
    assert_eq!(same::<ReviewDiffParams>(&params).reveal, Some(true));
    for golden in [
        json!({
            "path": "src/a.rs", "status": "modified", "text": "diff --git a/x b/x\n",
            "binary": false, "secret": false, "cut": true,
        }),
        json!({
            "path": ".env", "status": "added", "binary": false, "secret": true, "cut": false,
        }),
        json!({
            "path": "a.png", "status": "deleted", "binary": true, "secret": false, "cut": false,
        }),
    ] {
        same::<ReviewDiffResult>(&golden);
    }
}

/// T-O6-81 (P6, W1): `chat.stateChanged` and `chat.list` with a pending card's two fields; without a card neither is sent.
#[test]
fn t81_the_pending_fields() {
    let mut state = json!({
        "chatId": "c", "state": "idle", "pendingAsk": false, "openTask": false, "lastSeq": 4,
        "pendingReviewId": "k1", "pendingReviewMode": "auto",
    });
    let read: ChatStateChangedParams = serde_json::from_value(state.clone()).expect("a state");
    assert_eq!(read.pending_review_id.as_deref(), Some("k1"));
    let sent = serde_json::to_value(&read).expect("json");
    assert_eq!(sent["pendingReviewId"], "k1");
    assert_eq!(sent["pendingReviewMode"], "auto");
    let o = state.as_object_mut().expect("an object");
    o.remove("pendingReviewId");
    o.remove("pendingReviewMode");
    let read: ChatStateChangedParams = serde_json::from_value(state).expect("a state");
    let sent = serde_json::to_value(&read).expect("json");
    assert!(sent.get("pendingReviewId").is_none(), "{sent}");
    assert!(sent.get("pendingReviewMode").is_none(), "{sent}");
}

/// T-O6-81 (P1, P2, P7, F2, F8): the closed sets of words, and the one `ReviewLevel`, which O1's config uses too.
#[test]
fn t81_words() {
    words::<ReviewLevel>(&["auto", "approve", "inspect"]);
    words::<ReviewAnswer>(&["bringBack", "keep"]);
    words::<ReviewRow>(&[
        "criticalPath",
        "testChange",
        "riskyPath",
        "copiedPathLeftOut",
        "judge",
        "layerNotRun",
        "configHeld",
        "struggle",
        "agent",
        "minimum",
    ]);
    words::<ReviewDetail>(&[
        "agentWrite",
        "outside",
        "disputed",
        "couldNotRun",
        "tests",
        "constraints",
        "changedOutside",
        "unreadable",
        "failedRuns",
        "judgeNotDone",
        "judgeUnsure",
        "thirdBlock",
        "approve",
        "inspect",
    ]);
    words::<ReviewSectionKind>(&[
        "criticalPaths",
        "weakenedTests",
        "testsAndCheckConfig",
        "riskyPaths",
        "changedByChecks",
        "rest",
    ]);
    words::<InvalidParamsReason>(&["sectionsNotOpened", "unknownPath", "unknownCard"]);
    let _: fn(&ProjectConfig) -> ReviewLevel = |c| c.review_minimum;
}
