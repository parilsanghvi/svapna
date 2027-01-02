//! T-USE-33: Auto's two checks of a command.

use svapna_judge::{FailureCause, JudgeInput, JudgeRole, Verdict};
use svapna_provider::fake_provider::FakeStep;
use svapna_provider::{ProviderError, ProviderId};

use crate::a2::{LIGHT, STRONG, chat, d0, ji1, unsure};
use crate::both::{B, YES, bad_answer};
use crate::cl::{Reply, says};
use crate::day::{BOTH, Day};

const SPENT: FailureCause = FailureCause::DailyLimit;

/// Both checks on Gemini, or the strong one alone on Claude.
fn checks(provider: ProviderId, gemini: Vec<FakeStep>, claude: Vec<Reply>) -> B {
    match provider {
        ProviderId::Gemini => {
            let b = B::pair(Some(LIGHT), STRONG, []);
            b.push(gemini);
            b
        }
        ProviderId::Claude => B::alone(claude),
    }
}

/// Asks with the day's places, and everything scripted has to be used.
async fn asks(b: &B, day: &std::sync::Arc<Day>, input: &JudgeInput) -> Verdict {
    let outcome = b.judge.judge(input, &day.handle()).await;
    b.gemini.assert_done();
    assert_eq!(b.cl.left(), 0, "an answer nobody asked for");
    outcome.verdict
}

fn unavailable(cause: FailureCause) -> Verdict {
    Verdict::Unavailable { cause }
}

/// Rows a and e: the day is used up, so nothing is sent.
#[tokio::test(start_paused = true)]
async fn t33_used_up() {
    for provider in BOTH {
        let day = Day::of(provider, 1, 1);
        let b = checks(provider, Vec::new(), Vec::new());
        assert_eq!(asks(&b, &day, &ji1()).await, unavailable(SPENT));
        assert_eq!(day.used(provider), (1, 1), "{provider:?}");
    }
}

/// Rows b, c, c2 and d, and their like on Claude: each call and each re-ask needs a place of its own.
#[tokio::test(start_paused = true)]
async fn t33_each_call_needs_a_place() {
    let malformed = || FakeStep::err(ProviderError::MalformedDecision);
    let gemini = [
        ("b", 1, vec![unsure()], [1, 0], Some(SPENT)),
        ("c", 2, vec![unsure(), chat("maybe")], [1, 1], Some(SPENT)),
        ("c2", 1, vec![malformed()], [1, 0], Some(SPENT)),
        ("d", 1, vec![d0()], [1, 0], None),
        ("whole", 2, vec![unsure(), chat(YES)], [1, 1], None),
        (
            "re-asked",
            3,
            vec![unsure(), chat("maybe"), chat(YES)],
            [1, 2],
            None,
        ),
    ];
    for (row, limit, steps, [light, strong], cause) in gemini {
        let provider = ProviderId::Gemini;
        let day = Day::of(provider, limit, 0);
        let b = checks(provider, steps, Vec::new());
        let verdict = asks(&b, &day, &ji1()).await;
        match cause {
            Some(cause) => assert_eq!(verdict, unavailable(cause), "{row}"),
            None => assert!(matches!(verdict, Verdict::Allow { .. }), "{row}"),
        }
        assert_eq!(day.rows(provider, JudgeRole::JudgeLight), light, "{row}");
        assert_eq!(day.rows(provider, JudgeRole::JudgeStrong), strong, "{row}");
        assert_eq!(day.used(provider), (light + strong, 0), "{row}");
    }
    let claude = [
        ("c", 1, vec![bad_answer()], 1, Some(SPENT)),
        ("whole", 1, vec![says(YES)], 1, None),
        ("re-asked", 2, vec![bad_answer(), says(YES)], 2, None),
    ];
    for (row, limit, replies, strong, cause) in claude {
        let provider = ProviderId::Claude;
        let day = Day::of(provider, limit, 0);
        let b = checks(provider, Vec::new(), replies);
        let verdict = asks(&b, &day, &ji1()).await;
        match cause {
            Some(cause) => assert_eq!(verdict, unavailable(cause), "{row}"),
            None => assert!(matches!(verdict, Verdict::Allow { .. }), "{row}"),
        }
        assert_eq!(day.rows(provider, JudgeRole::JudgeStrong), strong, "{row}");
        assert_eq!(day.used(provider), (strong, 0), "{row}");
    }
}

/// Row f: a limit that can't be kept lets no check out, and says so.
#[tokio::test(start_paused = true)]
async fn t33_a_limit_that_cannot_be_kept() {
    for provider in BOTH {
        for (state, day) in Day::unreadable(provider) {
            let b = checks(provider, Vec::new(), Vec::new());
            let verdict = asks(&b, &day, &ji1()).await;
            let want = unavailable(FailureCause::LimitUnreadable);
            assert_eq!(verdict, want, "{provider:?}, {state}");
        }
    }
}

/// T-USE-33 g to h need the flow around the judge; here the other provider's limit says nothing.
#[tokio::test(start_paused = true)]
async fn t33_the_other_providers_limit() {
    for (provider, other) in [(BOTH[0], BOTH[1]), (BOTH[1], BOTH[0])] {
        let day = Day::of(other, 1, 1);
        let b = checks(provider, vec![unsure(), chat(YES)], vec![says(YES)]);
        let verdict = asks(&b, &day, &ji1()).await;
        assert!(matches!(verdict, Verdict::Allow { .. }), "{provider:?}");
    }
}

/// T-USE-13 f2: a check that is dropped during its answer counts once, with its row.
#[tokio::test(start_paused = true)]
async fn t13_a_check_is_dropped() {
    for provider in BOTH {
        let day = Day::of(provider, 1, 0);
        let b = checks(provider, vec![FakeStep::Silent], vec![Reply::Silent]);
        let (input, handle) = (ji1(), day.handle());
        let wait = std::time::Duration::from_millis(5);
        let asked = b.judge.judge(&input, &handle);
        assert!(tokio::time::timeout(wait, asked).await.is_err());
        assert_eq!(day.used(provider), (1, 0), "{provider:?}");
        let again = checks(provider, Vec::new(), Vec::new());
        assert_eq!(asks(&again, &day, &input).await, unavailable(SPENT));
    }
}
