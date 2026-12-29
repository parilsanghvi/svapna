//! Perf PR 2B: what the store holds after a load and across appends (T-PERF-39, 41 to 45, 47, 48, 51 to 53; Z5.1 to Z5.4).

use std::fs;
use std::path::Path;

use serde_json::{Map, Value, json};
use svapna_protocol::TaskRunState;
use svapna_store::layout::{log_path, messages_path, meta_path, tasks_path};
use svapna_store::{ChatId, ChatState, torn_path};

use super::jsonl::new_chat;
use super::support::{Home, append_raw, json_file, obj, read_str, write};

fn rec(seq: u64) -> String {
    format!("{{\"v\":1,\"seq\":{seq},\"type\":\"note\",\"n\":{seq}}}\n")
}

fn recs(from: u64, to: u64) -> String {
    (from..=to).map(rec).collect()
}

fn note() -> Map<String, Value> {
    obj(json!({ "type": "note", "n": 0 }))
}

fn task_state(task: &Value, state: &Value) -> Map<String, Value> {
    obj(json!({ "type": "taskState", "taskId": task, "state": state }))
}

fn messages(home: &Home, id: &ChatId) -> std::path::PathBuf {
    messages_path(home.root(), id)
}

fn len_of(p: &Path) -> u64 {
    fs::metadata(p).map_or(0, |m| m.len())
}

fn reference_mark(records: &[Map<String, Value>]) -> Option<(String, TaskRunState)> {
    let mut mark = None;
    for r in records {
        if r.get("type").and_then(Value::as_str) != Some("taskState") {
            continue;
        }
        let state = r
            .get("state")
            .cloned()
            .and_then(|v| serde_json::from_value::<TaskRunState>(v).ok());
        if let (Some(task), Some(state)) = (r.get("taskId").and_then(Value::as_str), state) {
            mark = Some((task.to_owned(), state));
        }
    }
    mark
}

fn state_name(state: TaskRunState) -> &'static str {
    match state {
        TaskRunState::Running => "running",
        TaskRunState::Waiting => "waiting",
        TaskRunState::Stopped => "stopped",
        TaskRunState::Finished => "finished",
        TaskRunState::Discarded => "discarded",
    }
}

// T-PERF-39

/// T-PERF-39: `load_chat` returns every record as `jsonl::parse` reads it; `lastSeq` is the stored maximum whichever way `meta.json` is wrong.
#[test]
fn perf39_load_returns_every_record_and_reconciles_last_seq() {
    let mut home = Home::new("perf39");
    let id = new_chat(&mut home);
    let types = [
        "userMessage",
        "partStart",
        "partDelta",
        "partEnd",
        "toolCall",
        "toolResult",
        "taskState",
        "harnessNote",
        "broughtBack",
        "bringBackHeld",
        "interruptedByRestart",
        "note",
    ];
    let mut text = String::new();
    let mut want = Vec::new();
    for n in 1..=500_u64 {
        let ty = types[usize::try_from(n).expect("n") % types.len()];
        let line = format!(
            "{{\"v\":1,\"seq\":{n},\"type\":\"{ty}\",\"text\":\"line {n} caf\\u00e9\",\"nested\":{{\"k\":[1,2,{n}]}}}}\n"
        );
        want.push(serde_json::from_str::<Value>(&line).expect("json"));
        text.push_str(&line);
    }
    write(&messages(&home, &id), &text);
    for wrong in [3_u64, 9_999] {
        let meta_file = meta_path(home.root(), &id);
        let mut raw = json_file(&meta_file);
        raw["lastSeq"] = json!(wrong);
        write(&meta_file, serde_json::to_vec_pretty(&raw).expect("json"));
        home.reopen();
        let loaded = home.store.load_chat(&id).expect("load");
        assert_eq!(loaded.messages.len(), 500);
        for (got, want) in loaded.messages.iter().zip(&want) {
            assert_eq!(&Value::Object(got.clone()), want);
        }
        assert_eq!(loaded.meta.last_seq, 500, "lastSeq {wrong} reconciled");
        assert_eq!(home.store.last_seq(&id).expect("seq"), 500);
    }
    assert_eq!(
        home.store.append_message(&id, &note()).expect("append"),
        501
    );
    assert_eq!(
        json_file(&meta_path(home.root(), &id))["lastSeq"],
        json!(501)
    );
}

