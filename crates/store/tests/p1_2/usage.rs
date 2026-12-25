//! The usage meter (T-P1.2-20 totals part, 22 to 33, 119; A4, A14, U1 to U4, D3, S7, S10, S11, S40).

use std::sync::Arc;

use serde_json::json;
use svapna_store::layout::{meter_dir, usage_totals_path};
use svapna_store::{ChatId, Provider, StoreError};

use super::jsonl::{call, new_chat};
use super::support::{Home, at, is_rfc3339_utc, json_file, json_lines, read, write};

fn is_uuid_v7(s: &str) -> bool {
    svapna_store::is_lowercase_uuid(s) && s.as_bytes()[14] == b'7'
}

fn total_calls(t: &svapna_store::UsageTotals) -> u64 {
    t.days
        .values()
        .flat_map(std::collections::BTreeMap::values)
        .map(|r| r.calls)
        .sum()
}

/// T-P1.2-22: a call writes a full meter row in the UTC month's file and updates the local day's totals (U1, S10, S11, S22, S40).
#[test]
fn t22_record_writes_row_and_totals() {
    let mut home = Home::new("t22");
    home.clock.set("2026-11-29T10:00:00Z");
    let chat: ChatId = new_chat(&mut home);
    let clock = Arc::clone(&home.clock);
    clock.set_offset_fn(|_| 5 * 3600 + 1800);
    let mut c1 = call(Provider::Fake, "wake", Some(100), Some(20));
    c1.chat_id = Some(chat.clone());
    let r1 = home.store.record_model_call(&c1).expect("record 1");
    let r2 = home
        .store
        .record_model_call(&call(Provider::Fake, "wake", Some(100), Some(20)))
        .expect("record 2");
    let rows = json_lines(&meter_dir(home.root()).join("2026-11.jsonl"));
    assert_eq!(rows.len(), 2);
    for (row, rec) in rows.iter().zip([&r1, &r2]) {
        for k in [
            "v",
            "id",
            "at",
            "provider",
            "model",
            "calls",
            "attempts",
            "inputTokens",
            "outputTokens",
            "tokensComplete",
            "role",
            "owner",
        ] {
            assert!(row.get(k).is_some(), "meter row lacks {k}: {row}");
        }
        assert!(is_uuid_v7(row["id"].as_str().unwrap_or_default()), "{row}");
        assert!(
            is_rfc3339_utc(row["at"].as_str().unwrap_or_default()),
            "{row}"
        );
        assert_eq!(row["id"], json!(rec.id));
        assert_eq!(row["provider"], json!("fake"));
        assert_eq!(row["role"], json!("wake"));
        assert_eq!(row["owner"], json!("task-1"));
    }
    assert_eq!(rows[0]["chatId"], json!(chat.as_str()));
    assert!(rows[1].get("chatId").is_none_or(serde_json::Value::is_null));
    let totals = home.store.usage_totals(Provider::Fake).expect("totals");
    let t = totals.for_day("2026-11-29", "wake");
    assert_eq!((t.calls, t.input_tokens, t.output_tokens), (2, 200, 40));
    let file = json_file(&usage_totals_path(home.root(), Provider::Fake));
    assert_eq!(file["v"], json!(1));
    assert_eq!(file["lastRowId"], json!(r2.id));
}

/// T-P1.2-23: totals sum per role, and `calls` sums the field (U1).
#[test]
fn t23_totals_per_role() {
    let home = Home::new("t23");
    for i in 0..5 {
        home.store
            .record_model_call(&call(Provider::Gemini, "wake", Some(10 + i), Some(i)))
            .expect("wake");
    }
    for _ in 0..2 {
        home.store
            .record_model_call(&call(Provider::Gemini, "reviewer", Some(7), Some(3)))
            .expect("reviewer");
    }
    let mut three = call(Provider::Gemini, "reviewer", Some(1), Some(1));
    three.calls = 3;
    home.store.record_model_call(&three).expect("calls 3");
    let t = home.store.usage_totals(Provider::Gemini).expect("totals");
    let w = t.for_day("2026-11-29", "wake");
    assert_eq!((w.calls, w.input_tokens, w.output_tokens), (5, 60, 10));
    let r = t.for_day("2026-11-29", "reviewer");
    assert_eq!((r.calls, r.input_tokens, r.output_tokens), (5, 15, 7));
}

