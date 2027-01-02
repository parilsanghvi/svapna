//! Gemini API v1, `store: false` and cache writes (gemini-v1-store-tests.md): T-GV-02, 03, 05, 06, 09 to 13, T-CW-01 to 04.

use serde_json::{Map, Value, json};
use svapna_provider::{
    CacheUse, CallRequest, FakeExchange, Message, Part, RecordedRequest, Role, ToolDeclaration,
    ToolOutcome,
};

use super::stream::results_for;
use super::support::{
    H, MODEL, PFX, body_json, error_body, fixture, model_message, raw, request, respond, simple,
    sse, user,
};

fn count(n: u64) -> FakeExchange {
    raw(200, &[&json!({ "totalTokens": n }).to_string()])
}

fn stream_path(model: &str) -> String {
    format!("{PFX}{model}:streamGenerateContent?alt=sse")
}

fn count_path(model: &str) -> String {
    format!("{PFX}{model}:countTokens")
}

/// The version string other than PFX's, which no path may hold (GV2).
fn other_version() -> &'static str {
    if PFX.contains("v1beta") {
        "/v1/"
    } else {
        "v1beta"
    }
}

fn sized(bytes: usize) -> CallRequest {
    request(vec![user(&"x".repeat(bytes))])
}

/// STORE(r): top-level `store` is the boolean false, and the key appears once in the bytes.
#[track_caller]
fn store_false(r: &RecordedRequest, label: &str) {
    let body = body_json(r);
    assert_eq!(
        body.get("store"),
        Some(&Value::Bool(false)),
        "{label}: {body}"
    );
    let text = String::from_utf8_lossy(&r.body);
    assert_eq!(text.matches("\"store\"").count(), 1, "{label}: {text}");
}

/// What keeps Gemini from writing to its cache, as it stands at the start of a body.
const NO_WRITES: &str = r#""cacheControl":{"mode":"OFF"},"#;

/// A chat's use, with the places that only Claude reads.
const fn chat(previous_task: usize, current_task: usize) -> CacheUse {
    CacheUse::Conversation {
        previous_task,
        current_task,
    }
}

/// Each use, and whether it switches cache writes off.
const USES: [(CacheUse, bool); 3] = [
    (CacheUse::Once, true),
    (CacheUse::FixedInstructions, true),
    (chat(0, 0), false),
];

fn with(cache: CacheUse, mut request: CallRequest) -> CallRequest {
    request.options.cache = cache;
    request
}

/// The one request that this call sends.
async fn sent(request: CallRequest) -> RecordedRequest {
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let _ = h.run(request).await;
    h.requests().remove(0)
}

/// OFF(r) or ON(r): the field as Google names it, once and at the top, or nowhere.
#[track_caller]
fn cache_writes(r: &RecordedRequest, are_off: bool, label: &str) {
    let body = body_json(r);
    let off = json!({ "mode": "OFF" });
    let want = are_off.then_some(&off);
    assert_eq!(body.get("cacheControl"), want, "{label}: {body}");
    let text = String::from_utf8_lossy(&r.body);
    let count = text.matches("\"cacheControl\"").count();
    assert_eq!(count, usize::from(are_off), "{label}: {text}");
}

fn has_key(v: &Value, key: &str) -> bool {
    match v {
        Value::Object(m) => m.contains_key(key) || m.values().any(|x| has_key(x, key)),
        Value::Array(a) => a.iter().any(|x| has_key(x, key)),
        _ => false,
    }
}

fn top(body: &Value) -> Vec<String> {
    let mut keys: Vec<String> = body.as_object().expect("object").keys().cloned().collect();
    keys.sort();
    keys
}

fn text(t: &str) -> Part {
    Part::Text {
        text: t.to_owned(),
        provider: None,
    }
}