// T-PERF-41

/// T-PERF-41: a 300 MB transcript loads its meta in constant memory; run alone, `--ignored --exact`, it prints the growth.
#[test]
#[ignore = "on demand: writes 300 MB and reads the process's peak working set"]
fn perf41_constant_memory_large_file() {
    fn peak_mb() -> f64 {
        let out = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-Command",
                &format!("(Get-Process -Id {}).PeakWorkingSet64", std::process::id()),
            ])
            .output()
            .expect("powershell");
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<f64>()
            .expect("number")
            / 1_048_576.0
    }
    let mut home = Home::new("perf41");
    let id = new_chat(&mut home);
    let file = messages(&home, &id);
    {
        use std::io::Write as _;
        let mut out = std::io::BufWriter::new(fs::File::create(&file).expect("create"));
        let filler = "x".repeat(2000);
        let mut seq = 0_u64;
        let mut written = 0_u64;
        while written < 300 * 1024 * 1024 {
            seq += 1;
            let line =
                format!("{{\"v\":1,\"seq\":{seq},\"type\":\"note\",\"text\":\"{filler}\"}}\n");
            out.write_all(line.as_bytes()).expect("write");
            written += line.len() as u64;
        }
    }
    home.reopen();
    let before = peak_mb();
    let meta = home.store.chat_meta(&id).expect("meta");
    let after = peak_mb();
    println!(
        "T-PERF-41 300 MB: last_seq {} peak {before:.0} -> {after:.0} MB",
        meta.last_seq
    );
    assert!(after - before <= 32.0, "grew {} MB", after - before);
}

// T-PERF-42

/// T-PERF-42: only a clean, valid load marks the file checked, with the bytes it read.
#[test]
fn perf42_marked_only_after_a_clean_load() {
    let mut home = Home::new("perf42");
    let id = new_chat(&mut home);
    let file = messages(&home, &id);
    let try_load = |home: &mut Home, bytes: Option<&str>| {
        match bytes {
            Some(b) => write(&file, b),
            None => {
                let _ = fs::remove_file(&file);
            }
        }
        home.reopen();
        let r = home.store.load_chat(&id);
        (r.is_ok(), home.store.checked_len(&file))
    };
    let clean = recs(1, 5);
    assert_eq!(
        try_load(&mut home, Some(&clean)),
        (true, Some(clean.len() as u64)),
        "a clean tail"
    );
    let torn = format!("{}{{\"v\":1,\"se", recs(1, 3));
    assert_eq!(try_load(&mut home, Some(&torn)), (true, None), "torn");
    let nonl = format!("{}{}", recs(1, 3), rec(4).trim_end());
    assert_eq!(try_load(&mut home, Some(&nonl)), (true, None), "no newline");
    assert_eq!(try_load(&mut home, None), (true, None), "missing");
    assert_eq!(try_load(&mut home, Some("")), (true, Some(0)), "empty");

    for (label, bytes) in [
        ("corrupt", format!("{}garbage\n{}", recs(1, 2), recs(4, 5))),
        (
            "newer",
            format!("{}{{\"v\":99,\"seq\":3,\"type\":\"note\"}}\n", recs(1, 2)),
        ),
        (
            "bad seq",
            format!(
                "{}{{\"v\":1,\"seq\":0,\"type\":\"note\"}}\n{}",
                recs(1, 2),
                recs(4, 5)
            ),
        ),
    ] {
        write(&file, &clean);
        home.reopen();
        home.store.load_chat(&id).expect("good load");
        assert_eq!(home.store.checked_len(&file), Some(clean.len() as u64));
        write(&file, &bytes);
        assert!(home.store.load_chat(&id).is_err(), "{label}");
        assert_eq!(home.store.checked_len(&file), None, "{label}: forgotten");
    }

    write(&file, &clean);
    home.reopen();
    home.store.load_chat(&id).expect("load");
    home.store.load_chat(&id).expect("again");
    assert_eq!(home.store.checked_len(&file), Some(clean.len() as u64));
    home.store.append_message(&id, &note()).expect("append");
    assert_eq!(home.store.checked_len(&file), Some(len_of(&file)));
    home.store.append_message(&id, &note()).expect("append");
    assert_eq!(home.store.checked_len(&file), Some(len_of(&file)));
}

