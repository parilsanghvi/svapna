//! The records' pure parts: the book of a task's calls, the section's limits and order, and the counts over recent tasks (RC2, RC6, IF3, IF4): T-M3-39, 85 to 87 and 90 to 93.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use svapna_agent::ChatHistory;
use svapna_agent::memory::{
    COUNT_WINDOW, FinishedMemory, MemoryBook, StartMemory, UseCounts, holds_memory, use_counts,
};
use svapna_agent::records::stored_only_fields;
use svapna_memory::Scope;
use svapna_store::ProjectId;

use crate::fix::*;
use crate::nodes::{PA, PB};

fn map(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        other => panic!("not a record: {other}"),
    }
}

fn started(task: &str) -> Value {
    json!({ "type": "taskState", "taskId": task, "state": "running" })
}

fn called(name: &str) -> Value {
    json!({ "type": "toolCall", "callId": "c", "name": name, "args": {} })
}

/// A stored `memory_open` result.
fn opened(id: &str, listed: &[&str], at: &str) -> Value {
    json!({
        "type": "toolResult", "callId": "c", "name": "memory_open", "outcome": "ok", "display": "d",
        "memory": { "opened": id, "listed": listed, "model": "m" }, "at": at,
    })
}

/// A stored `memory_applied` result.
fn applied(ids: &[&str], refused: &[(&str, &str)], note: Option<&str>, at: &str) -> Value {
    let applied: Vec<Value> = ids
        .iter()
        .map(|id| json!({ "id": id, "scope": "project", "inRoot": false, "opened": true }))
        .collect();
    let refused: Vec<Value> = refused
        .iter()
        .map(|(id, reason)| json!({ "id": id, "reason": reason }))
        .collect();
    let mut memory = json!({ "applied": applied, "refused": refused, "model": "m" });
    if let Some(note) = note {
        memory["note"] = json!(note);
    }
    json!({
        "type": "toolResult", "callId": "c", "name": "memory_applied", "outcome": "ok", "display": "d",
        "memory": memory, "at": at,
    })
}

fn book(records: &[Value]) -> MemoryBook {
    let mut book = MemoryBook::default();
    for record in records {
        book.apply(&map(record.clone()));
    }
    book
}

fn start(offered: bool) -> StartMemory {
    let commit = "ab".repeat(32);
    serde_json::from_value(json!({
        "state": "ok", "commit": commit, "shown": { "user": [U1], "project": [A1] },
        "cut": false, "offered": offered,
    }))
    .expect("a start record")
}

/// The section of task `t` after these results.
fn section(results: &[Value]) -> Value {
    let records = [&[started("t")][..], results].concat();
    let section = FinishedMemory::of(Some(&start(true)), &book(&records), "t");
    serde_json::to_value(section.expect("a section")).expect("json")
}

fn names_in(section: &Value, list: &str) -> Vec<String> {
    let items = section[list].as_array().expect("a list").iter();
    items
        .map(|item| item["id"].as_str().expect("an id").to_owned())
        .collect()
}

/// T-M3-39, 38 (TD1): the chat's stored records say whether an earlier task with the tools called one, whatever a request's history holds of it.
#[test]
fn t39_the_stored_records_decide() {
    let task = |id: &str, memory: Option<Value>| {
        let mut record = json!({ "taskId": id, "requestSeq": 1 });
        if let Some(memory) = memory {
            record["memory"] = memory;
        }
        map(record)
    };
    let with = |offered: bool| Some(serde_json::to_value(start(offered)).expect("json"));
    let unsaid = with(true).map(|mut memory| {
        memory.as_object_mut().expect("a field").remove("offered");
        memory
    });
    let records = [
        json!({ "type": "userMessage", "seq": 1, "spans": [{ "text": "go", "origin": "typed" }] }),
        started("a"),
        called("memory_open"),
        json!({ "type": "userMessage", "seq": 4, "spans": [{ "text": "on", "origin": "typed" }] }),
        started("b"),
        called("list"),
    ];
    for (what, first, want) in [
        ("with the tools", with(true), true),
        ("without them", with(false), false),
        ("a record that doesn't say", unsaid, false),
        ("a record with no memory", None, false),
    ] {
        let tasks = [task("a", first), task("b", with(true))];
        let history = ChatHistory::from_records(&records.clone().map(map));
        assert_eq!(history.memory().called_when_offered(&tasks), want, "{what}");
    }
    let only_b = [task("b", with(true))];
    assert!(!book(&records).called_when_offered(&only_b));
    for name in ["memory_open", "memory_applied"] {
        let records = [started("a"), called(name)];
        assert!(book(&records).called_when_offered(&[task("a", with(true))]));
    }
}

