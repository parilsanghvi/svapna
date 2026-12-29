//! What is kept of each labelled task: `gate` and `unread`, what it had of memory, its calls and its model (T-D8-02, 04, 05).

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::PathBuf;

use serde_json::{Value, json};
use svapna_dream::{CorrectedBy, Skipped, Words};
use svapna_store::layout::meter_dir;

use crate::h::put;
use crate::lab::*;
use crate::nodes::PA;
use crate::pc::*;
use crate::rec::{BEFORE_WAITED, ENDED, FIRST_NIGHT, NOW, Pc, STARTED, WAITED, after_record, tk};

/// Brought back at `auto`, from a card, and kept.
const A: &[&str] = &["B"];
const RB: &[&str] = &["R", "B"];
const K: &[&str] = &["K"];

fn made(
    label: &str,
    how: &'static str,
    runs: &'static str,
    after: &[&str],
) -> (Pc, svapna_store::ChatId) {
    let (pc, ch1) = one(label, &work(TK1, how, runs));
    for what in after {
        pc.record(&ch1, after_record(what, &[TK1], "2026-12-14T09:10:00Z"));
    }
    (pc, ch1)
}

fn said(label: &str, gate: bool, unread: bool) -> (String, bool, bool) {
    (label.to_owned(), gate, unread)
}

#[track_caller]
fn words(changes: &[svapna_dream::Change]) -> (String, bool, bool) {
    let found = label_and_line(changes);
    let (label, line) = found.unwrap_or_else(|| panic!("no label: {changes:?}"));
    let is = |name: &str| line[name].as_bool().expect("yes or no");
    (label, is("gate"), is("unread"))
}

#[test]
fn t02_from_the_records() {
    let rows: [(&str, &str, &str, &[&str], &str, bool); 14] = [
        ("a", "agent", "P", A, "passedFirst", true),
        ("b", "agent", "F P", A, "passedAfterRetry", true),
        ("e", "user", "F", &[], "failed", true),
        ("f", "user", "FJ", &[], "failed", false),
        ("g", "agent", "", A, "noSignal", false),
        ("h", "agent", "P", K, "noSignal", true),
        ("i", "agent", "", RB, "reviewedClean", false),
        ("j1", "agent", "D", A, "noSignal", false),
        ("j2", "agent", "J", A, "noSignal", false),
        ("k", "agent", "PD", A, "passedFirst", true),
        ("l", "agent", "F D", A, "noSignal", true),
        ("m", "user", "C", &[], "noSignal", false),
        ("t1", "abandoned", "F", &[], "abandoned", true),
        ("t2", "discarded", "", &[], "discarded", false),
    ];
    for (row, how, runs, after, label, gate) in rows {
        let (pc, _) = made(row, how, runs, after);
        assert_eq!(words(&labels(&pc, NOW)), said(label, gate, false), "{row}");
        assert!(
            labels(&pc, NOW).is_empty(),
            "{row}: a second run adds nothing"
        );
    }
}

#[test]
fn t02_the_users_words_against_it() {
    for (row, runs, gate) in [("c", "P", true), ("d", "", false)] {
        let (pc, ch1) = made(row, "agent", runs, A);
        let message = pc.say(&ch1, "2026-12-14T10:00:00Z");
        let changes = labels_with(&pc, NOW, |_, heard, _| {
            heard.words.push(Words {
                task: TK1.to_owned(),
                chat: ch1.clone(),
                message,
            });
        });
        assert_eq!(words(&changes), said("corrected", gate, false), "{row}");
    }
}

#[test]
fn t02_the_chat_is_deleted_before_the_label() {
    let rows: [(&str, &str, &str, &[&str], &str, bool, bool); 4] = [
        ("n", "agent", "P", A, "noSignal", true, true),
        ("r", "agent", "", A, "noSignal", false, true),
        ("s", "user", "F", &[], "failed", true, true),
        ("t3", "chatDeleted", "", &[], "abandoned", false, false),
    ];
    for (row, how, runs, after, label, gate, unread) in rows {
        let (pc, ch1) = made(row, how, runs, after);
        assert_eq!(label_and_line(&labels(&pc, FIRST_NIGHT)), None, "{row}");
        pc.delete(&ch1, "2026-12-14T18:00:00Z");
        assert_eq!(words(&labels(&pc, NOW)), said(label, gate, unread), "{row}");
    }
}

