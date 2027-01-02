//! One list of what must stay hidden (T-C1-08), and a key that is replaced or removed while requests run (T-C1-27).

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use svapna_protocol::Secret;
use svapna_provider::clock::BoxFuture;
use svapna_provider::scrub::{KEY_PLACEHOLDER, contains_key, replace_key, scrub, scrub_chunks};
use svapna_provider::{
    AuthCause, BodyStep, Event, FakeExchange, FakeTransport, GeminiOptions, GeminiParts,
    GeminiProvider, Hide as _, HttpRequest, HttpResponse, KeyPattern, KeyStore as _, Provider as _,
    ProviderError, Providers, ResponseBody, Secrets, TokioClock, Transport, TransportError,
};

use crate::p13::{
    Capture, H, canary_key, chunk, entry, event, json_escape_all, last, leak, pass, percent_all,
    raw, respond, simple, sse, steps, text_of,
};

/// What a second provider's key looks like, made up for these cases.
const SHAPE: KeyPattern = KeyPattern {
    prefix: "fk-",
    at_least: 20,
    allowed: |byte| byte.is_ascii_lowercase(),
};

/// A key of that shape that svapna never held.
fn unknown() -> String {
    format!("{}{}", "fk-", "q".repeat(24))
}

/// A held key without a known shape.
fn held() -> String {
    format!("{}{}", "sec-f/", uuid::Uuid::now_v7().simple())
}

fn list(keys: &[&str]) -> Secrets {
    let secrets = Secrets::default();
    secrets.add_pattern(SHAPE);
    for key in keys {
        secrets.add(&Secret::new((*key).to_owned()));
    }
    secrets
}

#[test]
fn t08_every_key_and_shape_is_hidden_in_every_form() {
    let (gemini, other, shaped) = (canary_key(), held(), unknown());
    let secrets = list(&[&gemini, &other]);
    for key in [&gemini, &other] {
        for form in [
            key.clone(),
            percent_all(key),
            json_escape_all(key),
            key.replace('/', "\\/"),
        ] {
            let text = format!("a {form} b");
            assert!(contains_key(&text, &secrets), "{form}");
            assert_eq!(replace_key(&text, &secrets, "#"), "a # b", "{form}");
        }
    }
    let text = format!("{shaped} {gemini}{other} x{shaped}y {shaped}");
    let hidden = replace_key(&text, &secrets, "#");
    assert_eq!(hidden, "# ## x# #", "a shape ends where its letters do");
    let clean = scrub(&text, &secrets);
    assert_eq!(clean.matches(KEY_PLACEHOLDER).count(), 5, "{clean}");
    assert!(!contains_key(&clean, &secrets), "{clean}");
}

#[test]
fn t08_a_shape_needs_its_length() {
    let secrets = list(&[]);
    for (letters, is_hidden) in [(0, false), (19, false), (20, true), (200, true)] {
        let text = format!("fk-{}!", "q".repeat(letters));
        assert_eq!(contains_key(&text, &secrets), is_hidden, "{letters}");
    }
    for text in [
        format!("fk-{}", "Q".repeat(24)),
        format!("fk-{}\u{e9}", "q".repeat(10)),
        "nothing".to_owned(),
        String::new(),
    ] {
        assert!(!contains_key(&text, &secrets), "{text}");
    }
    let nothing = Secrets::default();
    assert!(!contains_key(&unknown(), &nothing), "no shape was added");
}

#[test]
fn t08_places_that_overlap_are_hidden_as_one() {
    let shaped = unknown();
    let secrets = list(&[&shaped, &shaped[..12], &format!("{}!", &shaped[6..])]);
    let text = format!("a {shaped}! b");
    assert_eq!(secrets.ranges(&text), [(2, 2 + shaped.len() + 1)]);
    assert_eq!(replace_key(&text, &secrets, "#"), "a # b");
}

#[test]
fn t08_the_list_is_shared_and_only_grows() {
    let secrets = list(&[]);
    let copy = secrets.clone();
    copy.add(&Secret::new(String::new()));
    assert!(secrets.keys().is_empty(), "an empty key hides nothing");
    let (first, second) = (held(), held());
    for key in [&first, &second, &first] {
        copy.add(&Secret::new(key.clone()));
    }
    let known = secrets.keys();
    let known: Vec<&str> = known.iter().map(Secret::expose).collect();
    assert_eq!(known, [&*first, &*second]);
    let shown = format!("{secrets:?} {:?}", secrets.keys());
    assert!(!contains_key(&shown, &secrets), "{shown}");
}

