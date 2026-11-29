//! Append-only files: torn last lines, `.torn` files, corrupt lines and
//! schema versions (T-P1.2-02 to T-P1.2-19; A1 to A3, A15, R1, R3, R3-1, R4,
//! S2 to S5, S29, S36).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use svapna_store::layout::{log_path, messages_path, meter_dir, tasks_path};
use svapna_store::{ChatId, ModelCall, ProjectId, Provider, StoreError, torn_path};

use super::support::{
    Home, Rng, append_raw, capture, is_rfc3339_utc, json_lines, logged, obj, read, read_str, write,
};

pub const PROJECT: &str = "019ad000-0000-7000-8000-000000000001";

pub fn project() -> ProjectId {
    ProjectId::parse(PROJECT).expect("project id")
}

/// A chat created through the store, then the store reopened so the next
/// operation starts from what is on disk.
pub fn new_chat(home: &mut Home) -> ChatId {
    let meta = home
        .store
        .create_chat(&project(), "C:\\work\\repo")
        .expect("create chat");
    home.reopen();
    meta.chat_id
}

/// `n` valid message records with seq 1..=n, each ending in `\n`.
pub fn records(n: u64) -> String {
    use std::fmt::Write as _;
    (1..=n).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "{{\"v\":1,\"seq\":{i},\"type\":\"note\",\"n\":{i}}}");
        out
    })
}

fn msgs(home: &Home, id: &ChatId) -> PathBuf {
    messages_path(home.root(), id)
}

fn note(n: u64) -> serde_json::Map<String, Value> {
    obj(json!({ "type": "note", "n": n }))
}

fn seqs(home: &Home, id: &ChatId) -> Vec<u64> {
    home.store
        .load_chat(id)
        .expect("load")
        .messages
        .iter()
        .map(|m| m["seq"].as_u64().expect("seq"))
        .collect()
}

fn assert_valid_lines(p: &Path) {
    let text = read(p);
    assert!(
        text.ends_with(b"\n"),
        "{} does not end at a newline",
        p.display()
    );
    for l in String::from_utf8_lossy(&text).lines() {
        if l.trim().is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(l).unwrap_or_else(|_| panic!("invalid line: {l}"));
        assert!(v.is_object(), "not an object: {l}");
    }
}

pub fn call(provider: Provider, role: &str, input: Option<u64>, output: Option<u64>) -> ModelCall {
    ModelCall {
        provider,
        model: "m1".to_owned(),
        calls: 1,
        attempts: 1,
        input_tokens: input,
        output_tokens: output,
        // P1.5 C2 added the field (test fix, P1.5 test agent).
        cached_input_tokens: None,
        tokens_complete: true,
        role: role.to_owned(),
        owner: "task-1".to_owned(),
        chat_id: None,
    }
}

/// T-P1.2-02: a torn last line is skipped on load, with a warning naming the
/// file; the load does not change the file (A1, R3, S2).
#[test]
fn t02_torn_last_line_skipped() {
    let mut home = Home::new("t02");
    let id = new_chat(&mut home);
    let file = msgs(&home, &id);
    let original = format!("{}{{\"v\":1,\"seq\":4,\"au", records(3));
    write(&file, &original);
    let (loaded, events) = capture(|| home.store.load_chat(&id));
    let loaded = loaded.expect("load");
    assert_eq!(loaded.messages.len(), 3);
    assert_eq!(loaded.messages[2]["n"], json!(3));
    assert!(
        logged(&events, &["messages.jsonl"]),
        "no warning naming the file: {events:?}"
    );
    assert_eq!(read_str(&file), original, "load changed the file");
    assert!(!torn_path(&file).exists(), ".torn written by a load");
}

