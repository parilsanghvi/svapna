//! What stays hidden: reasoning, keys, ids, and any other login (T-C2-27, 38, 41).

use std::fmt::Write as _;
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use svapna_protocol::Secret;
use svapna_provider::clock::BoxFuture;
use svapna_provider::scrub::{contains_key, scrub_chunks};
use svapna_provider::{
    AuthCause, Event, HttpRequest, HttpResponse, KeyStore as _, Provider as _, ProviderError,
    Transport, TransportError,
};

use crate::cl::{
    Cl, OPUS, Reply, answer, block, call, ending, error, error_event, plain, redacted, says, start,
    stop, stream, text, thinking, usage,
};
use crate::p13::{Capture, last, leak, pass};
use crate::rig::{Chat, R, claude_key, entry, notes, reasoning, request, simple, stored, user};

/// Everything svapna says of a call, but for the blocks it stores.
fn told(events: &[Event], usage: &svapna_provider::Usage, capture: &Capture) -> String {
    let mut all = format!("{usage:?} {}", serde_json::to_string(usage).expect("json"));
    for event in events {
        if !matches!(event, Event::PartEnd { .. }) {
            let _ = write!(all, "{event:?} ");
        }
        if let Event::Error(error) = event {
            let _ = write!(all, "{error} ");
        }
    }
    all + &capture.text()
}

/// The model thinks these words, though nobody asked for notes; then an error repeats some of them.
async fn overheard(thought: &str, said: &str, is_open: bool) -> (R, Chat, String) {
    let whole = thinking(thought, "CLSIG-1");
    let mut events = vec![start(OPUS, &usage(10, 0, 0, 1))];
    events.extend(block(0, &whole));
    if is_open {
        events.pop();
    }
    events.push(error_event("invalid_request_error", said));
    let r = R::new([stream(&events)]);
    let capture = Capture::install();
    let mut chat = Chat::new();
    chat.say("Go.");
    let (events, usage) = r.run(chat.request.clone()).await;
    assert!(notes(&events).is_empty());
    let kept = if is_open {
        vec![]
    } else {
        vec![reasoning(&whole)]
    };
    assert_eq!(stored(&events).parts, kept);
    chat.keep(&events);
    let all = told(&events, &usage, &capture);
    (r, chat, all)
}

#[tokio::test(start_paused = true)]
async fn t27_reasoning_nobody_asked_for_stays_hidden() {
    let thought = "CLTHINK-1: the \"key\" is in b.txt.\n\u{928}";
    for is_open in [false, true] {
        let said = format!("Bad block: {thought} (end)");
        let (r, mut chat, all) = overheard(thought, &said, is_open).await;
        assert!(!all.contains("CLTHINK-1"), "{is_open}: {all}");
        assert!(
            all.contains("Bad block: ") && all.contains("(end)"),
            "{all}"
        );
        r.cl.push(says("fine"));
        chat.add(user("Go on."));
        chat.turn(&r).await;
        let sent = r.cl.seen()[1].text();
        assert_eq!(sent.contains("CLTHINK-1"), !is_open, "only in its block");
    }
}

/// CN3: an error that repeats only a part of the reasoning shows reasoning too.
#[tokio::test(start_paused = true)]
async fn t27_a_part_of_the_reasoning_is_reasoning() {
    let thought = "First I look around. CLTHINK-1: the key is in b.txt. Then I go on.";
    let said = "Refused: CLTHINK-1: the key is in b.txt.";
    let (_, _, all) = overheard(thought, said, false).await;
    assert!(!all.contains("CLTHINK-1"), "{all}");
}

