//! SSE framing: P1.3-A8 and G4, V26 (T-P1.3-52 to 57).

use serde_json::json;
use svapna_provider::sse::SseReader;
use svapna_provider::{BodyStep, Event, FakeExchange, ProviderError};

use super::support::{H, chunk, event, fixture, fixtures_dir, last, raw, steps, text_of};

/// Events of one run of the provider over a 200 body given as byte chunks.
async fn run_chunks(chunks: Vec<Vec<u8>>) -> Vec<Event> {
    let h = H::new(vec![steps(
        200,
        &[],
        chunks.into_iter().map(BodyStep::Chunk).collect(),
    )]);
    let (events, _) = h.run_simple().await;
    events
}

/// Events with call ids blanked (they are fresh on every run).
fn normalise(events: Vec<Event>) -> Vec<Event> {
    events
        .into_iter()
        .map(|e| match e {
            Event::ToolCall {
                part_index,
                name,
                args,
                provider,
                ..
            } => Event::ToolCall {
                part_index,
                call_id: String::new(),
                name,
                args,
                provider,
            },
            other => other,
        })
        .collect()
}

/// A small deterministic generator for the random splits.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap_or(0) % n.max(1)
    }
}

fn split_random(bytes: &[u8], seed: u64) -> Vec<Vec<u8>> {
    let mut rng = Lcg(seed);
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let n = 1 + rng.next(40);
        let end = (i + n).min(bytes.len());
        out.push(bytes[i..end].to_vec());
        i = end;
    }
    out
}

/// The 200 SSE fixtures.
fn stream_fixtures() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(fixtures_dir())
        .expect("fixtures")
        .filter_map(Result::ok)
        .map(|e| {
            e.file_name()
                .to_string_lossy()
                .trim_end_matches(".json")
                .to_owned()
        })
        .filter(|n| {
            let f = fixture(n);
            f.response.status == 200 && f.request.path.contains("streamGenerateContent")
        })
        .collect();
    names.sort();
    assert!(names.len() >= 10, "{names:?}");
    names
}

/// T-P1.3-52: re-chunking never changes the events (A8, G4, F1).
#[tokio::test(start_paused = true)]
async fn t52_rechunking() {
    for name in stream_fixtures() {
        let f = fixture(&name);
        let body = f.body().into_bytes();
        let recorded: Vec<Vec<u8>> = f
            .response
            .chunks
            .iter()
            .map(|c| c.as_bytes().to_vec())
            .collect();
        let want = normalise(run_chunks(recorded.clone()).await);
        let mut variants: Vec<(String, Vec<Vec<u8>>)> = vec![
            ("one chunk".to_owned(), vec![body.clone()]),
            ("bytes".to_owned(), body.iter().map(|b| vec![*b]).collect()),
            (
                "empty chunks".to_owned(),
                recorded
                    .iter()
                    .flat_map(|c| [Vec::new(), c.clone(), Vec::new()])
                    .collect(),
            ),
        ];
        for seed in 0..50 {
            variants.push((format!("seed {seed}"), split_random(&body, seed)));
        }
        for (what, chunks) in variants {
            assert_eq!(normalise(run_chunks(chunks).await), want, "{name}, {what}");
        }
    }
}

fn text_body() -> String {
    [
        chunk(&json!([{ "text": "café " }]), None, None),
        chunk(&json!([{ "text": "→ " }]), None, None),
        chunk(&json!([{ "text": "😀 done" }]), Some("STOP"), None),
    ]
    .iter()
    .map(event)
    .collect()
}

/// T-P1.3-53: splits at the awkward places, inside multi-byte characters
/// too (G4).
#[tokio::test(start_paused = true)]
async fn t53_awkward_splits() {
    let body = text_body();
    let want = run_chunks(vec![body.clone().into_bytes()]).await;
    assert_eq!(text_of(&want), "café → 😀 done");
    let bytes = body.as_bytes();
    let mut points = vec![2, 5, 6, body.find("\r\n").expect("crlf") + 1];
    points.push(body.find("\r\n\r\n").expect("blank") + 3);
    for ch in ['é', '→', '😀'] {
        let at = body.find(ch).expect("char");
        for k in 1..ch.len_utf8() {
            points.push(at + k);
        }
    }
    for p in points {
        let events = run_chunks(vec![bytes[..p].to_vec(), bytes[p..].to_vec()]).await;
        assert_eq!(events, want, "split at {p}");
        assert!(!format!("{events:?}").contains('\u{fffd}'));
    }
}

