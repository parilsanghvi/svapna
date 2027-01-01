//! T-C1-17 and 28 for the end check (O5 K9): where the provider counts for judges, its number decides, before each of the two questions.

use svapna_judge::{CompletionCause, CompletionVerdict};
use svapna_provider::{AuthCause, ProviderError};

use crate::o5::{Ch, caps, chat, cnr};

const CLAUDE: &str = "claude-opus-5-6";

fn counting(context: u64) -> Ch {
    let h = Ch::with(Some(CLAUDE), &[(CLAUDE, caps(Some(context), &["medium"]))]);
    h.fp().count_judged();
    h
}

#[tokio::test(start_paused = true)]
async fn t28_the_end_check_is_counted_before_each_question() {
    let h = counting(1_000_000);
    h.fp().count_with(|_| Ok(10_000));
    h.push([chat("done"), chat("DONE")]);
    assert_eq!(h.ci1().await.verdict, CompletionVerdict::Done);
    h.done();
    let counted = h.fp().counted();
    assert_eq!(
        counted,
        h.requests(),
        "each request is counted as it is sent"
    );
    assert_eq!(counted.len(), 2);
    assert_eq!(h.rows().len(), 2, "a count is no call, so it has no row");
}

#[tokio::test(start_paused = true)]
async fn t28_nothing_is_counted_where_the_provider_does_not_ask_for_it() {
    let h = Ch::new();
    h.push([chat("done"), chat("DONE")]);
    assert_eq!(h.ci1().await.verdict, CompletionVerdict::Done);
    assert_eq!(h.fp().counted(), [] as [svapna_provider::CallRequest; 0]);
}

#[tokio::test(start_paused = true)]
async fn t17_the_providers_number_decides_at_the_limit() {
    for (context, limit) in [(1_000_000, 100_000), (50_000, 50_000)] {
        let h = counting(context);
        h.fp().count_with(move |_| Ok(limit));
        h.push([chat("DONE")]);
        assert_eq!(h.ci1().await.verdict, CompletionVerdict::Done, "{context}");

        let h = counting(context);
        h.fp().count_with(move |_| Ok(limit + 1));
        let outcome = h.ci1().await;
        assert_eq!(outcome.verdict, cnr(CompletionCause::RequestTooLarge));
        assert!(outcome.calls.is_empty() && h.requests().is_empty());
        assert!(h.rows().is_empty(), "{context}");
    }
}

#[tokio::test(start_paused = true)]
async fn t28_a_count_that_fails_never_says_done() {
    let rejected = ProviderError::AuthFailed {
        cause: AuthCause::KeyRejected,
    };
    for (error, cause) in [
        (rejected, CompletionCause::AuthFailed),
        (ProviderError::ModelNotFound, CompletionCause::ModelNotFound),
        (ProviderError::Transient, CompletionCause::Transient),
    ] {
        let h = counting(1_000_000);
        let why = error.clone();
        h.fp().count_with(move |_| Err(why.clone()));
        let outcome = h.ci1().await;
        assert_eq!(outcome.verdict, cnr(cause), "{error}");
        assert!(h.requests().is_empty(), "{error}");
    }
}