/// T-P1.2-24: totals and meter rows survive a restart, and consistent totals are not rewritten on read (A4, U2).
#[test]
fn t24_survive_restart() {
    let mut home = Home::new("t24");
    for i in 0..4 {
        home.store
            .record_model_call(&call(Provider::Gemini, "wake", Some(i), Some(1)))
            .expect("record");
    }
    let before = home.store.usage_totals(Provider::Gemini).expect("totals");
    let meter = read(&meter_dir(home.root()).join("2026-11.jsonl"));
    let totals_file = usage_totals_path(home.root(), Provider::Gemini);
    let totals_bytes = read(&totals_file);
    let mtime = std::fs::metadata(&totals_file)
        .and_then(|m| m.modified())
        .ok();
    home.reopen();
    assert_eq!(
        home.store.usage_totals(Provider::Gemini).expect("after"),
        before
    );
    assert_eq!(read(&meter_dir(home.root()).join("2026-11.jsonl")), meter);
    assert_eq!(read(&totals_file), totals_bytes);
    assert_eq!(
        std::fs::metadata(&totals_file)
            .and_then(|m| m.modified())
            .ok(),
        mtime
    );
}

/// T-P1.2-25 and T-P1.2-26: a missing or unreadable totals file is rebuilt from the meter rows (A4, U3).
#[test]
fn t25_t26_rebuild_missing_or_unreadable() {
    let damages = [
        None,
        Some(""),
        Some("{not json"),
        Some("{\"v\":1,\"lastRowId\":"),
        Some("{\"v\":1,\"lastRowId\":5,\"days\":[]}"),
    ];
    for (i, damage) in damages.iter().enumerate() {
        let mut home = Home::new(&format!("t25-{i}"));
        for role in ["wake", "wake", "reviewer"] {
            home.store
                .record_model_call(&call(Provider::Gemini, role, Some(4), Some(2)))
                .expect("record");
        }
        let want = home.store.usage_totals(Provider::Gemini).expect("totals");
        let file = usage_totals_path(home.root(), Provider::Gemini);
        match damage {
            None => std::fs::remove_file(&file).expect("rm"),
            Some(text) => write(&file, text),
        }
        home.reopen();
        assert_eq!(
            home.store.usage_totals(Provider::Gemini).expect("rebuilt"),
            want,
            "case {i}"
        );
        let rewritten = json_file(&file);
        assert_eq!(rewritten["lastRowId"], json!(want.last_row_id), "case {i}");
    }
}

/// T-P1.2-27: totals that disagree with the meter are rebuilt; tampered values with the right row id are kept (A14, U3).
#[test]
fn t27_disagreeing_totals() {
    let mut home = Home::new("t27");
    for _ in 0..4 {
        home.store
            .record_model_call(&call(Provider::Gemini, "wake", Some(10), Some(1)))
            .expect("record");
    }
    let file = usage_totals_path(home.root(), Provider::Gemini);
    let after4 = read(&file);
    home.store
        .record_model_call(&call(Provider::Gemini, "wake", Some(10), Some(1)))
        .expect("record 5");
    // (a) crash between the meter append and the totals write: totals name row 4.
    write(&file, &after4);
    home.reopen();
    let t = home.store.usage_totals(Provider::Gemini).expect("a");
    assert_eq!(t.for_day("2026-11-29", "wake").calls, 5, "row 5 missing");
    // (b) totals name a row that is not in the meter.
    let mut v = json_file(&file);
    v["lastRowId"] = json!("019ad000-0000-7000-8000-0000000fffff");
    v["days"]["2026-11-29"]["wake"]["calls"] = json!(99);
    write(&file, serde_json::to_vec(&v).expect("json"));
    home.reopen();
    let t = home.store.usage_totals(Provider::Gemini).expect("b");
    assert_eq!(t.for_day("2026-11-29", "wake").calls, 5);
    // (c) tampered values, matching row id: kept as stored.
    let mut v = json_file(&file);
    v["days"]["2026-11-29"]["wake"]["calls"] = json!(42);
    write(&file, serde_json::to_vec(&v).expect("json"));
    home.reopen();
    let t = home.store.usage_totals(Provider::Gemini).expect("c");
    assert_eq!(t.for_day("2026-11-29", "wake").calls, 42);
}

