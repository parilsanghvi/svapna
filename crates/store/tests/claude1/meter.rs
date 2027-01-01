//! Meter rows and totals of more than one provider.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::{Value, json};
use svapna_store::layout::{meter_dir, usage_totals_path};
use svapna_store::{ModelCall, Provider, RoleTotals};

use crate::support::{Home, append_raw, json_file, json_lines, names, read, read_str, write};

const DAY: &str = "2026-11-29";

fn call(provider: Provider, input: u64) -> ModelCall {
    ModelCall {
        provider,
        model: "m1".to_owned(),
        calls: 1,
        attempts: 1,
        input_tokens: Some(input),
        output_tokens: Some(1),
        cached_input_tokens: None,
        cache_write_tokens: None,
        tokens_complete: true,
        role: "wake".to_owned(),
        owner: "task-1".to_owned(),
        chat_id: None,
        tier: None,
    }
}

fn meter(home: &Home) -> PathBuf {
    meter_dir(home.root()).join("2026-11.jsonl")
}

fn record(home: &Home, call: &ModelCall) -> String {
    home.store.record_model_call(call).expect("a row").id
}

/// A provider's calls and input tokens on `DAY`.
fn sums(home: &Home, provider: Provider) -> (u64, u64) {
    let totals = home.store.usage_totals(provider).expect("totals");
    let day = totals.for_day(DAY, "wake");
    (day.calls, day.input_tokens)
}

fn files(home: &Home) -> BTreeSet<String> {
    let dir = usage_totals_path(home.root(), Provider::Gemini);
    let dir = dir.parent().expect("the usage folder");
    names(dir).into_iter().collect()
}

#[test]
fn t18_what_a_row_says_about_the_cache() {
    let mut home = Home::new("c1t18");
    record(&home, &call(Provider::Gemini, 10));
    let claude = ModelCall {
        cached_input_tokens: Some(5_000),
        cache_write_tokens: Some(2_000),
        ..call(Provider::Claude, 7_100)
    };
    record(&home, &claude);
    record(&home, &call(Provider::Claude, 3));
    let cut = ModelCall {
        input_tokens: None,
        output_tokens: None,
        tokens_complete: false,
        ..call(Provider::Claude, 0)
    };
    record(&home, &cut);
    let rows = json_lines(&meter(&home));
    let row = &rows[1];
    assert_eq!(row["provider"], "claude");
    assert_eq!(row["inputTokens"], 7_100);
    assert_eq!(row["cachedInputTokens"], 5_000);
    assert_eq!(row["cacheWriteTokens"], 2_000);
    for n in [0, 2, 3] {
        let row = rows[n].as_object().expect("a row");
        assert!(!row.contains_key("cacheWriteTokens"), "{n}: {row:?}");
    }
    assert_eq!(rows[3]["inputTokens"], Value::Null, "unknown is never 0");
    home.reopen();
    let read = home.store.meter_rows().expect("rows");
    let written: Vec<_> = read.iter().map(|row| row.cache_write_tokens).collect();
    assert_eq!(written, [None, Some(2_000), None, None]);
}

/// The fields of a Gemini row, in their order, are those of the version before.
#[test]
fn t18_a_gemini_row_gained_nothing() {
    let home = Home::new("c1t18b");
    let id = record(&home, &call(Provider::Gemini, 10));
    let at = json_lines(&meter(&home))[0]["at"].clone();
    let want = format!(
        "{{\"v\":1,\"id\":\"{id}\",\"at\":{at},\"provider\":\"gemini\",\"model\":\"m1\",\"calls\":1,\
         \"attempts\":1,\"inputTokens\":10,\"outputTokens\":1,\"cachedInputTokens\":null,\
         \"tokensComplete\":true,\"role\":\"wake\",\"owner\":\"task-1\",\"tier\":null}}"
    );
    assert_eq!(read_str(&meter(&home)).trim_end(), want);
}

