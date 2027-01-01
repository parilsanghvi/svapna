//! What a request will cost, asked of Claude or estimated (T-C2-39, 40).

use svapna_provider::claude::estimate_tokens;
use svapna_provider::{AuthCause, CallRequest, KeyStore as _, Provider as _, ProviderError};

use crate::cl::{
    COUNT, Reply, answer, counted, error, limited, overloaded, plain, read, says, thinking,
};
use crate::p13::Capture;
use crate::rig::{Chat, R, entry, request, simple, tools, user};

const SCHEMA: &str = r#"{"type":"object","properties":{"answer":{"type":"string","enum":["yes","no"]}},"required":["answer"]}"#;

/// Some requests as the jobs send them.
fn jobs() -> Vec<CallRequest> {
    let mut agent = request(vec![user("Read a.txt, then b.txt.")]);
    agent.tools = tools();
    agent.options.notes = true;
    let mut dream = simple();
    dream.options.answer_schema = Some(SCHEMA);
    let hindi = request(vec![user(
        &"\u{928}\u{92e}\u{938}\u{94d}\u{924}\u{947} ".repeat(50),
    )]);
    vec![simple(), agent, dream, hindi]
}

#[tokio::test(start_paused = true)]
async fn t39_the_count_is_claudes_own_number() {
    for asking in jobs() {
        let r = R::new([counted(1_234), says("fine")]);
        assert_eq!(r.count(asking.clone()).await, Ok(1_234));
        r.run(asking).await;
        let seen = r.cl.seen();
        assert_eq!(seen[0].path, COUNT);
        let mut call = seen[1].json();
        let fields = call.as_object_mut().expect("a body");
        assert!(fields.remove("stream").is_some() && fields.remove("max_tokens").is_some());
        assert_eq!(seen[0].json(), call);
        assert_eq!(seen[0].headers, seen[1].headers);
    }
}

#[tokio::test(start_paused = true)]
async fn t39_a_count_that_fails() {
    let rejected = ProviderError::AuthFailed {
        cause: AuthCause::KeyRejected,
    };
    for (what, reply, end) in [
        ("529", overloaded(), None),
        ("429", limited(), None),
        ("500", plain(500, "<html>"), None),
        ("400", error(400, "invalid_request_error", "No."), None),
        ("no connection", Reply::NoConnection, None),
        ("silence", Reply::Silent, None),
        ("no number", plain(200, "{}"), None),
        ("no JSON", plain(200, "1,234"), None),
        (
            "401",
            error(401, "authentication_error", "invalid x-api-key"),
            Some(rejected.clone()),
        ),
        (
            "403",
            error(403, "permission_error", "Not you."),
            Some(rejected),
        ),
        (
            "404",
            error(404, "not_found_error", "model: x"),
            Some(ProviderError::ModelNotFound),
        ),
    ] {
        let r = R::new([reply]);
        let want = end.map_or_else(|| Ok(r.provider.estimate(&simple())), Err);
        assert_eq!(r.count(simple()).await, want, "{what}");
        assert_eq!(r.cl.seen().len(), 1, "{what}: asked once");
    }
}

#[tokio::test(start_paused = true)]
async fn t39_without_a_key_nothing_is_counted() {
    let r = R::new([]);
    let capture = Capture::install();
    r.keys.delete(&entry()).expect("remove the key");
    let missing = ProviderError::AuthFailed {
        cause: AuthCause::KeyMissing,
    };
    assert_eq!(r.count(simple()).await, Err(missing));
    assert!(r.cl.seen().is_empty());
    assert!(!capture.text().contains(&r.key));
}

/// C1 N11: a check's request is counted before it is sent, since the estimate is no measure of Claude's tokens.
#[test]
fn t39_a_checks_request_is_counted() {
    assert!(R::new([]).provider.counts_judged(crate::cl::OPUS));
}

#[test]
fn t40_half_the_bytes_and_a_format_in_full() {
    for (bytes, format, tokens) in [
        (0, 0, 0),
        (1, 0, 1),
        (5, 0, 3),
        (2_500, 0, 1_250),
        (2_501, 0, 1_251),
        (2_500 + 1_974, 1_974, 3_224),
        (2_500 + 1_975, 1_975, 3_225),
    ] {
        assert_eq!(estimate_tokens(bytes, format), tokens, "{bytes} {format}");
    }
}