/// T-PERF-42 (g): a load that finds a torn or unterminated tail forgets an earlier mark.
#[test]
fn perf42_a_later_unclean_load_forgets_the_mark() {
    let mut home = Home::new("perf42b");
    let id = new_chat(&mut home);
    let file = messages(&home, &id);
    write(&file, recs(1, 3));
    home.reopen();
    home.store.load_chat(&id).expect("load");
    assert!(home.store.checked_len(&file).is_some());
    append_raw(&file, "{\"v\":1,\"se");
    home.store.load_chat(&id).expect("torn load");
    assert_eq!(home.store.checked_len(&file), None);
}

// T-PERF-43

/// T-PERF-43: the first append after each tail state, bytes and `.torn` as main leaves them.
#[test]
fn perf43_first_append_after_each_tail_state() {
    let mut home = Home::new("perf43");
    let id = new_chat(&mut home);
    let file = messages(&home, &id);
    let torn = torn_path(&file);

    let cut = "{\"v\":1,\"seq\":4,\"ty";
    write(&file, format!("{}{cut}", recs(1, 3)));
    home.reopen();
    home.store.load_chat(&id).expect("load");
    assert_eq!(home.store.append_message(&id, &note()).expect("a"), 4);
    let text = read_str(&file);
    assert!(text.starts_with(&recs(1, 3)) && text.ends_with('\n'));
    assert_eq!(text.lines().count(), 4);
    let kept = read_str(&torn);
    assert!(
        kept.starts_with("torn at 2026-11-29T10:00:00") && kept.contains(cut),
        "{kept}"
    );

    append_raw(&file, "{\"v\":1,\"seq\":5,\"x");
    home.reopen();
    home.store.load_chat(&id).expect("load");
    home.store.append_message(&id, &note()).expect("second cut");
    let kept2 = read_str(&torn);
    assert!(
        kept2.starts_with(&kept) && kept2.contains("{\"v\":1,\"seq\":5,\"x"),
        "S4: appended"
    );
    assert_eq!(kept2.matches("torn at ").count(), 2);

    let id2 = new_chat(&mut home);
    let file2 = messages(&home, &id2);
    write(&file2, format!("{}{}", recs(1, 2), rec(3).trim_end()));
    home.reopen();
    home.store.load_chat(&id2).expect("load");
    home.store.append_message(&id2, &note()).expect("append");
    let text = read_str(&file2);
    assert_eq!(
        text.lines().count(),
        4,
        "the record is kept and a newline inserted"
    );
    assert!(text.ends_with('\n') && !torn_path(&file2).exists());

    let id3 = new_chat(&mut home);
    let file3 = messages(&home, &id3);
    write(&file3, recs(1, 2));
    home.reopen();
    home.store.load_chat(&id3).expect("load");
    home.store.append_message(&id3, &note()).expect("append");
    assert_eq!(read_str(&file3).lines().count(), 3);
    assert!(!torn_path(&file3).exists());

    let id4 = new_chat(&mut home);
    let file4 = messages(&home, &id4);
    assert!(!file4.exists());
    home.store.append_message(&id4, &note()).expect("append");
    assert_eq!(read_str(&file4).lines().count(), 1);
}

// T-PERF-44, 45

