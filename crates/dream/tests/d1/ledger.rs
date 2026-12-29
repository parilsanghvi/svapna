//! The ledger's events, keys, bad lines and torn ends, and what is refused before it is written (T-D1-20 to 24, 28, 90).

use std::collections::BTreeSet;

use serde_json::json;
use svapna_dream::reading::Cause;
use svapna_dream::{
    BenchState, By, Change, DreamError, Event, ItemStore, LedgerState, Night, Origin, Reason,
    State, Trigger,
};
use svapna_memory::{Date, NodeId, Scope};
use svapna_store::{ChatId, ProjectId};

use crate::h::hash_of;
use crate::lab::*;
use crate::nodes::PA;

fn assert_step(home: &Home, w: &World, change: Change, what: &str, holds: impl Fn(&LedgerState)) {
    w.change(By::User, |_| vec![change])
        .unwrap_or_else(|e| panic!("{what}: {e}"));
    let now = w.read().expect("read");
    holds(&now.ledger);
    let again = home.open_no_git().read().expect("read");
    assert_eq!(again, now, "{what}: after a restart");
}

#[test]
fn t20_each_events_effect() {
    let home = Home::bare("effects");
    let w = home.open_no_git();
    let score_is = |want: u32| {
        move |state: &LedgerState| assert_eq!(state.nodes[&node_id(K3)].score, Some(want))
    };
    for (seq, want) in [(10, 10), (25, 25), (7, 25)] {
        let what = format!("watermark {seq}");
        assert_step(&home, &w, watermark(CH1, seq), &what, |state| {
            assert_eq!(state.watermarks[&chat(CH1)], want);
        });
    }
    let again = event(
        format!("watermark:{CH1}:25.again"),
        Event::Watermark {
            chat: chat(CH1),
            seq: 25,
        },
    );
    assert_step(&home, &w, again, "watermark 25 again", |state| {
        assert_eq!(state.watermarks[&chat(CH1)], 25);
    });
    let rows: [(Change, u32); 10] = [
        (score_set("1", K3, 50_000), 50_000),
        (score("2", K3, -125), 49_875),
        (score("3", K3, 60_000), 100_000),
        (score("4", K3, -125), 99_875),
        (score("5", K3, -100_000), 0),
        (score("6", K3, 125), 125),
        (score_set("7", K3, 0), 0),
        (score_set("8", K3, 100_000), 100_000),
        (score("9", K3, i64::MAX), 100_000),
        (score("10", K3, i64::MIN), 0),
    ];
    for (n, (change, want)) in rows.into_iter().enumerate() {
        assert_step(&home, &w, change, &format!("score row {n}"), score_is(want));
    }
    let states = [
        (BenchState::Probation, Some("2026-12-29")),
        (BenchState::Stale, None),
        (BenchState::Deletion, Some("2027-01-05")),
        (BenchState::Regression, None),
        (BenchState::None, None),
    ];
    for (n, (state, until)) in states.into_iter().enumerate() {
        let what = format!("bench {state:?}");
        let change = bench(&n.to_string(), K3, state, until);
        assert_step(&home, &w, change, &what, |ledger| {
            let bench = ledger.nodes[&node_id(K3)].bench.clone();
            if state == BenchState::None {
                assert_eq!(bench, None, "{what}");
                return;
            }
            let bench = bench.expect("a bench");
            let got = (bench.state, bench.since, bench.from, bench.until);
            assert_eq!(
                got,
                (state, day(TODAY), day(TODAY), until.map(day)),
                "{what}"
            );
        });
    }
    for (n, task) in [TK1, TK2].into_iter().enumerate() {
        assert_step(&home, &w, strike(K3, task), "strike", |ledger| {
            let strikes = &ledger.nodes[&node_id(K3)].strikes;
            assert_eq!(strikes.len(), n + 1);
            assert_eq!(
                (strikes[n].task.as_str(), &strikes[n].day),
                (task, &day(TODAY))
            );
        });
    }
    for (n, (from, task, message)) in [(CH1, TK1, 12), (CH2, TK2, 3)].into_iter().enumerate() {
        assert_step(
            &home,
            &w,
            source(K3, from, task, message),
            "source",
            |ledger| {
                let sources = &ledger.nodes[&node_id(K3)].sources;
                assert_eq!(sources.len(), n + 1);
                let last = &sources[n];
                let got = (&last.chat, last.task.as_deref(), last.message, &last.day);
                assert_eq!(got, (&chat(from), Some(task), message, &day(TODAY)));
            },
        );
    }
}

/// T-D3-85: the two events of D3's build step.
#[test]
fn t85_an_approved_text_and_a_place() {
    let home = Home::bare("approved");
    let w = home.open_no_git();
    let (one, two) = (hash_of(&"1".repeat(64)), hash_of(&"2".repeat(64)));
    let approved = |key: &str, hash| {
        let node = node_id(K3);
        event(key.to_owned(), Event::Approved { node, hash })
    };
    let key = format!("approved:{K3}");
    assert_step(&home, &w, approved(&key, one), "approved", |ledger| {
        let known = &ledger.nodes[&node_id(K3)];
        assert_eq!((known.approved, known.placed.clone()), (Some(one), None));
        assert_eq!((known.score, known.bench.is_none()), (None, true));
    });
    assert_step(&home, &w, approved(&key, two), "the same key", |ledger| {
        assert_eq!(ledger.nodes[&node_id(K3)].approved, Some(one));
    });
    for bad in ["approved:zz000001", "approved", "approved:pc000004:1"] {
        let refused = w.change(By::User, |_| vec![approved(bad, two)]);
        assert!(refused.is_err(), "{bad}");
    }
    for text in ["2026-12-20", "2026-12-23"] {
        let day = Date::parse(text).expect("a day");
        let node = node_id(K3);
        let change = event(
            format!("placedByUser:{K3}:{text}"),
            Event::PlacedByUser {
                node,
                day: day.clone(),
            },
        );
        assert_step(&home, &w, change, text, |ledger| {
            let known = &ledger.nodes[&node_id(K3)];
            assert_eq!(known.placed, Some(day.clone()));
            assert_eq!(known.approved, Some(one));
        });
    }
    let lines = std::fs::read_to_string(home.file("ledger.jsonl")).expect("the ledger");
    let last = lines.lines().last().expect("a line");
    let line: serde_json::Value = serde_json::from_str(last).expect("JSON");
    assert_eq!(line["key"], format!("placedByUser:{K3}:2026-12-23"));
    assert_eq!(line["event"]["node"], K3);
    assert_eq!(line["event"]["day"], "2026-12-23");
}

