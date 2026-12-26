//! The four events in their exact form, and nothing that is malformed (T-D8-01, 10).

use serde_json::{Value, json};
use svapna_dream::{By, Change, DreamError, Night, Reason, Trigger};

use crate::lab::{Home, T0, TK1, TK2};
use crate::nodes::PA;

const R0: &str = "019b0000-0000-7000-8000-0000000000a0";

/// The lines of "Shapes used", by key.
pub fn shapes() -> [(String, String); 4] {
    [
        (
            format!("seen:{TK1}"),
            format!(
                r#"{{"kind":"seen","project":"{PA}","task":"{TK1}","started":"2026-12-14T08:40:00Z","ended":"2026-12-14"}}"#
            ),
        ),
        (format!("taskMemory:{TK1}"), task_memory(R0)),
        (format!("dreamed:{R0}"), DREAMED.replace("<PA>", PA)),
        (
            format!("userChanged:{}", "ab".repeat(32)),
            format!(r#"{{"kind":"userChanged","time":"2026-12-14T08:40:00Z","scopes":["{PA}"]}}"#),
        ),
    ]
}

pub fn task_memory(run: &str) -> String {
    format!(
        r#"{{"kind":"taskMemory","project":"{PA}","task":"{TK1}","started":"2026-12-14T08:40:00Z","gate":true,"unread":false,"dream":"{run}","shown":["rtpf0001","cnvx0001"],"opened":["cnvx0001","tests001"],"declared":["tests001"],"modelCalls":14,"model":"6a5ec930","prompt":6,"thinking":"high"}}"#
    )
}

/// The `dreamed` event of FULLNIGHT.
pub const DREAMED: &str = r#"{"kind":"dreamed","model":"6a5ec930","logic":1,"scopes":{"<PA>":{"promoted":["pnpm0001"],"benched":["cmmt0001","psh00001"],"hidden":["ptrz0001"],"moved":["kdgt0001","rtpf0001"],"deleted":["fade0001"]}}}"#;

fn change(key: &str, event: &Value) -> Result<Change, serde_json::Error> {
    let key = key.to_owned();
    serde_json::from_value(event.clone()).map(|event| Change::Event { key, event })
}

/// A line of the ledger; a `dreamed` line is its own run's.
fn line(key: &str, event: &str) -> String {
    let by = if event.contains("\"kind\":\"dreamed\"") {
        R0
    } else {
        "user"
    };
    line_by(by, key, event)
}

fn line_by(by: &str, key: &str, event: &str) -> String {
    format!("{{\"v\":1,\"key\":\"{key}\",\"at\":\"{T0}\",\"by\":\"{by}\",\"event\":{event}}}\n")
}

fn parsed(key: &str, event: &str) -> Change {
    let event = serde_json::from_str(event).expect("json");
    change(key, &event).expect("an event")
}

/// What a run writes that commits only this.
fn night_of(changes: Vec<Change>) -> Night {
    Night {
        changes,
        memory: None,
        note: None,
    }
}

#[test]
fn t01_each_event_byte_for_byte() {
    let home = Home::new("shapes");
    let w = home.open();
    let run = w.begin(Trigger::Schedule).expect("begin");
    let id = run.id().to_string();
    let nothing = r#"{"kind":"taskMemory","project":"<PA>","task":"<TK2>","started":"2026-12-14T08:40:00Z","gate":false,"unread":false,"dream":null,"shown":[],"opened":[],"declared":[],"modelCalls":null,"model":"9eb90f39","prompt":7,"thinking":null}"#;
    let nothing = nothing.replace("<PA>", PA).replace("<TK2>", TK2);
    let mut all = shapes().to_vec();
    all[2].0 = format!("dreamed:{id}");
    all.push((format!("taskMemory:{TK2}"), nothing));
    let changes = all.iter().map(|(key, event)| parsed(key, event));
    let night = night_of(changes.collect());
    run.commit(w.at(), |_| Ok(night)).expect("good events");
    let wanted: String = all
        .iter()
        .map(|(key, event)| line_by(&id, key, event))
        .collect();
    assert_eq!(home.text("ledger.jsonl"), wanted);
    drop((run, w));
    home.open().read().expect("read again after a restart");
}

/// T-D8-06 m: a night that only added evidence has its line, with no scope.
#[test]
fn t01_a_dream_with_no_list() {
    let home = Home::bare("no-list");
    let event = r#"{"kind":"dreamed","model":"6a5ec930","logic":1,"scopes":{}}"#;
    home.write("ledger.jsonl", line(&format!("dreamed:{R0}"), event));
    home.open_no_git().read().expect("a good line");
}

/// Every bad event of T-D8-10: what is wrong, its key, and the event.
fn bad() -> Vec<(&'static str, String, Value)> {
    let good = shapes().map(|(key, event)| {
        let event: Value = serde_json::from_str(&event).expect("json");
        (key, event)
    });
    let with = |n: usize, field: &str, value: Value| {
        let (key, mut event) = good[n].clone();
        event[field] = value;
        (key, event)
    };
    let without = |n: usize, field: &str| {
        let (key, mut event) = good[n].clone();
        event
            .as_object_mut()
            .expect("an object")
            .remove(field)
            .expect("the field");
        (key, event)
    };
    let (seen, task, dream, user) = (0, 1, 2, 3);
    let mut all = vec![
        ("calls below 0", with(task, "modelCalls", json!(-1))),
        ("half a call", with(task, "modelCalls", json!(1.5))),
        ("calls as text", with(task, "modelCalls", json!("14"))),
        ("no calls field", without(task, "modelCalls")),
        ("a dream called none", with(task, "dream", json!("none"))),
        ("no dream field", without(task, "dream")),
        (
            "a start without a zone",
            with(task, "started", json!("2026-12-14T08:40:00")),
        ),
        ("no gate", without(task, "gate")),
        ("a title", with(task, "title", json!("DREAM-TEXT"))),
        (
            "a memory that is no id",
            with(task, "shown", json!(["Use pnpm"])),
        ),
        (
            "an opened one that is no id",
            with(task, "opened", json!(["a b"])),
        ),
        ("a prompt as text", with(task, "prompt", json!("6"))),
        (
            "a level with a space",
            with(task, "thinking", json!("very high")),
        ),
        (
            "a level of 33 characters",
            with(task, "thinking", json!("h".repeat(33))),
        ),
        ("no thinking field", without(task, "thinking")),
        ("logic as text", with(dream, "logic", json!("1"))),
        ("a dream's title", with(dream, "title", json!("DREAM-TEXT"))),
        (
            "an unknown list",
            with(dream, "scopes", json!({ PA: { "loved": ["pnpm0001"] } })),
        ),
        (
            "a scope that is none",
            with(
                dream,
                "scopes",
                json!({ "svapna": { "promoted": ["pnpm0001"] } }),
            ),
        ),
        ("no scope", with(user, "scopes", json!([]))),
        (
            "a changed scope that is none",
            with(user, "scopes", json!(["svapna"])),
        ),
        (
            "a time without a zone",
            with(user, "time", json!("2026-12-14T08:40:00")),
        ),
        ("no start", without(seen, "started")),
        (
            "a start that is no time",
            with(seen, "started", json!("yesterday")),
        ),
    ];
    for (n, name) in [(task, "a task's model"), (dream, "a dream's model")] {
        for model in ["6a5ec93", "6a5ec9300", "6A5EC930", "gemini-helium"] {
            all.push((name, with(n, "model", json!(model))));
        }
    }
    let mut other = |what, n: usize, key: String| all.push((what, (key, good[n].1.clone())));
    other("another task's key", task, format!("taskMemory:{TK2}"));
    other("another task's seen", seen, format!("seen:{TK2}"));
    other("a key that is no run", dream, "dreamed:tonight".to_owned());
    other(
        "another kind's key",
        dream,
        format!("userChanged:{}", "ab".repeat(32)),
    );
    let flat = |(what, (key, event))| (what, key, event);
    all.into_iter().map(flat).collect()
}

#[test]
fn t10_one_bad_event_refuses_the_whole_list() {
    let home = Home::new("bad-events");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let _ = w.read().expect("read");
    let before = home.snap();
    let is_refused =
        |got: &Result<(), DreamError>| matches!(got, Err(DreamError::InvalidChange { .. }));
    for (what, key, event) in bad() {
        // The run's own key, so that only the event is wrong.
        let key = key.replace(R0, run.id().as_str());
        // An event that has no such form can't be handed over at all.
        let Ok(bad) = change(&key, &event) else {
            continue;
        };
        let (good_key, good) = &shapes()[3];
        let list = vec![parsed(good_key, good), bad];
        let night = night_of(list.clone());
        let got = run.commit(w.at(), |_| Ok(night)).map(|_| ());
        assert!(is_refused(&got), "{what}: {got:?}");
        let got = w.change(By::User, |_| list);
        assert!(is_refused(&got), "{what}: {got:?}");
        assert_eq!(home.snap(), before, "{what}");
    }
}

/// The `dreamed` line of a run is its own: neither another run nor the user can write it.
#[test]
fn t10_a_key_over_another_run() {
    let home = Home::new("another-run");
    let w = home.open();
    let run = w.begin(Trigger::Now).expect("begin");
    let _ = w.read().expect("read");
    let before = home.snap();
    let (key, event) = &shapes()[2];
    let others = parsed(key, event);
    let night = night_of(vec![others]);
    let got = run.commit(w.at(), |_| Ok(night)).map(|_| ());
    assert!(
        matches!(got, Err(DreamError::InvalidChange { .. })),
        "{got:?}"
    );
    let own = parsed(&format!("dreamed:{}", run.id()), event);
    let got = w.change(By::User, |_| vec![own]);
    assert!(
        matches!(got, Err(DreamError::InvalidChange { .. })),
        "{got:?}"
    );
    assert_eq!(home.snap(), before);
}

#[test]
fn t10_the_same_in_the_file_is_damaged() {
    for (what, key, event) in bad() {
        let home = Home::bare("bad-lines");
        let (good_key, good) = &shapes()[3];
        let good = line(good_key, good);
        home.write(
            "ledger.jsonl",
            format!("{good}{}{good}", line(&key, &event.to_string())),
        );
        let w = home.open_no_git();
        let wanted = Reason::Damaged {
            path: home.file("ledger.jsonl"),
            line: Some(2),
        };
        match w.read().map(|_| ()) {
            Err(DreamError::Unavailable { reason }) => assert_eq!(reason, wanted, "{what}"),
            other => panic!("{what}: {other:?}"),
        }
        let report = svapna_dream::helping::Records::read(home.lab.home.clone(), &*home.fc);
        match report.map(|_| ()) {
            Err(DreamError::Unavailable { reason }) => assert_eq!(reason, wanted, "{what}"),
            other => panic!("the report, {what}: {other:?}"),
        }
    }
}

/// A `dreamed` line in the file that another run, or the user, has written.
#[test]
fn t10_anothers_dreamed_line_is_damaged() {
    let (key, event) = &shapes()[2];
    for by in ["user", "svapna", "019b0000-0000-7000-8000-0000000000a1"] {
        let home = Home::bare("anothers-line");
        home.write("ledger.jsonl", line_by(by, key, event));
        let wanted = Reason::Damaged {
            path: home.file("ledger.jsonl"),
            line: Some(1),
        };
        match home.open_no_git().read().map(|_| ()) {
            Err(DreamError::Unavailable { reason }) => assert_eq!(reason, wanted, "{by}"),
            other => panic!("{by}: {other:?}"),
        }
    }
}
