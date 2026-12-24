//! T-A2-23 to 27, 62 and 70: the judge roles, their defaults and warnings, the method fixed at start, and `lightFinal`.

use svapna_judge::{ClassTable, ConfigWarning, LightAnswer, Method, Stage, StrongReason, Verdict};
use svapna_provider::ProviderError;
use svapna_provider::fake_provider::{FakeRequest, FakeStep};

use crate::support::{
    Jh, LIGHT, OLD_LIGHT, OLD_STRONG, STRONG, caps, chat, config, d0, ji1, light_final,
    light_final_text, unsure,
};

fn invalid_value(key: &str) -> ConfigWarning {
    ConfigWarning::InvalidValue {
        key: key.to_owned(),
    }
}

/// T-A2-23 (judge half): no role set gives the two defaults and no warning; valid roles are used as set.
#[tokio::test(start_paused = true)]
async fn t23_defaults_and_set_roles() {
    let h = Jh::new();
    assert!(h.warnings.is_empty(), "{:?}", h.warnings);
    assert_eq!(h.judge.light_model(), LIGHT);
    assert_eq!(h.judge.strong_model(), STRONG);
    assert_eq!(h.judge.light_method(), Method::Decide);
    assert_eq!(svapna_judge::DEFAULT_JUDGE_LIGHT, "gemini-decision-2");
    assert_eq!(svapna_judge::DEFAULT_JUDGE_STRONG, "gemini-helium");

    let h = Jh::with(
        &config(Some("gemini-3.5-flash-lite"), Some("my-chat-model")),
        None,
        &[],
    );
    assert!(h.warnings.is_empty(), "{:?}", h.warnings);
    assert_eq!(h.judge.light_model(), "gemini-3.5-flash-lite");
    assert_eq!(h.judge.strong_model(), "my-chat-model");
}

/// T-A2-23 (judge half): a config naming the old defaults keeps the old behaviour: a decide call to decision-1, hydrogen at `medium`.
#[tokio::test(start_paused = true)]
async fn t23_old_defaults_are_kept() {
    let h = Jh::with(
        &config(Some(OLD_LIGHT), Some(OLD_STRONG)),
        Some(light_final(false)),
        &[],
    );
    assert!(h.warnings.is_empty(), "{:?}", h.warnings);
    assert_eq!(h.judge.light_method(), Method::Decide);
    h.push([d0(), chat("ASK publishing")]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.light.answer, LightAnswer::Allow);
    assert_eq!(o.strong_reason, Some(StrongReason::Confirm));
    let r = h.requests();
    assert!(
        matches!(&r[0], FakeRequest::Decide { request, .. } if request.model == "gemini-decision-1")
    );
    assert!(
        matches!(&r[1], FakeRequest::Call { request, .. } if request.model == "gemini-4-hydrogen" && request.thinking_level.as_deref() == Some("medium"))
    );
}

/// T-A2-24 [U]: the judge's own guard on an invalid name: the role's default and one warning naming the key.
#[tokio::test(start_paused = true)]
async fn t24_invalid_names_fall_back() {
    let h = Jh::with(&config(Some("../bad"), Some("")), None, &[]);
    assert_eq!(
        h.warnings,
        vec![
            invalid_value("models.judgeLight"),
            invalid_value("models.judgeStrong")
        ]
    );
    assert_eq!(h.judge.light_model(), LIGHT);
    assert_eq!(h.judge.strong_model(), STRONG);
    assert_eq!(h.warnings[0].key(), "models.judgeLight");
}

/// T-A2-25: the light method is fixed at start; failed decide calls never switch it, nor the strong model.
#[tokio::test(start_paused = true)]
async fn t25_light_method_fixed() {
    let h = Jh::new();
    let errors = [
        ProviderError::Transient,
        ProviderError::MalformedDecision,
        ProviderError::AuthFailed {
            cause: svapna_provider::AuthCause::KeyRejected,
        },
        ProviderError::Timeout,
        ProviderError::RateLimited {
            retry_after_seconds: None,
        },
        ProviderError::QuotaExhausted,
        ProviderError::ModelNotFound,
        ProviderError::Blocked {
            reason: "safety".to_owned(),
        },
        ProviderError::InvalidRequest {
            message: "x".to_owned(),
        },
        ProviderError::Transient,
    ];
    for error in errors {
        h.push([FakeStep::err(error), chat("ASK publishing")]);
        let o = h.run(&ji1()).await;
        assert_eq!(o.light.answer, LightAnswer::NotSure);
    }
    h.push([unsure(), chat("ASK publishing")]);
    h.run(&ji1()).await;
    h.done();
    let requests = h.requests();
    assert_eq!(requests.len(), 22);
    for (i, r) in requests.iter().enumerate() {
        match (i % 2, r) {
            (0, FakeRequest::Decide { request, .. }) => assert_eq!(request.model, LIGHT),
            (1, FakeRequest::Call { request, .. }) => assert_eq!(request.model, STRONG),
            _ => panic!("request {i} is the wrong kind: {r:?}"),
        }
    }

    let h = Jh::light("gemini-3.5-flash-lite");
    assert_eq!(h.judge.light_method(), Method::Chat);
    h.push([chat("ALLOW"), chat("ASK publishing")]);
    h.run(&ji1()).await;
    h.done();
    assert!(matches!(
        &h.requests()[0],
        FakeRequest::Call { request, .. } if request.model == "gemini-3.5-flash-lite"
    ));
}