/// T-D1-90: the mark that the places from before a fresh start were read.
#[test]
fn t90_the_places_were_read() {
    let home = Home::bare("places-read");
    let w = home.open_no_git();
    let base = svapna_memory::CommitId::parse(&"0a".repeat(32)).expect("a commit");
    let key = format!("placesRead:{base}");
    let read = |key: &str| event(key.to_owned(), Event::PlacesRead { base });
    let lines = || home.text("ledger.jsonl").lines().count();
    for bad in ["placesRead", "placesRead:x", "fresh:x"] {
        assert!(w.change(By::User, |_| vec![read(bad)]).is_err(), "{bad}");
    }
    let before = w.read().expect("read").ledger.clone();
    let after = LedgerState {
        begun: Some(base),
        ..before
    };
    assert_step(&home, &w, read(&key), "once", |ledger| {
        assert_eq!(*ledger, after, "it changes nothing else");
    });
    let count = lines();
    assert_step(&home, &w, read(&key), "twice", |_| {});
    drop(w);
    let w = home.open_no_git();
    w.change(By::User, |_| vec![read(&key)]).expect("a restart");
    assert_eq!(lines(), count, "one line");
    let text = home.text("ledger.jsonl");
    let line: serde_json::Value =
        serde_json::from_str(text.lines().last().expect("a line")).expect("JSON");
    assert_eq!(line["key"], key);
    let want = json!({ "kind": "placesRead", "base": base.to_string() });
    assert_eq!(line["event"], want);
}

/// T-D1-90: a snapshot that svapna wrote before it kept where a ledger began anew.
#[test]
fn t90_a_snapshot_without_where_it_began() {
    let home = Home::bare("places-snapshot");
    let w = home.open_no_git();
    let base = svapna_memory::CommitId::parse(&"0a".repeat(32)).expect("a commit");
    w.change(By::User, |_| vec![score_set("seed", K3, 50_000)])
        .expect("a score");
    let known = w.read().expect("read").ledger.clone();
    assert_eq!(known.begun, None);
    drop(w);
    let old = home.text("ledger.snapshot.json");
    assert!(!old.contains("begun"), "nothing to keep: {old}");
    let w = home.open_no_git();
    assert_eq!(w.read().expect("an old snapshot").ledger, known);
    let mark = event(format!("placesRead:{base}"), Event::PlacesRead { base });
    w.change(By::User, |_| vec![mark]).expect("the mark");
    let after = w.read().expect("read").ledger.clone();
    assert_eq!(after.begun, Some(base));
    drop(w);

    let snapshot = home.text("ledger.snapshot.json");
    let from_snapshot = home.open_no_git().read().expect("read").ledger.clone();
    assert_eq!(from_snapshot, after, "from {snapshot}");
    home.write("ledger.snapshot.json", &old);
    let from_both = home.open_no_git().read().expect("read").ledger.clone();
    assert_eq!(from_both, after, "an old snapshot and the lines after it");
    std::fs::remove_file(home.file("ledger.snapshot.json")).expect("the snapshot");
    let from_ledger = home.open_no_git().read().expect("read").ledger.clone();
    assert_eq!(from_ledger, after, "from the whole ledger");
}

#[test]
fn t21_a_repeated_key_does_nothing() {
    let home = Home::begun("repeated");
    let w = home.open();
    let (_run, done) = w.commit_night(false);
    done.expect("commit");
    let was = home.text("ledger.jsonl");
    let state = w.read().expect("read");
    let same = |w: &World, what: &str, list: Vec<Change>| {
        w.change(By::User, |_| list)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(home.text("ledger.jsonl"), was, "{what}");
        assert_eq!(w.read().expect("read"), state, "{what}");
    };
    same(&w, "a", vec![score_set("seed", K3, 50_000)]);
    same(&w, "b", vec![score_set("seed", K3, 7)]);
    let other = Event::ScoreSet {
        node: node_id(P8),
        value: 1,
        day: day(TODAY),
    };
    same(&w, "c", vec![event(format!("scoreSet:{K3}:seed"), other)]);
    same(&w, "d", vec![score("night", K3, -125), watermark(CH1, 25)]);
    drop(w);
    let w = home.open_no_git();
    same(
        &w,
        "e",
        vec![score("night", K3, 9), score_set("seed", K3, 7)],
    );

    let mixed = vec![
        score_set("seed", K3, 7),
        score_set("new", K3, 1_000),
        score_set("new", K3, 2_000),
        score("night", K3, 9),
        watermark(CH2, 3),
    ];
    w.change(By::User, |_| mixed).expect("f");
    let set =
        format!("{{\"kind\":\"scoreSet\",\"node\":\"{K3}\",\"value\":1000,\"day\":\"{TODAY}\"}}");
    let mark = format!("{{\"kind\":\"watermark\",\"chat\":\"{CH2}\",\"seq\":3}}");
    let want = was
        + &line(&format!("scoreSet:{K3}:new"), T0, "user", &set)
        + &line(&format!("watermark:{CH2}:3"), T0, "user", &mark);
    assert_eq!(home.text("ledger.jsonl"), want, "f");
    assert_eq!(
        w.read().expect("read").ledger.nodes[&node_id(K3)].score,
        Some(1_000)
    );
}

