//! T-USE-34: the check at a task's end.

use std::sync::Arc;

use svapna_judge::{CompletionCause, CompletionJudge, CompletionVerdict, JudgeRole};
use svapna_provider::ProviderId;
use svapna_provider::fake_provider::FakeStep;

use crate::a2::{chat, clock};
use crate::both::B;
use crate::cl::{Reply, SONNET, counted, says};
use crate::day::{BOTH, Day};
use crate::o5::{DEFAULT_MODEL, ci1, cnr};

const ROLE: JudgeRole = JudgeRole::CompletionJudge;

/// Asks with these answers, and all of them have to be used.
async fn ends(provider: ProviderId, answers: &[&str], day: &Arc<Day>) -> CompletionVerdict {
    let b = B::alone(match provider {
        ProviderId::Gemini => Vec::new(),
        ProviderId::Claude => {
            let each = answers.iter().flat_map(|text| [counted(1_000), says(text)]);
            each.collect()
        }
    });
    if provider == ProviderId::Gemini {
        b.push(answers.iter().map(|text| chat(text)));
    }
    asks(provider, &b, day).await
}

async fn asks(provider: ProviderId, b: &B, day: &Arc<Day>) -> CompletionVerdict {
    let model = match provider {
        ProviderId::Gemini => DEFAULT_MODEL,
        ProviderId::Claude => SONNET,
    };
    let judge = CompletionJudge::of(model.to_owned(), true, b.provider.clone(), clock());
    let (task, diff) = ci1();
    let outcome = judge.judge(&task, &diff, &day.handle()).await;
    b.gemini.assert_done();
    assert_eq!(b.cl.left(), 0, "an answer nobody asked for");
    outcome.verdict
}

/// Rows a and b, and a check that has just enough room.
#[tokio::test(start_paused = true)]
async fn t34_each_call_needs_a_place() {
    let spent = || cnr(CompletionCause::DailyLimit);
    for provider in BOTH {
        let day = Day::of(provider, 1, 1);
        assert_eq!(ends(provider, &[], &day).await, spent(), "{provider:?} a");
        assert_eq!(day.rows(provider, ROLE), 0);

        let day = Day::of(provider, 1, 0);
        let bad = ends(provider, &["It is DONE"], &day).await;
        assert_eq!(bad, spent(), "{provider:?} b: the re-ask isn't sent");
        assert_eq!((day.rows(provider, ROLE), day.used(provider)), (1, (1, 0)));

        for answers in [&["DONE"][..], &["It is DONE", "DONE"]] {
            let many = answers.len() as u64;
            let day = Day::of(provider, many, 0);
            let verdict = ends(provider, answers, &day).await;
            assert_eq!(verdict, CompletionVerdict::Done, "{provider:?}");
            assert_eq!(day.rows(provider, ROLE), many);
        }
    }
}

/// Rows c and d: a limit that can't be kept, and an unreadable meter without a limit.
#[tokio::test(start_paused = true)]
async fn t34_what_cannot_be_read() {
    for provider in BOTH {
        for (state, day) in Day::unreadable(provider) {
            let verdict = ends(provider, &[], &day).await;
            let want = cnr(CompletionCause::LimitUnreadable);
            assert_eq!(verdict, want, "{provider:?}, {state}");
        }
        let day = Day::without_meter(provider, "");
        let verdict = ends(provider, &["DONE"], &day).await;
        assert_eq!(verdict, CompletionVerdict::Done, "{provider:?}: no limit");
    }
}

/// T-USE-13 b: a change too long for the model is found before the call, so its place is free again.
#[tokio::test(start_paused = true)]
async fn t13_too_long_for_the_model() {
    let provider = ProviderId::Claude;
    let day = Day::of(provider, 1, 0);
    let b = B::alone([counted(5_000_000)]);
    let verdict = asks(provider, &b, &day).await;
    assert_eq!(verdict, cnr(CompletionCause::RequestTooLarge));
    assert_eq!(day.used(provider), (0, 0));
    assert_eq!(
        ends(provider, &["DONE"], &day).await,
        CompletionVerdict::Done
    );
}

/// T-USE-13 f2: dropped during the answer, it counts once and has its row.
#[tokio::test(start_paused = true)]
async fn t13_the_check_is_dropped() {
    for provider in BOTH {
        let day = Day::of(provider, 1, 0);
        let b = B::alone(match provider {
            ProviderId::Gemini => Vec::new(),
            ProviderId::Claude => vec![counted(1_000), Reply::Silent],
        });
        if provider == ProviderId::Gemini {
            b.push([FakeStep::Silent]);
        }
        let wait = std::time::Duration::from_millis(5);
        assert!(
            tokio::time::timeout(wait, asks(provider, &b, &day))
                .await
                .is_err()
        );
        assert_eq!((day.rows(provider, ROLE), day.used(provider)), (1, (1, 0)));
    }
}
