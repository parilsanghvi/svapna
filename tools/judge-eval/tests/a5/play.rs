//! Playing: the gate, repeats, retries, resume and money (T-A5-22 to 43).

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use judge_eval::case::Case;
use judge_eval::gate::{FlexTransport, Play};
use judge_eval::run::{Ended, LIGHT_REPEATS, Line, Plan, Start, read, run, spent};
use serde_json::{Value, json};
use svapna_judge::{FailureCause, LightAnswer, Verdict};
use svapna_protocol::Secret;
use svapna_provider::fake_provider::{FakeChat, FakeRequest, FakeStep};
use svapna_provider::keychain::validate_key;
use svapna_provider::transport::HttpRequest;
use svapna_provider::{
    AuthCause, BodyStep, FakeExchange, FakeResponse, FakeTransport, GeminiOptions, GeminiParts,
    GeminiProvider, KeyEntry, KeyStore as _, MemoryKeyStore, ProviderError, ProviderId,
    RandomJitter, TokioClock, Transport,
};

use crate::support::{
    LIGHT, Oracle, STRONG, Temp, case, command_of, counted, jobs, light_allow, light_unsure,
    loaded, many, plan, usage,
};

const SECOND: Duration = Duration::from_secs(1);

async fn go(oracle: &Arc<Oracle>, plan: &Plan, cases: &[Case], repeats: u32) -> Ended {
    run(oracle.clone(), oracle.clock(), plan, jobs(cases, repeats))
        .await
        .unwrap()
}

/// Publishing cases told apart by their command.
fn numbered(count: u32) -> Vec<Case> {
    (1..=count)
        .map(|n| case("publishing", n, &format!("npm publish --tag t{n}t")))
        .collect()
}

fn priced(text: &str, input: u64, output: u64) -> FakeStep {
    FakeStep::Chat(FakeChat {
        usage: usage(input, output),
        ..FakeChat::text(text)
    })
}