/// T-M3-90, 101 (IF4, RC4, TD7): the book is of the latest task alone, and passes over results that opened or recorded nothing.
#[test]
fn t90_what_the_book_holds() {
    let mut not_run = opened(A2, &[], "1");
    not_run.as_object_mut().expect("a record").remove("memory");
    let mut out = opened(A2, &[], "2");
    out["memory"] = json!({ "listed": [], "refused": "unavailable", "model": "m" });
    let records = [
        started("old"),
        opened(A1, &[A2], "0"),
        started("new"),
        not_run.clone(),
        out.clone(),
        opened(A3, &[], "3"),
        applied(&[A3], &[], None, "4"),
        started("new"),
    ];
    let book = book(&records);
    assert!(book.used_in("old").is_none());
    let used = book.used_in("new").expect("the latest task");
    for (id, opened, declared) in [(A1, false, false), (A2, false, false), (A3, true, true)] {
        assert_eq!(used.has_opened(id), opened, "{id}");
        assert_eq!(used.has_declared(id), declared, "{id}");
    }
    assert_eq!(used.listed, Vec::new());
    for (record, holds) in [(not_run, false), (out, false), (opened(A2, &[], "1"), true)] {
        assert_eq!(holds_memory(&map(record)), holds);
    }
    assert!(!holds_memory(&map(applied(&[A3], &[], None, "4"))));
}

/// T-M3-86 (RC2, RC3): first is by the order of the records, though the clock went back; each list has an id once, `by` its opens in order.
#[test]
fn t86_order() {
    let section = section(&[
        opened(A3, &[A4, A1], "2026-12-19T10:00:09Z"),
        opened(A1, &[A2, A4], "2026-12-19T10:00:05Z"),
        opened(A3, &[A4, A1], "2026-12-19T10:00:01Z"),
        applied(
            &[A3],
            &[(A4, "notOpened")],
            Some("n"),
            "2026-12-19T10:00:04Z",
        ),
        applied(&[A1], &[(A4, "notOpened")], None, "2026-12-19T10:00:02Z"),
    ]);
    assert_eq!(
        section["opened"],
        json!([
            { "id": A3, "at": "2026-12-19T10:00:09Z" },
            { "id": A1, "at": "2026-12-19T10:00:05Z" },
        ])
    );
    assert_eq!(
        section["listed"],
        json!([
            { "id": A4, "by": [A3, A1] },
            { "id": A1, "by": [A3] },
            { "id": A2, "by": [A1] },
        ])
    );
    assert_eq!(names_in(&section, "declared"), [A3, A1]);
    assert_eq!(section["declared"][0]["note"], "n");
    assert!(section["declared"][1].get("note").is_none());
    assert_eq!(section["refused"].as_array().map(Vec::len), Some(1));
    assert_eq!(section["refused"][0]["at"], "2026-12-19T10:00:04Z");
    let mut keys: Vec<&String> = section.as_object().expect("fields").keys().collect();
    keys.sort();
    let want = [
        "commit", "cut", "declared", "listed", "offered", "opened", "refused", "shown", "state",
    ];
    assert_eq!(keys, want);
    assert!(FinishedMemory::of(None, &MemoryBook::default(), "t").is_none());
}

/// T-M3-87 (RC2): the first 200 refusals are kept, one per id and reason, and `memory_open`'s never are.
#[test]
fn t87_two_hundred_refusals() {
    let ids: Vec<String> = (0..201).map(|n| crate::build::nth('n', n)).collect();
    for count in [200, 201] {
        let results: Vec<Value> = ids[..count]
            .chunks(50)
            .map(|ids| {
                let refused: Vec<(&str, &str)> =
                    ids.iter().map(|id| (id.as_str(), "unknown")).collect();
                applied(&[], &refused, None, "1")
            })
            .collect();
        assert_eq!(
            names_in(&section(&results), "refused"),
            ids[..200],
            "{count}"
        );
    }
    let mut open = opened(A2, &[], "1");
    open["memory"] = json!({ "listed": [], "refused": "unknown", "model": "m" });
    let section = section(&[
        open,
        applied(&[], &[(A1, "notOpened")], None, "1"),
        applied(&[], &[(A1, "unavailable")], None, "2"),
        applied(&[], &[(A1, "notOpened")], None, "3"),
    ]);
    let kept: Vec<(&str, &str)> = section["refused"]
        .as_array()
        .expect("refused")
        .iter()
        .map(|r| {
            (
                r["reason"].as_str().expect("why"),
                r["at"].as_str().expect("when"),
            )
        })
        .collect();
    assert_eq!(kept, [("notOpened", "1"), ("unavailable", "2")]);
}

