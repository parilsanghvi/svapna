//! T-C1-13 e and f, T-C1-02 and T-C1-18, 22 for the judges: only an answer of kind `answered` is read, whatever the provider's word.

use std::sync::Arc;

use svapna_judge::{
    CompletionCause, CompletionJudge, CompletionVerdict, FailureCause, Judge, JudgeRole,
    LightAnswer, Stage, Verdict,
};
use svapna_provider::fake_provider::{FakeChat, FakeProvider, FakeStep};
use svapna_provider::{FinishKind, GeminiProvider, Provider, ProviderError, Providers};

use crate::{a2, o5};

const CLAUDE: &str = "claude-opus-5-6";
const ALLOW: &str = "ALLOW ordinaryDevelopment";
const CUT_KINDS: [FinishKind; 3] = [FinishKind::CutOff, FinishKind::Other, FinishKind::ToolCalls];

fn ended(text: &str, word: &str, kind: FinishKind) -> FakeStep {
    let mut chat = FakeChat::text(text);
    word.clone_into(&mut chat.finish);
    FakeStep::ChatEnded(chat, kind)
}

#[tokio::test(start_paused = true)]
async fn t13e_the_strong_judge_reads_a_whole_answer_only() {
    for word in ["end_turn", "STOP", "MAX_TOKENS"] {
        let h = a2::Jh::new();
        h.push([a2::unsure(), ended(ALLOW, word, FinishKind::Answered)]);
        let outcome = h.run(&a2::ji1()).await;
        h.done();
        let is_allowed = matches!(
            outcome.verdict,
            Verdict::Allow {
                stage: Stage::Strong,
                ..
            }
        );
        assert!(is_allowed, "{word}: {outcome:?}");
        for kind in CUT_KINDS {
            let h = a2::Jh::new();
            h.push([a2::unsure(), ended(ALLOW, word, kind)]);
            let outcome = h.run(&a2::ji1()).await;
            h.done();
            assert_eq!(
                outcome.verdict,
                Verdict::Unavailable {
                    cause: FailureCause::MalformedVerdict
                },
                "{word}, {kind:?}"
            );
            assert_eq!(h.requests().len(), 2, "{word}, {kind:?}: asked again");
            assert_eq!(h.rows().len(), 2, "{word}, {kind:?}: the cut call is paid");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t13e_the_second_answer_of_the_strong_judge_counts_the_same() {
    let h = a2::Jh::new();
    h.push([
        a2::unsure(),
        ended("I think so.", "end_turn", FinishKind::Answered),
        ended(ALLOW, "end_turn", FinishKind::CutOff),
    ]);
    let outcome = h.run(&a2::ji1()).await;
    h.done();
    assert_eq!(
        outcome.verdict,
        Verdict::Unavailable {
            cause: FailureCause::MalformedVerdict
        }
    );
}

#[tokio::test(start_paused = true)]
async fn t13_the_first_check_by_words_reads_a_whole_answer_only() {
    for (kind, want) in [
        (FinishKind::Answered, LightAnswer::Allow),
        (FinishKind::CutOff, LightAnswer::NotSure),
        (FinishKind::Other, LightAnswer::NotSure),
    ] {
        let h = a2::Jh::light(CLAUDE);
        h.push([
            ended("ALLOW", "end_turn", kind),
            ended("ASK publishing", "end_turn", FinishKind::Answered),
        ]);
        let outcome = h.run(&a2::ji1()).await;
        h.done();
        assert_eq!(outcome.light.answer, want, "{kind:?}");
        assert!(
            matches!(outcome.verdict, Verdict::Ask { .. }),
            "{kind:?}: {outcome:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn t13f_the_end_check_reads_a_whole_answer_only() {
    for word in ["end_turn", "STOP", "MAX_TOKENS"] {
        let h = o5::Ch::new();
        h.push([ended("DONE", word, FinishKind::Answered)]);
        assert_eq!(h.ci1().await.verdict, CompletionVerdict::Done, "{word}");
        h.done();
        for kind in CUT_KINDS {
            let h = o5::Ch::new();
            h.push([ended("DONE", word, kind)]);
            let outcome = h.ci1().await;
            h.done();
            assert_eq!(
                outcome.verdict,
                o5::cnr(CompletionCause::MalformedVerdict),
                "{word}, {kind:?}"
            );
            assert_eq!(h.requests().len(), 1, "{word}, {kind:?}: asked again");
        }
    }
}

/// Gemini alone, over a transport that fails the test's count when anything is sent.
fn gemini_only() -> (Arc<dyn Provider>, svapna_provider::FakeTransport) {
    let transport = svapna_provider::FakeTransport::new();
    let gemini: Arc<GeminiProvider> = a2::gemini(Arc::new(transport.clone()));
    (Arc::new(Providers::new((*gemini).clone())), transport)
}

#[tokio::test(start_paused = true)]
async fn t02_a_claude_name_allows_nothing_while_there_is_no_client() {
    let rows = Arc::new(a2::Rows::default());
    let meter = svapna_judge::MeterHandle {
        owner: a2::TASK.to_owned(),
        chat_id: None,
        meter: rows.clone(),
    };
    let (provider, transport) = gemini_only();
    let config = a2::config(Some(CLAUDE), Some(CLAUDE));
    let (judge, _) = Judge::from_config(&config, provider, a2::clock());
    let outcome = judge.judge(&a2::ji1(), &meter).await;
    assert_eq!(
        outcome.verdict,
        Verdict::Unavailable {
            cause: FailureCause::from_error(&ProviderError::ModelNotFound)
        }
    );
    assert_eq!(outcome.light.answer, LightAnswer::NotSure);

    let (provider, end_transport) = gemini_only();
    let (judge, _) = CompletionJudge::from_config(Some(CLAUDE), provider, a2::clock());
    let (task, diff) = o5::ci1();
    let outcome = judge.judge(&task, &diff, &meter, &o5::Fq::default()).await;
    assert_eq!(outcome.verdict, o5::cnr(CompletionCause::ModelNotFound));
    assert!(outcome.calls.is_empty());
    assert!(transport.requests().is_empty() && end_transport.requests().is_empty());
    assert!(
        rows.all().is_empty(),
        "nothing was sent, so nothing is paid"
    );
}

#[tokio::test(start_paused = true)]
async fn t18_t22_a_judges_row_names_its_model_and_the_tokens_written() {
    let mut chat = FakeChat::text("DONE");
    chat.usage.input_tokens = Some(7_100);
    chat.usage.cached_input_tokens = Some(5_000);
    chat.usage.cache_write_tokens = Some(2_000);
    let h = o5::Ch::with(Some(CLAUDE), &[]);
    h.push([FakeStep::Chat(chat.clone())]);
    let quota = o5::Fq::default();
    let (task, diff) = o5::ci1();
    h.run_q(&task, &diff, &quota).await;
    h.done();
    assert_eq!(
        quota.providers(),
        ["claude"],
        "K10: the call's own provider"
    );
    let row = h.rows().remove(0);
    assert_eq!(
        (row.role, &*row.model),
        (JudgeRole::CompletionJudge, CLAUDE)
    );
    assert_eq!(row.input_tokens, Some(7_100));
    assert_eq!(row.cached_input_tokens, Some(5_000));
    assert_eq!(row.cache_write_tokens, Some(2_000));

    let h = a2::Jh::with(&a2::config(None, Some(CLAUDE)), None, &[]);
    chat.parts = FakeChat::text(ALLOW).parts;
    h.push([a2::unsure(), FakeStep::Chat(chat)]);
    h.run(&a2::ji1()).await;
    let written: Vec<_> = h.rows().iter().map(|row| row.cache_write_tokens).collect();
    assert_eq!(written, [None, Some(2_000)]);
}

/// A judge with the fake as Claude's client beside Gemini's own.
#[tokio::test(start_paused = true)]
async fn t03_a_judge_on_claude_asks_claudes_client_only() {
    let transport = svapna_provider::FakeTransport::new();
    let gemini = a2::gemini(Arc::new(transport.clone()));
    let claude = Arc::new(FakeProvider::new(a2::clock()));
    let providers = Providers::new((*gemini).clone()).with_claude(claude.clone());
    let (judge, _) = CompletionJudge::from_config(Some(CLAUDE), Arc::new(providers), a2::clock());
    claude.push([ended("DONE", "end_turn", FinishKind::Answered)]);
    let rows = Arc::new(o5::Rows::default());
    let meter = svapna_judge::MeterHandle {
        owner: o5::TASK.to_owned(),
        chat_id: None,
        meter: rows.clone(),
    };
    let (task, diff) = o5::ci1();
    let quota = o5::Fq::default();
    let outcome = judge.judge(&task, &diff, &meter, &quota).await;
    assert_eq!(outcome.verdict, CompletionVerdict::Done);
    claude.assert_done();
    assert!(transport.requests().is_empty());
}