#[test]
fn t02_o_a_part_was_skipped() {
    let (pc, ch1) = made("o", "agent", "P", A);
    let message = pc.say(&ch1, "2026-12-14T10:00:00Z");
    let changes = labels_with(&pc, NOW, |_, heard, _| {
        let (from, to) = (message, message);
        let chat = ch1.clone();
        heard.skipped.push(Skipped { chat, from, to });
    });
    assert_eq!(words(&changes), said("noSignal", true, true));
}

#[test]
fn t02_p_its_chat_cannot_be_read_for_14_days() {
    let (pc, ch1) = made("p", "agent", "P", A);
    pc.say(&ch1, "2026-12-14T10:00:00Z");
    assert_eq!(label_and_line(&labels(&pc, FIRST_NIGHT)), None);
    pc.damage(&ch1, "messages.jsonl");
    let unheard = |now: &str| label_and_line(&labels(&pc, now));
    assert_eq!(unheard(NOW), None);
    assert_eq!(unheard(BEFORE_WAITED), None);
    let (label, line) = unheard(WAITED).expect("a label at last");
    assert_eq!(
        (label.as_str(), &line["gate"], &line["unread"]),
        ("noSignal", &json!(true), &json!(true))
    );
}

#[test]
fn t02_q_corrected_by_git_and_then_deleted() {
    let (pc, ch1) = made("q", "agent", "P", A);
    let first = labels_with(&pc, FIRST_NIGHT, |_, _, evidence| {
        evidence.undone.push((TK1.to_owned(), CorrectedBy::Undone));
    });
    assert_eq!(label_and_line(&first), None);
    pc.delete(&ch1, "2026-12-14T18:00:00Z");
    assert_eq!(words(&labels(&pc, NOW)), said("corrected", true, false));
}

/// Which tasks have a line at all.
#[test]
fn t02_the_others_have_none() {
    let pc = Pc::new("others");
    let ch1 = pc.chat(PA);
    work(TK1, "agent", "P").write(&pc, &ch1);
    let draft = pc.chat(PA);
    work(&tk(1), "agent", "P").write(&pc, &draft);
    pc.onboard(&draft);
    let old = pc.chat(PA);
    work(&tk(2), "legacy", "").write(&pc, &old);
    let open = pc.chat(PA);
    work(&tk(3), "agent", "P").open(&pc, &open);
    pc.fillers(PA, 0);
    let changes = labels(&pc, NOW);
    assert_eq!(words(&changes), said("passedFirst", true, false));
    for n in 1..=3 {
        for kind in ["label", "taskMemory"] {
            assert_eq!(about(&changes, kind, &tk(n)), None, "{kind} {n}");
        }
    }
    let seen = about(&changes, "seen", TK1).expect("it was seen");
    let wanted = json!({ "kind": "seen", "project": PA, "task": TK1, "started": STARTED, "ended": "2026-12-14" });
    assert_eq!(seen, wanted);
}

// What the task saw of memory

const USERS: &str = "rtpf0001";
const INDEX: &str = "cnvx0001";
const OWN: &str = "prvt0001";

fn lists(line: &Value) -> [Vec<String>; 3] {
    ["shown", "opened", "declared"]
        .map(|name| serde_json::from_value(line[name].clone()).expect("ids"))
}

fn line_of(work: &Work, label: &str) -> Value {
    let (pc, _) = one(label, work);
    label_and_line(&labels(&pc, NOW)).expect("a label").1
}

#[test]
fn t04_what_it_saw() {
    let shown = json!({ "user": [USERS], "project": [INDEX, OWN] });
    let nothing = json!({ "user": [], "project": [] });
    let twice = json!({ "user": [USERS], "project": [INDEX, USERS] });
    let agent = || work(TK1, "agent", "P");
    let rows: [(&str, Work, [&[&str]; 3]); 6] = [
        (
            "a",
            agent().memory(&shown, &[], &[]),
            [&[USERS, INDEX, OWN], &[], &[]],
        ),
        (
            "b",
            agent().memory(&twice, &[], &[]),
            [&[USERS, INDEX], &[], &[]],
        ),
        (
            "c",
            agent().memory(&nothing, &["tests001"], &[]),
            [&[], &["tests001"], &[]],
        ),
        (
            "d",
            agent().memory(&nothing, &[], &["tests001", INDEX]),
            [&[], &[], &["tests001", INDEX]],
        ),
        (
            "e",
            work(TK1, "abandoned", "").memory(&shown, &["tests001"], &[]),
            [&[USERS, INDEX, OWN], &["tests001"], &[]],
        ),
        ("h", agent().memory(&nothing, &[], &[]), [&[], &[], &[]]),
    ];
    for (row, work, wanted) in rows {
        assert_eq!(
            lists(&line_of(&work, row)),
            wanted.map(<[&str]>::to_vec),
            "{row}"
        );
    }
    let line = line_of(&agent(), "before memory existed");
    assert_eq!(lists(&line), [const { Vec::<String>::new() }; 3]);
}