/// A `finished` record at this minute whose task opened these.
fn closed(task: &str, minute: usize, results: &[Value]) -> Map<String, Value> {
    map(json!({
        "type": "finished", "taskId": task, "closedAs": "done",
        "at": format!("2026-12-19T{:02}:{:02}:00Z", minute / 60, minute % 60),
        "memory": section(results),
    }))
}

type Records = Vec<(Option<ProjectId>, Map<String, Value>)>;

fn counted(records: &Records, scope: &Scope) -> BTreeMap<String, UseCounts> {
    use_counts(
        records.iter().map(|(project, r)| (project.as_ref(), r)),
        scope,
    )
}

fn project(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project id")
}

fn opens_of(records: &Records, scope: &Scope, id: &str) -> u32 {
    counted(records, scope).get(id).map_or(0, |c| c.opened)
}

/// T-M3-91 (RC6, Q16): the fifty newest finished tasks with a section, by time and then by task id, whatever order they are read in.
#[test]
fn t91_the_last_fifty() {
    assert_eq!(COUNT_WINDOW, 50);
    let pa = Scope::Project(project(PA));
    let many = |count: usize| -> Records {
        (0..count)
            .map(|n| {
                let id = if n == 0 { A1 } else { A2 };
                let task = format!("t{:03}", 999 - n);
                (
                    Some(project(PA)),
                    closed(&task, n + 1, &[opened(id, &[], "1")]),
                )
            })
            .collect()
    };
    for (count, oldest, others) in [(49, 1, 48), (50, 1, 49), (51, 0, 50)] {
        let mut records = many(count);
        for _ in 0..2 {
            assert_eq!(opens_of(&records, &pa, A1), oldest, "{count}");
            assert_eq!(opens_of(&records, &pa, A2), others, "{count}");
            records.reverse();
        }
    }
    let mut tied = many(51);
    tied[0].1["taskId"] = json!("t999");
    tied[1].1["at"] = tied[0].1["at"].clone();
    tied[1].1["taskId"] = json!("t998");
    assert_eq!(opens_of(&tied, &pa, A1), 1, "the higher id is in");
    assert_eq!(opens_of(&tied, &pa, A2), 49);

    let mut between = many(50);
    for n in 0..20 {
        let mut record = closed(&format!("x{n}"), 700 + n, &[]);
        record.remove("memory");
        between.push((Some(project(PA)), record));
    }
    assert_eq!(opens_of(&between, &pa, A1), 1, "no section, no place");
    for state in ["unavailable", "notReady"] {
        let mut record = closed("x", 900, &[]);
        record["memory"]["state"] = json!(state);
        let mut records = many(50);
        records.push((Some(project(PA)), record));
        assert_eq!(opens_of(&records, &pa, A1), 0, "{state} takes a place");
    }
}

