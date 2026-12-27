//! The memories a finished task names, on the wire (M3 DV1, DV4): T-M3-97, from m3-memory-wake-tests.md.

use std::path::Path;

use serde_json::{Value, json};
use svapna_protocol::{ChatEvent, PROTOCOL_VERSION, TaskMemory, TaskMemoryScope};

/// Reads `golden` as an event and writes it back the same.
#[track_caller]
fn same(golden: &Value) -> ChatEvent {
    let read: ChatEvent =
        serde_json::from_value(golden.clone()).unwrap_or_else(|e| panic!("{e}: {golden}"));
    assert_eq!(&serde_json::to_value(&read).expect("json"), golden);
    read
}

/// T-M3-97 (DV1): `taskFinished` with both fields, with the list alone, and without them.
#[test]
fn t97_task_finished() {
    let mut golden = json!({
        "type": "taskFinished", "taskId": "t1", "by": "agent", "closedAs": "done",
        "filesChanged": 0, "checks": "noneRan", "flags": [],
        "memories": [
            { "id": "0d4vh8tr", "scope": "project", "title": "a < b & c" },
            { "id": "7k2m9qxa", "scope": "user" },
        ],
        "memoriesMore": 1,
    });
    let ChatEvent::TaskFinished {
        memories,
        memories_more,
        ..
    } = same(&golden)
    else {
        panic!("a taskFinished");
    };
    let one = |id: &str, scope, title: Option<&str>| TaskMemory {
        id: id.to_owned(),
        scope,
        title: title.map(str::to_owned),
    };
    let want = vec![
        one("0d4vh8tr", TaskMemoryScope::Project, Some("a < b & c")),
        one("7k2m9qxa", TaskMemoryScope::User, None),
    ];
    assert_eq!((memories, memories_more), (Some(want), Some(1)));
    for key in ["memoriesMore", "memories"] {
        golden.as_object_mut().expect("an object").remove(key);
        same(&golden);
    }
    let ChatEvent::TaskFinished {
        memories: None,
        memories_more: None,
        ..
    } = same(&golden)
    else {
        panic!("neither field");
    };
    for bad in [
        json!({ "id": "0d4vh8tr" }),
        json!({ "scope": "user" }),
        json!({ "id": "0d4vh8tr", "scope": "other" }),
    ] {
        assert!(
            serde_json::from_value::<TaskMemory>(bad.clone()).is_err(),
            "{bad}"
        );
    }
}

/// T-M3-97 (DV4): M3 itself left the version alone, and the TypeScript has the fields as ones that can be absent.
#[test]
fn t97_the_version_and_the_types() {
    assert_eq!(
        PROTOCOL_VERSION, 21,
        "M4 WT5 raised it to 11, UI-2 to 12, issue 302 to 13, the task answer to 14, #304 to 15, V2.5 D3 to 16, the catch-up to 17, V2.5 D9 and D6 to 18, V2.5 D5 to 19, V2.5 D10a to 20, V2.5 D10b to 21"
    );
    let krate = Path::new(env!("CARGO_MANIFEST_DIR"));
    for folder in ["bindings", "../../app/src/generated"] {
        let read = |name: &str| {
            let file = krate.join(folder).join(format!("{name}.ts"));
            std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
        };
        let event = read("ChatEvent");
        assert!(event.contains("memories?: Array<TaskMemory>"), "{folder}");
        assert!(event.contains("memoriesMore?: number"), "{folder}");
        let item = read("TaskMemory");
        for field in ["id: string", "scope: TaskMemoryScope", "title?: string"] {
            assert!(item.contains(field), "{folder}: {field} in {item}");
        }
        assert!(read("TaskMemoryScope").contains(r#""user" | "project""#));
    }
}