/// T-P1.2-03: the next append cuts the torn bytes into `.torn` (after a UTC
/// header) and leaves a valid file; the new record reuses seq 4 (A1, A15,
/// R3-1, S4, S9, N2).
#[test]
fn t03_append_cuts_torn_line() {
    let mut home = Home::new("t03");
    let id = new_chat(&mut home);
    let file = msgs(&home, &id);
    let good = records(3);
    write(&file, format!("{good}{{\"v\":1,\"seq\":4,\"au"));
    let seq = home.store.append_message(&id, &note(4)).expect("append");
    assert_eq!(seq, 4);
    let text = read_str(&file);
    assert!(text.starts_with(&good), "prefix changed");
    assert_valid_lines(&file);
    assert_eq!(json_lines(&file).len(), 4);
    let torn = read_str(&torn_path(&file));
    let (header, rest) = torn.split_once('\n').expect("header line");
    let stamp = header.rsplit(' ').next().unwrap_or_default();
    assert!(is_rfc3339_utc(stamp), "header has no UTC time: {header}");
    assert!(
        rest.starts_with("{\"v\":1,\"seq\":4,\"au"),
        "cut bytes missing: {rest:?}"
    );
}

/// T-P1.2-04: a valid last record missing only its `\n` is kept; the next
/// append writes the `\n` first; no `.torn` (S2).
#[test]
fn t04_valid_last_record_without_newline_kept() {
    let mut home = Home::new("t04");
    let id = new_chat(&mut home);
    let file = msgs(&home, &id);
    let original = format!("{}{{\"v\":1,\"seq\":4,\"n\":4}}", records(3));
    write(&file, &original);
    let (loaded, events) = capture(|| home.store.load_chat(&id));
    assert_eq!(loaded.expect("load").messages.len(), 4);
    assert!(
        !logged(&events, &["torn"]),
        "a valid record was reported torn: {events:?}"
    );
    let seq = home.store.append_message(&id, &note(5)).expect("append");
    assert_eq!(seq, 5);
    let text = read_str(&file);
    assert!(
        text.starts_with(&format!("{original}\n")),
        "4th record changed"
    );
    assert_eq!(json_lines(&file).len(), 5);
    assert!(!torn_path(&file).exists());
}

/// T-P1.2-05: a last line ending in `\n` that is not valid JSON is torn, not
/// an R4 failure (S2, R3).
#[test]
fn t05_invalid_last_line_with_newline_is_torn() {
    for (i, tail) in ["{\"v\":1,\"seq\":4,\n", "garbage\n", "garbage\r\n"]
        .iter()
        .enumerate()
    {
        let mut home = Home::new(&format!("t05-{i}"));
        let id = new_chat(&mut home);
        let file = msgs(&home, &id);
        write(&file, format!("{}{tail}", records(3)));
        let (loaded, events) = capture(|| home.store.load_chat(&id));
        assert_eq!(loaded.expect("load").messages.len(), 3, "tail {tail:?}");
        assert!(logged(&events, &["messages.jsonl"]), "tail {tail:?}");
        home.store.append_message(&id, &note(4)).expect("append");
        assert_valid_lines(&file);
        assert_eq!(json_lines(&file).len(), 4);
        assert!(read_str(&torn_path(&file)).contains(tail.trim_end()));
    }
}

/// T-P1.2-06: a file holding only a torn fragment (R3, R3-1).
#[test]
fn t06_only_a_fragment() {
    let mut home = Home::new("t06");
    let id = new_chat(&mut home);
    let file = msgs(&home, &id);
    write(&file, "{\"v\":1,\"se");
    assert_eq!(home.store.load_chat(&id).expect("load").messages.len(), 0);
    assert_eq!(home.store.append_message(&id, &note(1)).expect("append"), 1);
    assert_eq!(json_lines(&file).len(), 1);
    assert_valid_lines(&file);
    assert!(read_str(&torn_path(&file)).contains("{\"v\":1,\"se"));
}