/// T-P1.3-54: LF, CRLF, mixed and CR-only line endings (A8, V26).
#[tokio::test(start_paused = true)]
async fn t54_line_endings() {
    let crlf = text_body();
    let want = run_chunks(vec![crlf.clone().into_bytes()]).await;
    let lf = crlf.replace("\r\n", "\n");
    let cr = crlf.replace("\r\n", "\r");
    let mut mixed = String::new();
    for (i, block) in lf.split("\n\n").filter(|b| !b.is_empty()).enumerate() {
        mixed.push_str(block);
        mixed.push_str(["\n\n", "\r\n\r\n", "\r\r", "\n\r\n"][i % 4]);
    }
    for (what, body) in [("lf", lf), ("cr", cr), ("mixed", mixed)] {
        assert_eq!(run_chunks(vec![body.into_bytes()]).await, want, "{what}");
    }
}

/// T-P1.3-55: comments, keep-alives, BOM and other fields (A8, G4).
#[tokio::test(start_paused = true)]
async fn t55_comments_and_fields() {
    let body = text_body();
    let want = run_chunks(vec![body.clone().into_bytes()]).await;
    let noisy = format!(
        "\u{feff}: keep-alive\r\n\r\n:\n\n\r\nevent: message\r\nid: 7\r\nretry: 1000\r\n{}\r\n\r\n: bye\r\n",
        body.replace("\r\n\r\n", "\r\n\r\n: ping\r\n\r\n\r\n")
    );
    assert_eq!(run_chunks(vec![noisy.into_bytes()]).await, want);
}

/// T-P1.3-56: joined, spanning and long events; `data:` without a space;
/// two data lines in one event (A8, G4).
#[tokio::test(start_paused = true)]
async fn t56_joined_and_long_events() {
    let long = "y".repeat(1 << 20);
    let events = run_chunks(vec![
        event(&chunk(&json!([{ "text": long }]), Some("STOP"), None)).into_bytes(),
    ])
    .await;
    assert_eq!(text_of(&events).len(), 1 << 20);
    let one = chunk(&json!([{ "text": "a" }]), Some("STOP"), None).to_string();
    let no_space = format!("data:{one}\n\n");
    let split = one.find("\"parts\"").expect("parts");
    let two_lines = format!("data: {}\ndata: {}\n\n", &one[..split], &one[split..]);
    let want = run_chunks(vec![format!("data: {one}\n\n").into_bytes()]).await;
    assert_eq!(run_chunks(vec![no_space.into_bytes()]).await, want);
    assert_eq!(run_chunks(vec![two_lines.into_bytes()]).await, want);
    // The reader on its own: an event spanning three chunks.
    let mut r = SseReader::new();
    assert!(r.feed(b"da").is_empty(), "dispatched early");
    assert!(r.feed(b"ta: {\"a\"").is_empty(), "dispatched early");
    assert_eq!(
        r.feed(b":1}\r\n\r\ndata: 2\n\n"),
        vec![b"{\"a\":1}".to_vec(), b"2".to_vec()]
    );
}

/// T-P1.3-57: an unterminated last event is dispatched; invalid JSON ends
/// with `transient` and no retry (V26).
#[tokio::test(start_paused = true)]
async fn t57_unterminated_and_invalid() {
    let one = chunk(&json!([{ "text": "a" }]), Some("STOP"), None).to_string();
    let want = run_chunks(vec![format!("data: {one}\n\n").into_bytes()]).await;
    assert_eq!(
        run_chunks(vec![format!("data: {one}").into_bytes()]).await,
        want
    );
    assert_eq!(
        run_chunks(vec![format!("data: {one}\r\n").into_bytes()]).await,
        want
    );
    let first = event(&chunk(&json!([{ "text": "before" }]), None, None));
    let h = H::new(vec![
        raw(200, &[&first, "data: {not json\r\n\r\n"]),
        FakeExchange::from(&fixture("synthetic-text-answer")),
    ]);
    let (events, u) = h.run_simple().await;
    assert_eq!(text_of(&events), "before");
    assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
    assert_eq!((u.attempts, h.requests().len()), (1, 1));
}
