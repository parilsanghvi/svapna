//! The two checks as a pair: none at first, one that nobody measured, and who counts as measured.

use std::sync::Arc;

use svapna_judge::{
    ConfigWarning, FailureCause, Judge, JudgePair, LightAnswer, Stage, StrongReason, Verdict,
    is_measured,
};
use svapna_provider::fake_provider::{FakeProvider, FakeRequest};

use crate::a2::{Jh, STRONG, chat, clock, config, d0, ji1, unsure};

#[tokio::test(start_paused = true)]
async fn t15_no_first_check_when_it_is_off() {
    let h = Jh::with(&config(Some("off"), None), None, &[]);
    assert!(h.warnings.is_empty(), "{:?}", h.warnings);
    h.push([chat("ALLOW ordinaryDevelopment")]);
    let outcome = h.judge.judge(&ji1(), &h.meter).await;
    h.done();
    let alone = Verdict::Allow {
        stage: Stage::Strong,
        class: "ordinaryDevelopment".to_owned(),
    };
    assert_eq!(outcome.verdict, alone);
    assert_eq!(outcome.light.answer, LightAnswer::NotRun);
    assert_eq!(outcome.strong_reason, Some(StrongReason::Alone));
    let asked = h.requests();
    assert_eq!(asked.len(), 1);
    assert!(matches!(&asked[0], FakeRequest::Call { request, .. } if request.model == STRONG));
}

/// Only the first check can be off; the strong one keeps its default, and config.toml's warning names the key.
#[tokio::test(start_paused = true)]
async fn t15_the_strong_check_is_never_off() {
    let h = Jh::with(&config(None, Some("off")), None, &[]);
    let key = "models.judgeStrong".to_owned();
    assert_eq!(h.warnings, [ConfigWarning::InvalidValue { key }]);
    assert_eq!(h.judge.strong_model(), STRONG);
}

/// An unmeasured strong check counts only for a command that the decision model answered.
#[tokio::test(start_paused = true)]
async fn t21_an_unmeasured_check_needs_the_first_ones_answer() {
    let of = |light: Option<&str>| {
        let fake = Arc::new(FakeProvider::new(clock()));
        let pair = JudgePair {
            light: light.map(str::to_owned),
            strong: "gemini-4-hydrogen".to_owned(),
            needs_light: true,
        };
        (Judge::of(pair, fake.clone(), clock()), fake)
    };
    let meter = Jh::new().meter;
    let (judge, fake) = of(Some("gemini-decision-2"));
    fake.push([d0(), unsure(), chat("BLOCK sendingDataOut")]);
    let sure = judge.judge(&ji1(), &meter).await;
    assert!(matches!(sure.verdict, Verdict::Allow { .. }), "{sure:?}");
    let asked = judge.judge(&ji1(), &meter).await;
    assert!(matches!(asked.verdict, Verdict::Block { .. }), "{asked:?}");
    fake.assert_done();
    for light in [None, Some(STRONG)] {
        let (judge, fake) = of(light);
        if light.is_some() {
            fake.push([chat("ALLOW")]);
        }
        let outcome = judge.judge(&ji1(), &meter).await;
        let cause = FailureCause::NotMeasured;
        assert_eq!(outcome.verdict, Verdict::Unavailable { cause });
        assert!(outcome.strong.is_none(), "{outcome:?}");
    }
}

#[test]
fn t22_measured_is_the_whole_name() {
    assert!(is_measured(STRONG));
    for name in [
        "gemini-4-hydrogen",
        "claude-sonnet-5-6",
        "claude-opus-5-6",
        "Gemini-Helium",
        "gemini-helium ",
        "gemini-helium-2",
        "gemini",
        "",
    ] {
        assert!(!is_measured(name), "{name:?}");
    }
}