/// T-D8-04 f: only a `finished` record says what was opened and declared.
#[test]
fn t04_f_ended_without_a_finished_record() {
    for (label, how) in [("f1", "discarded"), ("f2", "chatDeleted")] {
        let shown = json!({ "user": [USERS], "project": [INDEX] });
        let mut own = work(TK1, how, "").memory(&shown, &[], &[]);
        own.end = None;
        let pc = Pc::new(label);
        let ch1 = pc.chat(PA);
        let first = own.open(&pc, &ch1);
        let told = json!({
            "type": "toolResult", "messageId": tk(8_005), "partIndex": 0, "callId": tk(8_006),
            "outcome": "ok", "sent": MARK, "memory": { "opened": "tests001", "applied": [INDEX] },
        });
        pc.append(&ch1, STARTED, told);
        own.close(&pc, &ch1, first);
        pc.fillers(PA, 0);
        let (_, line) = label_and_line(&labels(&pc, NOW)).expect("a label");
        let none: Vec<String> = Vec::new();
        assert_eq!(
            lists(&line),
            [vec![USERS.to_owned(), INDEX.to_owned()], none.clone(), none],
            "{how}"
        );
    }
}

#[test]
fn t04_i_hundreds_of_memories() {
    let ids = |letter: char, n: usize| -> Vec<String> {
        (0..n).map(|n| format!("{letter}{n:07}")).collect()
    };
    let (shown, opened) = (ids('m', 40), ids('k', 300));
    let mut own = work(TK1, "agent", "P");
    own = own.with(
        "memory",
        json!({ "state": "unavailable", "shown": { "user": [], "project": shown } }),
    );
    own.end = Some(json!({ "opened": opened, "declared": [] }));
    let (pc, _) = one("i", &own);
    let (_, line) = label_and_line(&labels(&pc, NOW)).expect("a label");
    assert_eq!(lists(&line), [shown, opened, Vec::new()]);
    let ledger = pc.nights.home.text("ledger.jsonl");
    let longest = ledger.lines().map(str::len).max().expect("a line");
    assert!(longest < 256 * 1024, "{longest}");
}

// Its calls, its model, its prompt and its level

fn month(pc: &Pc, name: &str) -> PathBuf {
    meter_dir(pc.root()).join(format!("{name}.jsonl"))
}

fn metered(label: &str, work: &Work) -> (Pc, svapna_store::ChatId) {
    let (pc, ch1) = one(label, work);
    calls(&pc, STARTED, 14, "wake", TK1);
    (pc, ch1)
}

fn calls_of(pc: &Pc) -> Value {
    let (label, line) = label_and_line(&labels(pc, NOW)).expect("a label");
    assert!(["passedFirst", "noSignal"].contains(&label.as_str()));
    line["modelCalls"].clone()
}

#[test]
fn t05_its_own_calls_to_its_model() {
    let agent = work(TK1, "agent", "P");
    let (pc, _) = metered("a", &agent);
    assert_eq!(calls_of(&pc), json!(14), "a");

    let (pc, _) = metered("b", &agent);
    calls(&pc, STARTED, 3, "judgeLight", TK1);
    calls(&pc, STARTED, 2, "completionJudge", TK1);
    assert_eq!(calls_of(&pc), json!(14), "b");

    let (pc, _) = one("d", &agent);
    calls(&pc, STARTED, 13, "wake", TK1);
    meter(&pc, "wake", TK1, 3);
    assert_eq!(calls_of(&pc), json!(14), "d");

    let (pc, _) = metered("e", &agent);
    calls(&pc, STARTED, 6, "wake", TK2);
    assert_eq!(calls_of(&pc), json!(14), "e");

    let (pc, ch1) = metered("g", &agent);
    let _ = labels(&pc, FIRST_NIGHT);
    pc.delete(&ch1, "2026-12-14T18:00:00Z");
    assert_eq!(calls_of(&pc), json!(14), "g");

    let (pc, _) = one("h", &agent);
    assert_eq!(calls_of(&pc), json!(0), "h: no meter file at all");
    let (pc, _) = one("h2", &agent);
    calls(&pc, STARTED, 2, "wake", TK2);
    assert_eq!(calls_of(&pc), json!(0), "h: no row of its own");
}