/// T-P1.2-07: torn handling for `tasks.jsonl`, `log.jsonl` and a meter file,
/// whose `.torn` sits next to it (R3, R3-1, A15, S4).
#[test]
fn t07_torn_in_every_append_only_file() {
    let mut home = Home::new("t07");
    let id = new_chat(&mut home);
    for file in [tasks_path(home.root(), &id), log_path(home.root(), &id)] {
        write(
            &file,
            "{\"v\":1,\"k\":1}\n{\"v\":1,\"k\":2}\n{\"v\":1,\"k\"",
        );
        home.reopen();
        let is_tasks = file.ends_with("tasks.jsonl");
        let before = if is_tasks {
            home.store.read_tasks(&id)
        } else {
            home.store.read_log(&id)
        };
        assert_eq!(before.expect("read").len(), 2, "{}", file.display());
        let rec = obj(json!({ "k": 3 }));
        if is_tasks {
            home.store.append_task(&id, &rec).expect("append task");
        } else {
            home.store.append_log(&id, &rec).expect("append log");
        }
        assert_valid_lines(&file);
        assert_eq!(json_lines(&file).len(), 3);
        assert!(read_str(&torn_path(&file)).contains("{\"v\":1,\"k\""));
    }
    // The meter file of the clock's UTC month (2026-11).
    let meter = meter_dir(home.root()).join("2026-11.jsonl");
    let row = |id: &str| {
        format!(
            "{{\"v\":1,\"id\":\"{id}\",\"at\":\"2026-11-29T09:00:00.000Z\",\"provider\":\"fake\",\"model\":\"m\",\"calls\":1,\"attempts\":1,\"inputTokens\":10,\"outputTokens\":1,\"tokensComplete\":true,\"role\":\"wake\",\"owner\":\"t\"}}\n"
        )
    };
    write(
        &meter,
        format!(
            "{}{}{{\"v\":1,\"id\":\"torn",
            row("019ad000-0000-7000-8000-00000000aa01"),
            row("019ad000-0000-7000-8000-00000000aa02")
        ),
    );
    home.reopen();
    let totals = home.store.usage_totals(Provider::Fake).expect("totals");
    assert_eq!(totals.for_day("2026-11-29", "wake").calls, 2);
    home.store
        .record_model_call(&call(Provider::Fake, "wake", Some(5), Some(1)))
        .expect("record");
    assert_valid_lines(&meter);
    assert_eq!(json_lines(&meter).len(), 3);
    assert!(
        meter_dir(home.root()).join("2026-11.jsonl.torn").is_file(),
        "meter .torn not next to the meter file"
    );
}

/// T-P1.2-08: loading never changes a file, neither a torn tail nor a missing
/// `\n` (R3-1, N2).
#[test]
fn t08_load_alone_never_modifies() {
    for (i, content) in [
        format!("{}{{\"v\":1,\"seq\":4,\"au", records(3)),
        format!("{}{{\"v\":1,\"seq\":4}}", records(3)),
    ]
    .iter()
    .enumerate()
    {
        let mut home = Home::new(&format!("t08-{i}"));
        let id = new_chat(&mut home);
        let file = msgs(&home, &id);
        write(&file, content);
        for _ in 0..3 {
            home.store.load_chat(&id).expect("load");
            home.reopen();
        }
        assert_eq!(&read_str(&file), content);
        assert!(!torn_path(&file).exists());
    }
}

/// T-P1.2-09: a second cut is appended to the existing `.torn` after its own
/// header (S4).
#[test]
fn t09_second_cut_appends_to_torn_file() {
    let mut home = Home::new("t09");
    let id = new_chat(&mut home);
    let file = msgs(&home, &id);
    write(&file, format!("{}FIRST-CUT", records(3)));
    home.store.append_message(&id, &note(4)).expect("append 1");
    let first = read_str(&torn_path(&file));
    home.reopen();
    append_raw(&file, "SECOND-CUT");
    home.clock.set("2026-11-29T11:00:00Z");
    home.store.append_message(&id, &note(5)).expect("append 2");
    let torn = read_str(&torn_path(&file));
    assert!(torn.starts_with(&first), "first cut lost or changed");
    let rest = &torn[first.len()..];
    let (header, cut) = rest.split_once('\n').expect("second header");
    assert!(
        is_rfc3339_utc(header.rsplit(' ').next().unwrap_or_default()),
        "{header}"
    );
    assert!(cut.starts_with("SECOND-CUT"));
    assert_valid_lines(&file);
    assert_eq!(seqs(&home, &id), vec![1, 2, 3, 4, 5]);
}

