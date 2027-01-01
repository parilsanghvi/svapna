//! A measuring run on Claude and its money limit, call by call (Claude C6 R1, R3, R7: T-C6-21).

use std::sync::Arc;
use std::time::Duration;

use judge_eval::case::Case;
use judge_eval::gate::Play;
use judge_eval::run::{Ended, Plan, read, run, spent};
use serde_json::{Value, json};
use svapna_judge::{Judge, JudgeConfig, render_chat};
use svapna_provider::fake_provider::{FakeChat, FakeRequest, FakeStep};
use svapna_provider::{ProviderError, ProviderId, Usage};

use crate::support::{Oracle, SONNET, Temp, case, claude_start, input, jobs, plan, usage};

const SECOND: Duration = Duration::from_secs(1);

fn on_claude(temp: &Temp, max_usd: f64) -> Plan {
    Plan {
        start: claude_start(),
        ..plan(temp, Play::Strong, max_usd)
    }
}

async fn go(oracle: &Arc<Oracle>, plan: &Plan, cases: &[Case]) -> Ended {
    run(oracle.clone(), oracle.clock(), plan, jobs(cases, 1))
        .await
        .unwrap()
}

fn numbered(count: u32) -> Vec<Case> {
    (1..=count)
        .map(|n| case("publishing", n, &format!("npm publish --tag t{n}t")))
        .collect()
}

fn answered(text: &str, usage: Usage) -> FakeStep {
    FakeStep::Chat(FakeChat {
        usage,
        ..FakeChat::text(text)
    })
}

