//! Who answers a model's name (T-C1-01 to 04).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::json;
use svapna_provider::clock::BoxFuture;
use svapna_provider::gemini::model::is_valid_model_name;
use svapna_provider::{
    CallRequest, Event, FakeExchange, FakeTransport, GeminiOptions, GeminiParts, GeminiProvider,
    HttpRequest, HttpResponse, KeyStore as _, MemoryKeyStore, Provider as _, ProviderError,
    ProviderId, Providers, RetryPolicy, TokioClock, Transport, TransportError, provider_of,
};
use tokio::task::JoinSet;

use crate::a2::{self, Half, light_request};
use crate::p13::{H, canary_key, chunk, entry, last, looked, pass, request, simple, sse, user};

const CLAUDE: &str = "claude-opus-5-6";
const GEMINI: &str = "gemini-helium";

#[test]
fn t01_the_name_decides_the_provider() {
    for name in [CLAUDE, "claude-", "claude-anything_new.1"] {
        assert_eq!(provider_of(name), ProviderId::Claude, "{name}");
    }
    for name in [
        "claude",
        "Claude-opus-5-6",
        "claude_x",
        "my-claude-x",
        "anthropic.claude-x",
        " claude-x",
        GEMINI,
        "gpt-x",
        "",
    ] {
        assert_eq!(provider_of(name), ProviderId::Gemini, "{name:?}");
    }
    for (id, name) in [
        (ProviderId::Gemini, "gemini"),
        (ProviderId::Claude, "claude"),
    ] {
        assert_eq!((id.as_str(), &*id.to_string()), (name, name));
        assert_eq!(serde_json::to_value(id).expect("json"), json!(name));
    }
}

#[test]
fn t01_one_rule_for_a_valid_name() {
    for (tail, is_valid) in [
        ("a", true),
        ("opus-5-6", true),
        ("a_b.c", true),
        ("a/b", false),
        ("..", false),
        ("a?b", false),
        ("a#b", false),
        ("a%2fb", false),
        ("a b", false),
        ("\u{e9}", false),
    ] {
        for family in ["claude-", "gemini-"] {
            let name = format!("{family}{tail}");
            assert_eq!(is_valid_model_name(&name), is_valid, "{name}");
        }
    }
}

fn asking(model: &str) -> CallRequest {
    CallRequest {
        model: model.to_owned(),
        ..simple()
    }
}

#[tokio::test(start_paused = true)]
async fn t02_a_claude_name_without_a_client_finds_no_model() {
    let h = H::new(vec![]);
    let providers = Providers::new(h.provider.clone());
    for model in [CLAUDE, "claude-", "claude-a/b"] {
        let call = providers.call(asking(model), pass());
        let events = call.events.collect().await;
        assert_eq!(
            events,
            [Event::Error(ProviderError::ModelNotFound)],
            "{model}"
        );
        assert_eq!(call.usage.get().attempts, 0, "{model}: nothing to pay for");
        let counted = providers.count(asking(model), &looked()).await;
        assert_eq!(counted, Err(ProviderError::ModelNotFound), "{model}");
        let mut question = light_request(RetryPolicy::None, 5);
        model.clone_into(&mut question.model);
        let decide = providers.decide(question, pass());
        assert_eq!(
            decide.future.await,
            Err(ProviderError::ModelNotFound),
            "{model}"
        );
        assert_eq!(decide.usage.get().attempts, 0, "{model}");
        assert!(!providers.capabilities(model).decide, "{model}");
        assert!(!providers.counts_judged(model), "{model}");
    }
    assert!(h.requests().is_empty(), "{:?}", h.requests());
    assert!(h.provider.secrets().keys().is_empty(), "no key was read");
}

/// Answers each request by its own number, `base` higher, and notes what it saw.
struct Echo {
    base: u64,
    seen: Mutex<Vec<(String, u64)>>,
}

impl Echo {
    fn new(base: u64) -> Arc<Self> {
        Arc::new(Self {
            base,
            seen: Mutex::default(),
        })
    }

    fn seen(&self) -> Vec<(String, u64)> {
        let mut seen = self
            .seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        seen.sort();
        seen
    }

    fn client(self: &Arc<Self>) -> GeminiProvider {
        let keys = MemoryKeyStore::new();
        keys.set(&entry(), &canary_key().into()).expect("a key");
        GeminiProvider::new(GeminiParts {
            transport: self.clone(),
            keys: Arc::new(keys),
            entry: entry(),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::new(Half),
            options: GeminiOptions::default(),
        })
    }
}

fn number_in(text: &str) -> u64 {
    let after = text.split_once("number=").expect("a numbered request").1;
    let end = after.find(';').expect("its end");
    after[..end].parse().expect("a number")
}

