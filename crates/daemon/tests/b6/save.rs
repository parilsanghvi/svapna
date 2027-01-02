//! `usage.setLimits`: what a save changes and what it refuses (T-USE-18, 60 and 70).

use serde_json::{Value, json};
use svapna_protocol::ProviderId;

use crate::day::*;
use crate::h::{BOTH, until};

use crate::support::{F0, Step, code, gate, turn};

/// A file a user wrote, with CRLF, comments and keys svapna doesn't know.
const TYPED: &str = "# mine\r\n[models]\r\nwake = \"gemini-helium\" # the agent\r\n\r\n[daily_limits]\r\ngemini_tokens = 9000 # low\r\nclaude_tokens = 8000\r\ngemini_call = 50\r\n\r\n[providers.gemini]\r\ninput_tpm = 1000000\r\n";

fn limits(page: &Value, provider: ProviderId) -> Value {
    of(page, provider)["limits"].clone()
}

#[tokio::test]
async fn use60_only_what_is_named_changes() {
    for provider in BOTH {
        let d = Day::new("use60", Some(TYPED));
        let mut c = d.client().await;
        let others = limits(&get(&mut c).await, other(provider));
        let key = provider.as_str();
        let old = if provider == ProviderId::Gemini {
            9_000
        } else {
            8_000
        };
        assert_eq!(
            set(&mut c, &[change(provider, "calls", 5)]).await["result"],
            json!({})
        );
        let page = get(&mut c).await;
        assert_eq!(
            limits(&page, provider),
            json!({ "calls": 5, "tokens": old, "damaged": [] })
        );
        assert_eq!(limits(&page, other(provider)), others);
        let text = d.config().expect("the file");
        let kept: Vec<&str> = text
            .split_inclusive('\n')
            .filter(|line| !line.contains(&format!("{key}_calls")))
            .collect();
        assert_eq!(kept.concat(), TYPED, "only the new line is new");

        assert_eq!(
            set(&mut c, &[change(provider, "tokens", Value::Null)]).await["result"],
            json!({})
        );
        assert_eq!(
            limits(&get(&mut c).await, provider),
            json!({ "calls": 5, "damaged": [] })
        );
        assert_eq!(
            set(&mut c, &[change(provider, "tokens", Value::Null)]).await["result"],
            json!({}),
            "nothing to clear"
        );

        let most = [
            change(provider, "calls", 1_000_000),
            change(provider, "tokens", 10_000_000_000_u64),
            change(other(provider), "calls", 1),
            change(other(provider), "tokens", 1),
        ];
        assert_eq!(set(&mut c, &most).await["result"], json!({}));
        for _ in 0..2 {
            let page = get(&mut c).await;
            assert_eq!(
                limits(&page, provider),
                json!({ "calls": 1_000_000, "tokens": 10_000_000_000_u64, "damaged": [] })
            );
            assert_eq!(
                limits(&page, other(provider)),
                json!({ "calls": 1, "tokens": 1, "damaged": [] })
            );
        }
        drop(c);
        let d = d.again().await;
        let mut c = d.client().await;
        assert_eq!(
            limits(&get(&mut c).await, provider)["tokens"],
            10_000_000_000_u64,
            "after a start too"
        );
    }
}

#[tokio::test]
async fn use60_what_is_refused() {
    let d = Day::new("use60r", Some(TYPED));
    let mut c = d.client().await;
    let before = get(&mut c).await;
    let good = change(ProviderId::Gemini, "calls", 5);
    let gemini = |unit: &str, value: Value| change(ProviderId::Gemini, unit, value);
    let bad = [
        json!({ "provider": "openai", "unit": "calls", "value": 5 }),
        json!({ "provider": "Gemini", "unit": "calls", "value": 5 }),
        gemini("call", json!(5)),
        gemini("calls", json!(6)),
        gemini("tokens", json!(0)),
        gemini("tokens", json!(-1)),
        change(ProviderId::Claude, "calls", 1_000_001),
        gemini("tokens", json!(10_000_000_001_u64)),
        gemini("tokens", json!(1.5)),
        gemini("tokens", json!("5")),
        gemini("tokens", json!(true)),
        json!({ "provider": "gemini", "unit": "tokens" }),
        json!({ "provider": "gemini", "unit": "tokens", "value": 5, "force": true }),
    ];
    let mut asked: Vec<Value> = bad
        .into_iter()
        .map(|bad| json!({ "changes": [good, bad] }))
        .collect();
    asked.extend([
        json!({ "changes": [] }),
        json!({}),
        json!({ "changes": [good], "force": true }),
        json!([good]),
    ]);
    for params in asked {
        let answer = c.call("usage.setLimits", params.clone()).await;
        assert_eq!(code(&answer), Some(-32_602), "{params}: {answer}");
        assert_eq!(d.config().as_deref(), Some(TYPED), "{params}");
    }
    assert_eq!(get(&mut c).await, before, "the old limits hold");
}

/// T-USE-60: the first limit on a home that has no `config.toml`.
#[tokio::test]
async fn use60_a_home_without_a_file() {
    let d = Day::new("use60n", None);
    let mut c = d.client().await;
    limit(&mut c, ProviderId::Claude, Some(500), None).await;
    let text = d.config().expect("a file");
    let lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
    assert_eq!(lines, ["[daily_limits]", "claude_calls = 500"]);
}

