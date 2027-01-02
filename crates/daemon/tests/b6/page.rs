//! `usage.get`: what the Usage page is told (T-USE-48 and 59, and the second part of 20).

use serde_json::{Value, json};
use svapna_protocol::ProviderId;
use svapna_store::seams::{Fault, FileStep, on_file_steps};

use crate::day::*;
use crate::h::{BOTH, HELIUM};

fn role(name: &str, calls: u64, input: u64, output: u64) -> Value {
    json!({
        "role": name, "calls": calls, "inputTokens": input, "cachedInputTokens": 0,
        "outputTokens": output, "unknownCalls": 0,
    })
}

#[tokio::test]
async fn use59_a_home_where_nothing_was_used() {
    let d = Day::with_keys("use59", None, &[]);
    let mut c = d.client().await;
    let one = |provider: ProviderId| {
        json!({
            "provider": provider.as_str(), "hasKey": false, "room": "open",
            "limits": { "damaged": [] }, "used": { "calls": 0, "tokens": 0 }, "notRecorded": 0,
            "periods": { "today": [], "yesterday": [], "week": [], "allTime": [] },
        })
    };
    let want = json!({ "day": TODAY, "config": "ok", "providers": BOTH.map(one) });
    assert_eq!(get(&mut c).await, want);
    let usage = crate::support::all_files(&d.still_home().join("usage"));
    assert!(usage.is_empty(), "asking writes nothing: {usage:?}");
    assert!(d.config().is_none());
}

/// Four rows, one call under way, one that ended without a row and one whose row couldn't be written.
#[tokio::test]
async fn use59_the_checks_own_count() {
    for provider in BOTH {
        let d = Day::new("use59b", None);
        let store = d.store();
        for name in ["wake", "wake", "judgeLight", "futureRole"] {
            d.used(provider, name, 1, 1_100);
        }
        let under_way = store.take_place(provider.into()).expect("no limit");
        let (place, pass) = store.take_place(provider.into()).expect("no limit");
        pass.mark_sent();
        drop(place);
        let (place, pass) = store.take_place(provider.into()).expect("no limit");
        pass.mark_sent();
        let full = on_file_steps(
            d.home(),
            Box::new(|_: &std::path::Path, step: FileStep<'_>| {
                matches!(step, FileStep::Write(_)).then(|| Fault {
                    written: 0,
                    error: std::io::Error::other("no room on the disk"),
                })
            }),
        );
        let lost = store.record_placed_call(&row(provider, "wake", 1, 1_100), place);
        assert!(lost.is_err(), "the disk is full");
        drop(full);
        let mut c = d.client().await;
        let page = get(&mut c).await;
        assert_eq!(page["since"], TODAY);
        let one = of(&page, provider);
        assert_eq!(one["hasKey"], true);
        assert_eq!(one["used"], json!({ "calls": 7, "tokens": 5_500 }));
        assert_eq!(one["notRecorded"], 2);
        let today = [
            role("futureRole", 1, 1_100, 0),
            role("judgeLight", 1, 1_100, 0),
            role("wake", 2, 2_200, 0),
        ];
        assert_eq!(one["periods"]["today"], json!(today));
        drop(under_way);
        let after = of(&get(&mut c).await, provider);
        assert_eq!(after["used"], json!({ "calls": 6, "tokens": 5_500 }));
        let still = of(&page, other(provider));
        assert_eq!(still["used"], json!({ "calls": 0, "tokens": 0 }));
    }
}

/// What a real call adds, with its counts and without.
#[tokio::test]
async fn use59_the_counts_of_a_call() {
    let d = Day::new("use59c", None);
    let mut without = row(ProviderId::Claude, "wake", 1, 0);
    (without.input_tokens, without.output_tokens) = (None, None);
    without.tokens_complete = false;
    let store = d.store();
    store.record_model_call(&without).expect("a row");
    let mut cached = row(ProviderId::Claude, "dream", 1, 10_000);
    cached.output_tokens = Some(500);
    (cached.cached_input_tokens, cached.cache_write_tokens) = (Some(9_500), Some(200));
    store.record_model_call(&cached).expect("a row");
    let mut c = d.client().await;
    let claude = of(&get(&mut c).await, ProviderId::Claude);
    let want = json!([
        {
            "role": "dream", "calls": 1, "inputTokens": 10_000, "cachedInputTokens": 9_500,
            "cacheWriteTokens": 200, "outputTokens": 500, "unknownCalls": 0,
        },
        {
            "role": "wake", "calls": 1, "inputTokens": 0, "cachedInputTokens": 0,
            "outputTokens": 0, "unknownCalls": 1,
        },
    ]);
    assert_eq!(claude["periods"]["today"], want);
    assert_eq!(claude["used"], json!({ "calls": 2, "tokens": 10_500 }));
}

fn calls_of(one: &Value) -> [u64; 4] {
    ["today", "yesterday", "week", "allTime"].map(|period| {
        let roles = one["periods"][period].as_array().expect("a period").iter();
        roles
            .map(|role| role["calls"].as_u64().expect("calls"))
            .sum()
    })
}

