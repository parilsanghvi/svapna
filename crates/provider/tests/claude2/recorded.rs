//! The answers of step 0 (31 Dec 2026, the real API) replayed byte for byte (T-C2-44, C2-A1).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use svapna_provider::{Event, Fixture, Part, ProviderError};

use crate::cl::{OPUS, Reply, Step, whole_blocks};
use crate::p13::{last, retries, text_of};
use crate::rig::{R, notes, stored, with_notes};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/claude2/fixtures")
}

fn fixture(name: &str) -> Fixture {
    let path = dir().join(format!("recorded-{name}.json"));
    Fixture::load(&path).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Its events, read here and not by svapna.
fn said(fixture: &Fixture) -> Vec<Value> {
    let body = fixture.body();
    let lines = body.lines().filter_map(|line| line.strip_prefix("data: "));
    lines
        .map(|line| serde_json::from_str(line).expect("json"))
        .collect()
}

fn replay(name: &str) -> Reply {
    let Fixture { response, .. } = fixture(name);
    let chunks = response.chunks.into_iter();
    Reply::Http {
        status: response.status,
        headers: response.headers,
        body: chunks.map(|chunk| Step::Bytes(chunk.into())).collect(),
        blocks: Vec::new(),
    }
}

/// A part as the list below names it.
fn named(part: &Part) -> String {
    match part {
        Part::Text {
            provider: Some(_), ..
        } => "reasoning".to_owned(),
        Part::Text { text, .. } => format!("text of {}", text.len()),
        Part::ToolCall { name, args, .. } => format!("{name} {}", args["path"]),
        Part::ToolResult { .. } | Part::Picture { .. } => "?".to_owned(),
    }
}

/// An answer, its parts, its end, and its input, the parts written and read, and its output.
type Row = (
    &'static str,
    &'static [&'static str],
    &'static str,
    [u64; 4],
);

const ANSWERS: [Row; 11] = [
    (
        "loop-2",
        &["reasoning", "text of 132", "read_file \"auth.py\""],
        "tool_use",
        [768, 0, 0, 131],
    ),
    (
        "switch-two-calls",
        &["read_file \"auth.py\"", "read_file \"settings.py\""],
        "tool_use",
        [972, 0, 0, 97],
    ),
    (
        "notes-2",
        &["reasoning", "text of 123", "read_file \"auth.py\""],
        "tool_use",
        [825, 0, 0, 154],
    ),
    (
        "stop-at-max-tokens",
        &["reasoning"],
        "max_tokens",
        [521, 0, 0, 60],
    ),
    (
        "format-read",
        &["text of 544"],
        "end_turn",
        [1_676, 0, 0, 226],
    ),
    (
        "format-compare",
        &["reasoning", "text of 131"],
        "end_turn",
        [295, 0, 0, 107],
    ),
    (
        "format-check",
        &["text of 211"],
        "end_turn",
        [459, 0, 0, 101],
    ),
    (
        "format-validator",
        &["text of 442"],
        "end_turn",
        [1_152, 0, 0, 172],
    ),
    (
        "cache-1",
        &["text of 7"],
        "end_turn",
        [10_205, 10_191, 0, 6],
    ),
    (
        "cache-2",
        &["reasoning", "text of 7"],
        "end_turn",
        [10_205, 0, 10_191, 16],
    ),
    ("set-haiku", &["text of 107"], "end_turn", [51, 0, 0, 35]),
];

