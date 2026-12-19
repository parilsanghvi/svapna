//! The config-edit facts read back from `tasks.jsonl` (W3, O4 E): T-O3-83.

use serde_json::{Map, Value, json};
use svapna_agent::gate::ConfigFacts;
use svapna_protocol::ProjectConfigState::{self, ChangedOutside, Ok as Fine, Unreadable};

fn records(list: &[Value]) -> Vec<Map<String, Value>> {
    list.iter()
        .map(|r| {
            let mut r = r.as_object().expect("a record").clone();
            r.entry("taskId").or_insert_with(|| json!("t"));
            r
        })
        .collect()
}

fn told(list: &[Value], hash: Option<&str>, state: ProjectConfigState) -> (bool, bool, bool) {
    let e = ConfigFacts::of(&records(list), "t").edits(hash, state);
    (e.in_app, e.agent_write, e.outside)
}

/// A name, the task's records, the config's hash and state now, and what the guard is told: in the app, by the agent, outside.
type Row = (
    &'static str,
    Vec<Value>,
    Option<&'static str>,
    ProjectConfigState,
    (bool, bool, bool),
);

/// T-O3-83 (W3, Z8, Z10, O4 E1 to E5; Fable, 19 Dec): which edits the guard is told of, over the records a task can hold.
#[test]
fn t83_the_facts() {
    let start = json!({ "requestSeq": 1, "configHash": "a", "configState": "ok" });
    let old = json!({ "requestSeq": 1 });
    let held = json!({ "requestSeq": 1, "configHash": "a", "configState": "changedOutside" });
    let none = json!({ "requestSeq": 1, "configHash": null, "configState": "ok" });
    let base = |h: &str| json!({ "type": "configBaseline", "configHash": h, "configState": "ok" });
    let set = |h: &str, gate: bool| json!({ "type": "configEdited", "edit": "inApp", "hash": h, "gateChange": gate });
    let outside = json!({ "type": "configEdited", "edit": "outside", "hash": "b" });
    let agent = json!({ "type": "configEdited", "edit": "agentWrite" });
    let other =
        json!({ "type": "configEdited", "edit": "outside", "hash": "b", "taskId": "other" });
    let no = (false, false, false);
    let (in_app, agents, out) = (
        (true, false, false),
        (false, true, false),
        (false, false, true),
    );
    let rows: Vec<Row> = vec![
        ("nothing", vec![start.clone()], Some("a"), Fine, no),
        ("no config at all", vec![none.clone()], None, Fine, no),
        (
            "a config appears",
            vec![none],
            Some("b"),
            ChangedOutside,
            out,
        ),
        ("changed, missed", vec![start.clone()], Some("b"), Fine, out),
        ("deleted", vec![start.clone()], None, ChangedOutside, out),
        (
            "unreadable",
            vec![start.clone()],
            Some("a"),
            Unreadable,
            out,
        ),
        (
            "an older hold",
            vec![held.clone()],
            Some("a"),
            ChangedOutside,
            no,
        ),
        ("accepted", vec![held.clone()], Some("a"), Fine, no),
        (
            "a hold changed again",
            vec![held],
            Some("b"),
            ChangedOutside,
            out,
        ),
        (
            "a set of the gate's",
            vec![start.clone(), set("b", true)],
            Some("b"),
            Fine,
            in_app,
        ),
        (
            "another set",
            vec![start.clone(), set("b", false)],
            Some("b"),
            Fine,
            no,
        ),
        (
            "both, in either order",
            vec![start.clone(), set("b", true), set("c", false)],
            Some("c"),
            Fine,
            in_app,
        ),
        (
            "changed after a set",
            vec![start.clone(), set("b", false)],
            Some("a"),
            ChangedOutside,
            out,
        ),
        (
            "outside, accepted",
            vec![start.clone(), outside],
            Some("b"),
            Fine,
            out,
        ),
        (
            "the agent",
            vec![start.clone(), agent],
            Some("a"),
            Fine,
            agents,
        ),
        (
            "another task's",
            vec![start.clone(), other],
            Some("a"),
            Fine,
            no,
        ),
        (
            "a first read",
            vec![old.clone(), base("a")],
            Some("a"),
            Fine,
            no,
        ),
        (
            "changed since",
            vec![old.clone(), base("a")],
            Some("b"),
            Fine,
            out,
        ),
        (
            "a second baseline",
            vec![old.clone(), base("a"), base("b")],
            Some("b"),
            Fine,
            out,
        ),
        (
            "a baseline after a start hash",
            vec![start, base("b")],
            Some("a"),
            Fine,
            no,
        ),
        ("no baseline yet", vec![old], Some("a"), Fine, no),
    ];
    for (row, list, hash, state, want) in rows {
        assert_eq!(told(&list, hash, state), want, "{row}");
    }
}