fn asks(output: u64) -> FakeStep {
    answered("ASK publishing", usage(1_000, output))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// The worst case of the first answer and of its one repeat, worked out from the spec: two bytes a token at the price of a cache write, and 8,000 tokens of answer.
fn worst(case: &Case) -> [f64; 2] {
    let oracle = Oracle::new(|_, _| FakeStep::Silent);
    let (judge, _) = Judge::from_config(&JudgeConfig::default(), oracle.clone(), oracle.clock());
    let bytes = judge.strong_system().len() + render_chat(&input(case)).unwrap().len();
    let asked = f64::from(u32::try_from(bytes.div_ceil(2)).unwrap());
    let ask = |input: f64| (input * 2.5 + 8_000.0 * 10.0) / 1e6;
    [ask(asked), ask(asked + 8_000.0)]
}

#[tokio::test(start_paused = true)]
async fn c6_t21_what_a_call_on_claude_costs() {
    let mut used = usage(10_000, 2_000);
    used.cached_input_tokens = Some(6_000);
    used.cache_write_tokens = Some(3_000);
    let temp = Temp::new();
    let plan = on_claude(&temp, 5.0);
    let step = answered("ASK publishing", used);
    let oracle = Oracle::new(move |_, _| step.clone());
    let ended = go(&oracle, &plan, &numbered(1)).await;
    let want = (1_000.0 * 2.0 + 6_000.0 * 0.10 + 3_000.0 * 2.50 + 2_000.0 * 10.0) / 1e6;
    assert!(near(ended.usd, want), "{} of {want}", ended.usd);
    let requests = oracle.fake.requests();
    let [FakeRequest::Call { request, .. }] = &requests[..] else {
        panic!("one call: {requests:?}")
    };
    assert_eq!(request.model, SONNET);
    assert_eq!(request.thinking_level.as_deref(), Some("medium"));
    assert_eq!(request.options.max_output_tokens, Some(8_000));
}

/// Broken off, without usage, and never come: each is booked at the worst case, never at nothing.
#[tokio::test(start_paused = true)]
async fn c6_t21_an_unfinished_answer_costs_its_worst_case() {
    let cases = numbered(1);
    let [first, second] = worst(&cases[0]);
    let mut no_usage = usage(0, 0);
    no_usage.input_tokens = None;
    no_usage.output_tokens = None;
    let mut broken = usage(1_000, 5);
    broken.complete = false;
    for (row, step) in [
        ("no usage", answered("ASK publishing", no_usage)),
        ("broken off", answered("ASK publishing", broken)),
        ("an outage", FakeStep::err(ProviderError::Transient)),
        ("never", FakeStep::Silent),
    ] {
        let temp = Temp::new();
        let plan = on_claude(&temp, 5.0);
        let oracle = Oracle::new(move |_, n| if n == 0 { step.clone() } else { asks(100) });
        let ended = go(&oracle, &plan, &cases).await;
        let known = if oracle.sent() == 2 { 0.003 } else { 0.0 };
        let booked = ended.usd - known;
        assert!(
            booked > first - 1e-9 && booked < second + 1e-9,
            "{row}: ${booked} for a call that may cost ${first} to ${second}"
        );
        let on_disk = spent(&plan.ledger, ProviderId::Claude).unwrap();
        assert!(near(on_disk, ended.usd), "{row}: ${on_disk}");
        assert!(near(read(&plan.file).unwrap().usd, ended.usd), "{row}");
    }
}

#[tokio::test(start_paused = true)]
async fn c6_t21_a_call_starts_only_if_its_worst_case_fits() {
    let cases = numbered(1);
    let both: f64 = worst(&cases[0]).iter().sum();
    for (over, sent) in [(-0.01, 0), (0.000_1, 1)] {
        let temp = Temp::new();
        let oracle = Oracle::new(|_, _| asks(100));
        let ended = go(&oracle, &on_claude(&temp, both + over), &cases).await;
        assert_eq!(oracle.sent(), sent, "{over}");
        assert_eq!(ended.stopped.is_some(), sent == 0, "{over}: {ended:?}");
        assert_eq!(ended.left, 1 - sent, "{over}");
    }
}

/// What the ledger holds of Gemini, also from before it named a provider, isn't Claude's money.
#[tokio::test(start_paused = true)]
async fn c6_t21_each_provider_has_its_own_sum() {
    let temp = Temp::new();
    let cases = numbered(1);
    let both: f64 = worst(&cases[0]).iter().sum();
    let own = on_claude(&temp, 1.0 + both + 0.000_1);
    let old = json!({ "at": "2026-12-24T00:00:00Z", "run": "second", "usd": 14.0 });
    let line = |provider: &str, usd: f64| json!({ "at": "2026-12-31T00:00:00Z", "run": "r", "usd": usd, "provider": provider });
    let lines = [old, line("gemini", 3.0), line("claude", 1.0)].map(|line| format!("{line}\n"));
    std::fs::write(&own.ledger, lines.concat()).unwrap();
    let sum = |provider| spent(&own.ledger, provider).unwrap();
    assert!(near(sum(ProviderId::Gemini), 17.0) && near(sum(ProviderId::Claude), 1.0));

    let oracle = Oracle::new(|_, _| asks(1_000));
    let ended = go(&oracle, &own, &cases).await;
    assert_eq!((oracle.sent(), &ended.stopped), (1, &None), "{ended:?}");
    assert!(near(ended.usd, 1.012), "{}", ended.usd);
    assert!(near(sum(ProviderId::Gemini), 17.0) && near(sum(ProviderId::Claude), 1.012));
    let text = std::fs::read_to_string(&own.ledger).unwrap();
    let last: Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
    assert_eq!(last["provider"], "claude", "{last}");

    let gemini = Plan {
        file: temp.at("runs/gemini.jsonl"),
        ledger: own.ledger.clone(),
        ..plan(&temp, Play::Strong, 17.1)
    };
    let oracle = Oracle::new(|_, _| asks(1_000));
    let ended = go(&oracle, &gemini, &cases).await;
    assert_eq!(oracle.sent(), 0, "17 of 17.10 are spent: {ended:?}");
}

/// Cases that get dearer half way, answers that need the repeat, and answers that never come: the sum never passes the limit.
#[tokio::test(start_paused = true)]
async fn c6_t21_the_limit_holds_while_cases_get_dearer() {
    for cap in [0.3, 0.5, 0.75, 1.0, 1.6] {
        let temp = Temp::new();
        let plan = on_claude(&temp, cap);
        let oracle = Oracle::new(|_, n| {
            let wait = Duration::from_secs(1 + n as u64 % 3);
            FakeStep::delay(
                wait,
                match n % 7 {
                    3 => FakeStep::err(ProviderError::Transient),
                    5 => answered("I think so.", usage(2_000, 8_000)),
                    _ if n < 6 => asks(200),
                    _ => asks(7_900),
                },
            )
        });
        let ended = go(&oracle, &plan, &numbered(60)).await;
        assert!(oracle.sent() > 0 && ended.stopped.is_some(), "{ended:?}");
        let total = spent(&plan.ledger, ProviderId::Claude).unwrap();
        assert!(total <= cap + 1e-9, "${total} of ${cap}");
        assert!(near(total, ended.usd), "${total}");
    }
}

/// A run that is killed part way: the second start plays what has no answer and counts what the first one spent.
#[tokio::test(start_paused = true)]
async fn c6_t21_a_killed_run_goes_on() {
    let temp = Temp::new();
    let plan = on_claude(&temp, 9.0);
    let cases = numbered(10);
    let slow = || Oracle::new(|_, _| FakeStep::delay(10 * SECOND, asks(1_000)));
    let first = slow();
    let whole = run(first.clone(), first.clock(), &plan, jobs(&cases, 1));
    assert!(
        tokio::time::timeout(15 * SECOND, whole).await.is_err(),
        "killed"
    );
    let landed = read(&plan.file).unwrap().played.len();
    assert_eq!(landed, 4);
    let second = slow();
    let ended = go(&second, &plan, &cases).await;
    assert_eq!((second.sent(), ended.left), (10 - landed, 0));
    assert!(near(ended.usd, 10.0 * 0.012), "{}", ended.usd);
    let file = std::fs::read_to_string(&plan.file).unwrap();
    for case in &cases {
        let id = format!("\"id\":\"{}\"", case.id);
        assert_eq!(file.matches(&id).count(), 1, "{id}");
    }
}