/// T-USE-48: the four periods over the end of a year, and when the next week begins.
#[tokio::test]
async fn use48_the_four_periods() {
    const DAY: i64 = 24 * 3_600;
    for provider in BOTH {
        let d = Day::new("use48", None);
        for (before, calls) in [(-9, 1), (-8, 2), (-6, 4), (-5, 8), (-4, 16)] {
            d.wall.at(before * DAY);
            d.used(provider, "wake", calls, 0);
        }
        d.wall.at(-4 * DAY + 2 * 3_600);
        let mut c = d.client().await;
        let friday = get(&mut c).await;
        assert_eq!(
            (&friday["day"], &friday["since"]),
            (&json!("2027-01-01"), &json!("2026-12-27"))
        );
        assert_eq!(calls_of(&of(&friday, provider)), [16, 8, 30, 31]);
        d.wall.at(-2 * DAY);
        let sunday = get(&mut c).await;
        assert_eq!(calls_of(&of(&sunday, provider)), [0, 0, 30, 31]);
        d.wall.at(-DAY);
        let monday = get(&mut c).await;
        assert_eq!(calls_of(&of(&monday, provider)), [0, 0, 0, 31]);
    }
}

/// T-USE-20 and 59: which field is damaged, and what the limits are.
#[tokio::test]
async fn use20_a_damaged_field_on_the_page() {
    let rows = [
        ("calls = 0", json!({ "damaged": ["calls"] }), "unreadable"),
        (
            "tokens = \"2M\"",
            json!({ "damaged": ["tokens"] }),
            "unreadable",
        ),
        (
            "calls = 5\nx_tokens = 5.0",
            json!({ "calls": 5, "damaged": ["tokens"] }),
            "unreadable",
        ),
        (
            "calls = true\nx_tokens = -1",
            json!({ "damaged": ["calls", "tokens"] }),
            "unreadable",
        ),
        (
            "calls = 5\nx_tokens = 2_000_000",
            json!({ "calls": 5, "tokens": 2_000_000, "damaged": [] }),
            "open",
        ),
    ];
    for (lines, limits, room) in rows {
        for provider in BOTH {
            let key = provider.as_str();
            let lines = format!("{key}_{}", lines.replace("x_", &format!("{key}_")));
            let d = Day::new("use20p", Some(&format!("[daily_limits]\n{lines}\n")));
            let mut c = d.client().await;
            let page = get(&mut c).await;
            assert_eq!(page["config"], "ok", "{lines}");
            let one = of(&page, provider);
            assert_eq!(
                (&one["limits"], &one["room"]),
                (&limits, &json!(room)),
                "{lines}"
            );
            let free = of(&page, other(provider));
            assert_eq!(
                (&free["limits"], &free["room"]),
                (&json!({ "damaged": [] }), &json!("open"))
            );
        }
    }
}

/// T-USE-21, 20 and 59: the file's three states, and the notice a window gets.
#[tokio::test]
async fn use21_what_the_page_is_told_of_the_file() {
    let models = format!("[models]\nwake = \"{HELIUM}\"\n");
    let rows = [
        (None, "ok", "open", Value::Null),
        (Some(models.clone()), "ok", "open", Value::Null),
        (
            Some(format!("{models}[daily_limits]\n")),
            "ok",
            "open",
            Value::Null,
        ),
        (
            Some("[models\n[daily_limits]\ngemini_calls = 100\n".to_owned()),
            "unreadable",
            "unreadable",
            json!({ "keys": [], "unreadable": true }),
        ),
        (
            Some("a = 1\na = 1\n".to_owned()),
            "unreadable",
            "unreadable",
            json!({ "keys": [], "unreadable": true }),
        ),
        (
            Some("[daily_limits]\ngemini_calls = 9223372036854775808\n".to_owned()),
            "unreadable",
            "unreadable",
            json!({ "keys": [], "unreadable": true }),
        ),
        (
            Some("daily_limits = 5\n".to_owned()),
            "limitsNotATable",
            "unreadable",
            json!({ "keys": ["daily_limits"], "unreadable": false }),
        ),
        (
            Some("daily_limits = []\n".to_owned()),
            "limitsNotATable",
            "unreadable",
            json!({ "keys": ["daily_limits"], "unreadable": false }),
        ),
        (
            Some("[daily_limits]\ngemini_call = 50\nclaude_tokens = 0\n".to_owned()),
            "ok",
            "",
            json!({ "keys": ["daily_limits.claude_tokens", "daily_limits.gemini_call"], "unreadable": false }),
        ),
    ];
    for (config, state, room, notice) in rows {
        let d = Day::new("use21p", config.as_deref());
        let mut c = d.client().await;
        let page = get(&mut c).await;
        assert_eq!(page["config"], state, "{config:?}");
        for provider in BOTH {
            if !room.is_empty() {
                assert_eq!(of(&page, provider)["room"], room, "{config:?}");
            }
        }
        let note = c
            .notes
            .iter()
            .find(|note| note["method"] == "daemon.configWarning");
        let mut told = note.map_or(Value::Null, |note| note["params"].clone());
        if let Some(keys) = told.get_mut("keys").and_then(Value::as_array_mut) {
            keys.sort_by_key(Value::to_string);
        }
        assert_eq!(told, notice, "{config:?}");
    }
}

/// T-USE-59: nobody else may ask for more than there is.
#[tokio::test]
async fn use59_wrong_questions() {
    let d = Day::new("use59d", None);
    let mut c = d.client().await;
    for params in [json!({ "provider": "gemini" }), json!([1])] {
        let answer = c.call("usage.get", params.clone()).await;
        assert_eq!(
            crate::support::code(&answer),
            Some(-32_602),
            "{params}: {answer}"
        );
    }
}