fn put_raw(id: &str, item: serde_json::Value) -> Change {
    Change::Put {
        store: ItemStore::Candidates,
        scope: pa(),
        id: node_id(id),
        item: object(item),
    }
}

/// Every bad entry of T-D1-22 that the types let through.
fn bad_entries() -> Vec<(&'static str, Vec<Change>)> {
    let set = |key: String| {
        let set = Event::ScoreSet {
            node: node_id(K3),
            value: 1,
            day: day(TODAY),
        };
        vec![event(key, set)]
    };
    let task = |task: &str| {
        let blame = Event::Strike {
            node: node_id(K3),
            task: task.to_owned(),
            day: day(TODAY),
        };
        vec![event("strike:x", blame)]
    };
    vec![
        ("an empty key", set(String::new())),
        ("201 bytes", set(format!("scoreSet:{}", "k".repeat(192)))),
        ("a space", set("scoreSet:a b".to_owned())),
        ("a letter with an accent", set("scoreSet:\u{e9}".to_owned())),
        ("a newline", set("scoreSet:a\nb".to_owned())),
        ("a slash", set("scoreSet:a/b".to_owned())),
        ("another kind", set("score:k".to_owned())),
        ("no colon", set("scoreSet".to_owned())),
        ("a kind that only begins so", set("scoreSets:k".to_owned())),
        (
            "a score that is too high",
            vec![score_set("x", K3, 100_001)],
        ),
        ("no score yet", vec![score("x", P8, 1)]),
        (
            "its score comes later",
            vec![score("x", P8, 1), score_set("x", P8, 9)],
        ),
        ("a sentence for a task", task(&format!("{MARK} did it"))),
        ("a task in capitals", task(&TK1.to_uppercase())),
        (
            "a source's task",
            vec![source(K3, CH1, &format!("{MARK} did it"), 1)],
        ),
        (
            "another id",
            vec![put_raw(C6, json!({ "id": C5, "chats": [], "text": MARK }))],
        ),
        (
            "no id",
            vec![put_raw(C6, json!({ "chats": [], "text": MARK }))],
        ),
        (
            "no chats",
            vec![put_raw(C6, json!({ "id": C6, "text": MARK }))],
        ),
        (
            "chats that aren't a list",
            vec![put_raw(C6, json!({ "id": C6, "chats": CH1 }))],
        ),
        (
            "a chat that isn't an id",
            vec![put_raw(C6, json!({ "id": C6, "chats": [MARK] }))],
        ),
        (
            "a chat that is a number",
            vec![put_raw(C6, json!({ "id": C6, "chats": [7] }))],
        ),
    ]
}

fn assert_invalid(what: &str, got: Result<(), DreamError>, at: usize) {
    match got {
        Err(DreamError::InvalidChange { detail }) => {
            assert!(
                detail.starts_with(&format!("change {at}: ")),
                "{what}: {detail}"
            );
            assert!(!detail.contains(MARK), "{what}: {detail}");
        }
        other => panic!("{what}: expected invalidChange, got {other:?}"),
    }
}

#[test]
fn t22_a_bad_entry_refuses_the_whole_list() {
    let home = Home::begun("refused");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let _ = w.read().expect("read");
    let before = home.snap_home();
    for (what, bad) in bad_entries() {
        let mut list = night_changes();
        list.splice(5..5, bad);
        let build = Night {
            changes: list.clone(),
            ..night(true)
        };
        let got = run.commit(w.at(), |_| Ok(build)).map(|_| ());
        assert_invalid(&format!("{what}, commit"), got, 6);
        assert_invalid(&format!("{what}, change"), w.change(By::User, |_| list), 6);
        assert_eq!(home.snap_home(), before, "{what}");
    }
    let mut fields = note();
    fields.insert("run".to_owned(), json!("x"));
    let own = Night {
        note: Some(fields),
        ..Night::default()
    };
    let got = run.commit(w.at(), |_| Ok(own));
    assert!(
        matches!(got, Err(DreamError::InvalidChange { .. })),
        "a note's own field: {got:?}"
    );
    assert_eq!(home.snap_home(), before, "a note's own field");
    assert_paid("the run is open", &run);

    let long = format!("scoreSet:aZ09-_.:{}", "k".repeat(200 - 17));
    assert_eq!(long.len(), 200);
    let set = Event::ScoreSet {
        node: node_id(K3),
        value: 9,
        day: day(TODAY),
    };
    let good = vec![
        event(long, set),
        score_set("x", P8, 9),
        score("x", P8, 1),
        put_raw(C6, json!({ "id": C6, "chats": [] })),
    ];
    run.commit(w.at(), |_| Ok(only(good)))
        .expect("the controls");
    let state = w.read().expect("read");
    assert_eq!(state.ledger.nodes[&node_id(P8)].score, Some(10));
    assert_eq!(state.candidates[&pa()].len(), 3);
}

#[test]
fn t22_badly_formed_ids_and_days_cannot_be_made() {
    for text in ["", "K3M9Q2XA", "k3m9q2x", "k3m9q2xaa", "k3m9 2xa", "..\\x"] {
        assert!(NodeId::parse(text).is_none(), "node {text}");
    }
    for text in [
        "",
        "2026-13-01",
        "2026-02-30",
        "26-12-01",
        "2026-12-1",
        "today",
    ] {
        assert!(Date::parse(text).is_none(), "day {text}");
    }
    let capitals = CH1.to_uppercase();
    for text in ["", "x", &capitals, "..\\x"] {
        assert!(ChatId::parse(text).is_err(), "chat {text}");
        assert!(ProjectId::parse(text).is_err(), "project {text}");
    }
}

