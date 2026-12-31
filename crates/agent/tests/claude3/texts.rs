//! T-C3-41: every text names the provider that was called, and Gemini's words are the ones of before.

use svapna_agent::copy::{
    declined, malformed_tool_call, not_run_stopped, onboarding_provider_copy, picked_unknown,
    provider_copy, provider_reason,
};
use svapna_protocol::{ProviderId, StopReason};
use svapna_provider::{AuthCause, CreditCause, ProviderError, TooLargeLimit};

use crate::cl::{self, OPUS, SONNET, says};
use crate::rig::{HELIUM, Rig, lines};

/// Every error a run can stop on, with what the user reads when Gemini or Claude was called; `{}` is the provider's name.
fn stops() -> Vec<(ProviderError, &'static str)> {
    let auth = |cause| ProviderError::AuthFailed { cause };
    vec![
        (
            ProviderError::RateLimited {
                retry_after_seconds: None,
            },
            "{} is rate-limiting this key. Finished steps are kept. Wait a minute, then press Try again or send a message.",
        ),
        (
            auth(AuthCause::KeyMissing),
            "The {} key is missing or was rejected. Set it again.",
        ),
        (
            auth(AuthCause::KeyRejected),
            "The {} key is missing or was rejected. Set it again.",
        ),
        (
            ProviderError::Blocked {
                reason: "SAFETY".to_owned(),
            },
            "{} blocked this response (SAFETY).",
        ),
        (
            ProviderError::InvalidRequest {
                message: "bad schema".to_owned(),
            },
            "{} rejected the request: bad schema.",
        ),
        (
            ProviderError::Transient,
            "{} had a problem or the connection dropped. Finished steps are kept. Press Try again, or send a message.",
        ),
        (
            ProviderError::ChatTooLong,
            "This chat is too long to continue. Start a new chat.",
        ),
    ]
}

#[test]
fn t41_each_stop_names_the_provider_that_was_called() {
    for (model, name) in [(HELIUM, "Gemini"), (SONNET, "Claude"), (OPUS, "Claude")] {
        for (error, text) in stops() {
            assert_eq!(provider_copy(&error, model), text.replace("{}", name));
        }
        assert_eq!(
            provider_copy(&ProviderError::ModelNotFound, model),
            format!("{name} doesn't know the model {model}. Check models.wake in your config.")
        );
        assert_eq!(
            picked_unknown(model),
            format!("{name} doesn't know the model {model}. Pick another model.")
        );
    }
    let quota = provider_copy(&ProviderError::QuotaExhausted, HELIUM);
    assert_eq!(
        quota,
        "Gemini's quota for this key is used up. A per-day limit resets at midnight Pacific time; try again later."
    );
    let too_large = ProviderError::RequestTooLarge {
        limit: TooLargeLimit::AccountTokensPerMinute,
        input_tokens: 20,
        max: 10,
    };
    assert_eq!(
        provider_copy(&too_large, HELIUM),
        "This request is too big for your account's per-minute token limit (20 tokens over 10). Start a new chat or ask about a smaller part."
    );
}

#[test]
fn t41_claudes_quota_texts_name_no_time() {
    for (cause, want) in [
        (
            CreditCause::SpendLimit,
            "Your spend limit on the Claude Console is reached.",
        ),
        (
            CreditCause::Balance,
            "The Claude Console has no credit left.",
        ),
    ] {
        let error = ProviderError::CreditExhausted { cause };
        assert_eq!(provider_reason(&error), StopReason::QuotaExhausted);
        for text in [
            provider_copy(&error, SONNET),
            onboarding_provider_copy(&error, SONNET),
        ] {
            assert_eq!(text, want);
        }
    }
}

#[test]
fn t41_the_calls_a_stop_left_and_the_setup_run() {
    for (provider, model) in [(ProviderId::Gemini, HELIUM), (ProviderId::Claude, SONNET)] {
        let name = provider.name();
        let other = if name == "Claude" { "Gemini" } else { "Claude" };
        assert_eq!(
            not_run_stopped(StopReason::RateLimited, provider),
            format!("not run: the task stopped because {name} is rate-limiting this key")
        );
        assert!(malformed_tool_call(provider).contains(&format!("{name} could not read")));
        for (error, _) in stops() {
            let said = [
                onboarding_provider_copy(&error, model),
                not_run_stopped(provider_reason(&error), provider),
            ];
            for text in said {
                assert!(!text.contains(other), "{text}");
            }
        }
    }
}

#[test]
fn t41_a_declined_request_offers_what_fits() {
    let ways = [
        (false, true, "switch to another model and press Continue."),
        (false, false, "switch to another model and press Continue."),
        (true, true, "switch to Gemini and press Continue."),
        (true, false, "Write a new message to go on."),
    ];
    for (needs_gemini, has_gemini, end) in ways {
        for why in [
            None,
            Some(""),
            Some("I can't."),
            Some("I can't"),
            Some("Why?"),
        ] {
            let text = declined(why, needs_gemini, has_gemini);
            assert!(text.starts_with("Claude declined this request"), "{text}");
            assert!(text.contains("Write a new message"), "{text}");
            assert!(text.ends_with(end), "{text}");
            assert!(!text.contains("..") && !text.contains(": ."), "{text}");
        }
    }
}

/// The window's retry line, the diagnostics, and the text of a model nobody knows, from real runs.
#[tokio::test]
async fn t41_a_run_names_who_it_called() {
    let rig = Rig::new("c3t41", [cl::overloaded(), says("Hello.")]);
    let mut chat = rig.chat();
    let ran = rig.say(&chat, "hello").await;
    let retries = ran.of("retrying");
    assert_eq!(retries.len(), 1);
    assert_eq!(retries[0]["provider"], "claude");
    let failed: Vec<String> = lines(&ran.task)
        .into_iter()
        .filter(|line| line.contains("provider attempt failed"))
        .collect();
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert!(failed[0].contains("claude") && failed[0].contains(SONNET));
    assert!(!failed[0].to_lowercase().contains("gemini"), "{failed:?}");

    rig.switch(&mut chat, "claude-gone-1");
    let ran = rig.say(&chat, "and you?").await;
    let want = "Claude doesn't know the model claude-gone-1. Pick another model.";
    assert_eq!(ran.stop(), ("modelNotFound".to_owned(), want.to_owned()));
    rig.switch(&mut chat, HELIUM);
    let stopped = rig.stored(&chat, "error").pop().expect("the stop");
    assert_eq!(stopped["message"], want, "whatever the chat runs on now");

    let born = rig.chat_on("claude-gone-1");
    let ran = rig.say(&born, "hello").await;
    rig.used();
    assert_eq!(
        ran.stop().1,
        "Claude doesn't know the model claude-gone-1. Check models.wake in your config."
    );
}