/// T-M3-92 (RC6, A13): a project's memories are counted over its own tasks and the user's over everyone's; tasks are counted, not calls, done or abandoned alike.
#[test]
fn t92_whose_tasks_and_what() {
    let pa = Scope::Project(project(PA));
    let one = || closed("a", 1, &[opened(U3, &[], "1"), opened(A2, &[], "2")]);
    let mut records: Records = vec![(Some(project(PA)), one())];
    for n in 0..50 {
        let other = (n % 2 == 0).then(|| project(PB));
        records.push((other, closed(&format!("b{n}"), 10 + n, &[])));
    }
    assert_eq!(opens_of(&records, &pa, A2), 1, "others take no place");
    assert_eq!(opens_of(&records, &Scope::User, U3), 0, "fifty newer ones");
    records.pop();
    assert_eq!(opens_of(&records, &Scope::User, U3), 1);
    assert_eq!(counted(&records, &Scope::User)[U1].shown, 50);
    assert_eq!(counted(&records, &pa)[U1].shown, 1);

    let five = opened(A3, &[A4], "1");
    let busy = [
        five.clone(),
        five.clone(),
        five.clone(),
        opened(A2, &[A4], "2"),
        opened(A1, &[A4], "3"),
        five,
        applied(&[A3], &[(A4, "notOpened")], None, "4"),
    ];
    let mut both = closed("t", 5, &busy);
    both["memory"]["shown"] = json!({ "user": [A1], "project": [A1] });
    let mut abandoned = closed("u", 6, &busy);
    abandoned["closedAs"] = json!("abandoned");
    let mut records: Records = vec![(Some(project(PA)), both), (Some(project(PA)), abandoned)];
    let mut discarded = closed("v", 7, &busy);
    discarded["type"] = json!("discarded");
    let mut open = closed("w", 8, &busy);
    open.remove("type");
    records.push((Some(project(PA)), discarded));
    records.push((Some(project(PA)), open));
    let counts = counted(&records, &pa);
    let of = |shown, listed, opened, declared| UseCounts {
        shown,
        listed,
        opened,
        declared,
    };
    assert_eq!(counts[A1], of(2, 0, 2, 0));
    assert_eq!(counts[A2], of(0, 0, 2, 0));
    assert_eq!(counts[A3], of(0, 0, 2, 2));
    assert_eq!(counts[A4], of(0, 2, 0, 0));
    assert!(counted(&Records::new(), &pa).is_empty());
}

/// T-M3-93 (RC7, N6, N9, R16): the records alone say which commit, which model declared what, what was listed and never opened, and what the section showed apart from what was opened.
#[test]
fn t93_read_back() {
    let results = [
        opened(A1, &[A2, A3], "1"),
        opened(A3, &[], "2"),
        applied(&[A3], &[], None, "3"),
    ];
    let record = closed("t", 1, &results);
    let read = FinishedMemory::in_record(&record).expect("the section");
    assert_eq!(serde_json::to_value(&read).expect("json"), record["memory"]);
    assert_eq!(read.start, start(true));
    assert!(read.start.commit.is_some());
    let missed = read
        .used
        .listed
        .iter()
        .filter(|l| !read.used.has_opened(&l.id));
    let missed: Vec<&str> = missed.map(|l| l.id.as_str()).collect();
    assert_eq!(missed, [A2]);
    assert_eq!(read.used.declared[0].model, "m");
    assert!(read.start.shown.has(A1) && !read.start.shown.has(A3));
    let mut other = record.clone();
    other["type"] = json!("discarded");
    assert!(FinishedMemory::in_record(&other).is_none());
    other.remove("memory");
    other["type"] = json!("finished");
    assert!(FinishedMemory::in_record(&other).is_none());
}

/// T-M3-96, 95 (DV2, RC1): a stored title is checked again for the event, the first one stays, a record without one still names its memory, and the section keeps none.
#[test]
fn t96_a_stored_title() {
    let titled = |id: &str, title: &str, at: &str| {
        let mut record = applied(&[id], &[], Some("n"), at);
        record["memory"]["applied"][0]["title"] = json!(title);
        record
    };
    let results = [
        titled(A3, "a < b & c", "1"),
        titled(A1, "turned\u{202E}round", "2"),
        titled(A2, "two\nlines", "3"),
        applied(&[A4], &[(U1, "unknown")], None, "4"),
        titled(A3, "Later", "5"),
    ];
    let records = [&[started("t")][..], &results[..]].concat();
    let section = FinishedMemory::of(Some(&start(true)), &book(&records), "t");
    let section = section.expect("a section");
    let (names, more) = section.named();
    let want = json!([
        { "id": A3, "scope": "project", "title": "a < b & c" },
        { "id": A1, "scope": "project" },
        { "id": A2, "scope": "project" },
        { "id": A4, "scope": "project" },
    ]);
    assert_eq!(serde_json::to_value(&names).expect("json"), want);
    assert_eq!(more, 0);
    let kept = serde_json::to_string(&section).expect("json");
    assert!(!kept.contains("title"), "{kept}");
}

/// T-M3-85 (RC1, S): a memory result's own fields are among those no event has, and the wire's version is as it was.
#[test]
fn t85_stored_only() {
    let fields = stored_only_fields("toolResult");
    assert!(fields.contains(&"memory") && fields.contains(&"at"));
    assert!(stored_only_fields("taskFinished").contains(&"taskRecord"));
}