impl Transport for Echo {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let number = number_in(&String::from_utf8_lossy(&request.body));
        let (path, tokens) = (request.path.clone(), self.base + number);
        let exchange = if path.contains(":countTokens") {
            a2::raw(200, &json!({ "totalTokens": tokens }).to_string())
        } else {
            let usage = json!({
                "promptTokenCount": tokens, "candidatesTokenCount": 1, "totalTokenCount": tokens + 1
            });
            sse(&[chunk(
                &json!([{ "text": tokens.to_string() }]),
                Some("STOP"),
                Some(&usage),
            )])
        };
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((path, number));
        // Every second request answers later, so that answers overtake each other.
        let wait = Duration::from_millis(100 * (number % 2 + 1));
        FakeTransport::with_script([FakeExchange::After(wait, Box::new(exchange))]).send(request)
    }
}

/// Forty calls and counts at once, for the two providers in turn.
#[tokio::test(start_paused = true)]
async fn t03_each_request_goes_to_its_own_models_client() {
    let (gemini, claude) = (Echo::new(1_000), Echo::new(500_000));
    let providers = Providers::new(gemini.client()).with_claude(Arc::new(claude.client()));
    let mut running = JoinSet::new();
    for number in 0..40_u64 {
        let (is_claude, is_count) = (number % 2 == 1, number % 4 >= 2);
        let mut asked = request(vec![user(&format!("number={number};"))]);
        let model = if is_claude { CLAUDE } else { GEMINI };
        model.clone_into(&mut asked.model);
        let providers = providers.clone();
        running.spawn(async move {
            let base = if is_claude { 500_000 } else { 1_000 };
            let want = base + number;
            if is_count {
                assert_eq!(
                    providers.count(asked, &looked()).await,
                    Ok(want),
                    "{number}"
                );
                return;
            }
            let call = providers.call(asked, pass());
            let events = call.events.collect().await;
            assert!(matches!(last(&events), Event::Finished { .. }), "{number}");
            assert_eq!(call.usage.get().input_tokens, Some(want), "{number}");
            assert_eq!(crate::p13::text_of(&events), want.to_string(), "{number}");
        });
    }
    while let Some(ended) = running.join_next().await {
        ended.expect("its own answer");
    }
    for (echo, model, first) in [(gemini, GEMINI, 0), (claude, CLAUDE, 1)] {
        let mut want: Vec<(String, u64)> = (first..40)
            .step_by(2)
            .map(|number| {
                let method = if number % 4 >= 2 {
                    "countTokens"
                } else {
                    "streamGenerateContent?alt=sse"
                };
                (format!("/v1/models/{model}:{method}"), number)
            })
            .collect();
        want.sort();
        assert_eq!(echo.seen(), want, "{model}");
    }
}

#[tokio::test(start_paused = true)]
async fn t03_a_decision_on_a_claude_name_never_asks_gemini() {
    let gemini = a2::Dh::new(vec![a2::respond("decide-recorded-a0")]);
    let claude = a2::Dh::new(vec![]);
    let providers =
        Providers::new(gemini.provider.clone()).with_claude(Arc::new(claude.provider.clone()));
    let mut question = light_request(RetryPolicy::None, 5);
    CLAUDE.clone_into(&mut question.model);
    let refused = providers.decide(question, pass()).future.await;
    assert!(
        matches!(refused, Err(ProviderError::InvalidRequest { .. })),
        "its client can't decide: {refused:?}"
    );
    assert!(gemini.requests().is_empty() && claude.requests().is_empty());
    let decided = providers.decide(light_request(RetryPolicy::None, 5), pass());
    assert!(decided.future.await.is_ok());
    assert_eq!((gemini.requests().len(), claude.requests().len()), (1, 0));
}

#[tokio::test(start_paused = true)]
async fn t03_a_dropped_stream_ends_its_own_request_only() {
    let (gemini, claude) = (
        H::new(vec![FakeExchange::Stall]),
        H::new(vec![FakeExchange::Stall]),
    );
    let providers =
        Providers::new(gemini.provider.clone()).with_claude(Arc::new(claude.provider.clone()));
    let mut calls = [GEMINI, CLAUDE].map(|model| providers.call(asking(model), pass()));
    for call in &mut calls {
        let nothing = tokio::time::timeout(Duration::from_secs(1), call.events.next()).await;
        assert!(nothing.is_err(), "{nothing:?}");
    }
    let held = || (gemini.fake.in_flight(), claude.fake.in_flight());
    assert_eq!(held(), (1, 1));
    let [of_gemini, of_claude] = calls;
    drop(of_gemini.events);
    assert_eq!(held(), (0, 1));
    drop(of_claude.events);
    assert_eq!(held(), (0, 0));
    assert_eq!(of_gemini.usage.get().attempts, 1);
}

#[test]
fn t04_what_gemini_sells_is_as_before() {
    let transport = Echo::new(0);
    let gemini = transport.client();
    let providers = Providers::new(gemini.clone());
    for model in [
        GEMINI,
        "gemini-4-hydrogen",
        "gemini-decision-1",
        "gemini-decision-2",
        "gemini-9-unlisted",
    ] {
        let able = providers.capabilities(model);
        assert_eq!(able, gemini.capabilities(model), "{model}");
        assert!(able.flex, "{model}");
        assert_eq!(able.max_output_tokens, None, "{model}");
    }
}