/// The fixture recorder scrubs whole answers, then refuses a text that still holds a key.
#[test]
fn t08_a_recorded_answer_holds_no_key() {
    let (gemini, other, shaped) = (canary_key(), held(), unknown());
    let secrets = list(&[&gemini, &other]);
    let body = json!({ "error": { "message": format!("{gemini}, {other} and {shaped}.") } });
    let body = body.to_string();
    for at in (0..body.len()).step_by(7) {
        let chunks = [body[..at].to_owned(), body[at..].to_owned()];
        let clean = scrub_chunks(&chunks, &secrets).concat();
        assert!(!contains_key(&clean, &secrets), "{at}: {clean}");
        assert_eq!(clean, scrub(&body, &secrets), "{at}");
    }
    for key in [gemini, other, shaped] {
        let text = format!("{{\"chunks\":[\"{key}\"]}}");
        assert!(contains_key(&text, &secrets), "it would be saved");
    }
}

#[tokio::test(start_paused = true)]
async fn t08_no_error_and_no_log_line_shows_one() {
    let capture = Capture::install();
    let (other, shaped) = (held(), unknown());
    let h = H::new(vec![]);
    let secrets = h.provider.secrets();
    secrets.add_pattern(SHAPE);
    secrets.add(&Secret::new(other.clone()));
    let said = format!("bad {} and {other} and {shaped}", h.key);
    let error = json!({ "error": { "code": 400, "status": said, "message": said } });
    let mut all = String::new();
    for answer in [
        raw(400, &[&error.to_string()]),
        sse(std::slice::from_ref(&error)),
    ] {
        h.fake.push(answer);
        let (events, usage) = h.run_simple().await;
        assert_eq!(
            last(&events),
            &Event::Error(ProviderError::InvalidRequest {
                message: "bad [redacted] and [redacted] and [redacted]".to_owned()
            })
        );
        let failure = usage.failures.last().expect("a failed attempt");
        let hidden = format!("bad {KEY_PLACEHOLDER} and {KEY_PLACEHOLDER} and {KEY_PLACEHOLDER}");
        assert_eq!(failure.provider_message.as_ref(), Some(&hidden));
        assert_eq!(failure.provider_status.as_ref(), Some(&hidden));
        let sent = serde_json::to_string(&events).expect("json");
        let _ = write!(all, "{events:?} {usage:?} {sent}");
    }
    let _ = write!(all, "{:?}", Providers::new(h.provider.clone()));
    all.push_str(&capture.text());
    for key in [&h.key, &other, &shaped] {
        assert!(leak(&all, key).is_none(), "one of the three is shown");
    }
}

fn store(h: &H, key: &str) {
    let key = Secret::new(key.to_owned());
    h.keys.set(&entry(), &key).expect("store the key");
}

fn sent_keys(h: &H) -> Vec<String> {
    let all = h.requests();
    all.iter()
        .map(|request| request.api_key.expose().to_owned())
        .collect()
}

fn retrying() -> Vec<FakeExchange> {
    vec![respond("synthetic-503"), respond("synthetic-text-answer")]
}

#[tokio::test(start_paused = true)]
async fn t27_a_waiting_retry_goes_out_with_the_new_key() {
    let h = H::new(retrying());
    let mut call = h.provider.call(simple(), pass());
    let first = call.events.next().await;
    assert!(matches!(first, Some(Event::Retrying { .. })), "{first:?}");
    let second = canary_key();
    store(&h, &second);
    let events = call.events.collect().await;
    assert!(
        matches!(last(&events), Event::Finished { .. }),
        "{events:?}"
    );
    assert_eq!(sent_keys(&h), [h.key.clone(), second]);
}