/// A ledger of five good lines with this one in place of the second.
fn with_second(bad: &str) -> String {
    let good = |seq| {
        let mark = format!("{{\"kind\":\"watermark\",\"chat\":\"{CH1}\",\"seq\":{seq}}}");
        line(&format!("watermark:{CH1}:{seq}"), T0, "user", &mark)
    };
    format!("{}{bad}\n{}{}{}", good(1), good(3), good(4), good(5))
}

fn assert_damaged_line(what: &str, text: &str, number: usize) {
    let home = Home::bare("bad-line");
    home.write("ledger.jsonl", text);
    let before = home.snap();
    let w = home.open_no_git();
    assert_all_unavailable(what, &w, &home.damaged_line("ledger.jsonl", number));
    w.seam.assert_still(what);
    assert_eq!(home.snap(), before, "{what}");
}

fn set_json(value: &str, more: &str) -> String {
    format!(
        "{{\"kind\":\"scoreSet\",\"node\":\"{K3}\",\"value\":{value},\"day\":\"{TODAY}\"{more}}}"
    )
}

fn as_line(key: &str, by: &str, event: &str) -> String {
    line(key, T0, by, event).trim_end().to_owned()
}

fn mark_json(chat: &str, seq: &str) -> String {
    format!("{{\"kind\":\"watermark\",\"chat\":\"{chat}\",\"seq\":{seq}}}")
}

fn bench_json(until: &str) -> String {
    format!(
        "{{\"kind\":\"bench\",\"node\":\"{K3}\",\"state\":\"stale\",\"since\":\"{TODAY}\",\"from\":\"{TODAY}\"{until}}}"
    )
}

fn source_json(origin: &str) -> String {
    format!(
        "{{\"kind\":\"source\",\"node\":\"{K3}\",\"chat\":\"{CH1}\",\"task\":\"{TK1}\",\"message\":1,\"day\":\"{TODAY}\"{origin}}}"
    )
}