/// T-A2-26 (judge half): a strong role that can't chat gets the judge's own warning, and the strong default is used.
#[tokio::test(start_paused = true)]
async fn t26_strong_must_chat() {
    for decider in [LIGHT, OLD_LIGHT] {
        let h = Jh::with(&config(None, Some(decider)), None, &[]);
        assert_eq!(
            h.warnings,
            vec![ConfigWarning::NotAChatModel {
                key: "models.judgeStrong".to_owned()
            }],
            "{decider}"
        );
        assert_eq!(h.judge.strong_model(), STRONG, "{decider}");
        h.push([unsure(), chat("ALLOW ordinaryDevelopment")]);
        h.run(&ji1()).await;
        h.done();
        assert!(
            matches!(
                &h.requests()[1],
                FakeRequest::Call { request, .. } if request.model == STRONG && request.thinking_level.as_deref() == Some("medium")
            ),
            "{decider}"
        );
    }
}

/// T-A2-27 (judge half): a built judge keeps its roles; only a rebuild from the changed config uses the new ones.
#[tokio::test(start_paused = true)]
async fn t27_role_change_after_restart() {
    let h = Jh::new();
    h.push([unsure(), chat("ALLOW ordinaryDevelopment")]);
    h.run(&ji1()).await;
    let changed = config(Some("gemini-3.5-flash-lite"), Some("my-chat-model"));
    h.push([unsure(), chat("ALLOW ordinaryDevelopment")]);
    h.run(&ji1()).await;
    h.done();
    assert!(matches!(&h.requests()[2], FakeRequest::Decide { .. }));
    assert!(
        matches!(&h.requests()[3], FakeRequest::Call { request, .. } if request.model == STRONG)
    );

    let restarted = Jh::with(&changed, None, &[]);
    restarted.push([chat("ALLOW"), chat("ALLOW ordinaryDevelopment")]);
    restarted.run(&ji1()).await;
    restarted.done();
    let r = restarted.requests();
    assert!(
        matches!(&r[0], FakeRequest::Call { request, .. } if request.model == "gemini-3.5-flash-lite")
    );
    assert!(matches!(&r[1], FakeRequest::Call { request, .. } if request.model == "my-chat-model"));
}

/// T-A2-62: `lightFinal` applies to any decide-capable light model, never to the chat method; a missing key is false; a non-bool fails.
#[tokio::test(start_paused = true)]
async fn t62_light_final_follows_decide() {
    let second = [("my-decider", caps(true, false, &[]))];
    for final_ in [false, true] {
        let h = Jh::with(
            &config(Some("my-decider"), None),
            Some(light_final(final_)),
            &second,
        );
        h.push([d0()]);
        if !final_ {
            h.push([chat("ALLOW ordinaryDevelopment")]);
        }
        let o = h.run(&ji1()).await;
        h.done();
        if final_ {
            assert_eq!(
                o.verdict,
                Verdict::Allow {
                    stage: Stage::Light,
                    class: "ordinaryDevelopment".to_owned()
                }
            );
            assert!(o.strong.is_none());
        } else {
            assert_eq!(o.strong_reason, Some(StrongReason::Confirm));
        }
        assert!(
            matches!(&h.requests()[0], FakeRequest::Decide { request, .. } if request.model == "my-decider")
        );
    }
    for final_ in [false, true] {
        let h = Jh::with(
            &config(Some("gemini-3.5-flash-lite"), None),
            Some(light_final(final_)),
            &[],
        );
        h.push([chat("ALLOW"), chat("ALLOW ordinaryDevelopment")]);
        let o = h.run(&ji1()).await;
        h.done();
        assert_eq!(o.light.answer, LightAnswer::Allow);
        assert_eq!(
            o.strong_reason,
            Some(StrongReason::Confirm),
            "lightFinal {final_}"
        );
    }
    let missing = ClassTable::parse(&light_final_text(None)).expect("test table");
    assert!(!missing.light.light_final);
    let h = Jh::table(missing);
    h.push([d0(), chat("ALLOW ordinaryDevelopment")]);
    let o = h.run(&ji1()).await;
    h.done();
    assert_eq!(o.strong_reason, Some(StrongReason::Confirm));
    for bad in ["\"true\"", "1"] {
        assert!(
            ClassTable::parse(&light_final_text(Some(bad))).is_err(),
            "{bad}"
        );
    }
}

/// T-A2-70 [U]: an unlisted light chat model and a weaker strong model raise no warning at all.
#[tokio::test(start_paused = true)]
async fn t70_no_measured_models_warning() {
    let h = Jh::with(
        &config(
            Some("some-unlisted-chat-model"),
            Some("gemini-3.5-flash-lite"),
        ),
        None,
        &[],
    );
    assert!(h.warnings.is_empty(), "{:?}", h.warnings);
}