/// T-PERF-44: a marked file's appends run no tail check; an unmarked one runs one.
#[test]
fn perf44_marked_file_is_not_reparsed() {
    let mut home = Home::new("perf44");
    let id = new_chat(&mut home);
    let file = messages(&home, &id);
    write(&file, recs(1, 1000));
    home.reopen();
    home.store.load_chat(&id).expect("load");
    assert_eq!(home.store.tail_checks(&file), 0);
    home.store.append_message(&id, &note()).expect("a");
    home.store.append_message(&id, &note()).expect("b");
    assert_eq!(home.store.tail_checks(&file), 0, "marked: no check");

    let id2 = new_chat(&mut home);
    let file2 = messages(&home, &id2);
    write(&file2, format!("{}{{\"v\":1,\"se", recs(1, 3)));
    home.reopen();
    home.store.load_chat(&id2).expect("load");
    home.store.append_message(&id2, &note()).expect("a");
    assert_eq!(home.store.tail_checks(&file2), 1, "unmarked: one check");
    home.store.append_message(&id2, &note()).expect("b");
    assert_eq!(home.store.tail_checks(&file2), 1, "then none");

    let id3 = new_chat(&mut home);
    let file3 = messages(&home, &id3);
    home.store
        .append_message(&id3, &note())
        .expect("first of a new chat");
    assert_eq!(home.store.tail_checks(&file3), 1);
}

/// T-PERF-45: a marked file whose length changed outside is checked before the next append, as between two appends on main.
#[test]
fn perf45_length_changed_outside_is_rechecked() {
    let mut home = Home::new("perf45");
    let id = new_chat(&mut home);
    let file = messages(&home, &id);
    write(&file, recs(1, 3));
    home.reopen();
    home.store.load_chat(&id).expect("load");
    append_raw(&file, "{\"v\":1,\"se");
    home.store.append_message(&id, &note()).expect("append");
    assert_eq!(home.store.tail_checks(&file), 1);
    assert!(read_str(&torn_path(&file)).contains("{\"v\":1,\"se"));
    let text = read_str(&file);
    assert_eq!(text.lines().count(), 4);
    assert!(text.ends_with("\"type\":\"note\"}\n"));

    append_raw(&file, "{\"v\":1,\"seq\":9,\"type\":\"foreign\"}\n");
    home.store.append_message(&id, &note()).expect("append");
    assert_eq!(home.store.tail_checks(&file), 2);
    let text = read_str(&file);
    assert!(text.contains("\"foreign\""));
    assert_eq!(text.lines().count(), 6);
}

// T-PERF-47, 48

fn sequences() -> Vec<(&'static str, Vec<(Value, Value)>)> {
    let t = |s: &str, st: &str| (json!(s), json!(st));
    vec![
        ("a", vec![t("t1", "running")]),
        ("b", vec![t("t1", "running"), t("t1", "waiting")]),
        (
            "c",
            vec![t("t1", "running"), t("t1", "stopped"), t("t2", "running")],
        ),
        ("d", vec![t("t1", "running"), t("t1", "finished")]),
        ("d2", vec![t("t1", "running"), t("t1", "discarded")]),
        ("e", vec![t("t1", "running"), t("t1", "bogus")]),
        (
            "f",
            vec![t("t1", "running"), (Value::Null, json!("waiting"))],
        ),
        (
            "g",
            vec![
                t("t1", "running"),
                (json!(7), json!("waiting")),
                (json!({ "a": 1 }), json!("waiting")),
            ],
        ),
        ("h", vec![t("t1", "running"), (json!("t2"), json!(5))]),
        ("i", vec![t("t1", "running"), t("t9", "waiting")]),
        ("j", vec![t("t1", "bogus"), t("t2", "also bogus")]),
        (
            "k",
            (0..5000)
                .map(|n| {
                    let states = [
                        "running",
                        "waiting",
                        "stopped",
                        "finished",
                        "discarded",
                        "x",
                    ];
                    (
                        json!(format!("t{}", n % 7)),
                        json!(states[n % states.len()]),
                    )
                })
                .collect(),
        ),
    ]
}