/// Lines that no ledger may hold, each for its own reason.
fn bad_lines(good: &str) -> [(&'static str, String); 21] {
    [
        ("broken JSON", "{\"v\":1,\"key\":".to_owned()),
        ("an empty line", String::new()),
        ("no key", good.replace("\"key\":\"scoreSet:k\",", "")),
        (
            "a bad key",
            as_line("scoreSet:a b", "user", &set_json("125", "")),
        ),
        (
            "another kind's key",
            as_line("score:k", "user", &set_json("125", "")),
        ),
        (
            "an unknown kind",
            as_line("mood:k", "user", "{\"kind\":\"mood\",\"x\":1}"),
        ),
        (
            "an unknown field",
            as_line("scoreSet:k", "user", &set_json("125", ",\"mood\":1")),
        ),
        (
            "half a point",
            as_line("scoreSet:k", "user", &set_json("125.5", "")),
        ),
        (
            "a score that is too high",
            as_line("scoreSet:k", "user", &set_json("100001", "")),
        ),
        (
            "somebody",
            as_line("scoreSet:k", "someone", &set_json("125", "")),
        ),
        ("no time", good.replace(T0, "yesterday")),
        ("no event", as_line("scoreSet:k", "user", "null")),
        ("a node's form", good.replace(K3, "K3M9Q2XA")),
        ("a day's form", good.replace(TODAY, "2026-13-23")),
        (
            "a chat's form",
            as_line("watermark:k", "user", &mark_json(&CH1.to_uppercase(), "1")),
        ),
        (
            "a seq below zero",
            as_line("watermark:k", "user", &mark_json(CH1, "-1")),
        ),
        (
            "a bench without `until`",
            as_line("bench:k", "user", &bench_json("")),
        ),
        (
            "an `until` that isn't a day",
            as_line("bench:k", "user", &bench_json(",\"until\":\"soon\"")),
        ),
        (
            "a source without `origin`",
            as_line("source:k", "user", &source_json("")),
        ),
        (
            "an unknown origin",
            as_line("source:k", "user", &source_json(",\"origin\":\"dreamt\"")),
        ),
        ("no `v`", good.replace("\"v\":1,", "")),
    ]
}

#[test]
fn t24_a_bad_line_anywhere_else() {
    let good = as_line("scoreSet:k", "user", &set_json("125", ""));
    for (what, bad) in bad_lines(&good) {
        assert_damaged_line(what, &with_second(&bad), 2);
    }
    for (what, control) in [
        (
            "bench",
            as_line("bench:k", "user", &bench_json(",\"until\":null")),
        ),
        (
            "source",
            as_line("source:k", "svapna", &source_json(",\"origin\":\"fact\"")),
        ),
        ("scoreSet", good.clone()),
    ] {
        let home = Home::bare("good-line");
        home.write("ledger.jsonl", with_second(&control));
        home.open_no_git()
            .read()
            .unwrap_or_else(|e| panic!("{what}: {e}"));
    }
    let last = with_second(&good) + "{\"v\":1,\"at\":\"x\"}\n";
    assert_damaged_line("a last line with no key", &last, 6);
}

#[test]
fn t24_a_score_nobody_set_is_ignored_in_the_file() {
    let home = Home::bare("lone-score");
    let lone = format!("{{\"kind\":\"score\",\"node\":\"{P8}\",\"delta\":5,\"day\":\"{TODAY}\"}}");
    let lone = line("score:lone", T0, "user", &lone);
    home.write("ledger.jsonl", with_second(lone.trim_end()));
    let state = home.open_no_git().read().expect("read");
    assert_eq!(state.ledger.watermarks[&chat(CH1)], 5);
    assert_eq!(
        state.ledger.nodes.get(&node_id(P8)).and_then(|n| n.score),
        None
    );
}

fn torn_header(home: &Home) -> Vec<u8> {
    format!("torn at {}\n", home.fc.text()).into_bytes()
}

#[test]
fn t23_a_torn_last_line() {
    let event = format!("{{\"kind\":\"watermark\",\"chat\":\"{CH2}\",\"seq\":5}}");
    let whole = line(&format!("watermark:{CH2}:5"), T0, "user", &event);
    let half = &whole[..whole.len() / 2];
    let rows: [(&str, &str, Vec<u8>); 5] = [
        ("a", "SEED", half.into()),
        ("c", "SEED", vec![b'{', 0xff, 0xfe, 0xc3]),
        ("d", "SEED", b"{\"v\":1,\"key\":}\n".to_vec()),
        ("e", "", half.into()),
        ("e, broken", "", b"{".to_vec()),
    ];
    for (row, start, torn) in rows {
        let home = Home::bare("torn");
        home.fc.set("2026-12-23T01:02:03.004Z");
        let good = if start.is_empty() {
            String::new()
        } else {
            seed_lines()
        };
        home.write("ledger.jsonl", [good.as_bytes(), &torn].concat());
        let older = b"torn at an earlier time\nolder\n".to_vec();
        home.write("ledger.jsonl.torn", &older);
        let before = home.snap();
        let w = home.open_no_git();
        let state = w.read().expect(row);
        assert_eq!(
            state.ledger.watermarks.contains_key(&chat(CH1)),
            !start.is_empty(),
            "{row}"
        );
        assert_eq!(state.ledger.watermarks.get(&chat(CH2)), None, "{row}");
        w.seam.assert_still(row);
        assert_eq!(home.snap(), before, "{row}: a read writes nothing");

        w.change(By::User, |_| vec![watermark(CH2, 5)]).expect(row);
        let end = if torn.ends_with(b"\n") {
            &b""[..]
        } else {
            b"\n"
        };
        let want = [older, torn_header(&home), torn, end.to_vec()].concat();
        let kept = std::fs::read(home.file("ledger.jsonl.torn")).expect("the torn part");
        assert_eq!(kept, want, "{row}");
        let own = whole.replace(T0, &home.fc.text());
        assert_eq!(home.text("ledger.jsonl"), good + &own, "{row}");
        assert_eq!(
            w.read().expect("read").ledger.watermarks[&chat(CH2)],
            5,
            "{row}"
        );
        drop(w);
        home.assert_snapshot(row);
    }
}

#[test]
fn t23_b_a_whole_last_line_without_its_end_counts() {
    let home = Home::bare("no-line-end");
    let text = seed_lines();
    home.write("ledger.jsonl", text.trim_end());
    let before = home.snap();
    let w = home.open_no_git();
    assert_eq!(w.read().expect("read").ledger.watermarks[&chat(CH1)], 10);
    assert_eq!(home.snap(), before);
    w.change(By::User, |_| vec![watermark(CH1, 10)])
        .expect("a known key");
    assert_eq!(home.text("ledger.jsonl"), text.trim_end(), "nothing to add");
    w.change(By::User, |_| vec![watermark(CH2, 5)])
        .expect("change");
    let event = format!("{{\"kind\":\"watermark\",\"chat\":\"{CH2}\",\"seq\":5}}");
    let added = line(&format!("watermark:{CH2}:5"), T0, "user", &event);
    assert_eq!(home.text("ledger.jsonl"), text + &added);
    assert!(!home.has("ledger.jsonl.torn"));
    drop(w);
    home.assert_snapshot("b");
}

/// Where the night's write is cut: the bytes kept, and which of them are a torn line.
fn cuts_of_a_write(night: &str) -> Vec<(usize, String)> {
    let ends: Vec<usize> = night.match_indices('\n').map(|(at, _)| at).collect();
    let inside = ends[2] + 20;
    vec![
        (0, String::new()),
        (15, night[..15].to_owned()),
        (ends[0], String::new()),
        (ends[0] + 1, String::new()),
        (inside, night[ends[2] + 1..inside].to_owned()),
        (night.len() - 1, String::new()),
    ]
}

fn new_event_line(at: &str) -> String {
    let mark = format!("{{\"kind\":\"watermark\",\"chat\":\"{CH2}\",\"seq\":1}}");
    line(&format!("watermark:{CH2}:1"), at, "user", &mark)
}

fn assert_part_stored(restart: bool) {
    let night = night_lines(&"x".repeat(36), T0);
    let mut cuts: Vec<(Option<usize>, String)> = Vec::new();
    cuts.extend(
        cuts_of_a_write(&night)
            .into_iter()
            .map(|(k, torn)| (Some(k), torn)),
    );
    cuts.push((None, String::new()));
    for (kept, torn) in cuts {
        let what = format!("{kept:?} bytes kept, restart: {restart}");
        let home = Home::begun("part");
        let mut w = home.open();
        match kept {
            Some(kept) => w.seam.keep("append ledger.jsonl", kept),
            None => w.seam.fault(
                "append ledger.jsonl",
                || svapna_dream::Fault::Report(full()),
            ),
        }
        let (run, done) = w.commit_night(false);
        assert_unapplied(&what, done, Some(home.run()));
        drop(run);
        let torn = torn.replace(&"x".repeat(36), home.run().as_str());
        home.fc.set("2026-12-24T22:00:00.000Z");
        if restart {
            drop(w);
            w = home.open();
        } else {
            w.seam.calm();
        }
        w.change(By::User, |state| {
            assert_eq!(
                state.ledger.nodes[&node_id(K3)].score,
                Some(49_875),
                "{what}"
            );
            vec![watermark(CH2, 1)]
        })
        .unwrap_or_else(|e| panic!("{what}: {e}"));
        let mut want = after_files(home.run(), T0);
        let ledger = want.get_mut("ledger.jsonl").expect("the ledger");
        ledger.push_str(&new_event_line(&home.fc.text()));
        if !torn.is_empty() {
            let header = String::from_utf8(torn_header(&home)).expect("text");
            want.insert("ledger.jsonl.torn".to_owned(), format!("{header}{torn}\n"));
        }
        assert_eq!(home.files(), want, "{what}");
        drop(w);
        home.assert_snapshot(&what);
    }
}

#[test]
fn t28_an_append_that_stores_a_part_in_one_process() {
    assert_part_stored(false);
}

#[test]
fn t28_an_append_that_stores_a_part_then_a_restart() {
    assert_part_stored(true);
}

#[test]
fn t28_one_write_and_one_flush_before_the_items() {
    let home = Home::begun("one-write");
    let w = home.open();
    w.seam.take();
    let (_run, done) = w.commit_night(false);
    done.expect("commit");
    let log = w.seam.changes();
    let appends: Vec<_> = log
        .iter()
        .filter(|line| line.contains("ledger.jsonl"))
        .collect();
    assert_eq!(appends, ["append ledger.jsonl 6", "appended ledger.jsonl"]);
    let at = |what: &str| {
        log.iter()
            .position(|line| line.starts_with(what))
            .expect("in the log")
    };
    assert!(at("appended ledger.jsonl") < at("write candidates/"));
}

#[test]
fn t22_a_result_with_a_bad_change_is_damaged() {
    let rows = [
        ("a scope in capitals", PA, PA.to_uppercase()),
        ("a scope that leaves", PA, "..\\\\x".to_owned()),
        ("a scope that is no scope", PA, "root".to_owned()),
        ("a node's form", C5, "C0000005".to_owned()),
        (
            "an unknown field",
            "\"op\":\"remove\"",
            "\"op\":\"remove\",\"x\":1".to_owned(),
        ),
        (
            "an unknown store",
            "\"candidates\"",
            "\"maybes\"".to_owned(),
        ),
        (
            "an event L3 refuses",
            "\"value\":25000",
            "\"value\":100001".to_owned(),
        ),
        ("a score nobody set", K3, P8.to_owned()),
    ];
    for (what, from, to) in rows {
        let home = Home::bare_begun("bad-result");
        let text = result_text(home.run(), home.lab.mem.commit, false);
        home.write("runs/R/result.json", text.replace(from, &to));
        let before = home.snap();
        let w = home.open_no_git();
        assert_all_unavailable(what, &w, &home.damaged("runs/R/result.json"));
        w.seam.assert_still(what);
        assert_eq!(home.snap(), before, "{what}");
    }
}

#[test]
fn t24_a_state_after_damage_is_never_silently_empty() {
    let home = Home::bare_seeded("not-empty");
    let w = home.open_no_git();
    let state: State = (*w.read().expect("read")).clone();
    assert_eq!(state.candidates[&Scope::User].len(), 1);
    home.write("ledger.jsonl", "{\"v\":1}\n");
    let want = Reason::Damaged {
        path: home.file("ledger.jsonl"),
        line: Some(1),
    };
    assert_unavailable("recover", w.recover(), &want);
    assert_unavailable("read", w.read(), &want);
    assert_unavailable("runs", w.runs(), &want);
}

// T-D4-74

pub fn part_failed(of: &str, from: u64, to: Option<u64>, on: &str) -> Change {
    let failed = Event::PartFailed {
        chat: chat(of),
        from,
        to,
        day: day(on),
    };
    event(format!("partFailed:{of}:{from}:{on}"), failed)
}

pub fn part_skipped(of: &str, from: u64, to: Option<u64>) -> Change {
    let chat = chat(of);
    event(
        format!("partSkipped:{of}:{from}"),
        Event::PartSkipped { chat, from, to },
    )
}

/// The memory is to blame, or the model when none is named.
pub fn cause(task: &str, node: Option<&str>) -> Change {
    let blamed = Event::Cause {
        task: task.to_owned(),
        cause: node.map_or(Cause::Model, |_| Cause::Memory),
        node: node.map(node_id),
    };
    event(format!("cause:{task}"), blamed)
}

/// A source from a `/remember` that was sent before the chat's first task.
pub fn source_of_no_task(node: &str, of: &str, message: u64) -> Change {
    let from = Event::Source {
        node: node_id(node),
        chat: chat(of),
        task: None,
        message,
        day: day(TODAY),
        origin: Origin::Typed,
    };
    event(format!("source:{node}:{of}:{message}"), from)
}

pub fn not_working(node: &str, task: &str) -> Change {
    let there = Event::NotWorking {
        node: node_id(node),
        task: task.to_owned(),
    };
    event(format!("notWorking:{node}:{task}"), there)
}

fn no_task_json(task: &str) -> String {
    format!(
        "{{\"kind\":\"source\",\"node\":\"{K3}\",\"chat\":\"{CH1}\"{task},\"message\":12,\"day\":\"{TODAY}\",\"origin\":\"typed\"}}"
    )
}

fn not_working_json(node: &str, task: &str) -> String {
    format!("{{\"kind\":\"notWorking\"{node}{task}}}")
}

fn in_tk1() -> String {
    format!(",\"task\":\"{TK1}\"")
}

fn failed_json(from: &str, to: &str) -> String {
    format!(
        "{{\"kind\":\"partFailed\",\"chat\":\"{CH1}\",\"from\":{from}{to},\"day\":\"{TODAY}\"}}"
    )
}

fn skipped_json(from: &str, to: &str) -> String {
    format!("{{\"kind\":\"partSkipped\",\"chat\":\"{CH1}\",\"from\":{from}{to}}}")
}

fn cause_json(cause: &str, node: &str) -> String {
    format!("{{\"kind\":\"cause\",\"task\":\"{TK1}\",\"cause\":\"{cause}\"{node}}}")
}

const TO: &str = ",\"to\":20";
const NO_END: &str = ",\"to\":null";
const NO_NODE: &str = ",\"node\":null";

fn by_k3() -> String {
    format!(",\"node\":\"{K3}\"")
}

#[test]
fn d4_t74_the_bytes_of_the_new_lines() {
    let failed = format!("partFailed:{CH1}:11:{TODAY}");
    let skipped = format!("partSkipped:{CH1}:11");
    let blamed = format!("cause:{TK1}");
    let there = format!("notWorking:{K3}:{TK1}");
    let said = format!("source:{K3}:{CH1}:12");
    let rows = [
        (
            part_failed(CH1, 11, Some(20), TODAY),
            &failed,
            failed_json("11", TO),
        ),
        (
            part_failed(CH1, 11, None, TODAY),
            &failed,
            failed_json("11", NO_END),
        ),
        (
            part_skipped(CH1, 11, Some(20)),
            &skipped,
            skipped_json("11", TO),
        ),
        (
            part_skipped(CH1, 11, None),
            &skipped,
            skipped_json("11", NO_END),
        ),
        (
            cause(TK1, Some(K3)),
            &blamed,
            cause_json("memory", &by_k3()),
        ),
        (cause(TK1, None), &blamed, cause_json("model", NO_NODE)),
        (
            not_working(K3, TK1),
            &there,
            not_working_json(&by_k3(), &in_tk1()),
        ),
        (
            source_of_no_task(K3, CH1, 12),
            &said,
            no_task_json(",\"task\":null"),
        ),
    ];
    for (change, key, json) in rows {
        let home = Home::bare("d4-lines");
        let w = home.open_no_git();
        for _ in 0..2 {
            let same = change.clone();
            w.change(By::Svapna, |_| vec![same]).expect(key);
        }
        let want = line(key, T0, "svapna", &json);
        assert_eq!(home.text("ledger.jsonl"), want, "once");
    }
}

#[test]
fn d4_t74_what_the_new_events_do() {
    let home = Home::bare("d4-effects");
    let w = home.open_no_git();
    let (one, two, three) = ("2026-12-22", "2026-12-23", "2026-12-24");
    let (four, five) = ("2026-12-25", "2026-12-26");
    let nights = |ledger: &LedgerState| {
        let part = ledger.failed.get(&chat(CH1));
        part.map(|part| (part.from, part.to, part.nights.0.len()))
    };
    let rows = [
        (part_failed(CH1, 11, Some(20), one), Some((11, Some(20), 1))),
        (part_failed(CH1, 11, Some(20), two), Some((11, Some(20), 2))),
        (watermark(CH1, 10), Some((11, Some(20), 2))),
        (part_failed(CH1, 9, None, one), Some((9, None, 1))),
        (watermark(CH1, 20), None),
        (part_failed(CH1, 21, None, one), Some((21, None, 1))),
        // The nights of a file and of a part of it are counted apart (RD6).
        (part_failed(CH1, 21, None, two), Some((21, None, 2))),
        (
            part_failed(CH1, 21, Some(30), three),
            Some((21, Some(30), 1)),
        ),
        (
            part_failed(CH1, 21, Some(30), four),
            Some((21, Some(30), 2)),
        ),
        (part_failed(CH1, 21, None, five), Some((21, None, 1))),
        (part_skipped(CH1, 21, Some(30)), None),
    ];
    for (n, (change, want)) in rows.into_iter().enumerate() {
        assert_step(&home, &w, change, &format!("row {n}"), |ledger| {
            assert_eq!(nights(ledger), want, "row {n}");
            assert!(!ledger.is_given_up(&chat(CH1)), "row {n}");
        });
    }
    assert_step(
        &home,
        &w,
        part_skipped(CH1, 31, None),
        "given up",
        |ledger| {
            let parts = &ledger.skipped[&chat(CH1)];
            let parts: Vec<_> = parts.iter().map(|part| (part.from, part.to)).collect();
            assert_eq!(parts, [(21, Some(30)), (31, None)]);
            assert!(ledger.is_given_up(&chat(CH1)));
            assert!(!ledger.is_given_up(&chat(CH2)));
        },
    );
    for change in [cause(TK1, Some(K3)), cause(TK1, None)] {
        assert_step(&home, &w, change, "the first cause", |ledger| {
            let blame = &ledger.causes[TK1];
            assert_eq!(
                (blame.cause, &blame.node),
                (Cause::Memory, &Some(node_id(K3)))
            );
        });
    }
}

#[test]
fn d4_t74_a_source_of_no_task_and_a_memory_that_did_not_help() {
    let home = Home::bare("d4-no-task");
    let w = home.open_no_git();
    let of_none = source_of_no_task(K3, CH1, 12);
    assert_step(&home, &w, of_none, "a source of no task", |ledger| {
        let sources = &ledger.nodes[&node_id(K3)].sources;
        assert_eq!((sources.len(), &sources[0].task), (1, &None));
        assert_eq!((&sources[0].chat, sources[0].message), (&chat(CH1), 12));
    });
    // Two tasks count twice, and the same one again doesn't.
    for (node, task, want) in [
        (K3, TK1, vec![TK1]),
        (K3, TK2, vec![TK1, TK2]),
        (K3, TK1, vec![TK1, TK2]),
        (P8, TK1, vec![TK1]),
    ] {
        assert_step(&home, &w, not_working(node, task), "notWorking", |ledger| {
            let known = &ledger.nodes[&node_id(node)];
            let want: BTreeSet<String> = want.iter().map(|task| (*task).to_owned()).collect();
            assert_eq!(known.not_working, want, "{node} {task}");
            assert_eq!((known.score, known.strikes.len()), (None, 0), "no more");
        });
    }
}

#[test]
fn d4_t74_events_that_are_refused() {
    let home = Home::begun("d4-refused");
    let w = home.open();
    let _ = w.read().expect("read");
    let before = home.snap_home();
    let under = |key: String, change: Change| {
        let Change::Event { event, .. } = change else {
            unreachable!("an event");
        };
        Change::Event { key, event }
    };
    let blame = |cause, node: Option<&str>| {
        let blamed = Event::Cause {
            task: TK1.to_owned(),
            cause,
            node: node.map(node_id),
        };
        event(format!("cause:{TK1}"), blamed)
    };
    let task = |task: &str| {
        let blamed = Event::Cause {
            task: task.to_owned(),
            cause: Cause::Model,
            node: None,
        };
        event(format!("cause:{TK1}"), blamed)
    };
    let failed = || part_failed(CH1, 11, Some(20), TODAY);
    let rows = [
        (
            "another chat",
            under(format!("partFailed:{CH2}:11:{TODAY}"), failed()),
        ),
        (
            "another part",
            under(format!("partFailed:{CH1}:12:{TODAY}"), failed()),
        ),
        (
            "another day",
            under(format!("partFailed:{CH1}:11:2026-12-24"), failed()),
        ),
        ("no day", under(format!("partFailed:{CH1}:11"), failed())),
        (
            "another part skipped",
            under(format!("partSkipped:{CH1}:12"), part_skipped(CH1, 11, None)),
        ),
        (
            "another task",
            under(format!("cause:{TK2}"), cause(TK1, None)),
        ),
        (
            "failed, `to` before `from`",
            part_failed(CH1, 11, Some(10), TODAY),
        ),
        (
            "skipped, `to` before `from`",
            part_skipped(CH1, 11, Some(10)),
        ),
        ("the model and a memory", blame(Cause::Model, Some(K3))),
        ("nobody and a memory", blame(Cause::Unclear, Some(K3))),
        ("a task's form", task(&format!("{MARK} did it"))),
        (
            "not working, another task",
            under(format!("notWorking:{K3}:{TK2}"), not_working(K3, TK1)),
        ),
        (
            "not working, another memory",
            under(format!("notWorking:{P8}:{TK1}"), not_working(K3, TK1)),
        ),
        ("not working, a task's form", not_working(K3, "TK1")),
        ("a source, a task's form", source(K3, CH1, "TK1", 12)),
    ];
    for (what, bad) in rows {
        let list = vec![watermark(CH1, 90), bad];
        assert_invalid(what, w.change(By::User, |_| list), 2);
        assert_eq!(home.snap_home(), before, "{what}");
    }
    // A part of one message is a part, and an index that is to blame has no id.
    let index = blame(Cause::Memory, None);
    let good = vec![part_failed(CH1, 11, Some(11), TODAY), index];
    w.change(By::User, |_| good).expect("the control");
    let blamed = cause_json("memory", NO_NODE);
    assert!(home.text("ledger.jsonl").contains(&blamed), "an index");
}

#[test]
fn d4_t74_new_lines_that_no_ledger_may_hold() {
    let failed = format!("partFailed:{CH1}:11:{TODAY}");
    let skipped = format!("partSkipped:{CH1}:11");
    let blamed = format!("cause:{TK1}");
    let there = format!("notWorking:{K3}:{TK1}");
    let said = format!("source:{K3}:{CH1}:12");
    let good = failed_json("11", TO);
    let rows = [
        ("failed, no `to`", &failed, failed_json("11", "")),
        (
            "failed, an end before its start",
            &failed,
            failed_json("11", ",\"to\":10"),
        ),
        (
            "failed, a start below zero",
            &failed,
            failed_json("-11", TO),
        ),
        (
            "failed, a day's form",
            &failed,
            good.replace(TODAY, "2026-13-23"),
        ),
        (
            "failed, a chat's form",
            &failed,
            good.replace(CH1, &CH1.to_uppercase()),
        ),
        ("failed, under another key", &skipped, good.clone()),
        ("skipped, no `to`", &skipped, skipped_json("11", "")),
        (
            "skipped, an end before its start",
            &skipped,
            skipped_json("11", ",\"to\":10"),
        ),
        (
            "skipped, with a day",
            &skipped,
            skipped_json("11", ",\"to\":20,\"day\":\"2026-12-23\""),
        ),
        ("a source, no `task`", &said, no_task_json("")),
        (
            "a source, a task's form",
            &said,
            no_task_json(",\"task\":\"none\""),
        ),
        (
            "not working, no `task`",
            &there,
            not_working_json(&by_k3(), ""),
        ),
        (
            "not working, a null task",
            &there,
            not_working_json(&by_k3(), ",\"task\":null"),
        ),
        (
            "not working, no `node`",
            &there,
            not_working_json("", &in_tk1()),
        ),
        ("no node", &blamed, cause_json("model", "")),
        ("an unknown cause", &blamed, cause_json("luck", NO_NODE)),
        (
            "the model and a memory",
            &blamed,
            cause_json("model", &by_k3()),
        ),
        (
            "a node's form",
            &blamed,
            cause_json("memory", ",\"node\":\"K3M9Q2XA\""),
        ),
    ];
    for (what, key, json) in rows {
        assert_damaged_line(what, &with_second(&as_line(key, "svapna", &json)), 2);
    }
    for (key, json) in [
        (&failed, good),
        (&failed, failed_json("11", NO_END)),
        (&skipped, skipped_json("11", NO_END)),
        (&blamed, cause_json("memory", &by_k3())),
        (&blamed, cause_json("memory", NO_NODE)),
        (&there, not_working_json(&by_k3(), &in_tk1())),
        (&said, no_task_json(",\"task\":null")),
    ] {
        let home = Home::bare("d4-good-line");
        home.write("ledger.jsonl", with_second(&as_line(key, "svapna", &json)));
        home.open_no_git().read().expect(key);
    }
}