/// T-P1.2-11: blank lines, whitespace-only lines and CRLF endings (S3, S36).
#[test]
fn t11_blank_lines_and_crlf() {
    // (a) empty file.
    let mut home = Home::new("t11a");
    let id = new_chat(&mut home);
    let file = msgs(&home, &id);
    write(&file, "");
    let (loaded, events) = capture(|| home.store.load_chat(&id));
    assert_eq!(loaded.expect("load").messages.len(), 0);
    assert!(!logged(&events, &["torn"]), "{events:?}");
    home.store.append_message(&id, &note(1)).expect("append");
    assert_eq!(json_lines(&file).len(), 1);

    // (b), (d), (e), (f): blank lines skipped wherever they are.
    let r = records(3);
    let mut lines: Vec<&str> = r.lines().collect();
    lines.insert(1, "");
    lines.insert(2, "\r");
    lines.insert(3, "  \t ");
    let content = format!("{}\n\n", lines.join("\n"));
    let mut home = Home::new("t11b");
    let id = new_chat(&mut home);
    write(&msgs(&home, &id), &content);
    let (loaded, events) = capture(|| home.store.load_chat(&id));
    assert_eq!(loaded.expect("blank lines").messages.len(), 3);
    assert!(!logged(&events, &["torn"]), "{events:?}");

    // (c) CRLF: accepted, no `\r` in values, svapna appends LF.
    let crlf = records(3).replace('\n', "\r\n");
    let mut home = Home::new("t11c");
    let id = new_chat(&mut home);
    let file = msgs(&home, &id);
    write(&file, &crlf);
    let loaded = home.store.load_chat(&id).expect("crlf");
    assert_eq!(loaded.messages.len(), 3);
    assert!(
        !serde_json::to_string(&loaded.messages)
            .expect("json")
            .contains("\\r"),
        "a \\r leaked into a value"
    );
    home.store.append_message(&id, &note(4)).expect("append");
    let text = read_str(&file);
    assert!(text.starts_with(&crlf), "existing CRLF lines changed");
    let added = &text[crlf.len()..];
    assert!(added.ends_with('\n') && !added.contains('\r'), "{added:?}");
}

/// T-P1.2-12: a torn tail cut inside a multi-byte UTF-8 character is torn,
/// and `.torn` keeps the raw bytes (R3, S2).
#[test]
fn t12_torn_inside_utf8() {
    let mut home = Home::new("t12");
    let id = new_chat(&mut home);
    let file = msgs(&home, &id);
    let mut bytes = records(2).into_bytes();
    let cut = "{\"v\":1,\"seq\":3,\"t\":\"日本".as_bytes();
    let cut = &cut[..cut.len() - 2];
    bytes.extend_from_slice(cut);
    write(&file, &bytes);
    assert_eq!(home.store.load_chat(&id).expect("load").messages.len(), 2);
    home.store.append_message(&id, &note(3)).expect("append");
    let torn = read(&torn_path(&file));
    assert!(
        torn.windows(cut.len()).any(|w| w == cut),
        "raw bytes not kept"
    );
}

/// T-P1.2-13: the warning names the file but never holds chat content (R3,
/// R3-1).
#[test]
fn t13_warning_holds_no_content() {
    let mut home = Home::new("t13");
    let id = new_chat(&mut home);
    let file = msgs(&home, &id);
    write(
        &file,
        format!("{}{{\"v\":1,\"t\":\"SENTINEL-TORN-7f3a", records(2)),
    );
    let ((), events) = capture(|| {
        home.store.load_chat(&id).expect("load");
        home.store.append_message(&id, &note(3)).expect("append");
    });
    assert!(logged(&events, &["messages.jsonl"]), "{events:?}");
    assert!(
        !events.iter().any(|e| e.contains("SENTINEL-TORN-7f3a")),
        "chat content in diagnostics: {events:?}"
    );
}

/// T-P1.2-14: a corrupt middle line fails the load with the 1-based line
/// number, appends fail the same way, and a fixed file works again (A2, R4,
/// S5).
#[test]
fn t14_corrupt_middle_line() {
    let mut home = Home::new("t14");
    let id = new_chat(&mut home);
    let file = msgs(&home, &id);
    let r = records(5);
    let bad = r.replace(
        "{\"v\":1,\"seq\":3,\"type\":\"note\",\"n\":3}",
        "{\"v\":1,\"seq\":3,BROKEN}",
    );
    write(&file, &bad);
    let e = home.store.load_chat(&id).expect_err("corrupt");
    assert!(
        matches!(&e, StoreError::CorruptLine { file: f, line: 3 } if f == &file),
        "{e:?}"
    );
    let e = home
        .store
        .append_message(&id, &note(6))
        .expect_err("append");
    assert!(
        matches!(e, StoreError::CorruptLine { line: 3, .. }),
        "{e:?}"
    );
    assert_eq!(read_str(&file), bad, "append changed a corrupt file");
    write(&file, &r);
    home.store.load_chat(&id).expect("fixed");
    assert_eq!(home.store.append_message(&id, &note(6)).expect("append"), 6);
}