/// T-P1.2-28: local day bucketing across midnight and a DST change; UTC timestamps allow re-bucketing (U1, U4, S10).
#[test]
fn t28_local_day_bucketing() {
    let home = Home::new("t28");
    // +01:00 until 2026-03-29T01:00Z, then +02:00 (a European DST change).
    let switch = at("2026-03-29T01:00:00Z");
    home.clock
        .set_offset_fn(move |t| if t < switch { 3600 } else { 7200 });
    let times = [
        "2026-03-27T22:59:59Z", // local 23:59:59 on the 27th
        "2026-03-27T23:00:01Z", // local 00:00:01 on the 28th
        "2026-03-28T22:30:00Z", // local 23:30 (+01:00) on the 28th
        "2026-03-29T22:30:00Z", // local 00:30 (+02:00) on the 30th
    ];
    for t in times {
        home.clock.set(t);
        home.store
            .record_model_call(&call(Provider::Gemini, "wake", Some(1), Some(1)))
            .expect("record");
    }
    let totals = home.store.usage_totals(Provider::Gemini).expect("totals");
    let calls = |d: &str| totals.for_day(d, "wake").calls;
    assert_eq!(calls("2026-03-27"), 1);
    assert_eq!(calls("2026-03-28"), 2);
    assert_eq!(calls("2026-03-29"), 0);
    assert_eq!(calls("2026-03-30"), 1);
    // Re-bucket the stored rows to Pacific time (UTC-7 in late March).
    let mut pacific = std::collections::BTreeMap::new();
    for row in home.store.meter_rows().expect("rows") {
        let t = time::OffsetDateTime::from(at(&row.at))
            .to_offset(time::UtcOffset::from_hms(-7, 0, 0).expect("offset"));
        *pacific.entry(t.date().to_string()).or_insert(0) += row.calls;
    }
    assert_eq!(pacific.get("2026-03-27"), Some(&2));
    assert_eq!(pacific.get("2026-03-28"), Some(&1));
    assert_eq!(pacific.get("2026-03-29"), Some(&1));
}

/// T-P1.2-29: meter files are per UTC month while totals use the local day; a rebuild reads every month (S10, U3).
#[test]
fn t29_utc_month_files() {
    let mut home = Home::new("t29");
    home.clock.set_offset_fn(|_| 5 * 3600 + 1800);
    home.clock.set("2026-11-30T23:30:00Z");
    home.store
        .record_model_call(&call(Provider::Gemini, "wake", Some(1), Some(1)))
        .expect("nov");
    home.clock.set("2026-12-02T10:00:00Z");
    let last = home
        .store
        .record_model_call(&call(Provider::Gemini, "wake", Some(2), Some(2)))
        .expect("dec");
    assert_eq!(
        json_lines(&meter_dir(home.root()).join("2026-11.jsonl")).len(),
        1
    );
    assert_eq!(
        json_lines(&meter_dir(home.root()).join("2026-12.jsonl")).len(),
        1
    );
    std::fs::remove_file(usage_totals_path(home.root(), Provider::Gemini)).expect("rm");
    home.reopen();
    let t = home.store.usage_totals(Provider::Gemini).expect("rebuilt");
    assert_eq!(
        t.for_day("2026-12-01", "wake").calls,
        1,
        "local day of the November row"
    );
    assert_eq!(t.for_day("2026-12-02", "wake").calls, 1);
    assert_eq!(t.last_row_id, Some(last.id));
}

/// T-P1.2-30: providers are kept apart (U1, U3).
#[test]
fn t30_providers_apart() {
    let mut home = Home::new("t30");
    for p in [Provider::Gemini, Provider::Fake, Provider::Gemini] {
        home.store
            .record_model_call(&call(p, "wake", Some(5), Some(5)))
            .expect("record");
    }
    let fake_file = usage_totals_path(home.root(), Provider::Fake);
    let fake = read(&fake_file);
    std::fs::remove_file(usage_totals_path(home.root(), Provider::Gemini)).expect("rm");
    home.reopen();
    let g = home.store.usage_totals(Provider::Gemini).expect("gemini");
    assert_eq!(g.for_day("2026-11-29", "wake").calls, 2);
    assert_eq!(read(&fake_file), fake);
    let f = home.store.usage_totals(Provider::Fake).expect("fake");
    assert_eq!(f.for_day("2026-11-29", "wake").calls, 1);
}