/// T-D8-05 f: the line was written with the label, so nothing is lost when the chat goes.
#[test]
fn t05_f_the_chat_goes_after_the_label() {
    let (pc, ch1) = metered("f", &work(TK1, "agent", "P"));
    assert_eq!(calls_of(&pc), json!(14));
    let ledger = pc.nights.home.text("ledger.jsonl");
    pc.delete(&ch1, "2026-12-18T08:00:00Z");
    pc.purge(&ch1);
    let later = labels(&pc, "2027-01-18T22:00:00Z");
    assert_eq!(
        (
            about(&later, "taskMemory", TK1),
            about(&later, "label", TK1)
        ),
        (None, None)
    );
    assert!(pc.nights.home.text("ledger.jsonl").starts_with(&ledger));
}

fn over_two_months() -> Work {
    work(TK1, "agent", "P").at("2026-11-30T20:00:00Z", "2026-12-01T02:00:00Z")
}

fn in_two_months(label: &str) -> Pc {
    let (pc, _) = one(label, &over_two_months());
    calls(&pc, "2026-11-30T21:00:00Z", 9, "wake", TK1);
    calls(&pc, "2026-12-01T01:00:00Z", 5, "wake", TK1);
    pc
}

#[test]
fn t05_c_a_task_over_two_months() {
    assert_eq!(calls_of(&in_two_months("c")), json!(14));
}

#[test]
fn t05_i_a_month_that_cannot_be_read() {
    for name in ["2026-11", "2026-12"] {
        let pc = in_two_months("damaged");
        let file = month(&pc, name);
        let whole = std::fs::read_to_string(&file).expect("the month");
        put(&file, format!("{{broken\n{whole}"));
        assert_eq!(calls_of(&pc), Value::Null, "{name}, damaged");

        let pc = in_two_months("newer");
        let file = month(&pc, name);
        let whole = std::fs::read_to_string(&file).expect("the month");
        put(&file, whole.replacen("\"v\":1", "\"v\":99", 1));
        assert_eq!(calls_of(&pc), Value::Null, "{name}, newer");
    }
    let pc = in_two_months("locked");
    let file = month(&pc, "2026-11");
    let lock = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(file)
        .expect("the month");
    assert_eq!(calls_of(&pc), Value::Null, "locked");
    drop(lock);

    let pc = in_two_months("another");
    put(&month(&pc, "2026-10"), "{broken\n{broken\n");
    assert_eq!(calls_of(&pc), json!(14), "a month that isn't the task's");
}

#[test]
fn t05_j_a_torn_last_line() {
    let (pc, _) = metered("j", &work(TK1, "agent", "P"));
    let file = month(&pc, "2026-12");
    let whole = std::fs::read_to_string(&file).expect("the month");
    let half = whole.trim_end().len() - 20;
    put(&file, &whole[..half]);
    assert_eq!(calls_of(&pc), json!(13));
}

#[test]
fn t05_its_model_its_prompt_and_its_level() {
    let agent = || work(TK1, "agent", "P");
    let mut later = agent().with("model", json!("gemini-hydrogen"));
    later = later
        .with("systemPromptVersion", json!(7))
        .with("thinkingLevel", json!("low"));
    let mut no_level = agent();
    let start = no_level.start.as_object_mut().expect("an object");
    start.remove("thinkingLevel").expect("the level");
    let rows = [
        ("helium", agent(), json!(["6a5ec930", 6, "high"])),
        ("hydrogen", later, json!(["9eb90f39", 7, "low"])),
        ("no level", no_level, json!(["6a5ec930", 6, null])),
        (
            "null",
            agent().with("thinkingLevel", Value::Null),
            json!(["6a5ec930", 6, null]),
        ),
    ];
    let own = |line: &Value| json!([line["model"], line["prompt"], line["thinking"]]);
    for (row, work, wanted) in rows {
        assert_eq!(own(&line_of(&work, row)), wanted, "{row}");
    }

    // The user goes on under another model, prompt and level.
    let pc = Pc::new("goes on");
    let ch1 = pc.chat(PA);
    let work = agent();
    let first = work.open(&pc, &ch1);
    let now = json!({ "type": "resumed", "taskId": TK1, "at": ENDED, "model": "gemini-hydrogen", "systemPromptVersion": 7, "thinkingLevel": "low" });
    pc.record(&ch1, now);
    work.close(&pc, &ch1, first);
    pc.fillers(PA, 0);
    let (_, line) = label_and_line(&labels(&pc, NOW)).expect("a label");
    assert_eq!(own(&line), json!(["6a5ec930", 6, "high"]));
}