/// T-P1.2-14 (b): S5 also holds when a middle line is damaged after the store
/// last appended and the file length did not change: once a load has failed
/// with R4, appends fail too.
#[test]
fn t14b_corrupt_after_append_same_length() {
    let home = Home::new("t14b");
    let id = home
        .store
        .create_chat(&project(), "C:\\work\\repo")
        .expect("create")
        .chat_id;
    let file = msgs(&home, &id);
    for n in 1..=3 {
        home.store.append_message(&id, &note(n)).expect("append");
    }
    // Damage line 2 in place, keeping the length.
    let text = read_str(&file);
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let len = lines[1].len();
    lines[1] = format!("{{{}", "#".repeat(len - 1));
    let damaged = format!("{}\n", lines.join("\n"));
    assert_eq!(damaged.len(), text.len());
    write(&file, &damaged);
    let e = home.store.load_chat(&id).expect_err("load must fail");
    assert!(
        matches!(e, StoreError::CorruptLine { line: 2, .. }),
        "{e:?}"
    );
    let r = home.store.append_message(&id, &note(4));
    assert!(
        matches!(r, Err(StoreError::CorruptLine { line: 2, .. })),
        "S5: an append after an R4 failure must fail too, got {r:?}"
    );
    assert_eq!(read_str(&file), damaged, "appended past a corrupt line");
}

/// T-P1.2-15: corrupt-line variants each fail with file and line (R4, R1).
#[test]
fn t15_corrupt_line_variants() {
    let variants: [&[u8]; 11] = [
        b"\xff\xfe not utf-8",
        b"{\"v\":1,\"seq\":2,\"t\":\"a\0b\"",
        b"[1,2]",
        b"\"x\"",
        b"null",
        b"42",
        b"{\"seq\":2}",
        b"{\"v\":\"1\",\"seq\":2}",
        b"{\"v\":0,\"seq\":2}",
        b"{\"v\":-1,\"seq\":2}",
        b"{\"v\":1,\"type\":\"note\"}",
    ];
    for (i, bad) in variants.iter().enumerate() {
        let mut home = Home::new(&format!("t15-{i}"));
        let id = new_chat(&mut home);
        let file = msgs(&home, &id);
        let mut bytes = b"{\"v\":1,\"seq\":1}\n".to_vec();
        bytes.extend_from_slice(bad);
        bytes.extend_from_slice(b"\n{\"v\":1,\"seq\":3}\n");
        write(&file, &bytes);
        let e = home.store.load_chat(&id).expect_err("must fail");
        assert!(
            matches!(&e, StoreError::CorruptLine { file: f, line: 2 } if f == &file),
            "variant {i} ({}): {e:?}",
            String::from_utf8_lossy(bad)
        );
    }
}

/// T-P1.2-16: a corrupt penultimate line is not masked by a torn tail (R3,
/// R4, S5).
#[test]
fn t16_corrupt_penultimate_and_torn_last() {
    let mut home = Home::new("t16");
    let id = new_chat(&mut home);
    let file = msgs(&home, &id);
    let content = format!("{}{{BROKEN}}\n{{\"v\":1,\"se", records(3));
    write(&file, &content);
    let e = home.store.load_chat(&id).expect_err("must fail");
    assert!(
        matches!(e, StoreError::CorruptLine { line: 4, .. }),
        "{e:?}"
    );
    assert!(home.store.append_message(&id, &note(5)).is_err());
    assert_eq!(read_str(&file), content);
    assert!(!torn_path(&file).exists());
}

/// T-P1.2-17: a 20 MiB record loads byte-identical (no hidden line cap).
#[test]
fn t17_very_long_line() {
    let mut home = Home::new("t17");
    let id = new_chat(&mut home);
    let big: String = "x".repeat(20 * 1024 * 1024);
    home.store
        .append_log(&id, &obj(json!({ "k": "small1" })))
        .expect("small");
    home.store
        .append_log(&id, &obj(json!({ "k": "big", "out": big })))
        .expect("big");
    home.store
        .append_log(&id, &obj(json!({ "k": "small2" })))
        .expect("small");
    home.reopen();
    let log = home.store.read_log(&id).expect("read");
    assert_eq!(log.len(), 3);
    assert_eq!(log[1]["out"].as_str().map(str::len), Some(big.len()));
    home.store
        .append_log(&id, &obj(json!({ "k": "after" })))
        .expect("append after");
}