/// T-P1.2-31: concurrent recording through one store (U1, R2).
#[test]
fn t31_concurrent_recording() {
    let home = Home::new("t31");
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let store = Arc::clone(&home.store);
            std::thread::spawn(move || {
                for _ in 0..100 {
                    store
                        .record_model_call(&call(Provider::Gemini, "wake", Some(3), Some(1)))
                        .expect("record");
                }
            })
        })
        .collect();
    for t in threads {
        t.join().expect("thread");
    }
    let rows = json_lines(&meter_dir(home.root()).join("2026-11.jsonl"));
    assert_eq!(rows.len(), 800);
    let ids: std::collections::BTreeSet<_> = rows.iter().map(|r| r["id"].to_string()).collect();
    assert_eq!(ids.len(), 800, "row ids not unique");
    let t = home.store.usage_totals(Provider::Gemini).expect("totals");
    let w = t.for_day("2026-11-29", "wake");
    assert_eq!((w.calls, w.input_tokens, w.output_tokens), (800, 2400, 800));
    assert_eq!(
        t.last_row_id.as_deref(),
        rows.last().and_then(|r| r["id"].as_str())
    );
}

/// T-P1.2-32: a corrupt middle meter row fails reads and records, and nothing is written from partial data (R4, S5, U3).
#[test]
fn t32_corrupt_meter_row() {
    let mut home = Home::new("t32");
    for _ in 0..3 {
        home.store
            .record_model_call(&call(Provider::Gemini, "wake", Some(1), Some(1)))
            .expect("record");
    }
    let meter = meter_dir(home.root()).join("2026-11.jsonl");
    let text = String::from_utf8(read(&meter)).expect("utf-8");
    let mut lines: Vec<&str> = text.lines().collect();
    lines[1] = "{BROKEN}";
    let bad = format!("{}\n", lines.join("\n"));
    write(&meter, &bad);
    let totals = usage_totals_path(home.root(), Provider::Gemini);
    std::fs::remove_file(&totals).expect("rm");
    home.reopen();
    let e = home
        .store
        .usage_totals(Provider::Gemini)
        .expect_err("corrupt");
    assert!(
        matches!(e, StoreError::CorruptLine { line: 2, .. }),
        "{e:?}"
    );
    let e = home
        .store
        .record_model_call(&call(Provider::Gemini, "wake", Some(1), Some(1)))
        .expect_err("record");
    assert!(
        matches!(e, StoreError::CorruptLine { line: 2, .. }),
        "{e:?}"
    );
    assert!(!totals.exists(), "totals written from partial data");
    assert_eq!(read(&meter), bad.as_bytes());
}

/// T-P1.2-33: row ids are unique `UUIDv7`s across restarts, even within one millisecond (U3, S11).
#[test]
fn t33_row_ids_unique_across_restarts() {
    let mut home = Home::new("t33");
    let mut ids = std::collections::BTreeSet::new();
    for round in 0..2 {
        for _ in 0..50 {
            let r = home
                .store
                .record_model_call(&call(Provider::Gemini, "wake", Some(1), Some(1)))
                .expect("record");
            assert!(is_uuid_v7(&r.id), "{}", r.id);
            assert!(ids.insert(r.id), "duplicate row id in round {round}");
        }
        home.reopen();
    }
    let t = home.store.usage_totals(Provider::Gemini).expect("totals");
    assert_eq!(total_calls(&t), 100);
}

/// T-P1.2-20 (totals part): a totals file with a higher `v` is "newer format", never rebuilt or overwritten (S7).
#[test]
fn t20_totals_newer_format() {
    let mut home = Home::new("t20t");
    home.store
        .record_model_call(&call(Provider::Gemini, "wake", Some(1), Some(1)))
        .expect("record");
    let file = usage_totals_path(home.root(), Provider::Gemini);
    for v in [json!(2), json!(999_999_999_999_u64)] {
        let mut t = json_file(&file);
        t["v"] = v.clone();
        let bytes = serde_json::to_vec(&t).expect("json");
        write(&file, &bytes);
        home.reopen();
        let e = home
            .store
            .usage_totals(Provider::Gemini)
            .expect_err("newer");
        assert!(matches!(e, StoreError::NewerFormat { .. }), "{v}: {e:?}");
        let e = home
            .store
            .record_model_call(&call(Provider::Gemini, "wake", Some(1), Some(1)))
            .expect_err("record");
        assert!(matches!(e, StoreError::NewerFormat { .. }), "{v}: {e:?}");
        assert_eq!(read(&file), bytes, "a newer totals file was overwritten");
        let mut t = json_file(&file);
        t["v"] = json!(1);
        write(&file, serde_json::to_vec(&t).expect("json"));
    }
}