#[test]
fn t19_each_provider_has_its_own_totals() {
    let mut home = Home::new("c1t19");
    for input in [1, 2, 3] {
        record(&home, &call(Provider::Gemini, input));
    }
    assert!(!files(&home).contains("claude.json"), "{:?}", files(&home));
    for input in [100, 200] {
        record(&home, &call(Provider::Claude, input));
    }
    let both = |home: &Home| {
        assert_eq!(sums(home, Provider::Gemini), (3, 6));
        assert_eq!(sums(home, Provider::Claude), (2, 300));
        assert_eq!(sums(home, Provider::Fake), (0, 0));
    };
    both(&home);
    home.reopen();
    both(&home);

    let paths = [Provider::Gemini, Provider::Claude].map(|p| usage_totals_path(home.root(), p));
    let before = paths.each_ref().map(|path| json_file(path));
    for path in &paths {
        std::fs::remove_file(path).expect("remove");
    }
    home.reopen();
    both(&home);
    assert_eq!(paths.each_ref().map(|path| json_file(path)), before);

    home.clock.set("2026-11-30T10:00:00Z");
    record(&home, &call(Provider::Claude, 7));
    let (day, today) = home
        .store
        .usage_today(&[Provider::Gemini, Provider::Claude])
        .expect("today");
    assert_eq!(day, "2026-11-30");
    let sevens = RoleTotals {
        calls: 1,
        attempts: 1,
        input_tokens: 7,
        output_tokens: 1,
        ..RoleTotals::default()
    };
    assert_eq!(
        today,
        [
            (Provider::Gemini, RoleTotals::default()),
            (Provider::Claude, sevens)
        ]
    );
    both(&home);
}

/// Claude C5 U2: what was written to the cache is summed over calls and roles, and absent when no call said.
#[test]
fn c5_the_day_sums_what_was_written_to_the_cache() {
    let mut home = Home::new("c5u2");
    let written = |home: &Home| {
        let (_, today) = home
            .store
            .usage_today(&[Provider::Gemini, Provider::Claude])
            .expect("today");
        [0, 1].map(|n: usize| today[n].1.cache_write_tokens)
    };
    let claude = |role: &str, tokens: Option<u64>| ModelCall {
        cache_write_tokens: tokens,
        role: role.to_owned(),
        ..call(Provider::Claude, 10)
    };
    record(&home, &call(Provider::Gemini, 1));
    record(&home, &claude("wake", None));
    assert_eq!(written(&home), [None, None]);
    record(&home, &claude("judge", Some(0)));
    assert_eq!(written(&home), [None, Some(0)]);
    for (role, tokens) in [
        ("wake", Some(2_000)),
        ("wake", None),
        ("judge", Some(300)),
        ("wake", Some(40)),
    ] {
        record(&home, &claude(role, tokens));
    }
    assert_eq!(written(&home), [None, Some(2_340)]);
    let gemini = usage_totals_path(home.root(), Provider::Gemini);
    assert!(!read_str(&gemini).contains("cacheWriteTokens"));
    home.reopen();
    assert_eq!(written(&home), [None, Some(2_340)]);
    std::fs::remove_file(usage_totals_path(home.root(), Provider::Claude)).expect("remove");
    home.reopen();
    assert_eq!(written(&home), [None, Some(2_340)], "rebuilt from the rows");
}

/// NN3: asking for the totals of a provider that was never called writes nothing.
#[test]
fn t25_a_provider_never_called_gets_no_file() {
    let mut home = Home::new("c1t25");
    record(&home, &call(Provider::Gemini, 1));
    home.reopen();
    let before = files(&home);
    for _ in 0..2 {
        let totals = home.store.usage_totals(Provider::Claude).expect("totals");
        assert_eq!((totals.last_row_id, totals.days.len()), (None, 0));
        home.reopen();
    }
    assert_eq!(files(&home), before);
}

