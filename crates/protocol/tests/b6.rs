//! The Usage page's methods and what the daily limits added to older messages, on the wire (T-USE-59 to 62); the literal JSON is written from usage-and-limits.md.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use svapna_protocol::{
    ChatEvent, CompletionCause, DreamNotDone, DreamNowResult, DreamStatus, JudgeCause, PromptStop,
    StopReason, UsageGetParams, UsageGetResult, UsageSetLimitsParams, UsageSetLimitsResult,
    UsageTotalsParams, method,
};

/// Reads `golden` as a `T` and writes it back the same.
#[track_caller]
fn same<T: DeserializeOwned + Serialize>(golden: &Value) -> T {
    let read: T =
        serde_json::from_value(golden.clone()).unwrap_or_else(|e| panic!("{e}: {golden}"));
    assert_eq!(&serde_json::to_value(&read).expect("json"), golden);
    read
}

#[track_caller]
fn refused<T: DeserializeOwned + std::fmt::Debug>(odd: &Value) {
    let read = serde_json::from_value::<T>(odd.clone());
    assert!(read.is_err(), "{odd}: {read:?}");
}

#[test]
fn use59_usage_get() {
    assert_eq!(method::USAGE_GET, "usage.get");
    same::<UsageGetParams>(&json!({}));
    refused::<UsageGetParams>(&json!({ "day": "2027-01-05" }));
    let role = json!({
        "role": "wake", "calls": 2, "inputTokens": 10, "cachedInputTokens": 4,
        "outputTokens": 3, "unknownCalls": 1,
    });
    let mut written = role.clone();
    written["cacheWriteTokens"] = json!(0);
    let whole = json!({
        "provider": "claude", "hasKey": true, "room": "reached",
        "limits": { "calls": 2, "tokens": 9, "damaged": [] },
        "used": { "calls": 2, "tokens": 13 }, "notRecorded": 1,
        "periods": { "today": [role], "yesterday": [], "week": [written], "allTime": [role] },
    });
    let unreadable = json!({
        "provider": "gemini", "hasKey": false, "room": "unreadable",
        "limits": { "damaged": ["calls", "tokens"] },
    });
    for config in ["ok", "unreadable", "limitsNotATable"] {
        let page = json!({
            "day": "2027-01-05", "since": "2026-12-27", "config": config,
            "providers": [unreadable, whole],
        });
        same::<UsageGetResult>(&page);
    }
    same::<UsageGetResult>(&json!({ "day": "2027-01-05", "config": "ok", "providers": [] }));
}

#[test]
fn use60_usage_set_limits() {
    assert_eq!(method::USAGE_SET_LIMITS, "usage.setLimits");
    same::<UsageSetLimitsParams>(&json!({ "changes": [
        { "provider": "gemini", "unit": "calls", "value": 1_000_000 },
        { "provider": "claude", "unit": "tokens", "value": null },
    ] }));
    same::<UsageSetLimitsResult>(&json!({}));
    let change = |provider: &str, unit: &str, value: Value| json!({ "changes": [{ "provider": provider, "unit": unit, "value": value }] });
    for odd in [
        change("openai", "calls", json!(5)),
        change("gemini", "call", json!(5)),
        change("gemini", "calls", json!(-1)),
        change("gemini", "calls", json!(1.5)),
        change("gemini", "calls", json!("5")),
        json!({ "changes": [], "force": true }),
        json!({}),
    ] {
        refused::<UsageSetLimitsParams>(&odd);
    }
}

#[test]
fn use61_usage_totals() {
    let mut gemini = json!({
        "provider": "gemini", "calls": 1, "inputTokens": 10, "cachedInputTokens": 0,
        "cacheWriteTokens": 0, "outputTokens": 5, "limits": { "calls": 5, "damaged": [] },
        "used": { "calls": 2, "tokens": 15 }, "room": "open",
    });
    same::<UsageTotalsParams>(&json!({ "day": "2027-01-05", "providers": [gemini] }));
    let gone = gemini.as_object_mut().expect("an object");
    gone.remove("used");
    gone.insert("room".to_owned(), json!("unreadable"));
    same::<UsageTotalsParams>(&json!({ "day": "2027-01-05", "providers": [gemini] }));
}

/// T-USE-62: the two reasons in everything that can name them, and nothing new where there is no limit.
#[test]
fn use62_the_two_reasons() {
    let stopped = |limit: Value, kind: &str| json!({ "type": "error", "kind": kind, "message": "m", "limit": limit });
    for (kind, stop, judge, end) in [
        (
            "dailyLimit",
            StopReason::DailyLimit,
            JudgeCause::DailyLimit,
            CompletionCause::DailyLimit,
        ),
        (
            "limitUnreadable",
            StopReason::LimitUnreadable,
            JudgeCause::LimitUnreadable,
            CompletionCause::LimitUnreadable,
        ),
    ] {
        assert_eq!(same::<StopReason>(&json!(kind)), stop);
        assert_eq!(same::<JudgeCause>(&json!(kind)), judge);
        assert!(judge.is_outage(), "handled as in Ask");
        assert_eq!(same::<CompletionCause>(&json!(kind)), end);
        same::<PromptStop>(
            &json!({ "kind": "judgeUnavailable", "cause": kind, "limit": "claude" }),
        );
        for limit in [
            json!({ "provider": "gemini" }),
            json!({ "provider": "claude", "unit": "tokens", "amount": 9 }),
        ] {
            same::<ChatEvent>(&stopped(limit, kind));
        }
    }
    same::<PromptStop>(&json!({ "kind": "judgeUnavailable", "cause": "quotaExhausted" }));
    same::<ChatEvent>(&json!({ "type": "error", "kind": "transient", "message": "m" }));
}

/// T-USE-62: what dreams say of a limit.
#[test]
fn use62_dreams() {
    let size = json!({ "needed": 34_000, "share": 20_000 });
    for why in ["dailyLimit", "limitUnreadable", "limitTooSmall"] {
        same::<DreamNowResult>(&json!({ "started": false, "why": why, "provider": "gemini" }));
        same::<DreamNotDone>(&json!({ "why": why, "provider": "claude" }));
    }
    same::<DreamNotDone>(&json!({ "why": "dailyShare", "provider": "gemini" }));
    same::<DreamNowResult>(
        &json!({ "started": false, "why": "limitTooSmall", "provider": "gemini", "size": size }),
    );
    same::<DreamNotDone>(&json!({ "why": "limitTooSmall", "provider": "gemini", "size": size }));
    same::<DreamNowResult>(&json!({ "started": true }));
    refused::<DreamNowResult>(&json!({ "started": false, "why": "dailyShare" }));
    let waits = json!({ "state": "waiting", "why": "dailyLimit", "provider": "claude", "tokens": 0, "cap": 150_000 });
    same::<DreamStatus>(&waits);
}