/// T-PERF-47: the mark after each appended `taskState` equals what `ChatHistory::apply` keeps (a string `taskId` and a known `state`).
#[test]
fn perf47_mark_equals_apply_over_appends() {
    for (name, seq) in sequences() {
        let mut home = Home::new("perf47");
        let id = new_chat(&mut home);
        let mut stored = Vec::new();
        for (task, state) in &seq {
            let body = task_state(task, state);
            home.store.append_message_quiet(&id, &body).expect("append");
            stored.push(body);
            if name != "k" || stored.len() % 500 == 0 {
                assert_eq!(
                    home.store.last_task_mark(&id).expect("mark"),
                    reference_mark(&stored),
                    "{name} after {}",
                    stored.len()
                );
            }
        }
        assert_eq!(
            home.store.held_task_mark(&id),
            reference_mark(&stored),
            "{name} held"
        );
        let only = reference_mark(&stored);
        if let Some((_, state)) = only {
            let _ = state_name(state);
        }
    }
}

/// T-PERF-48: a load, warm or cold, gives the mark the records give; torn tails and failed loads give none beyond them.
#[test]
fn perf48_mark_after_load_equals_mark_after_appends() {
    for (name, seq) in sequences() {
        let mut home = Home::new("perf48");
        let id = new_chat(&mut home);
        let mut text = String::new();
        let mut stored = Vec::new();
        for (n, (task, state)) in seq.iter().enumerate() {
            let line = format!(
                "{{\"v\":1,\"seq\":{},\"type\":\"taskState\",\"taskId\":{task},\"state\":{state}}}\n",
                n + 1
            );
            stored.push(task_state(task, state));
            text.push_str(&line);
        }
        let file = messages(&home, &id);
        write(&file, &text);
        let want = reference_mark(&stored);
        home.reopen();
        assert_eq!(
            home.store.held_task_mark(&id),
            None,
            "{name}: nothing held yet"
        );
        assert_eq!(
            home.store.last_task_mark(&id).expect("cold"),
            want,
            "{name} cold"
        );
        home.reopen();
        home.store.load_chat(&id).expect("load");
        assert_eq!(home.store.held_task_mark(&id), want, "{name} load");
        home.store.load_chat(&id).expect("twice");
        assert_eq!(home.store.held_task_mark(&id), want, "{name} twice");
        if name == "c" {
            append_raw(
                &file,
                "{\"v\":1,\"seq\":4,\"type\":\"taskState\",\"taskId\":\"t3\",\"sta",
            );
            home.reopen();
            assert_eq!(
                home.store.last_task_mark(&id).expect("torn"),
                want,
                "torn line ignored"
            );
        }
    }
    let mut home = Home::new("perf48b");
    let id = new_chat(&mut home);
    write(
        &messages(&home, &id),
        format!(
            "{}garbage\n{}",
            "{\"v\":1,\"seq\":1,\"type\":\"taskState\",\"taskId\":\"t1\",\"state\":\"running\"}\n",
            recs(3, 4)
        ),
    );
    home.reopen();
    assert!(home.store.last_task_mark(&id).is_err());
    assert!(home.store.load_chat(&id).is_err());
    assert_eq!(
        home.store.held_task_mark(&id),
        None,
        "a failed load leaves no mark"
    );
}

// T-PERF-51