#[tokio::test(start_paused = true)]
async fn t27_reasoning_of_a_whole_answer_is_in_its_block_alone() {
    let whole = thinking("CLTHINK-1", "CLSIG-1");
    let mut refusal = vec![start(OPUS, &usage(10, 0, 0, 1))];
    refusal.extend(block(0, &whole));
    let details = json!({ "category": "CLTHINK-1", "explanation": "It said CLTHINK-1." });
    refusal.extend([ending("refusal", &details, &usage(10, 0, 0, 5)), stop()]);
    let odd = call("toolu_1", "read_file", &json!("[\"CLTHINK-1\"]"));
    for reply in [
        answer(&[whole.clone(), text("Done.")], "end_turn"),
        answer(&[whole.clone(), odd], "tool_use"),
        answer(&[redacted("CLTHINK-1"), text("Done.")], "end_turn"),
        stream(&refusal),
    ] {
        let r = R::new([reply]);
        let capture = Capture::install();
        let (events, usage) = r.run_simple().await;
        let all = told(&events, &usage, &capture);
        assert!(!all.contains("CLTHINK-1"), "{all}");
        assert!(matches!(events[0], Event::PartEnd { .. }), "{events:?}");
    }
}

const REQUEST_ID: &str = "req_011CSHoEeqs5C35K2UUqR7Fy";
const WORKSPACE: &str = "wrkspc_01JwQvzr7rXLA5AGx3HKfFUJ";
const ORGANIZATION: &str = "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";
const OTHER_ORGANIZATION: &str = "org_01JwQvzr7rXLA5AGx3HKfFUJ";

/// Everything that no text may carry on, and a sentence of Claude's that holds it all.
fn sentence(key: &str) -> (Vec<String>, String) {
    let unknown = claude_key();
    let cut = claude_key();
    let (front, back) = cut.split_at(30);
    let said = format!(
        "The key {key} and {unknown} and {front}\n{back} of {ORGANIZATION} or {OTHER_ORGANIZATION} in {WORKSPACE} may not say MARK-1 ({REQUEST_ID}). Ask them."
    );
    let hidden = [
        key,
        &unknown,
        &cut,
        front,
        back,
        ORGANIZATION,
        OTHER_ORGANIZATION,
        WORKSPACE,
        REQUEST_ID,
    ];
    (hidden.map(str::to_owned).to_vec(), said)
}

#[tokio::test(start_paused = true)]
async fn t38_nothing_private_in_an_error() {
    let r = R::new([]);
    let (hidden, said) = sentence(&r.key);
    let first = start(OPUS, &usage(10, 0, 0, 1));
    let begun = [vec![first.clone()], block(0, &text("Well,"))].concat();
    let inside = |before: &[Value], kind: &str| {
        let event = vec![error_event(kind, &said)];
        stream(&[before.to_vec(), event].concat())
    };
    let details = json!({ "category": "cyber", "explanation": said });
    let refusal = [
        first.clone(),
        ending("refusal", &details, &usage(10, 0, 0, 5)),
        stop(),
    ];
    let headers = [
        ("anthropic-organization-id", ORGANIZATION),
        ("request-id", REQUEST_ID),
        ("anthropic-ratelimit-requests-remaining", "MARK-3"),
        ("x-should-retry", "false"),
    ];
    let odd_kind = json!({ "type": "error", "error": { "type": said, "message": "x" } });
    for (what, reply) in [
        ("400", error(400, "invalid_request_error", &said)),
        ("401", error(401, "authentication_error", &said)),
        ("402", error(402, "billing_error", &said)),
        ("404", error(404, "not_found_error", &said)),
        ("422", error(422, "invalid_request_error", &said)),
        ("429", error(429, "rate_limit_error", &said)),
        ("529", error(529, "overloaded_error", &said)),
        ("a type", plain(400, &odd_kind.to_string())),
        ("no JSON", plain(400, &said)),
        ("inside", inside(&[first], "invalid_request_error")),
        ("inside, later", inside(&begun, "invalid_request_error")),
        ("inside, overloaded", inside(&begun, "overloaded_error")),
        ("declined", stream(&refusal)),
    ] {
        r.cl.push(reply.headers(&headers));
        let capture = Capture::install();
        let asking = request(vec![user("MARK-1 and MARK-2")]);
        let (events, usage) = r.run(asking).await;
        let mut all = told(&events, &usage, &capture);
        let _ = write!(all, "{:?} {:?}", r.provider, r.secrets);
        for one in &hidden {
            assert!(!all.contains(one.as_str()), "{what}: {one} in {all}");
        }
        assert!(leak(&all, &r.key).is_none(), "{what}");
        for mark in ["MARK-2", "MARK-3", "\"messages\""] {
            assert!(!all.contains(mark), "{what}: {all}");
        }
        if ["400", "inside", "inside, later"].contains(&what) {
            let Event::Error(ProviderError::InvalidRequest { message }) = last(&events) else {
                panic!("{what}: {events:?}")
            };
            let kept = message.starts_with("The key ") && message.ends_with("). Ask them.");
            assert!(kept && message.contains("may not say"), "{message}");
        }
    }
}

