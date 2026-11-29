//! The key in the provider: P1.3-A10 and K2 to K4, N2, V14, V17, V30
//! (T-P1.3-61, 62, 64 to 67, 130; the daemon side is in the daemon's
//! P1.3 tests).

use std::fmt::Write as _;

use serde_json::json;
use svapna_protocol::Secret;
use svapna_provider::keychain::{KeyRejection, MAX_KEY_BYTES, validate_key};
use svapna_provider::{
    AuthCause, Event, FakeExchange, GeminiOptions, KeyStore as _, ProviderError,
};

use super::support::{Capture, H, MODEL, entry, last, leak, raw, respond, sse};

/// T-P1.3-67: no key stored: `keyMissing`, nothing sent, no usage (A10,
/// K4, V6).
#[tokio::test(start_paused = true)]
async fn t67_no_key() {
    let mut options = GeminiOptions::default();
    options.input_tpm.insert(MODEL.to_owned(), 1);
    let h = H::build(vec![respond("synthetic-text-answer")], options, false, 0.5);
    let start = tokio::time::Instant::now();
    let (events, u) = h.run_simple().await;
    assert_eq!(
        events,
        vec![Event::Error(ProviderError::AuthFailed {
            cause: AuthCause::KeyMissing
        })]
    );
    assert_eq!(start.elapsed(), std::time::Duration::ZERO);
    assert!(h.requests().is_empty(), "a request without a key");
    assert_eq!(u.attempts, 0);
    // An empty stored value counts as no key.
    h.keys
        .set(&entry(), &Secret::new(String::new()))
        .expect("set");
    let (events, _) = h.run_simple().await;
    assert!(matches!(
        last(&events),
        Event::Error(ProviderError::AuthFailed {
            cause: AuthCause::KeyMissing
        })
    ));
}

/// T-P1.3-61 and 62: the key is read for each call (K3).
#[tokio::test(start_paused = true)]
async fn t61_t62_key_per_call() {
    let h = H::new(vec![
        respond("synthetic-text-answer"),
        respond("synthetic-text-answer"),
        respond("synthetic-text-answer"),
    ]);
    let _ = h.run_simple().await;
    let second = super::support::canary_key();
    h.keys
        .set(&entry(), &Secret::new(second.clone()))
        .expect("set");
    let _ = h.run_simple().await;
    let r = h.requests();
    assert_eq!(r[0].api_key.expose(), h.key);
    assert_eq!(r[1].api_key.expose(), second);
    h.keys.delete(&entry()).expect("delete");
    let (events, _) = h.run_simple().await;
    assert!(matches!(
        last(&events),
        Event::Error(ProviderError::AuthFailed {
            cause: AuthCause::KeyMissing
        })
    ));
    assert_eq!(h.requests().len(), 2);
}

/// T-P1.3-64 and 65: the key check `provider.setKey` and `svapna-set-key`
/// share (K2, V17).
#[test]
fn t64_t65_validate_key() {
    for (raw_key, want) in [
        ("  abc\r\n", Ok("abc")),
        ("\u{a0}\u{3000}abc\u{3000}", Ok("abc")),
        ("ab cd", Ok("ab cd")),
        ("", Err(KeyRejection::Empty)),
        (" \t\r\n", Err(KeyRejection::Empty)),
        ("\u{a0}\u{3000}", Err(KeyRejection::Empty)),
        ("ab\u{e9}", Err(KeyRejection::NotPrintableAscii)),
        ("a\u{0}b", Err(KeyRejection::NotPrintableAscii)),
        ("a\nb", Err(KeyRejection::NotPrintableAscii)),
        ("a\tb", Err(KeyRejection::NotPrintableAscii)),
    ] {
        let got = validate_key(raw_key).map(|s| s.expose().to_owned());
        assert_eq!(got.as_deref().map_err(|e| *e), want, "{raw_key:?}");
    }
    assert_eq!(MAX_KEY_BYTES, 512);
    assert!(validate_key(&"k".repeat(512)).is_ok());
    assert_eq!(
        validate_key(&"k".repeat(513)).map(|_| ()),
        Err(KeyRejection::TooLong)
    );
    for r in [
        KeyRejection::Empty,
        KeyRejection::NotPrintableAscii,
        KeyRejection::TooLong,
    ] {
        assert!(!r.to_string().is_empty(), "{r:?} has no text");
    }
}

/// T-P1.3-66: errors and secrets never print the key (K3, N2).
#[tokio::test(start_paused = true)]
async fn t66_formatting() {
    let key = super::support::canary_key();
    let secret = Secret::new(key.clone());
    for text in [
        format!("{secret:?}"),
        format!("{secret}"),
        format!("{secret:#?}"),
    ] {
        assert!(leak(&text, &key).is_none(), "{text}");
    }
    let errors = vec![
        ProviderError::RateLimited {
            retry_after_seconds: Some(1.0),
        },
        ProviderError::QuotaExhausted,
        ProviderError::Transient,
        ProviderError::InvalidRequest {
            message: "m".to_owned(),
        },
        ProviderError::AuthFailed {
            cause: AuthCause::KeyRejected,
        },
        ProviderError::AuthFailed {
            cause: AuthCause::KeyMissing,
        },
        ProviderError::Blocked {
            reason: "SAFETY".to_owned(),
        },
        ProviderError::MalformedToolCall,
        ProviderError::ModelNotFound,
    ];
    for e in errors {
        assert!(!e.to_string().is_empty(), "{e:?} has no text");
    }
    let h = H::new(vec![]);
    let provider_debug = format!("{:?}", h.provider);
    assert!(leak(&provider_debug, &h.key).is_none(), "{provider_debug}");
}

/// T-P1.3-130 (provider part): no key in any event, error text or log line
/// across the error paths.
#[tokio::test(start_paused = true)]
async fn t130_no_key_anywhere() {
    let capture = Capture::install();
    let script: Vec<FakeExchange> = vec![
        respond("synthetic-text-answer"),
        respond("synthetic-401"),
        respond("synthetic-400-api-key-invalid"),
        respond("synthetic-429-per-minute"),
        respond("synthetic-429-per-day"),
        respond("synthetic-in-stream-error"),
        respond("synthetic-stream-cut"),
        respond("synthetic-503"),
        FakeExchange::ConnectError,
        respond("synthetic-503"),
        respond("synthetic-503"),
    ];
    let h = H::new(script);
    // Messages that echo the key, as an adversarial Gemini might.
    let echo = raw(
        400,
        &[
            &json!({ "error": { "code": 400, "message": format!("bad key {}", h.key) } })
                .to_string(),
        ],
    );
    let in_stream_echo =
        sse(&[json!({ "error": { "code": 400, "message": format!("key {}", h.key) } })]);
    h.fake.push(echo);
    h.fake.push(in_stream_echo);
    let mut all = String::new();
    for _ in 0..9 {
        let (events, usage) = h.run_simple().await;
        all.push_str(&serde_json::to_string(&events).expect("json"));
        let _ = write!(all, "{events:?}{usage:?}");
        for e in &events {
            if let Event::Error(err) = e {
                all.push_str(&err.to_string());
            }
        }
    }
    all.push_str(&capture.text());
    if let Some(form) = leak(&all, &h.key) {
        panic!("the key leaked (as {} chars)", form.len());
    }
}