#[tokio::test(start_paused = true)]
async fn t40_the_estimate_is_taken_on_the_body_as_it_is_sent() {
    let r = R::new([answer(
        &[thinking("", "CLSIG-1"), read("toolu_1", "a.txt")],
        "tool_use",
    )]);
    let mut chat = Chat::new();
    chat.say("Read a.txt.");
    chat.step(&r, "A").await;
    let mut all = jobs();
    all.push(chat.request);
    for asking in all {
        r.cl.push(says("fine"));
        let estimate = r.provider.estimate(&asking);
        r.run(asking.clone()).await;
        let body = r.cl.seen().pop().expect("a request").text();
        let format = body.rsplit_once(",\"format\":").map_or(0, |(_, format)| {
            let format = format.strip_suffix("}}").expect("the end of the body");
            format.len()
        });
        assert_eq!(format > 0, asking.options.answer_schema.is_some());
        let halved = (body.len() - format).div_ceil(2);
        let want = u64::try_from(halved + format).expect("small");
        assert_eq!(estimate, want, "bytes count, not characters: {body}");
    }
}

/// Each request of step 0 that Claude answered: its bytes, those of its format, whether it had tools, and its input as Claude counted it.
const RECORDED: [(&str, usize, usize, bool, u64); 55] = [
    ("01-large-output", 244, 0, false, 25),
    ("05-loop-1", 835, 0, true, 521),
    ("06-loop-2", 2_675, 0, true, 768),
    ("07-floor-1", 833, 0, true, 521),
    ("09-floor-repair-setting", 3_191, 0, true, 733),
    ("11-floor-changed-effort", 3_107, 0, true, 868),
    ("12-floor-repeat", 1_592, 0, true, 733),
    ("13-floor-next", 3_288, 0, true, 962),
    ("15-floor-back-repeat", 2_950, 0, true, 1_137),
    ("16-boundary-1", 833, 0, true, 521),
    ("17-boundary-2", 3_181, 0, true, 886),
    ("18-boundary-2", 5_044, 0, true, 1_128),
    ("19-boundary-2", 7_108, 0, true, 1_425),
    ("20-boundary-untouched", 9_338, 0, true, 1_725),
    ("22-boundary-no-thinking", 2_968, 0, true, 1_091),
    ("23-stop-in-thinking", 835, 0, true, 521),
    ("24-stop-then-message", 946, 0, true, 540),
    ("25-stop-at-max-tokens", 831, 0, true, 521),
    ("26-stop-at-max-tokens-next", 2_119, 0, true, 596),
    ("27-stop-tool", 835, 0, true, 521),
    ("28-stop-tool-cancelled", 2_724, 0, true, 760),
    ("29-queued-1", 835, 0, true, 521),
    ("30-queued-after", 2_807, 0, true, 793),
    ("33-queued-empty-result", 2_500, 0, true, 716),
    ("34-shape-assistant-first", 773, 0, true, 512),
    ("35-shape-white-space", 729, 0, true, 485),
    ("36-shape-think", 835, 0, true, 521),
    ("37-shape-only-thinking", 2_117, 0, true, 601),
    ("38-switch-from-gemini", 1_266, 0, true, 657),
    ("39-switch-two-calls", 3_276, 0, true, 972),
    ("40-switch-back-again", 4_608, 0, true, 1_408),
    ("41-models-opus", 831, 0, true, 521),
    ("42-models-sonnet", 3_172, 0, true, 757),
    ("43-models-opus-again", 4_963, 0, true, 1_146),
    ("44-notes-1", 930, 0, true, 541),
    ("45-notes-2", 2_884, 0, true, 825),
    ("46-notes-off", 2_864, 0, true, 825),
    ("49-format-read", 2_278, 1_837, false, 1_676),
    ("51-format-compare", 631, 190, false, 295),
    ("52-format-check", 812, 371, false, 459),
    ("53-format-validator", 1_771, 1_330, false, 1_152),
    ("54-cache-1", 30_476, 0, false, 10_205),
    ("55-cache-2", 30_476, 0, false, 10_205),
    ("56-cache-short-1", 2_808, 0, false, 863),
    ("57-cache-short-2", 2_808, 0, false, 863),
    ("58-cache-agent-1", 30_972, 0, true, 10_675),
    ("59-cache-agent-2", 32_963, 0, true, 10_961),
    ("60-cache-agent-3", 34_807, 0, true, 11_193),
    ("61-count", 3_469, 0, true, 1_505),
    ("62-count-real", 3_501, 0, true, 1_505),
    ("63-count", 2_210, 1_837, false, 1_666),
    ("64-count", 363, 0, false, 64),
    ("65-count-format", 2_242, 1_837, false, 1_666),
    ("68-set-no-tool-calls", 718, 0, true, 478),
    ("70-set-haiku", 339, 0, false, 51),
];

#[test]
fn t40_the_estimate_against_what_claude_counted() {
    for (what, bytes, format, has_tools, real) in RECORDED {
        let estimate = estimate_tokens(bytes, format);
        let spare = if has_tools { 200 } else { 0 };
        assert!(estimate + spare >= real, "{what}: {estimate} for {real}");
    }
}