/// Shape (b): system, user, model (text and a tool call), a tool result, two tools.
fn full() -> CallRequest {
    let decl = |name: &str| ToolDeclaration {
        name: name.to_owned(),
        description: "d".to_owned(),
        parameters: json!({ "type": "object", "properties": {} }),
    };
    CallRequest {
        model: MODEL.to_owned(),
        system: "SYSTEM".to_owned(),
        messages: vec![
            user("go"),
            Message {
                role: Role::Model,
                parts: vec![
                    text("m1"),
                    Part::ToolCall {
                        call_id: "call_x".to_owned(),
                        name: "a".to_owned(),
                        args: Map::new(),
                        provider: None,
                    },
                ],
            },
            Message {
                role: Role::Tool,
                parts: vec![Part::ToolResult {
                    call_id: "call_x".to_owned(),
                    name: "a".to_owned(),
                    outcome: ToolOutcome::Ok { output: json!(1) },
                    provider: None,
                }],
            },
        ],
        tools: vec![decl("a"), decl("b")],
        ..super::support::request(vec![])
    }
}

/// Shape (a): one user message, no system instruction, no tools.
fn bare() -> CallRequest {
    CallRequest {
        model: MODEL.to_owned(),
        system: String::new(),
        messages: vec![user("go")],
        ..super::support::request(vec![])
    }
}