/// T-P1.2-119: attempts, incomplete streams and unknown tokens (S40).
#[test]
fn t119_attempts_and_unknown_tokens() {
    let mut home = Home::new("t119");
    let mut a = call(Provider::Gemini, "wake", Some(100), Some(20));
    a.attempts = 3;
    let mut b = call(Provider::Gemini, "wake", None, None);
    b.tokens_complete = false;
    let c = call(Provider::Gemini, "wake", Some(7), None);
    for x in [&a, &b, &c] {
        home.store.record_model_call(x).expect("record");
    }
    let rows = json_lines(&meter_dir(home.root()).join("2026-11.jsonl"));
    assert_eq!(rows[0]["attempts"], json!(3));
    assert_eq!(rows[0]["tokensComplete"], json!(true));
    assert_eq!(rows[1]["tokensComplete"], json!(false));
    assert!(
        rows[1]["inputTokens"].is_null(),
        "unknown written as {}",
        rows[1]["inputTokens"]
    );
    assert!(rows[1]["outputTokens"].is_null());
    assert_eq!(rows[2]["inputTokens"], json!(7));
    assert!(rows[2]["outputTokens"].is_null());
    for r in &rows {
        assert_eq!(r["calls"], json!(1));
    }
    let check = |t: &svapna_store::UsageTotals| {
        let w = t.for_day("2026-11-29", "wake");
        assert_eq!(w.calls, 3);
        assert_eq!(w.attempts, 5);
        assert_eq!(w.input_tokens, 107);
        assert_eq!(w.output_tokens, 20);
        assert_eq!(w.unknown_token_calls, 2);
    };
    let incremental = home.store.usage_totals(Provider::Gemini).expect("totals");
    check(&incremental);
    std::fs::remove_file(usage_totals_path(home.root(), Provider::Gemini)).expect("rm");
    home.reopen();
    let rebuilt = home.store.usage_totals(Provider::Gemini).expect("rebuilt");
    check(&rebuilt);
    assert_eq!(rebuilt, incremental);
}

/// T-D6-41: a dream's row has its tier and no chat; every other row's tier is null, an older row reads as null, and the totals never see it.
#[test]
fn d6_t41_the_tier_of_a_row() {
    let mut home = Home::new("d6-t41");
    let mut dream = call(Provider::Gemini, "dream", Some(100), Some(20));
    dream.tier = Some("flex".to_owned());
    assert_eq!(
        home.store
            .record_model_call(&dream)
            .expect("dream")
            .tier
            .as_deref(),
        Some("flex")
    );
    home.store
        .record_model_call(&call(Provider::Gemini, "wake", Some(4), Some(2)))
        .expect("wake");
    let file = meter_dir(home.root()).join("2026-11.jsonl");
    let rows = json_lines(&file);
    assert_eq!(
        (&rows[0]["tier"], rows[0].get("chatId")),
        (&json!("flex"), None)
    );
    assert_eq!(rows[1].get("tier"), Some(&serde_json::Value::Null));

    let totals = usage_totals_path(home.root(), Provider::Gemini);
    let (want, bytes) = (
        home.store.usage_totals(Provider::Gemini).expect("totals"),
        read(&totals),
    );
    assert!(!String::from_utf8_lossy(&bytes).contains("tier"));
    let old = String::from_utf8(read(&file).clone()).expect("text");
    let old = old
        .replace(",\"tier\":\"flex\"", "")
        .replace(",\"tier\":null", "");
    assert!(!old.contains("tier"), "{old}");
    write(&file, old.as_bytes());
    std::fs::remove_file(&totals).expect("the totals go");
    home.reopen();
    assert_eq!(
        home.store.usage_totals(Provider::Gemini).expect("rebuilt"),
        want
    );
    assert_eq!(read(&totals), bytes, "the rebuilt file");
}