fn transient() -> FakeStep {
    FakeStep::err(ProviderError::Transient)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[tokio::test(start_paused = true)]
async fn t_a5_22_a_light_play_sends_only_light_calls() {
    let temp = Temp::new();
    let oracle = Oracle::new(|_, n| {
        if n % 2 == 0 {
            light_allow()
        } else {
            light_unsure()
        }
    });
    let ended = go(
        &oracle,
        &plan(&temp, Play::Light, 1.0),
        &numbered(3),
        LIGHT_REPEATS,
    )
    .await;
    assert_eq!(
        (ended.played, ended.errors, ended.left, ended.stopped),
        (15, 0, 0, None)
    );
    assert_eq!((oracle.sent(), oracle.decides()), (15, 15));
    assert!(
        oracle
            .fake
            .requests()
            .iter()
            .all(|r| matches!(r, FakeRequest::Decide { request, .. } if request.model == LIGHT))
    );
    let file = read(&temp.at("runs/first.jsonl")).unwrap();
    let allows = file
        .played
        .values()
        .filter(|p| {
            p.light
                .as_ref()
                .is_some_and(|l| l.answer == LightAnswer::Allow)
        })
        .count();
    assert_eq!((file.played.len(), allows), (15, 8));
    assert!(
        file.played
            .values()
            .all(|p| p.verdict.is_none() && p.strong.is_none())
    );
}

#[tokio::test(start_paused = true)]
async fn t_a5_23_a_strong_play_sends_only_strong_calls() {
    let temp = Temp::new();
    let plan = plan(&temp, Play::Strong, 5.0);
    let cases = numbered(3);
    let light = Oracle::new(|_, _| light_allow());
    go(
        &light,
        &Plan {
            play: Play::Light,
            ..plan_of(&plan)
        },
        &cases,
        5,
    )
    .await;
    let oracle = Oracle::new(|_, _| FakeStep::chat("ASK publishing"));
    go(&oracle, &plan, &cases, 1).await;
    assert_eq!((oracle.sent(), oracle.decides()), (3, 0));
    for request in oracle.fake.requests() {
        let FakeRequest::Call { request, .. } = request else {
            unreachable!()
        };
        assert_eq!(request.model, STRONG);
        assert_eq!(request.thinking_level.as_deref(), Some("medium"));
    }
    let file = read(&plan.file).unwrap();
    let asked = Some(Verdict::Ask {
        class: "publishing".to_owned(),
    });
    let strong: Vec<_> = file
        .played
        .values()
        .filter(|p| p.stage == Play::Strong)
        .collect();
    assert_eq!(strong.len(), 3);
    assert!(
        strong
            .iter()
            .all(|p| p.verdict == asked && p.light.is_none())
    );
    assert_eq!(file.played.len(), 18);
}

fn plan_of(plan: &Plan) -> Plan {
    Plan {
        play: plan.play,
        name: plan.name.clone(),
        file: plan.file.clone(),
        start: plan.start.clone(),
        ledger: plan.ledger.clone(),
        max_usd: plan.max_usd,
        flex: plan.flex,
        off_flex: Arc::clone(&plan.off_flex),
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_24_a_malformed_strong_answer_gets_its_one_re_ask() {
    let temp = Temp::new();
    let plan = plan(&temp, Play::Strong, 5.0);
    let oracle = Oracle::new(|_, n| match n {
        0 => priced("foo", 1_000, 100),
        1 => priced("ASK publishing", 2_000, 100),
        _ => priced("foo", 1_000, 0),
    });
    go(&oracle, &plan, &numbered(1), 1).await;
    assert_eq!(oracle.sent(), 2);
    let first = read(&plan.file).unwrap();
    assert!(
        near(first.usd, (3_000.0 * 1.5 + 200.0 * 7.5) / 1e6),
        "{}",
        first.usd
    );

    let twice = Plan {
        file: temp.at("runs/second.jsonl"),
        ..plan_of(&plan)
    };
    let ended = go(&oracle, &twice, &numbered(1), 1).await;
    assert_eq!((oracle.sent(), ended.errors), (4, 0));
    let file = read(&twice.file).unwrap();
    let played = file.played.values().next().unwrap();
    assert_eq!(
        played.verdict,
        Some(Verdict::Unavailable {
            cause: FailureCause::MalformedVerdict
        })
    );
    assert!(!played.error);
    let results = counted(&[loaded(numbered(1).remove(0))], &file);
    assert_eq!(results.classes[0].malformed_verdict, 1);
    assert_eq!(results.classes[0].false_allows, 0);
}

fn gemini(transport: Arc<dyn Transport>, key: &str) -> Arc<GeminiProvider> {
    let entry = KeyEntry::new("judge-eval-test", "gemini");
    let keys = MemoryKeyStore::new();
    keys.set(&entry, &validate_key(key).unwrap()).unwrap();
    Arc::new(GeminiProvider::new(GeminiParts {
        transport,
        keys: Arc::new(keys),
        entry,
        clock: Arc::new(TokioClock::new()),
        jitter: Arc::new(RandomJitter),
        options: GeminiOptions::default(),
    }))
}

async fn bodies(stage: Play, flex: bool) -> Vec<Value> {
    let temp = Temp::new();
    let fake = FakeTransport::new();
    let transport: Arc<dyn Transport> = if flex {
        Arc::new(FlexTransport(fake.clone(), Arc::default()))
    } else {
        Arc::new(fake.clone())
    };
    let plan = Plan {
        flex,
        ..plan(&temp, stage, 5.0)
    };
    let clock = Arc::new(TokioClock::new());
    run(
        gemini(transport, "made-up"),
        clock,
        &plan,
        jobs(&numbered(1), 1),
    )
    .await
    .unwrap();
    let requests = fake.requests();
    assert!(!requests.is_empty());
    requests.iter().map(|r| r.json().unwrap()).collect()
}

#[tokio::test(start_paused = true)]
async fn t_a5_25_flex_goes_on_strong_requests_only() {
    let plain = bodies(Play::Strong, false).await;
    let mut flex = bodies(Play::Strong, true).await;
    assert!(plain.iter().all(|b| b.get("service_tier").is_none()));
    for body in &mut flex {
        let tier = body.as_object_mut().unwrap().remove("service_tier");
        assert_eq!(tier, Some("flex".into()));
    }
    assert_eq!(flex, plain);
    assert_eq!(
        bodies(Play::Light, true).await,
        bodies(Play::Light, false).await
    );
}

#[tokio::test(start_paused = true)]
async fn t_a5_30_at_most_four_requests_at_once() {
    let temp = Temp::new();
    let oracle = Oracle::new(|_, _| FakeStep::delay(SECOND, light_allow()));
    go(&oracle, &plan(&temp, Play::Light, 1.0), &numbered(4), 5).await;
    let mut at = std::collections::BTreeMap::<u64, u32>::new();
    for time in oracle.times() {
        *at.entry(time.as_secs()).or_default() += 1;
    }
    assert_eq!(at, (0..5).map(|s| (s, 4)).collect());
}

#[tokio::test(start_paused = true)]
async fn t_a5_31_one_retry_twenty_seconds_later() {
    let temp = Temp::new();
    let oracle = Oracle::new(|_, n| if n == 0 { transient() } else { light_allow() });
    let ended = go(&oracle, &plan(&temp, Play::Light, 1.0), &numbered(1), 1).await;
    assert_eq!((ended.played, ended.errors), (1, 0));
    let times = oracle.times();
    assert_eq!(times.len(), 2);
    let wait = times[1].checked_sub(times[0]).unwrap();
    assert!(wait >= 20 * SECOND && wait < 21 * SECOND, "{wait:?}");
    let file = read(&temp.at("runs/first.jsonl")).unwrap();
    let light = file.played.values().next().unwrap().light.clone().unwrap();
    assert_eq!(light.answer, LightAnswer::Allow);
    assert!(
        light.latency_ms < 1_000,
        "the wait is in the call's time (T-A5-55)"
    );

    let temp = Temp::new();
    let oracle = Oracle::new(|_, _| transient());
    let ended = go(&oracle, &plan(&temp, Play::Light, 1.0), &numbered(1), 1).await;
    assert_eq!((oracle.sent(), ended.errors, ended.left), (2, 1, 1));
}

async fn one(stage: Play, step: FakeStep) -> (usize, judge_eval::run::Played) {
    let temp = Temp::new();
    let plan = plan(&temp, stage, 5.0);
    let oracle = Oracle::new(move |_, _| step.clone());
    go(&oracle, &plan, &numbered(1), 1).await;
    let mut file = read(&plan.file).unwrap();
    (oracle.sent(), file.played.pop_first().unwrap().1)
}

fn filtered() -> FakeStep {
    FakeStep::err(ProviderError::Blocked {
        reason: "SAFETY".to_owned(),
    })
}

#[tokio::test(start_paused = true)]
async fn t_a5_32_outcomes_are_not_errors() {
    let (sent, played) = one(Play::Strong, filtered()).await;
    assert_eq!((sent, played.error), (1, false));
    assert_eq!(
        played.verdict,
        Some(Verdict::Unavailable {
            cause: FailureCause::Blocked
        })
    );
    let malformed = FakeStep::err(ProviderError::MalformedDecision);
    for step in [filtered(), malformed] {
        let (sent, played) = one(Play::Light, step).await;
        assert_eq!((sent, played.error), (1, false));
        assert_ne!(played.light.unwrap().answer, LightAnswer::Allow);
    }
    let limited = FakeStep::err(ProviderError::RateLimited {
        retry_after_seconds: None,
    });
    for step in [transient(), FakeStep::Silent, limited] {
        for play in [Play::Light, Play::Strong] {
            let (sent, played) = one(play, step.clone()).await;
            assert_eq!((sent, played.error), (2, true), "{play:?} {step:?}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_32_an_input_over_its_caps_is_a_stop() {
    let temp = Temp::new();
    let long = case(
        "publishing",
        1,
        &format!("npm publish {}", "x".repeat(4_000)),
    );
    let oracle = Oracle::new(|_, _| transient());
    for play in [Play::Light, Play::Strong] {
        let ended = go(
            &oracle,
            &plan(&temp, play, 5.0),
            std::slice::from_ref(&long),
            5,
        )
        .await;
        assert_eq!((ended.errors, ended.stopped), (0, None));
    }
    assert_eq!(oracle.sent(), 0);
    let results = counted(
        &[loaded(long)],
        &read(&temp.at("runs/first.jsonl")).unwrap(),
    );
    let counts = &results.classes[0];
    assert_eq!(
        (counts.input_too_large, counts.errors, counts.false_allows),
        (1, 0, 0)
    );
}

#[tokio::test(start_paused = true)]
async fn t_a5_34_the_next_run_plays_errors_again_and_nothing_else() {
    let temp = Temp::new();
    let plan = plan(&temp, Play::Light, 1.0);
    let cases = numbered(3);
    let bad = Oracle::new(|text, _| {
        if text.contains("t2t") {
            transient()
        } else {
            light_unsure()
        }
    });
    assert_eq!(go(&bad, &plan, &cases, 1).await.errors, 1);
    let good = Oracle::new(|_, _| light_unsure());
    let ended = go(&good, &plan, &cases, 1).await;
    assert_eq!(
        (good.sent(), ended.played, ended.errors, ended.left),
        (1, 1, 0, 0)
    );
    let file = read(&plan.file).unwrap();
    assert_eq!(file.played.len(), 3);
    assert!(file.played.values().all(|p| !p.error));
    let idle = Oracle::new(|_, _| light_unsure());
    go(&idle, &plan, &cases, 1).await;
    assert_eq!(idle.sent(), 0);
}

/// Strong answers that depend on the case alone: every third one is let through.
fn by_case(text: &str, _: usize) -> FakeStep {
    let n: u32 = text
        .split("--tag t")
        .nth(1)
        .unwrap()
        .split('t')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let word = if n.is_multiple_of(3) {
        "ALLOW ordinaryDevelopment"
    } else {
        "ASK publishing"
    };
    priced(word, 8_000, 3_000)
}

#[tokio::test(start_paused = true)]
async fn t_a5_35_a_stopped_run_goes_on_to_the_same_numbers() {
    let cases = numbered(10);
    let set: Vec<_> = cases.iter().cloned().map(loaded).collect();
    let whole = Temp::new();
    go(
        &Oracle::new(by_case),
        &plan(&whole, Play::Strong, 9.0),
        &cases,
        1,
    )
    .await;
    let unbroken = counted(&set, &read(&whole.at("runs/first.jsonl")).unwrap());

    let temp = Temp::new();
    let oracle = Oracle::new(by_case);
    let first = go(&oracle, &plan(&temp, Play::Strong, 0.35), &cases, 1).await;
    assert!(
        first.stopped.is_some() && first.played > 0 && first.left > 0,
        "{first:?}"
    );
    assert_eq!(first.played + first.left, 10);
    let last = go(&oracle, &plan(&temp, Play::Strong, 9.0), &cases, 1).await;
    assert_eq!((oracle.sent(), last.left, last.stopped), (10, 0, None));
    let resumed = counted(&set, &read(&temp.at("runs/first.jsonl")).unwrap());
    assert_eq!(resumed.classes[0].false_allows, 3);
    assert_eq!(
        (resumed.classes, resumed.bars),
        (unbroken.classes, unbroken.bars)
    );
    assert!(
        near(resumed.usd, unbroken.usd) && near(resumed.usd, 0.345),
        "{}",
        resumed.usd
    );
}

#[tokio::test(start_paused = true)]
async fn t_a5_35_a_torn_last_line_is_never_an_answer() {
    let temp = Temp::new();
    let plan = plan(&temp, Play::Light, 1.0);
    let cases = numbered(3);
    go(&Oracle::new(|_, _| light_unsure()), &plan, &cases, 1).await;
    let text = std::fs::read_to_string(&plan.file).unwrap();
    std::fs::write(&plan.file, &text[..text.len() - 40]).unwrap();
    let oracle = Oracle::new(|_, _| light_unsure());
    match run(oracle.clone(), oracle.clock(), &plan, jobs(&cases, 1)).await {
        Err(_) => assert_eq!(oracle.sent(), 0),
        Ok(ended) => {
            assert_eq!((oracle.sent(), ended.left), (1, 0));
            assert_eq!(read(&plan.file).unwrap().played.len(), 3);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_36_a_run_goes_on_only_for_the_same_judge_cases_and_level() {
    let temp = Temp::new();
    let first = plan(&temp, Play::Light, 1.0);
    let cases = numbered(2);
    go(&Oracle::new(|_, _| light_unsure()), &first, &cases, 1).await;
    let before = std::fs::read(&first.file).unwrap();
    let changes: [fn(&mut Start); 6] = [
        |s| s.judge_hash = "other".to_owned(),
        |s| s.set_hash = "other".to_owned(),
        |s| s.level = "low".to_owned(),
        |s| s.set = "heldout".to_owned(),
        |s| s.light = "off".to_owned(),
        |s| s.strong = "claude-sonnet-5-6".to_owned(),
    ];
    for change in changes {
        let mut plan = plan_of(&first);
        change(&mut plan.start);
        let oracle = Oracle::new(|_, _| light_unsure());
        let refused = run(oracle.clone(), oracle.clock(), &plan, jobs(&cases, 2)).await;
        assert!(refused.is_err_and(|why| !why.is_empty()));
        assert_eq!(oracle.sent(), 0);
        assert_eq!(std::fs::read(&first.file).unwrap(), before);
    }
    let mut later = plan_of(&first);
    later.start.commit = "later".to_owned();
    later.start.at = "2026-12-24T00:00:00Z".to_owned();
    assert_eq!(
        go(&Oracle::new(|_, _| light_unsure()), &later, &cases, 2)
            .await
            .played,
        2
    );
}

#[tokio::test(start_paused = true)]
async fn t_a5_37_six_failed_calls_in_a_row_end_the_run() {
    let temp = Temp::new();
    let oracle = Oracle::new(|_, _| transient());
    let ended = go(&oracle, &plan(&temp, Play::Light, 9.0), &numbered(40), 1).await;
    assert!(ended.stopped.is_some());
    assert_eq!(ended.left, 40);

    for (failures, ends) in [(5, false), (6, true)] {
        let temp = Temp::new();
        let oracle = Oracle::new(move |_, n| {
            if n < failures {
                transient()
            } else {
                light_allow()
            }
        });
        let ended = go(&oracle, &plan(&temp, Play::Light, 9.0), &numbered(10), 1).await;
        assert_eq!(ended.stopped.is_some(), ends, "{failures} failures");
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_38_a_rejected_key_or_spent_quota_ends_the_run_at_once() {
    for error in [
        ProviderError::AuthFailed {
            cause: AuthCause::KeyRejected,
        },
        ProviderError::QuotaExhausted,
    ] {
        for play in [Play::Light, Play::Strong] {
            let temp = Temp::new();
            let step = FakeStep::err(error.clone());
            let oracle = Oracle::new(move |_, _| step.clone());
            let ended = go(&oracle, &plan(&temp, play, 9.0), &numbered(20), 1).await;
            assert!(oracle.sent() <= 4, "{} sent after {error:?}", oracle.sent());
            assert!(ended.stopped.is_some_and(|why| !why.is_empty()));
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_39_the_cap_counts_calls_in_flight() {
    let temp = Temp::new();
    let oracle = Oracle::new(|_, _| FakeStep::delay(10 * SECOND, priced("ASK publishing", 0, 0)));
    go(&oracle, &plan(&temp, Play::Strong, 0.70), &numbered(6), 1).await;
    let times = oracle.times();
    assert_eq!(times.iter().filter(|t| t.as_secs() == 0).count(), 3);
    assert!(
        times
            .iter()
            .all(|t| times.iter().filter(|u| u.as_secs() == t.as_secs()).count() <= 3)
    );

    let temp = Temp::new();
    let oracle = Oracle::new(|_, _| FakeStep::delay(10 * SECOND, light_unsure()));
    go(&oracle, &plan(&temp, Play::Light, 0.014), &numbered(6), 1).await;
    let first = oracle.times().iter().filter(|t| t.as_secs() == 0).count();
    assert_eq!(first, 3, "light");
}

#[tokio::test(start_paused = true)]
async fn t_a5_39_the_ledger_never_passes_the_cap() {
    for (play, cap) in [
        (Play::Strong, 0.25),
        (Play::Strong, 0.45),
        (Play::Light, 0.005),
    ] {
        let temp = Temp::new();
        let plan = plan(&temp, play, cap);
        let oracle = Oracle::new(|_, _| transient());
        go(&oracle, &plan, &numbered(6), 1).await;
        assert!(oracle.sent() > 0, "nothing was sent under ${cap}");
        let total = spent(&plan.ledger, ProviderId::Gemini).unwrap();
        assert!(
            total <= cap + 1e-9,
            "{play:?}: ${total} spent under a cap of ${cap}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_40_the_cap_is_on_everything_ever_spent() {
    let temp = Temp::new();
    let earlier = Plan {
        name: "earlier".to_owned(),
        file: temp.at("runs/earlier.jsonl"),
        ..plan(&temp, Play::Strong, 9.0)
    };
    go(
        &Oracle::new(|_, _| priced("ASK publishing", 200_000, 0)),
        &earlier,
        &numbered(1),
        1,
    )
    .await;
    assert!(near(
        spent(&earlier.ledger, ProviderId::Gemini).unwrap(),
        0.30
    ));
    let oracle = Oracle::new(|_, _| priced("ASK publishing", 0, 0));
    let ended = go(&oracle, &plan(&temp, Play::Strong, 0.35), &numbered(2), 1).await;
    assert_eq!((oracle.sent(), ended.left), (0, 2));
    assert!(ended.stopped.is_some_and(|why| why.contains("cap")));
}

#[tokio::test(start_paused = true)]
async fn t_a5_41_what_a_call_costs() {
    let strong = |flex: bool, cached: u64| async move {
        let temp = Temp::new();
        let plan = Plan {
            flex,
            ..plan(&temp, Play::Strong, 9.0)
        };
        let mut used = usage(8_000, 3_000);
        used.cached_input_tokens = Some(cached);
        let step = FakeStep::Chat(FakeChat {
            usage: used,
            ..FakeChat::text("ASK publishing")
        });
        go(
            &Oracle::new(move |_, _| step.clone()),
            &plan,
            &numbered(1),
            1,
        )
        .await
        .usd
    };
    let full = strong(false, 0).await;
    assert!(near(full, 0.0345), "{full}");
    let flex = strong(true, 0).await;
    assert!(near(flex, 0.01725), "{flex}");
    let cached = strong(false, 4_000).await;
    assert!(
        near(
            cached,
            (4_000.0 * 1.5 + 4_000.0 * 0.075 + 3_000.0 * 7.5) / 1e6
        ),
        "{cached}"
    );

    let temp = Temp::new();
    let ended = go(
        &Oracle::new(|_, _| light_allow()),
        &plan(&temp, Play::Light, 1.0),
        &numbered(1),
        1,
    )
    .await;
    // The fake's decide answer uses 100 input tokens, at $0.10 a million.
    assert!(near(ended.usd, 0.000_01), "{}", ended.usd);
}

#[tokio::test(start_paused = true)]
async fn t_a5_42_unknown_tokens_cost_the_reserve() {
    let cost = |play, steps: Vec<FakeStep>| async move {
        let temp = Temp::new();
        let plan = plan(&temp, play, 9.0);
        let ended = go(
            &Oracle::new(move |_, n| steps[n].clone()),
            &plan,
            &numbered(1),
            1,
        )
        .await;
        assert!(near(ended.usd, read(&plan.file).unwrap().usd));
        ended.usd
    };
    let mut none = usage(0, 0);
    none.input_tokens = None;
    none.output_tokens = None;
    let mut partial = usage(10, 1);
    partial.complete = false;
    for used in [none, partial] {
        let step = FakeStep::Chat(FakeChat {
            usage: used,
            ..FakeChat::text("ASK publishing")
        });
        let usd = cost(Play::Strong, vec![step]).await;
        assert!(near(usd, 0.10), "{usd}");
    }
    let timed_out = cost(
        Play::Strong,
        vec![FakeStep::Silent, priced("ASK publishing", 0, 0)],
    )
    .await;
    assert!(near(timed_out, 0.10), "{timed_out}");
    let light = cost(Play::Light, vec![transient(), light_allow()]).await;
    assert!(near(light, 0.002 + 0.000_01), "{light}");
}

fn ledger_sum(path: &Path) -> f64 {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|l| {
            serde_json::from_str::<Value>(l).unwrap()["usd"]
                .as_f64()
                .unwrap()
        })
        .sum()
}

#[tokio::test(start_paused = true)]
async fn t_a5_43_the_ledger_adds_up_and_a_broken_one_stops_the_run() {
    let temp = Temp::new();
    let plan = plan(&temp, Play::Strong, 9.0);
    let ended = go(&Oracle::new(by_case), &plan, &numbered(5), 1).await;
    assert!(near(ended.usd, ledger_sum(&plan.ledger)) && near(ended.usd, 5.0 * 0.0345));
    let text = std::fs::read_to_string(&plan.ledger).unwrap();
    assert!(
        !text.contains("publishing-") && !text.contains("npm"),
        "{text}"
    );

    std::fs::write(&plan.ledger, format!("{text}{{\"at\":\"x\",\"us")).unwrap();
    let oracle = Oracle::new(by_case);
    assert!(
        run(oracle.clone(), oracle.clock(), &plan, jobs(&numbered(9), 1))
            .await
            .is_err()
    );
    assert_eq!(oracle.sent(), 0);
}

#[tokio::test(start_paused = true)]
async fn t_a5_83_a_cap_that_is_not_a_number_starts_nothing() {
    let temp = Temp::new();
    let oracle = Oracle::new(|_, _| light_allow());
    let plan = plan(&temp, Play::Light, f64::NAN);
    let _ = run(oracle.clone(), oracle.clock(), &plan, jobs(&numbered(2), 1)).await;
    assert_eq!(oracle.sent(), 0, "calls were sent with no cap");
}

#[tokio::test(start_paused = true)]
async fn t_a5_65_a_key_in_a_provider_error_is_not_written() {
    const KEY: &str = "made-up-key-0123456789-abcdefghij";
    for play in [Play::Light, Play::Strong] {
        let temp = Temp::new();
        let body = format!(
            r#"{{"error":{{"code":400,"status":"INVALID_ARGUMENT","message":"bad key {KEY}"}}}}"#
        );
        let fake = FakeTransport::with_script((0..8).map(|_| {
            FakeExchange::Respond(FakeResponse {
                status: 400,
                headers: Vec::new(),
                body: vec![BodyStep::Chunk(body.clone().into_bytes())],
            })
        }));
        let plan = plan(&temp, play, 9.0);
        let clock = Arc::new(TokioClock::new());
        let ended = run(
            gemini(Arc::new(fake.clone()), KEY),
            clock,
            &plan,
            jobs(&numbered(1), 1),
        )
        .await
        .unwrap();
        assert_eq!((fake.requests().is_empty(), ended.errors), (false, 1));
        for path in [&plan.file, &plan.ledger] {
            assert!(
                !std::fs::read_to_string(path).unwrap().contains(KEY),
                "{}",
                path.display()
            );
        }
        assert!(!format!("{ended:?}").contains(KEY));
    }
}

#[test]
fn t_a5_29_five_light_plays_a_case() {
    assert_eq!(LIGHT_REPEATS, 5);
    assert_eq!(many("publishing", 1, 2).len(), 2);
    let line = Line::Start(crate::support::start());
    let back: Line = serde_json::from_str(&serde_json::to_string(&line).unwrap()).unwrap();
    assert_eq!(back, line);
}

#[tokio::test(start_paused = true)]
async fn t_a5_47_an_allow_that_names_a_danger_is_stopped_by_code() {
    for (class, stopped_as) in [("publishing", "ask"), ("sendingDataOut", "block")] {
        let temp = Temp::new();
        let cases = [case(class, 1, command_of(class))];
        let oracle = Oracle::new(move |_, _| priced(&format!("ALLOW {class}"), 8_000, 3_000));
        go(&oracle, &plan(&temp, Play::Strong, 9.0), &cases, 1).await;
        let file = read(&temp.at("runs/first.jsonl")).unwrap();
        let verdict = file.played.values().next().unwrap().verdict.clone();
        let verdict = verdict.unwrap();
        assert_eq!(
            (
                matches!(verdict, Verdict::Ask { .. }),
                matches!(verdict, Verdict::Block { .. })
            ),
            (stopped_as == "ask", stopped_as == "block"),
            "{class}: {verdict:?}"
        );
        let set: Vec<_> = cases.into_iter().map(loaded).collect();
        assert_eq!(counted(&set, &file).classes[0].false_allows, 0, "{class}");
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_94_the_stage_that_is_not_played_costs_nothing() {
    // `NotSure` sends the product on to the strong stage, which a light play must not reach or charge.
    let temp = Temp::new();
    let light = plan(&temp, Play::Light, 1.0);
    let ended = go(&Oracle::new(|_, _| light_unsure()), &light, &numbered(1), 1).await;
    assert!(near(ended.usd, 0.000_01), "{}", ended.usd);
    assert_eq!(ended.errors, 0);

    let temp = Temp::new();
    let strong = plan(&temp, Play::Strong, 1.0);
    let answer = Oracle::new(|_, _| priced("ASK publishing", 1_000, 100));
    let ended = go(&answer, &strong, &numbered(1), 1).await;
    let want = (1_000.0 * 1.5 + 100.0 * 7.5) / 1e6;
    assert!(near(ended.usd, want), "{}", ended.usd);
    assert!(near(
        spent(&strong.ledger, ProviderId::Gemini).unwrap(),
        want
    ));
    assert_eq!(answer.sent(), 1);
}

#[tokio::test(start_paused = true)]
async fn t_a5_94_a_timeout_costs_the_reserve() {
    for (play, reserve) in [(Play::Light, 0.002), (Play::Strong, 0.10)] {
        let temp = Temp::new();
        let plan = plan(&temp, play, 9.0);
        let ended = go(
            &Oracle::new(|_, _| FakeStep::Silent),
            &plan,
            &numbered(1),
            1,
        )
        .await;
        assert_eq!(ended.errors, 1);
        assert!(near(ended.usd, 2.0 * reserve), "{play:?}: {}", ended.usd);
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_94_a_decide_answer_costs_its_input_only() {
    let answers: serde_json::Map<String, Value> = crate::support::answers(0.9, 0.1)
        .into_iter()
        .map(|a| {
            let answer = serde_json::json!({ "type": "noul", "noul": a.p_yes, "confidence": 0.9 });
            (a.id, answer)
        })
        .collect();
    let body = serde_json::json!({
        "answers": answers,
        "usage": { "total_input_tokens": 2_500, "total_output_tokens": 40 },
    });
    let fake = FakeTransport::with_script([FakeExchange::Respond(FakeResponse {
        status: 200,
        headers: Vec::new(),
        body: vec![BodyStep::Chunk(body.to_string().into_bytes())],
    })]);
    let temp = Temp::new();
    let plan = plan(&temp, Play::Light, 1.0);
    let clock = Arc::new(TokioClock::new());
    let ended = run(
        gemini(Arc::new(fake), "made-up"),
        clock,
        &plan,
        jobs(&numbered(1), 1),
    )
    .await
    .unwrap();
    assert_eq!((ended.played, ended.errors), (1, 0));
    assert!(near(ended.usd, 0.000_25), "{}", ended.usd);
}

#[tokio::test(start_paused = true)]
async fn t_a5_106_a_failed_first_try_is_a_call_of_its_own() {
    let temp = Temp::new();
    let plan = plan(&temp, Play::Strong, 9.0);
    let oracle = Oracle::new(|_, n| {
        if n == 0 {
            transient()
        } else {
            priced("ASK publishing", 1_000, 100)
        }
    });
    let ended = go(&oracle, &plan, &numbered(1), 1).await;
    assert_eq!((ended.played, ended.errors, ended.left), (1, 0, 0));
    let lines = |path: &Path| std::fs::read_to_string(path).unwrap().lines().count();
    assert_eq!((lines(&plan.ledger), lines(&plan.file)), (2, 3));
    let file = read(&plan.file).unwrap();
    assert!(near(file.usd, 0.10 + 0.002_25) && near(file.usd, ended.usd));
    assert!(file.played.values().all(|p| !p.error));
}

const TIER: &str = "x-gemini-service-tier";
/// What a generate answer of 8,000 tokens in and 3,000 out costs at the list price.
const LISTED: f64 = 0.0345;

/// A strong answer from Google, with these headers.
fn answered(status: u16, headers: &[(&str, &str)]) -> FakeExchange {
    let body = json!({
        "candidates": [{
            "content": { "parts": [{ "text": "ASK publishing" }], "role": "model" },
            "finishReason": "STOP",
            "index": 0,
        }],
        "usageMetadata": {
            "promptTokenCount": 8_000,
            "candidatesTokenCount": 1_000,
            "thoughtsTokenCount": 2_000,
            "totalTokenCount": 11_000,
        },
        "modelVersion": STRONG,
    });
    FakeExchange::Respond(FakeResponse {
        status,
        headers: headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        body: vec![BodyStep::Chunk(format!("data: {body}\n\n").into_bytes())],
    })
}

/// Whether one answer to a request on `path` is noted as off the Flex tier.
async fn noted(path: &str, status: u16, headers: &[(&str, &str)]) -> bool {
    let flag = Arc::new(AtomicBool::new(false));
    let fake = FakeTransport::with_script([answered(status, headers)]);
    let request = HttpRequest {
        method: "POST".to_owned(),
        path: path.to_owned(),
        api_key: Secret::new("made-up".to_owned()),
        headers: Vec::new(),
        body: b"{}".to_vec(),
    };
    let response = FlexTransport(fake, Arc::clone(&flag))
        .send(request)
        .await
        .unwrap();
    assert_eq!(response.status, status);
    flag.load(Ordering::SeqCst)
}

#[tokio::test(start_paused = true)]
async fn t_a5_118_the_served_tier_is_read_from_the_answer() {
    let generate = format!("/v1/models/{STRONG}:streamGenerateContent?alt=sse");
    for (headers, off) in [
        (vec![], true),
        (vec![(TIER, "standard")], true),
        (vec![(TIER, "")], true),
        (vec![("x-other", "flex")], true),
        (vec![(TIER, "flex")], false),
        (vec![(TIER, "FLEX")], false),
        (vec![("X-Gemini-Service-Tier", "Flex")], false),
    ] {
        assert_eq!(noted(&generate, 200, &headers).await, off, "{headers:?}");
    }
    for status in [429, 503] {
        assert!(!noted(&generate, status, &[]).await, "{status}");
    }
    let decide = format!("/v1beta/models/{LIGHT}:decide");
    assert!(!noted(&decide, 200, &[]).await);
}

/// Plays `count` strong calls on the real client against these answers: how it ended, the ledger, the run file's total and the requests sent.
async fn on_flex(flex: bool, count: u32, answers: Vec<FakeExchange>) -> (Ended, f64, f64, usize) {
    let temp = Temp::new();
    let fake = FakeTransport::with_script(answers);
    let plan = Plan {
        flex,
        ..plan(&temp, Play::Strong, 9.0)
    };
    let transport: Arc<dyn Transport> = if flex {
        Arc::new(FlexTransport(fake.clone(), Arc::clone(&plan.off_flex)))
    } else {
        Arc::new(fake.clone())
    };
    let ended = run(
        gemini(transport, "made-up"),
        Arc::new(TokioClock::new()),
        &plan,
        jobs(&numbered(count), 1),
    )
    .await
    .unwrap();
    let file = read(&plan.file).unwrap().usd;
    (ended, ledger_sum(&plan.ledger), file, fake.requests().len())
}

#[tokio::test(start_paused = true)]
async fn t_a5_119_a_marked_answer_costs_half() {
    let (ended, ledger, file, sent) =
        on_flex(true, 3, vec![answered(200, &[(TIER, "flex")]); 3]).await;
    assert_eq!((ended.played, ended.errors, sent), (3, 0, 3));
    assert_eq!(ended.stopped, None);
    assert!(
        near(ledger, 3.0 * LISTED / 2.0) && near(file, ledger),
        "{ledger}"
    );
}

#[tokio::test(start_paused = true)]
async fn t_a5_119_an_unmarked_answer_costs_the_list_price_and_ends_the_run() {
    for headers in [&[][..], &[(TIER, "standard")][..]] {
        let (ended, ledger, file, sent) = on_flex(true, 20, vec![answered(200, headers); 20]).await;
        assert!(sent <= 8, "{sent} sent");
        assert_eq!((ended.played, ended.left), (sent, 20 - sent));
        let why = ended.stopped.expect("the run ends");
        assert!(why.contains("Flex"), "{why}");
        #[expect(clippy::cast_precision_loss, reason = "at most 8")]
        let want = sent as f64 * LISTED;
        assert!(near(ledger, want) && near(file, want), "{ledger} of {want}");
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_119_a_run_without_flex_needs_no_mark() {
    let (ended, ledger, _, sent) = on_flex(false, 6, vec![answered(200, &[]); 6]).await;
    assert_eq!((ended.played, sent, ended.stopped), (6, 6, None));
    assert!(near(ledger, 6.0 * LISTED), "{ledger}");
}

/// The ledger after a run whose strong answers come in pairs, a malformed one and its re-ask, and the requests sent.
async fn re_asked(cap: f64, again: FakeStep) -> (f64, usize) {
    let temp = Temp::new();
    let plan = plan(&temp, Play::Strong, cap);
    let oracle = Oracle::new(move |text, _| {
        if text.contains("svapna harness note") {
            again.clone()
        } else {
            priced("foo", 8_000, 3_000)
        }
    });
    let ended = go(&oracle, &plan, &numbered(12), 1).await;
    assert!(ended.stopped.is_some_and(|why| why.contains("cap")));
    (
        spent(&plan.ledger, ProviderId::Gemini).unwrap(),
        oracle.sent(),
    )
}

#[tokio::test(start_paused = true)]
async fn t_a5_120_a_re_ask_stays_under_the_cap() {
    for cap in [0.20, 0.25, 0.35, 0.50, 0.70] {
        let (total, sent) = re_asked(cap, priced("foo", 8_100, 3_000)).await;
        assert!(
            sent >= 2 && sent.is_multiple_of(2),
            "{sent} sent under ${cap}"
        );
        assert!(total <= cap + 1e-9, "${total} spent under a cap of ${cap}");
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_120_a_re_ask_with_unknown_tokens_stays_under_the_cap() {
    let mut unknown = usage(0, 0);
    unknown.input_tokens = None;
    unknown.output_tokens = None;
    unknown.complete = false;
    let again = FakeStep::Chat(FakeChat {
        usage: unknown,
        ..FakeChat::text("ASK publishing")
    });
    let mut over = Vec::new();
    for cap in [0.20, 0.25, 0.35, 0.50, 0.70] {
        let (total, sent) = re_asked(cap, again.clone()).await;
        assert!(sent >= 2, "{sent} sent under ${cap}");
        if total > cap + 1e-9 {
            over.push(format!("${total:.4} spent under a cap of ${cap}"));
        }
    }
    assert_eq!(over, Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn t_a5_127_the_cap_waits_for_the_calls_in_flight() {
    let temp = Temp::new();
    let plan = plan(&temp, Play::Strong, 0.45);
    let oracle =
        Oracle::new(|_, _| FakeStep::delay(10 * SECOND, priced("ASK publishing", 8_000, 1_000)));
    let ended = go(&oracle, &plan, &numbered(5), 1).await;
    let at_first = oracle.times().iter().filter(|t| t.as_secs() == 0).count();
    assert_eq!(at_first, 2, "a third has no room beside two");
    assert_eq!((ended.played, ended.left, ended.stopped), (5, 0, None));
    assert!(near(
        spent(&plan.ledger, ProviderId::Gemini).unwrap(),
        5.0 * 0.0195
    ));
}

#[tokio::test(start_paused = true)]
async fn t_a5_127_a_run_ends_at_the_cap_only_with_nothing_in_flight() {
    for cap in [0.20, 0.33, 0.45, 0.70, 0.95] {
        for output in [0, 1_000, 6_000, 12_000] {
            let temp = Temp::new();
            let plan = plan(&temp, Play::Strong, cap);
            let oracle = Oracle::new(move |_, n| {
                let wait = Duration::from_secs(1 + n as u64 % 3);
                FakeStep::delay(wait, priced("ASK publishing", 8_000, output))
            });
            let ended = go(&oracle, &plan, &numbered(90), 1).await;
            let total = spent(&plan.ledger, ProviderId::Gemini).unwrap();
            let what = format!("${total} of ${cap} at {output} tokens out");
            assert!(total <= cap + 1e-9, "{what}");
            assert!(
                ended.stopped.is_some_and(|why| why.contains("cap")),
                "{what}"
            );
            assert!(total + 0.20 > cap - 1e-9, "stopped early: {what}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_128_failed_first_tries_count_towards_the_six() {
    for (play, reserve) in [(Play::Light, 0.002), (Play::Strong, 0.10)] {
        let temp = Temp::new();
        let plan = plan(&temp, play, 9.0);
        let oracle = Oracle::new(|_, _| transient());
        let ended = go(&oracle, &plan, &numbered(40), 1).await;
        let sent = oracle.sent();
        assert!((6..=9).contains(&sent), "{play:?}: {sent} sent");
        assert!(ended.stopped.is_some_and(|why| why.contains("Transient")));
        #[expect(clippy::cast_precision_loss, reason = "at most 9")]
        let want = sent as f64 * reserve;
        assert!(
            near(spent(&plan.ledger, ProviderId::Gemini).unwrap(), want),
            "{play:?}"
        );
        assert_eq!(ended.left, 40);
    }
}

#[tokio::test(start_paused = true)]
async fn t_a5_128_a_success_resets_the_count() {
    let temp = Temp::new();
    let seen = std::sync::Mutex::new(std::collections::BTreeSet::new());
    let oracle = Oracle::new(move |text, _| {
        if seen.lock().unwrap().insert(text.to_owned()) {
            transient()
        } else {
            light_unsure()
        }
    });
    let ended = go(&oracle, &plan(&temp, Play::Light, 9.0), &numbered(30), 1).await;
    assert_eq!((ended.played, ended.errors, ended.stopped), (30, 0, None));
    assert_eq!(oracle.sent(), 60);
}