#[tokio::test(start_paused = true)]
async fn t44_the_recorded_answers() {
    for (name, parts, word, [input, written, cached, output]) in ANSWERS {
        let r = R::new([replay(name)]);
        let (events, usage) = r.run(with_notes()).await;
        let message = stored(&events);
        let got: Vec<String> = message.parts.iter().map(named).collect();
        assert_eq!(got, parts, "{name}");
        let Event::Finished { reason, .. } = last(&events) else {
            panic!("{name}: {events:?}")
        };
        assert_eq!(reason, word, "{name}");
        assert_eq!(
            [
                usage.input_tokens,
                usage.cache_write_tokens,
                usage.cached_input_tokens,
                usage.output_tokens,
            ],
            [input, written, cached, output].map(Some),
            "{name}"
        );
        let model = if name == "set-haiku" {
            "claude-haiku-5-5"
        } else {
            "claude-sonnet-5-6"
        };
        assert_eq!(usage.model_version.as_deref(), Some(model), "{name}");
        assert!(usage.complete && notes(&events).is_empty(), "{name}");

        let said = said(&fixture(name));
        let whole = whole_blocks(&said);
        for (part, block) in message.parts.iter().zip(&whole) {
            match part {
                Part::Text {
                    provider: Some(own),
                    ..
                } => assert_eq!(own["claude"], *block, "{name}"),
                Part::Text { text, .. } => assert_eq!(block["text"], **text, "{name}"),
                Part::ToolCall { args, provider, .. } => {
                    assert_eq!(block["input"], json!(args), "{name}");
                    let own = &provider.as_ref().expect("Claude's own")["claude"];
                    assert_eq!(own["id"], block["id"], "{name}");
                    assert_eq!(own["caller"], json!({ "type": "direct" }), "{name}");
                }
                Part::ToolResult { .. } | Part::Picture { .. } => panic!("{name}: {part:?}"),
            }
        }
        if name.starts_with("format-") {
            let answer = serde_json::from_str::<Value>(&text_of(&events));
            assert!(answer.is_ok_and(|answer| answer.is_object()), "{name}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t44_the_recorded_connection_that_closed_in_the_first_block() {
    let r = R::new([replay("stop-in-thinking")]);
    let (events, usage) = r.run(with_notes()).await;
    assert!(stored(&events).parts.is_empty());
    assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
    assert!(retries(&events).is_empty());
    assert_eq!((usage.attempts, usage.complete), (1, false));
    assert_eq!(
        (usage.input_tokens, usage.output_tokens),
        (Some(521), Some(3))
    );
}

#[tokio::test(start_paused = true)]
async fn t44_the_recorded_counts() {
    for (name, tokens) in [("count-tools", 1_505), ("count-format", 1_666)] {
        let r = R::new([replay(name)]);
        assert_eq!(r.count(with_notes()).await, Ok(tokens), "{name}");
    }
}

/// The recorded refusals, each with what it means (T-C2-34); the rest keep Claude's words.
#[tokio::test(start_paused = true)]
async fn t44_the_recorded_errors() {
    let rejected = |message: u32| ProviderError::ReasoningRejected {
        message: Some(message),
    };
    for (name, want) in [
        (
            "error-wrong-key",
            Some(ProviderError::AuthFailed {
                cause: svapna_provider::AuthCause::KeyRejected,
            }),
        ),
        ("error-unknown-model", Some(ProviderError::ModelNotFound)),
        ("floor-changed-system", Some(rejected(1))),
        ("floor-changed-tools", Some(rejected(1))),
        ("boundary-stale-thinking", Some(rejected(3))),
        ("notes-no-header", Some(ProviderError::SettingRefused)),
        ("error-empty-text", None),
        ("queued-before", None),
        ("format-read-raw", None),
        ("format-compare-raw", None),
        ("set-temperature", None),
        ("set-thinking-off", None),
        ("set-forced-tool", None),
    ] {
        let recorded = fixture(name);
        let body: Value = serde_json::from_str(&recorded.body()).expect("json");
        let words = body["error"]["message"].as_str().expect("a message");
        let want = want.unwrap_or_else(|| ProviderError::InvalidRequest {
            message: words.to_owned(),
        });
        let r = R::new([replay(name)]);
        let (events, usage) = r.run(with_notes()).await;
        assert_eq!(last(&events), &Event::Error(want), "{name}");
        assert_eq!(usage.attempts, 1, "{name}");
        let failure = usage.failures.first().expect("a failed attempt");
        assert_eq!(failure.http_status, Some(recorded.response.status));
        assert_eq!(failure.provider_message.as_deref(), Some(words), "{name}");
        assert_eq!(
            failure.provider_status.as_deref(),
            body["error"]["type"].as_str()
        );
    }
}

#[test]
fn t44_no_recording_holds_anything_private() {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir()).expect("the recordings").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(entry.path()).expect("a recording");
        for (start, after) in [
            ("sk-ant", ""),
            ("Bearer", ""),
            ("req_", "scrubbed"),
            ("msg_", "scrubbed"),
            ("org_", "-"),
            ("wrkspc_", "-"),
            ("x-api-key: ", "-"),
        ] {
            let held = text.match_indices(start);
            for (at, _) in held {
                let rest = &text[at + start.len()..];
                assert!(
                    !after.is_empty() && rest.starts_with(after),
                    "{name}: {start}"
                );
            }
        }
        let words = text.split(|c: char| !c.is_ascii_hexdigit() && c != '-');
        for word in words {
            assert!(uuid::Uuid::try_parse(word).is_err(), "{name}: {word}");
        }
        let fixture = Fixture::from_json(&text).expect("a fixture");
        assert!(fixture.request.body.is_none(), "{name} keeps a request");
        let headers = fixture.response.headers.iter().map(|(name, _)| &**name);
        for header in headers {
            assert!(
                ["content-type", "x-should-retry"].contains(&header),
                "{name}"
            );
        }
        assert!(name.starts_with("recorded-"), "{name}");
        names.push(name);
    }
    assert_eq!(names.len(), 27, "{names:?}");
    assert!(!names.iter().any(|name| name.contains(OPUS)));
}