/// Rows of the version before, and one from before P1.5, whose totals stand as they are.
#[test]
fn t25_old_rows_are_read_and_left() {
    let mut home = Home::new("c1t25b");
    let id = |n: u32| format!("019ad000-0000-7000-8000-00000000000{n}");
    let mut older = json!({
        "v": 1, "id": id(1), "at": "2026-11-29T08:00:00.000Z", "provider": "gemini",
        "model": "gemini-4-hydrogen", "calls": 1, "attempts": 1, "inputTokens": 4,
        "outputTokens": 1, "tokensComplete": true, "role": "wake", "owner": "task-1"
    });
    let first = older.to_string();
    older["id"] = json!(id(2));
    older["cachedInputTokens"] = json!(2);
    older["tier"] = Value::Null;
    write(&meter(&home), format!("{first}\n{older}\n"));
    home.reopen();
    assert_eq!(sums(&home, Provider::Gemini), (2, 8));
    let paths = [
        meter(&home),
        usage_totals_path(home.root(), Provider::Gemini),
    ];
    let before = paths.each_ref().map(|path| read(path));
    home.reopen();
    let rows = home.store.meter_rows().expect("rows");
    assert!(rows.iter().all(|row| row.cache_write_tokens.is_none()));
    assert_eq!(sums(&home, Provider::Gemini), (2, 8));
    assert_eq!(sums(&home, Provider::Claude), (0, 0));
    assert_eq!(paths.each_ref().map(|path| read(path)), before);
    assert!(!files(&home).contains("claude.json"));
}

/// A row as a later version may write it, with a field nobody knows here.
fn future(n: u32) -> String {
    let row = json!({
        "v": 1, "id": format!("019ad000-0000-7000-8000-0000000000f{n}"),
        "at": "2026-11-29T10:00:00.000Z", "provider": "future", "model": "future-1",
        "calls": 1, "attempts": 1, "inputTokens": 1_000_000, "outputTokens": 1,
        "cachedInputTokens": null, "tokensComplete": true, "role": "wake", "owner": "task-1",
        "tier": null, "newField": { "a": 1 }
    });
    format!("{row}\n")
}

#[test]
fn t20_a_row_of_an_unknown_provider_is_skipped_and_kept() {
    let mut home = Home::new("c1t20");
    record(&home, &call(Provider::Gemini, 1));
    record(&home, &call(Provider::Claude, 10));
    append_raw(&meter(&home), future(1));
    home.reopen();
    record(&home, &call(Provider::Gemini, 2));
    record(&home, &call(Provider::Claude, 20));
    append_raw(&meter(&home), future(2));

    let paths = [Provider::Gemini, Provider::Claude].map(|p| usage_totals_path(home.root(), p));
    let before = paths.each_ref().map(|path| {
        let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        (read(path), changed)
    });
    for _ in 0..2 {
        home.reopen();
        assert_eq!(sums(&home, Provider::Gemini), (2, 3));
        assert_eq!(sums(&home, Provider::Claude), (2, 30));
        let after = paths.each_ref().map(|path| {
            let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok();
            (read(path), changed)
        });
        assert_eq!(after, before, "no rebuild at a start");
    }

    record(&home, &call(Provider::Claude, 30));
    for path in &paths {
        std::fs::remove_file(path).expect("remove");
    }
    home.reopen();
    assert_eq!(
        sums(&home, Provider::Gemini),
        (2, 3),
        "rebuilt past the row"
    );
    assert_eq!(sums(&home, Provider::Claude), (3, 60));
    let text = read_str(&meter(&home));
    assert_eq!(text.lines().count(), 7);
    for n in [1, 2] {
        assert!(text.contains(&future(n)), "{n}: the row changed");
    }
    let rows = home.store.meter_rows().expect("rows");
    assert_eq!(
        rows.iter().filter(|row| row.provider == "future").count(),
        2
    );
    assert!(!files(&home).contains("future.json"));
}

#[test]
fn t19_the_three_names() {
    for (provider, name) in [
        (Provider::Gemini, "gemini"),
        (Provider::Claude, "claude"),
        (Provider::Fake, "fake"),
    ] {
        assert_eq!(provider.as_str(), name);
        assert_eq!(Provider::parse(name), Ok(provider));
    }
    for name in ["future", "Claude", "anthropic", ""] {
        assert!(Provider::parse(name).is_err(), "{name}");
    }
}