/// T-PERF-51: the mark survives meta writes and goes with the slot; `meta.json` never holds it.
#[test]
fn perf51_mark_survives_meta_replacement_and_goes_with_the_slot() {
    let mut home = Home::new("perf51");
    let id = new_chat(&mut home);
    let mark = Some(("t1".to_owned(), TaskRunState::Running));
    home.store
        .append_message(&id, &task_state(&json!("t1"), &json!("running")))
        .expect("append");
    assert_eq!(home.store.held_task_mark(&id), mark);
    home.store.flush_meta(&id).expect("flush");
    assert_eq!(home.store.held_task_mark(&id), mark, "meta write");
    home.store
        .set_chat_state(&id, ChatState::Idle)
        .expect("state");
    assert_eq!(home.store.held_task_mark(&id), mark, "state change");
    home.store.append_message(&id, &note()).expect("note");
    assert_eq!(home.store.held_task_mark(&id), mark, "another record");
    home.store.load_chat(&id).expect("reload");
    assert_eq!(home.store.held_task_mark(&id), mark, "reload");
    home.store
        .append_message(&id, &task_state(&json!("t1"), &json!("waiting")))
        .expect("append");
    assert_eq!(
        home.store.held_task_mark(&id),
        Some(("t1".to_owned(), TaskRunState::Waiting))
    );

    let disk = json_file(&meta_path(home.root(), &id));
    for key in disk.as_object().expect("o").keys() {
        assert!(
            !key.to_lowercase().contains("task") && !key.to_lowercase().contains("mark"),
            "meta.json holds {key}"
        );
    }

    home.store.delete_chat(&id).expect("delete");
    assert_eq!(home.store.held_task_mark(&id), None, "dropped on delete");
    assert!(home.store.load_chat(&id).is_err());
    assert_eq!(home.store.held_task_mark(&id), None);
    let fresh = new_chat(&mut home);
    assert_eq!(home.store.held_task_mark(&fresh), None);
    assert_eq!(home.store.last_task_mark(&fresh).expect("fresh"), None);
}

// T-PERF-52, 53

/// T-PERF-52 (store row): a folder removed from outside fails the next append and is not recreated.
#[test]
fn perf52_folder_removed_mid_run_fails_the_append() {
    let mut home = Home::new("perf52");
    let id = new_chat(&mut home);
    let file = messages(&home, &id);
    write(&file, recs(1, 3));
    home.reopen();
    home.store.load_chat(&id).expect("load");
    assert!(home.store.checked_len(&file).is_some());
    let folder = file.parent().expect("folder").to_path_buf();
    fs::remove_dir_all(&folder).expect("remove the folder");
    let err = home.store.append_message(&id, &note());
    assert!(err.is_err(), "the append must fail");
    assert!(!folder.exists(), "the folder is not recreated");
    assert!(home.store.append_message_quiet(&id, &note()).is_err());
    assert!(!folder.exists());
}

/// T-PERF-53: where the file is not marked, the folder is created as before.
#[test]
fn perf53_directories_still_created_where_unmarked() {
    let mut home = Home::new("perf53");
    let id = new_chat(&mut home);
    let file = messages(&home, &id);
    let folder = file.parent().expect("folder").to_path_buf();
    write(&file, format!("{}{{\"v\":1,\"se", recs(1, 2)));
    home.reopen();
    home.store.load_chat(&id).expect("torn load: unmarked");
    assert_eq!(home.store.checked_len(&file), None);
    home.store.append_message(&id, &note()).expect("append");
    assert!(home.store.checked_len(&file).is_some());

    let tasks = tasks_path(home.root(), &id);
    let log = log_path(home.root(), &id);
    fs::remove_dir_all(&folder).expect("remove");
    home.store
        .append_task(&id, &obj(json!({ "type": "startCommit", "taskId": "t1" })))
        .expect("the folder is created for tasks.jsonl");
    assert!(tasks.exists());
    fs::remove_dir_all(&folder).expect("remove");
    home.store
        .append_log(&id, &obj(json!({ "type": "x" })))
        .expect("the folder is created for log.jsonl");
    assert!(log.exists());

    let gone = new_chat(&mut home);
    let gone_file = messages(&home, &gone);
    home.store.append_message(&gone, &note()).expect("append");
    assert!(home.store.checked_len(&gone_file).is_some());
    home.store.delete_chat(&gone).expect("delete");
    assert_eq!(
        home.store.checked_len(&gone_file),
        None,
        "forgotten with the delete"
    );
    home.store.delete_chat(&id).expect("delete");
    assert!(
        home.store
            .append_task(&id, &obj(json!({ "type": "ended", "taskId": "t1" })))
            .is_err()
    );
}
