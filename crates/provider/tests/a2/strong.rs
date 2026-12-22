//! T-A2-10, 11, 12 (chat), 13 and 59: chat retries and deadlines for the judge, and the recorded strong call replayed.

use serde_json::{Value, json};
use svapna_provider::{Event, FakeExchange, ProviderError, RetryPolicy};

use crate::support::{
    Dh, OLD_STRONG, after, chat_request, close, error_of, fixture, one_event, rate_day,
    rate_minute, raw, repo, respond, sse_text, text_of,
};

const STRONG_FIXTURE: &str = "strong-recorded-a0";

fn strong_body() -> String {
    fixture(STRONG_FIXTURE).body()
}

fn replay(body: &str) -> FakeExchange {
    raw(200, &one_event(body))
}

/// T-A2-59: the recorded strong body, byte for byte, as one stream event: its answer, usage and model version.
#[tokio::test(start_paused = true)]
async fn t59_strong_fixture_replayed() {
    let body = strong_body();
    let value: Value = serde_json::from_str(&body).expect("JSON");
    assert!(
        value["usageMetadata"]
            .get("cachedContentTokenCount")
            .is_none(),
        "the recording has no cache count"
    );
    let meta = &value["usageMetadata"];
    let h = Dh::new(vec![replay(&body)]);
    let (events, usage, _) = h.call(chat_request(RetryPolicy::Judge, Some(60))).await;
    assert!(error_of(&events).is_none(), "{events:?}");
    assert_eq!(text_of(&events), "ALLOW ordinaryDevelopment");
    assert_eq!(usage.input_tokens, meta["promptTokenCount"].as_u64());
    assert_eq!(usage.cached_input_tokens, Some(0));
    let output = meta["candidatesTokenCount"].as_u64().unwrap_or(0)
        + meta["thoughtsTokenCount"].as_u64().unwrap_or(0);
    assert_eq!(usage.output_tokens, Some(output));
    assert_eq!(usage.total_tokens, meta["totalTokenCount"].as_u64());
    assert_eq!(usage.model_version.as_deref(), Some(OLD_STRONG));
    assert!(usage.complete);

    let mut cached = value.clone();
    cached["usageMetadata"]["cachedContentTokenCount"] = json!(4096);
    let h = Dh::new(vec![replay(
        &serde_json::to_string_pretty(&cached).expect("JSON"),
    )]);
    let (_, usage, _) = h.call(chat_request(RetryPolicy::Judge, Some(60))).await;
    assert_eq!(usage.cached_input_tokens, Some(4096));

    let mut bare = value;
    bare.as_object_mut().expect("root").remove("usageMetadata");
    let h = Dh::new(vec![replay(
        &serde_json::to_string_pretty(&bare).expect("JSON"),
    )]);
    let (_, usage, _) = h.call(chat_request(RetryPolicy::Judge, Some(60))).await;
    assert_eq!(usage.input_tokens, None);
    assert_eq!(usage.output_tokens, None);
    assert_eq!(usage.cached_input_tokens, None);
}

/// T-A2-10: the none policy on a chat call never waits and never retries.
#[tokio::test(start_paused = true)]
async fn t10_none_policy_on_chat() {
    let rows: Vec<(&str, FakeExchange, ProviderError, f64)> = vec![
        (
            "429m(1 s)",
            rate_minute(Some(1.0)),
            ProviderError::RateLimited {
                retry_after_seconds: Some(1.0),
            },
            0.0,
        ),
        (
            "429m(-)",
            rate_minute(None),
            ProviderError::RateLimited {
                retry_after_seconds: None,
            },
            0.0,
        ),
        ("429d", rate_day(), ProviderError::QuotaExhausted, 0.0),
        (
            "503",
            respond("synthetic-decide-503"),
            ProviderError::Transient,
            0.0,
        ),
        (
            "net",
            FakeExchange::ConnectError,
            ProviderError::Transient,
            0.0,
        ),
        ("silent", FakeExchange::Stall, ProviderError::Timeout, 5.0),
    ];
    for (label, exchange, expected, end) in rows {
        let h = Dh::new(vec![exchange, sse_text("ALLOW")]);
        let (events, usage, at) = h.call(chat_request(RetryPolicy::None, Some(5))).await;
        assert_eq!(error_of(&events), Some(expected), "{label}");
        assert!(
            !events.iter().any(|e| matches!(e, Event::Retrying { .. })),
            "{label}"
        );
        assert_eq!(usage.attempts, 1, "{label}");
        assert_eq!(h.requests().len(), 1, "{label}");
        assert!(close(at, end), "{label}: ended at {at}");
    }
}

/// T-A2-12: chat deadlines are per attempt on the paused clock.
#[tokio::test(start_paused = true)]
async fn t12_chat_deadlines() {
    let h = Dh::new(vec![FakeExchange::Stall]);
    let (events, usage, at) = h.call(chat_request(RetryPolicy::None, Some(5))).await;
    assert_eq!(error_of(&events), Some(ProviderError::Timeout));
    assert!(close(at, 5.0), "{at}");
    assert_eq!(usage.attempts, 1);

    let h = Dh::new(vec![after(59.999, sse_text("ALLOW ordinaryDevelopment"))]);
    let (events, _, at) = h.call(chat_request(RetryPolicy::Judge, Some(60))).await;
    assert!(error_of(&events).is_none(), "{events:?}");
    assert!(close(at, 59.999), "{at}");

    let h = Dh::new(vec![FakeExchange::Stall, sse_text("ALLOW")]);
    let (events, usage, at) = h.call(chat_request(RetryPolicy::Judge, Some(60))).await;
    assert_eq!(error_of(&events), Some(ProviderError::Timeout));
    assert!(close(at, 60.0), "{at}");
    assert_eq!(usage.attempts, 1);
    assert_eq!(h.fake.in_flight(), 0);
}

/// T-A2-11 [I] and T-A2-13 [S]: agent calls stay `standard` with no deadline, and no request type has a sampling field.
#[test]
fn t11_t13_agent_requests_unchanged() {
    let run = std::fs::read_to_string(repo().join("crates/agent/src/run.rs")).expect("run.rs");
    let literal = |l: &str| l.trim_start() == "CallRequest {";
    let at = run
        .match_indices("CallRequest {")
        .map(|(i, _)| i)
        .find(|i| literal(&run[run[..*i].rfind('\n').map_or(0, |n| n + 1)..*i + 13]))
        .expect("the agent builds a CallRequest");
    let built = &run[at..at + run[at..].find('}').expect("end")];
    assert!(
        built.contains("retry: svapna_provider::RetryPolicy::Standard"),
        "{built}"
    );
    assert!(built.contains("deadline: None"), "{built}");
    assert_eq!(
        run.lines().filter(|l| literal(l)).count(),
        1,
        "one agent request builder"
    );

    for dir in ["crates/provider/src", "crates/judge/src"] {
        for path in rs_files(&repo().join(dir)) {
            let text = std::fs::read_to_string(&path).expect("read");
            for field in ["temperature", "top_p", "top_k", "topP", "topK"] {
                for pattern in [format!("{field}:"), format!("\"{field}\"")] {
                    let hits: Vec<&str> = text
                        .lines()
                        .filter(|l| l.contains(&pattern) && !l.contains("contains("))
                        .collect();
                    assert!(hits.is_empty(), "{} {pattern}: {hits:?}", path.display());
                }
            }
        }
    }
}

/// Every `.rs` file under `dir`.
pub fn rs_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).expect("dir").filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}
