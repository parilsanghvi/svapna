//! A task's usage from its meter rows (UI-2 US2, N3): U2-31.

use serde_json::{Value, json};
use svapna_agent::task::task_usage;
use svapna_store::layout::meter_dir;
use svapna_store::{ChatId, Store};

use crate::fixture::Root;

const CHAT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";
const TASK: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ac";
const OTHER: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ad";

type Counts = [Option<u64>; 3];

/// A meter row with its input, cached and output tokens.
fn row(role: &str, owner: &str, [input, cached, output]: Counts) -> Value {
    json!({
        "v": 1, "id": "0193a1b2-c3d4-7e5f-8a9b-0123456789ae", "at": "2026-12-23T10:00:00Z",
        "provider": "gemini", "model": "gemini-helium", "calls": 1, "attempts": 1,
        "inputTokens": input, "outputTokens": output, "cachedInputTokens": cached,
        "tokensComplete": input.is_some() && cached.is_some() && output.is_some(),
        "role": role, "owner": owner, "chatId": CHAT,
    })
}

/// The usage as `taskFinished` holds it, from a home with only these rows.
fn usage(rows: &[Value]) -> Value {
    let home = Root::new("ui2-usage");
    let file = meter_dir(&home.path).join("2026-12.jsonl");
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("folders");
    let text: String = rows.iter().map(|r| format!("{r}\n")).collect();
    std::fs::write(file, text).expect("the meter file");
    let store = Store::open(&home.path);
    let chat = ChatId::parse(CHAT).expect("a chat id");
    let usage = task_usage(&store, &chat, TASK).expect("the usage");
    serde_json::to_value(usage).expect("json")
}

fn role_of(calls: u64, [input, cached, output]: Counts, unknown: Option<u64>) -> Value {
    let mut out = json!({
        "calls": calls, "inputTokens": input, "cachedInputTokens": cached, "outputTokens": output,
    });
    if let Some(unknown) = unknown {
        out["unknownCalls"] = json!(unknown);
    }
    out
}

const ROLES: [(&str, &str); 4] = [
    ("wake", "agent"),
    ("judgeLight", "judge"),
    ("judgeStrong", "judge"),
    ("completionJudge", "completionJudge"),
];

struct Case {
    what: &'static str,
    rows: Vec<Counts>,
    sums: Counts,
    unknown: Option<u64>,
}

fn case(what: &'static str, rows: Vec<Counts>, sums: Counts, unknown: Option<u64>) -> Case {
    Case {
        what,
        rows,
        sums,
        unknown,
    }
}

fn cases() -> Vec<Case> {
    let n = Some;
    let full = |a, b, c| [Some(a), Some(b), Some(c)];
    let none = [None; 3];
    vec![
        case("no rows", vec![], full(0, 0, 0), None),
        case(
            "all known",
            vec![full(10, 0, 2), full(20, 5, 3)],
            full(30, 5, 5),
            None,
        ),
        case(
            "one call unknown",
            vec![full(10, 0, 2), none],
            full(10, 0, 2),
            n(1),
        ),
        case("all unknown", vec![none, none], none, n(2)),
        case(
            "one count unknown",
            vec![[n(10), None, n(2)], full(20, 5, 3)],
            full(30, 5, 5),
            n(1),
        ),
        case(
            "one count never known",
            vec![[n(10), None, n(2)], [n(20), None, n(3)]],
            [n(30), None, n(5)],
            n(2),
        ),
        case(
            "each lacks some",
            vec![[None, n(4), None], [n(7), None, None], [None, None, n(1)]],
            full(7, 4, 1),
            n(3),
        ),
    ]
}

/// U2-31 (US2, N3): each sum adds the counts that are known, for the role they belong to, and the calls that lack one are counted.
#[test]
fn u31_what_is_summed() {
    let filled = [Some(1_000), Some(100), Some(50)];
    for c in cases() {
        for (role, key) in ROLES {
            let mut rows: Vec<Value> = c.rows.iter().map(|r| row(role, TASK, *r)).collect();
            rows.push(row(role, OTHER, filled));
            for (other, other_key) in ROLES {
                if other_key != key && other != "judgeStrong" {
                    rows.push(row(other, TASK, filled));
                }
            }
            let got = usage(&rows);
            for (_, name) in ROLES {
                let mut want = if name == key {
                    let calls = u64::try_from(c.rows.len()).expect("a count");
                    role_of(calls, c.sums, c.unknown)
                } else {
                    role_of(1, filled, None)
                };
                if name == "judge" {
                    want["escalations"] = json!(0);
                }
                assert_eq!(got[name], want, "{} as {role}, {name}", c.what);
            }
        }
    }
}

/// U2-31 (US2, Q6): the counts decide, not the mark that the stream was dropped; an older row with no cached count lacks one.
#[test]
fn u31_marks_and_older_rows() {
    let full = [Some(10), Some(0), Some(2)];
    let mut dropped = row("wake", TASK, full);
    dropped["tokensComplete"] = json!(false);
    assert_eq!(usage(&[dropped])["agent"], role_of(1, full, None));

    let mut older = row("wake", TASK, full);
    let fields = older.as_object_mut().expect("a row");
    fields.remove("cachedInputTokens");
    let got = usage(&[older]);
    assert_eq!(got["agent"], role_of(1, [Some(10), None, Some(2)], Some(1)));
}

/// U2-31 (US2): one row of several calls counts them all when it lacks a count.
#[test]
fn u31_a_row_of_several_calls() {
    let mut three = row("wake", TASK, [None; 3]);
    three["calls"] = json!(3);
    let got = usage(&[three, row("wake", TASK, [Some(1), Some(1), Some(1)])]);
    assert_eq!(got["agent"], role_of(4, [Some(1); 3], Some(3)));
}