/// T-USE-20, 21 and 70: with such a file nothing can be saved, a clear neither, and it stays as it is.
#[tokio::test]
async fn use70_a_file_that_cant_be_read() {
    for text in ["[models\n", "daily_limits = 5\n"] {
        let started = Day::new("use70a", Some(text));
        let meanwhile = Day::new("use70b", Some("[daily_limits]\ngemini_calls = 7\n"));
        std::fs::write(meanwhile.home().join("config.toml"), text).expect("broken by hand");
        for d in [&started, &meanwhile] {
            let mut c = d.client().await;
            let before = get(&mut c).await;
            for value in [json!(5), Value::Null] {
                let answer = set(&mut c, &[change(ProviderId::Gemini, "calls", value)]).await;
                assert!(answer.get("error").is_some(), "{text}: {answer}");
                assert_eq!(d.config().as_deref(), Some(text));
            }
            assert_eq!(get(&mut c).await, before, "{text}: what held still holds");
        }
        std::fs::write(started.home().join("config.toml"), "").expect("repaired");
        let mut c = started.client().await;
        let answer = set(&mut c, &[change(ProviderId::Gemini, "calls", 5)]).await;
        assert!(
            answer.get("error").is_some(),
            "only after the next start: {answer}"
        );
        assert_eq!(started.config().as_deref(), Some(""));
    }
}

/// T-USE-70: what the user typed meanwhile holds together with what is saved.
#[tokio::test]
async fn use70_a_save_takes_over_what_was_typed() {
    let d = Day::new("use70c", Some("[daily_limits]\ngemini_calls = 7\n"));
    let mut c = d.client().await;
    std::fs::write(
        d.home().join("config.toml"),
        "[daily_limits]\ngemini_calls = 9\ngemini_tokens = 800\n",
    )
    .expect("typed");
    assert_eq!(
        limits(&get(&mut c).await, ProviderId::Gemini),
        json!({ "calls": 7, "damaged": [] })
    );
    limit(&mut c, ProviderId::Claude, Some(3), None).await;
    let page = get(&mut c).await;
    assert_eq!(
        limits(&page, ProviderId::Gemini),
        json!({ "calls": 9, "tokens": 800, "damaged": [] })
    );
    assert_eq!(
        limits(&page, ProviderId::Claude),
        json!({ "calls": 3, "damaged": [] })
    );
}

/// T-USE-18: two saves of one field at the same moment; the daemon and the file end on the same number.
#[tokio::test]
async fn use18_two_windows_save_at_once() {
    let d = Day::new("use18w", None);
    let (mut a, mut b) = (d.client().await, d.client().await);
    for round in 1..=10_u64 {
        let (one, two) = (
            [change(ProviderId::Gemini, "calls", round)],
            [change(ProviderId::Gemini, "calls", round + 100)],
        );
        let (one, two) = tokio::join!(set(&mut a, &one), set(&mut b, &two));
        assert_eq!((&one["result"], &two["result"]), (&json!({}), &json!({})));
        let held = limits(&get(&mut a).await, ProviderId::Gemini)["calls"].clone();
        assert!(held == round || held == round + 100, "{held}");
        let text = d.config().expect("the file");
        assert!(
            text.contains(&format!("gemini_calls = {held}\n")),
            "{held}: {text}"
        );
    }
}

/// T-USE-18: a limit saved while two chats wait for their answers.
#[tokio::test]
async fn use18_saved_during_a_run() {
    let f = F0::new("use18");
    for provider in BOTH {
        let d = Day::new("use18", None);
        d.used(provider, "wake", 5, 0);
        let mut c = d.client().await;
        let mut chats = Vec::new();
        let door = gate();
        for n in 1..=2 {
            let chat = d.chat(&mut c, provider, &f.repo).await;
            if provider == ProviderId::Gemini {
                let read = crate::support::call("read_file", &json!({ "path": "README.md" }));
                let step = Step::Gate(std::sync::Arc::clone(&door));
                d.tt.push(turn(&[read], "STOP").with_step(0, step));
            } else {
                d.door.shut(0);
                d.answers(provider, 1);
            }
            let taken = d.send(&mut c, &chat, "go").await;
            assert!(taken.get("result").is_some(), "{taken}");
            until("the request", || d.sent(provider) == n).await;
            chats.push(chat);
        }
        limit(&mut c, provider, Some(5), None).await;
        door.add_permits(2);
        d.door.open();
        d.door.open();
        for chat in &chats {
            d.rests(chat).await;
            d.stopped(chat, provider, Some(("calls", 5)), &reached(provider, 5));
            assert_eq!(
                d.of(chat, "toolResult").len(),
                1,
                "the answer and its result are kept"
            );
        }
        assert_eq!(d.sent(provider), 2);
        let first = &chats[0];

        limit(&mut c, provider, Some(7), None).await;
        resumes(&d, &mut c, first).await;
        d.stopped(first, provider, Some(("calls", 7)), &reached(provider, 7));
        limit(&mut c, provider, Some(8), None).await;
        assert_eq!(d.sent(provider), 2, "nothing goes on by itself");
        d.answers(provider, 1);
        resumes(&d, &mut c, first).await;
        d.stopped(first, provider, Some(("calls", 8)), &reached(provider, 8));
        assert_eq!(d.sent(provider), 3);
        limit(&mut c, provider, None, None).await;
        d.says(provider, "Done.");
        resumes(&d, &mut c, first).await;
        assert_eq!(d.of(first, "error").len(), 3);
        assert_eq!(d.sent(provider), 4);
        d.done();
    }
}

async fn resumes(d: &Day, c: &mut crate::support::Client, chat: &str) {
    crate::chats::resume(d, c, chat).await;
}