/// What the recorder saves goes through the same list, which knows the shape too.
#[test]
fn t38_a_recorded_answer_holds_no_key() {
    let r = R::new([]);
    r.secrets.add(&Secret::new(r.key.clone()));
    let unknown = claude_key();
    let body = error_event("invalid_request_error", &format!("{} or {unknown}", r.key)).to_string();
    for at in (0..body.len()).step_by(5) {
        let chunks = [body[..at].to_owned(), body[at..].to_owned()];
        let clean = scrub_chunks(&chunks, &r.secrets).concat();
        assert!(!contains_key(&clean, &r.secrets), "{at}: {clean}");
        assert!(!clean.contains("sk-ant"), "{at}: {clean}");
    }
}

/// A network that breaks down while it holds the request.
struct Panics(Arc<Mutex<String>>);

impl Transport for Panics {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let shown = format!("{request:?}");
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_from(&shown);
        panic!("{shown}")
    }
}

#[tokio::test(start_paused = true)]
async fn t38_a_panic_shows_no_key() {
    let shown = Arc::new(Mutex::new(String::new()));
    let key = claude_key();
    let network = Arc::new(Panics(Arc::clone(&shown)));
    let r = R::over(network, Cl::new(&key, []), key);
    let key = Secret::new(r.key.clone());
    r.keys.set(&entry(), &key).expect("store the key");
    let mut call = r.provider.call(simple(), pass());
    let next = std::panic::catch_unwind(AssertUnwindSafe(|| {
        let mut nobody = std::task::Context::from_waker(std::task::Waker::noop());
        call.events.poll_next(&mut nobody)
    }));
    let Err(panic) = next else {
        panic!("nothing broke down")
    };
    let text = panic.downcast_ref::<String>().expect("a text");
    let shown = shown.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert_eq!((text, shown.is_empty()), (&shown, false));
    assert!(leak(text, &r.key).is_none(), "the key is in the panic");
}

/// CN1: no key in svapna's own store means no request, whatever else lies about.
#[tokio::test(start_paused = true)]
async fn t41_without_svapnas_key_nothing_is_sent() {
    let r = R::new([]);
    r.keys.delete(&entry()).expect("remove the key");
    let missing = Event::Error(ProviderError::AuthFailed {
        cause: AuthCause::KeyMissing,
    });
    for empty in [false, true] {
        if empty {
            let nothing = Secret::new(String::new());
            r.keys.set(&entry(), &nothing).expect("store it");
        }
        let (events, usage) = r.run_simple().await;
        assert_eq!(events, std::slice::from_ref(&missing));
        assert_eq!(usage.attempts, 0);
    }
    assert!(r.cl.seen().is_empty());
}

/// The key of the entry goes out, and is read anew for each request.
#[tokio::test(start_paused = true)]
async fn t41_a_wait_that_ends_without_the_key_sends_nothing() {
    let r = R::new([Reply::NoConnection]);
    let mut call = r.provider.call(simple(), pass());
    let first = call.events.next().await;
    assert!(matches!(first, Some(Event::Retrying { .. })), "{first:?}");
    r.keys.delete(&entry()).expect("remove the key");
    let events = call.events.collect().await;
    let missing = Event::Error(ProviderError::AuthFailed {
        cause: AuthCause::KeyMissing,
    });
    assert_eq!(last(&events), &missing);
    assert_eq!(r.cl.seen().len(), 1);
}
