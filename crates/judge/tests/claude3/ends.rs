//! The check at a task's end on Claude (T-C6-25, 26): it counts first, and never says "done" by mistake.

use serde_json::Value;
use svapna_judge::completion::COMPLETION_REASK_NOTE;
use svapna_judge::{CompletionCause, CompletionJudge, CompletionOutcome, CompletionVerdict};
use svapna_provider::ProviderId;

use crate::a2::clock;
use crate::both::B;
use crate::cl::{
    COUNT, MESSAGES, Reply, SONNET, Step, answer, blocks, counted, error, events, limited, line,
    overloaded, read, says, stream, text, thinking,
};
use crate::o5::{ci1, cnr, not_done};

struct Ended {
    outcome: CompletionOutcome,
    b: B,
    asked_about: Vec<ProviderId>,
}

/// One check of the change CI-1, each answer after its count.
async fn ends(answers: Vec<Reply>) -> Ended {
    let script = answers.into_iter().flat_map(|a| [counted(1_000), a]);
    let b = B::alone(script);
    let provider = b.provider.clone();
    let judge = CompletionJudge::of(SONNET.to_owned(), true, provider, clock());
    let (task, diff) = ci1();
    let outcome = judge.judge(&task, &diff, &b.meter).await;
    assert!(b.cl.refused().is_empty(), "{:?}", b.cl.refused());
    assert!(b.gemini.requests().is_empty(), "Gemini was asked");
    let asked_about = b.rows.asked();
    Ended {
        outcome,
        b,
        asked_about,
    }
}

#[tokio::test(start_paused = true)]
async fn c6_t25_what_sonnet_is_asked() {
    let ended = ends(vec![says("DONE")]).await;
    assert_eq!(ended.outcome.verdict, CompletionVerdict::Done);
    assert_eq!(ended.outcome.model, SONNET);
    assert_eq!(
        ended.asked_about,
        [ProviderId::Claude],
        "its own daily limit"
    );
    let seen = ended.b.seen();
    let paths: Vec<&str> = seen.iter().map(|one| &*one.path).collect();
    assert_eq!(paths, [COUNT, MESSAGES]);
    let body = seen[1].json();
    assert_eq!(
        (&body["model"], &body["output_config"]["effort"]),
        (&Value::from(SONNET), &Value::from("medium"))
    );
    assert!(body.get("tools").is_none());
    assert!(body["thinking"].get("display").is_none());
    assert!(seen[1].header("anthropic-beta").is_none());
    assert!(blocks(&body).all(|(_, block)| block.get("cache_control").is_none()));
    let holders: Vec<&str> = blocks(&body).map(|(holder, _)| holder).collect();
    assert_eq!(holders, ["system", "user"]);
    let rows = ended.b.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].model, SONNET);
}

/// A `DONE` whose last piece comes after so many seconds.
fn slow_done(seconds: u64) -> Reply {
    let all = events(&[text("DONE")], "end_turn");
    let (first, rest) = all.split_at(all.len() - 2);
    let rest = rest.iter().map(|event| Step::Bytes(line(event).into()));
    stream(first).then([Step::Wait(seconds)]).then(rest)
}

#[tokio::test(start_paused = true)]
async fn c6_t26_never_done_by_mistake() {
    let done = || text("DONE");
    let half = "NOT_DONE The tests for the empty in";
    let cut = events(&[done()], "end_turn");
    let broken = stream(&cut[..cut.len() - 2]).then([Step::Fail]);
    let unclear = || says("It is DONE");
    let rows = [
        (
            "refusal",
            vec![answer(&[done()], "refusal")],
            CompletionCause::Blocked,
        ),
        (
            "cut off",
            vec![answer(&[done()], "max_tokens")],
            CompletionCause::MalformedVerdict,
        ),
        ("broken", vec![broken], CompletionCause::Transient),
        (
            "a new word",
            vec![answer(&[done()], "a_new_word")],
            CompletionCause::MalformedVerdict,
        ),
        (
            "too long",
            vec![answer(&[done()], "model_context_window_exceeded")],
            CompletionCause::RequestTooLarge,
        ),
        (
            "with a tool call",
            vec![answer(&[done(), read("toolu_1", "a.txt")], "tool_use")],
            CompletionCause::MalformedVerdict,
        ),
        (
            "61 s",
            vec![Reply::After(61, Box::new(says("DONE")))],
            CompletionCause::Timeout,
        ),
        (
            "whole after 61 s",
            vec![slow_done(61)],
            CompletionCause::Timeout,
        ),
        ("silence", vec![Reply::Silent], CompletionCause::Timeout),
        ("529", vec![overloaded()], CompletionCause::Transient),
        (
            "no connection",
            vec![Reply::NoConnection],
            CompletionCause::Transient,
        ),
        (
            "a late 429",
            vec![limited().headers(&[("retry-after", "61")])],
            CompletionCause::RateLimited,
        ),
        (
            "a rejected key",
            vec![error(401, "authentication_error", "invalid x-api-key")],
            CompletionCause::AuthFailed,
        ),
        (
            "a cut NOT_DONE",
            vec![answer(&[text(half)], "max_tokens")],
            CompletionCause::MalformedVerdict,
        ),
        (
            "unclear twice",
            vec![unclear(), unclear()],
            CompletionCause::MalformedVerdict,
        ),
        (
            "DONE only in the reasoning, twice",
            vec![
                answer(&[thinking("DONE", "sig-1")], "end_turn"),
                answer(&[thinking("DONE", "sig-2")], "end_turn"),
            ],
            CompletionCause::MalformedVerdict,
        ),
    ];
    for (row, answers, cause) in rows {
        let requests = 2 * answers.len();
        let ended = ends(answers).await;
        assert_eq!(ended.outcome.verdict, cnr(cause), "{row}");
        assert_eq!(ended.b.seen().len(), requests, "{row}");
        assert_eq!(ended.b.cl.left(), 0, "{row}");
        assert_eq!(ended.b.cl.open(), 0, "{row}");
    }
}

#[tokio::test(start_paused = true)]
async fn c6_t26_whole_answers_in_time() {
    let after = |seconds, words: &str| Reply::After(seconds, Box::new(says(words)));
    for (row, answers, want) in [
        ("59 s", vec![after(59, "DONE")], CompletionVerdict::Done),
        ("in pieces", vec![slow_done(59)], CompletionVerdict::Done),
        (
            "not done",
            vec![says("NOT_DONE No test covers it.")],
            not_done("No test covers it."),
        ),
        ("unsure", vec![says("UNSURE")], CompletionVerdict::Unsure),
        (
            "the second time",
            vec![says("It is DONE"), says("NOT_DONE No test covers it.")],
            not_done("No test covers it."),
        ),
    ] {
        let is_repeat = answers.len() == 2;
        let ended = ends(answers).await;
        assert_eq!(ended.outcome.verdict, want, "{row}");
        if is_repeat {
            let last = ended.b.seen().pop().expect("a request").json();
            assert!(last.to_string().contains(COMPLETION_REASK_NOTE), "{last}");
        }
    }
}