#[tokio::test(start_paused = true)]
async fn t27_a_waiting_retry_sends_nothing_once_the_key_is_gone() {
    let h = H::new(retrying());
    let mut call = h.provider.call(simple(), pass());
    assert!(matches!(
        call.events.next().await,
        Some(Event::Retrying { .. })
    ));
    h.keys.delete(&entry()).expect("remove the key");
    let events = call.events.collect().await;
    let missing = ProviderError::AuthFailed {
        cause: AuthCause::KeyMissing,
    };
    assert_eq!(last(&events), &Event::Error(missing));
    assert_eq!(h.requests().len(), 1);
}

/// The network, with a second before each part of an answer.
struct Slow(FakeTransport);

struct SlowBody(Box<dyn ResponseBody>);

impl Transport for Slow {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let sent = self.0.send(request);
        Box::pin(async move {
            let answer = sent.await?;
            Ok(HttpResponse {
                body: Box::new(SlowBody(answer.body)),
                ..answer
            })
        })
    }
}

impl ResponseBody for SlowBody {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        Box::pin(async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            self.0.next_chunk().await
        })
    }
}

/// Another client on the same key, network and list of secrets, whose answers come slowly.
fn slow(h: &H) -> GeminiProvider {
    let parts = GeminiParts {
        transport: Arc::new(Slow(h.fake.clone())),
        keys: Arc::new(h.keys.clone()),
        entry: entry(),
        clock: Arc::new(TokioClock::new()),
        jitter: h.jitter.clone(),
        options: GeminiOptions::default(),
    };
    GeminiProvider::with_secrets(parts, h.provider.secrets().clone())
}

fn two_halves() -> FakeExchange {
    let parts = [
        chunk(&json!([{ "text": "one " }]), None, None),
        chunk(&json!([{ "text": "two" }]), Some("STOP"), None),
    ];
    let body = parts
        .iter()
        .map(|part| BodyStep::Chunk(event(part).into_bytes()));
    steps(200, &[], body.collect())
}

#[tokio::test(start_paused = true)]
async fn t27_a_replaced_key_stays_hidden_and_is_never_sent_again() {
    let h = H::new(vec![two_halves()]);
    let mut keys = vec![h.key.clone()];
    let mut streaming = slow(&h).call(simple(), pass());
    let begun = streaming.events.next().await;
    assert!(matches!(begun, Some(Event::TextDelta { .. })), "{begun:?}");
    for step in ["a second key", "none", "a third key"] {
        if step == "none" {
            h.keys.delete(&entry()).expect("remove the key");
            let (events, usage) = h.run_simple().await;
            assert!(matches!(
                last(&events),
                Event::Error(ProviderError::AuthFailed { .. })
            ));
            assert_eq!(usage.attempts, 0, "{step}");
        } else {
            let key = canary_key();
            store(&h, &key);
            keys.push(key);
            let quoted = json!({ "error": { "code": 400, "message": keys.join(" ") } });
            h.fake.push(raw(400, &[&quoted.to_string()]));
            let (events, usage) = h.run_simple().await;
            let shown = format!("{events:?} {usage:?}");
            for key in &keys {
                assert!(leak(&shown, key).is_none(), "{step}: {}", events.len());
            }
        }
        assert_eq!(
            sent_keys(&h),
            keys,
            "{step}: each key once, the newest last"
        );
        for key in &keys {
            assert!(contains_key(key, h.provider.secrets()), "{step}");
        }
    }
    let rest = streaming.events.collect().await;
    assert!(matches!(last(&rest), Event::Finished { .. }), "{rest:?}");
    assert_eq!(
        text_of(&rest),
        "two",
        "the answer under way ends as it would"
    );
}

#[tokio::test(start_paused = true)]
async fn t27_the_other_providers_client_is_not_touched() {
    let (gemini, claude) = (
        H::new(vec![]),
        H::new(vec![respond("synthetic-text-answer")]),
    );
    let providers =
        Providers::new(gemini.provider.clone()).with_claude(Arc::new(claude.provider.clone()));
    store(&gemini, &canary_key());
    gemini.keys.delete(&entry()).expect("remove the key");
    let request = svapna_provider::CallRequest {
        model: "claude-opus-5-6".to_owned(),
        ..simple()
    };
    let events = providers.call(request, pass()).events.collect().await;
    assert!(
        matches!(last(&events), Event::Finished { .. }),
        "{events:?}"
    );
    assert_eq!(sent_keys(&claude), std::slice::from_ref(&claude.key));
    assert!(gemini.requests().is_empty());
}