/// One run's label, stream requests and count requests.
type Run = (&'static str, Vec<RecordedRequest>, Vec<RecordedRequest>);

/// Runs that between them make every request kind, each of a request used so.
async fn runs(cache: CacheUse) -> Vec<Run> {
    let simple = || with(cache, simple());
    let sized = |bytes| with(cache, sized(bytes));
    let mut out: Vec<Run> = Vec::new();
    let mut add =
        |label: &'static str, h: &H| out.push((label, h.stream_requests(), h.count_requests()));
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let _ = h.run(simple()).await;
    add("plain", &h);
    let h = H::new(vec![
        respond("synthetic-429-per-minute"),
        respond("synthetic-429-per-minute"),
        respond("synthetic-text-answer"),
    ]);
    let _ = h.run(simple()).await;
    add("429 twice", &h);
    let h = H::new(vec![
        respond("synthetic-503"),
        respond("synthetic-text-answer"),
    ]);
    let _ = h.run(simple()).await;
    add("503", &h);
    let h = H::with_tpm(
        vec![count(900), respond("synthetic-text-answer")],
        &[(MODEL, 1000)],
    );
    let _ = h.run(sized(3000)).await;
    add("pre-send count", &h);
    let h = H::new(vec![
        respond("synthetic-429-input-tokens"),
        count(1500),
        respond("synthetic-text-answer"),
    ]);
    let _ = h.run(simple()).await;
    add("input-token 429", &h);
    let error = error_body("synthetic-429-input-tokens")["error"].clone();
    let h = H::new(vec![sse(&[json!({ "error": error })]), count(1500)]);
    let _ = h.run(simple()).await;
    add("in-stream input-token", &h);
    out
}

/// T-GV-02: a pre-send count and its stream in one call share the prefix (GV1, GV2).
#[tokio::test(start_paused = true)]
async fn gv02_count_and_stream_share_the_prefix() {
    let h = H::with_tpm(
        vec![count(900), respond("synthetic-text-answer")],
        &[(MODEL, 1000)],
    );
    let _ = h.run(sized(3000)).await;
    let paths: Vec<String> = h.requests().into_iter().map(|r| r.path).collect();
    assert_eq!(paths, vec![count_path(MODEL), stream_path(MODEL)]);
}

/// T-GV-03: the countTokens made on an input-token 429 uses the same prefix (GV2).
#[tokio::test(start_paused = true)]
async fn gv03_after_the_fact_count() {
    let h = H::new(vec![
        respond("synthetic-429-input-tokens"),
        count(1500),
        respond("synthetic-text-answer"),
    ]);
    let _ = h.run_simple().await;
    assert_eq!(h.count_requests().len(), 1);
    assert_eq!(h.count_requests()[0].path, count_path(MODEL));
    for r in h.requests() {
        assert!(r.path.starts_with(PFX), "{}", r.path);
    }
}

/// T-GV-05: no version mix over every request kind (GV2).
#[tokio::test(start_paused = true)]
async fn gv05_no_version_mix() {
    let runs = runs(CacheUse::Once).await;
    let kinds = runs.iter().filter(|(_, _, c)| !c.is_empty()).count();
    assert_eq!(kinds, 3, "three runs make a countTokens");
    for (label, streams, counts) in runs {
        assert!(!streams.is_empty(), "{label}: no stream request");
        for r in streams.iter().chain(&counts) {
            assert!(r.path.starts_with(PFX), "{label}: {}", r.path);
            assert!(!r.path.contains(other_version()), "{label}: {}", r.path);
        }
        for r in &streams {
            assert_eq!(r.path, stream_path(MODEL), "{label}");
        }
        for r in &counts {
            assert_eq!(r.path, count_path(MODEL), "{label}");
        }
    }
}

/// T-GV-06: the path the provider sends equals the recorded fixtures' paths (GV-A1).
#[tokio::test(start_paused = true)]
async fn gv06_fixture_paths_are_what_is_sent() {
    // The fixtures were made for the model before this one.
    let path_of = |name: &str| {
        fixture(name)
            .request
            .path
            .replace("gemini-4-hydrogen", MODEL)
    };
    let h = H::new(vec![respond("synthetic-text-answer")]);
    let _ = h.run_simple().await;
    assert_eq!(h.requests()[0].path, path_of("synthetic-text-answer"));
    let h = H::with_tpm(
        vec![count(900), respond("synthetic-text-answer")],
        &[(MODEL, 1000)],
    );
    let _ = h.run(sized(3000)).await;
    for name in ["synthetic-count-tokens-ok", "synthetic-count-tokens-failed"] {
        assert_eq!(h.count_requests()[0].path, path_of(name), "{name}");
    }
}

/// T-GV-09: every stream body carries top-level `store: false`, outside every other field (GS1).
#[tokio::test(start_paused = true)]
async fn gv09_store_false_on_every_shape() {
    for (label, req) in [("bare", bare()), ("full", full()), ("simple", simple())] {
        let h = H::new(vec![respond("synthetic-text-answer")]);
        let _ = h.run(req).await;
        let r = &h.requests()[0];
        store_false(r, label);
        let body = body_json(r);
        for (k, v) in body.as_object().expect("object") {
            if k != "store" {
                assert!(!has_key(v, "store"), "{label}: store inside {k}");
            }
        }
    }
    let h = H::new(vec![
        respond("synthetic-tool-call-signed"),
        respond("synthetic-text-answer"),
    ]);
    let (events, _) = h.run_simple().await;
    let convo = vec![user("go"), model_message(&events), results_for(&events)];
    let _ = h.run(request(convo)).await;
    let r = &h.requests()[1];
    store_false(r, "signed echo");
    assert!(
        body_json(r)["contents"][1]["parts"][0]["thoughtSignature"].is_string(),
        "the signed call was not echoed"
    );
}

/// T-GV-10 and T-CW-06: a chat's request has no other field, and a one-off call's only `cacheControl` besides (GN1, V27, CW1, CW2).
#[tokio::test(start_paused = true)]
async fn gv10_no_other_field() {
    for (label, req, want) in [
        ("bare", bare(), vec!["contents", "store"]),
        (
            "full",
            full(),
            vec!["contents", "store", "systemInstruction", "tools"],
        ),
    ] {
        let once = body_json(&sent(with(CacheUse::Once, req.clone())).await);
        let more = [&["cacheControl"][..], &want].concat();
        assert_eq!(top(&once), more, "{label}: {once}");
        let body = body_json(&sent(with(chat(0, 0), req)).await);
        assert_eq!(top(&body), want, "{label}: {body}");
        for absent in [
            "generationConfig",
            "thinkingConfig",
            "safetySettings",
            "cachedContent",
            "toolConfig",
        ] {
            assert!(!has_key(&body, absent), "{label}: {absent}");
        }
    }
}

/// T-GV-11: the body is `serde_json`'s own output, the same on every send (GS1 key order).
#[tokio::test(start_paused = true)]
async fn gv11_key_order() {
    let mut sent = Vec::new();
    for _ in 0..2 {
        let h = H::new(vec![respond("synthetic-text-answer")]);
        let _ = h.run(full()).await;
        let r = h.requests().remove(0);
        let rewritten = serde_json::to_vec(&body_json(&r)).expect("json");
        assert_eq!(
            String::from_utf8_lossy(&r.body),
            String::from_utf8_lossy(&rewritten),
            "not serde_json's key order"
        );
        sent.push(r.body);
    }
    assert_eq!(sent[0], sent[1], "two sends differ");
}

/// T-GV-12 and T-CW-03: every stream attempt of a call carries `store: false`, and `cacheControl` as its use has it, byte-identical to the first (GS1, CW1).
#[tokio::test(start_paused = true)]
async fn gv12_every_attempt() {
    for (cache, are_off) in USES {
        for (label, streams, _) in runs(cache).await {
            for (i, r) in streams.iter().enumerate() {
                let label = format!("{cache:?}, {label}, attempt {i}");
                store_false(r, &label);
                cache_writes(r, are_off, &label);
                assert_eq!(r.body, streams[0].body, "{label} differs");
            }
        }
    }
}

/// T-GV-13 and T-CW-04: countTokens carries no `store` and no `cacheControl`; the wrapped request is the stream body without them, whatever its use (GS2, CW3).
#[tokio::test(start_paused = true)]
async fn gv13_count_has_no_store() {
    let mut all = Vec::new();
    for (cache, _) in USES {
        let mut seen = Vec::new();
        for (label, streams, counts) in runs(cache).await {
            let Some(s) = streams.first() else { continue };
            let mut stream_body = body_json(s);
            let fields = stream_body.as_object_mut().expect("object");
            fields.remove("store");
            fields.remove("cacheControl");
            for c in counts {
                let body = body_json(&c);
                for never in ["store", "cacheControl"] {
                    assert!(!has_key(&body, never), "{cache:?}, {label}: {body}");
                }
                assert_eq!(top(&body), vec!["generateContentRequest"], "{label}");
                let inner = &body["generateContentRequest"];
                for (k, v) in stream_body.as_object().expect("object") {
                    assert_eq!(&inner[k], v, "{cache:?}, {label}: {k}");
                }
                seen.push(c.body);
            }
        }
        assert_eq!(seen.len(), 3, "three countTokens requests");
        all.push(seen);
    }
    assert!(
        all.iter().all(|one| *one == all[0]),
        "a use changes a count"
    );
}

/// T-CW-01: every call but a chat's switches cache writes off, also one that doesn't say what it is, and nothing else of it changes (CW1, CW2).
#[tokio::test(start_paused = true)]
async fn cw01_the_field_follows_the_use() {
    assert_eq!(full().options.cache, CacheUse::Once);
    let mut rest = Vec::new();
    for (cache, are_off) in USES.into_iter().chain([(chat(1, 2), false)]) {
        let r = sent(with(cache, full())).await;
        let label = format!("{cache:?}");
        cache_writes(&r, are_off, &label);
        store_false(&r, &label);
        rest.push(String::from_utf8_lossy(&r.body).replacen(NO_WRITES, "", 1));
    }
    assert!(rest.iter().all(|one| *one == rest[0]), "{rest:?}");
}

/// T-CW-02: no model is left out by its name (CW1).
#[tokio::test(start_paused = true)]
async fn cw02_for_every_model() {
    for model in [
        "gemini-helium",
        "gemini-4-hydrogen",
        "gemini-3-flash",
        "gemini-2.5-flash",
        "unheard-of-1",
    ] {
        for (cache, are_off) in USES {
            let asking = CallRequest {
                model: model.to_owned(),
                ..with(cache, simple())
            };
            let r = sent(asking).await;
            assert_eq!(r.path, stream_path(model));
            cache_writes(&r, are_off, &format!("{model}, {cache:?}"));
        }
    }
}