/// T-P1.2-18: random bytes and mutations never panic a load (R3, R4, R1,
/// S6).
#[test]
fn t18_fuzzed_contents_never_panic() {
    let mut home = Home::new("t18");
    let id = new_chat(&mut home);
    let meta = svapna_store::layout::meta_path(home.root(), &id);
    let valid_meta = read(&meta);
    let pid = project();
    let project_file = svapna_store::layout::project_path(home.root(), &pid);
    let valid_msgs = records(4).into_bytes();
    let mut rng = Rng::new(0x5eed);
    for i in 0..300u64 {
        let base: &[u8] = if i % 2 == 0 { &valid_msgs } else { &valid_meta };
        let mut bytes = base.to_vec();
        for _ in 0..=rng.below(6) {
            let len = u64::try_from(bytes.len()).unwrap_or(0);
            let pos = usize::try_from(rng.below(len + 1)).unwrap_or(0);
            let b = u8::try_from(rng.below(256)).unwrap_or(0);
            match rng.below(3) {
                0 if pos < bytes.len() => bytes[pos] = b,
                1 => bytes.insert(pos, b),
                _ => bytes.truncate(pos),
            }
        }
        let target = match i % 5 {
            0 => msgs(&home, &id),
            1 => meta.clone(),
            2 => project_file.clone(),
            3 => home.root().join("usage").join("gemini.json"),
            _ => home.root().join("config.toml"),
        };
        write(&target, &bytes);
        home.reopen();
        let _ = home.store.load_chat(&id);
        let _ = home.store.load_project(&pid);
        let _ = home.store.usage_totals(Provider::Gemini);
        let _ = home.store.load_config();
        // Restore the meta so the chat stays loadable for message fuzzing.
        write(&meta, &valid_meta);
    }
}

/// T-P1.2-19: a record with a higher `v` fails as "newer format", in the
/// middle or as the last line (never torn), and appends fail the same way
/// (A3, R1, S29).
#[test]
fn t19_newer_format_record() {
    let newer = "{\"v\":2,\"seq\":9,\"future\":true}\n";
    for position in ["middle", "last"] {
        let mut home = Home::new(&format!("t19-{position}"));
        let id = new_chat(&mut home);
        let file = msgs(&home, &id);
        let content = if position == "middle" {
            format!("{}{newer}{}", records(1), "{\"v\":1,\"seq\":2}\n")
        } else {
            format!("{}{newer}", records(2))
        };
        write(&file, &content);
        let e = home.store.load_chat(&id).expect_err("newer");
        assert!(
            matches!(&e, StoreError::NewerFormat { file: f, version: 2 } if f == &file),
            "{position}: {e:?}"
        );
        let e = home
            .store
            .append_message(&id, &note(3))
            .expect_err("append");
        assert!(matches!(e, StoreError::NewerFormat { .. }), "{e:?}");
        assert_eq!(read_str(&file), content);
        assert!(!torn_path(&file).exists());
    }
    // tasks.jsonl, log.jsonl and a meter file too.
    let mut home = Home::new("t19-other");
    let id = new_chat(&mut home);
    for file in [tasks_path(home.root(), &id), log_path(home.root(), &id)] {
        write(&file, "{\"v\":1}\n{\"v\":2}\n");
        home.reopen();
        let is_tasks = file.ends_with("tasks.jsonl");
        let r = if is_tasks {
            home.store.append_task(&id, &obj(json!({})))
        } else {
            home.store.append_log(&id, &obj(json!({})))
        };
        assert!(matches!(r, Err(StoreError::NewerFormat { .. })), "{r:?}");
    }
    let meter = meter_dir(home.root()).join("2026-11.jsonl");
    write(&meter, "{\"v\":2}\n");
    home.reopen();
    let r = home
        .store
        .record_model_call(&call(Provider::Gemini, "wake", Some(1), Some(1)));
    assert!(matches!(r, Err(StoreError::NewerFormat { .. })), "{r:?}");
}
