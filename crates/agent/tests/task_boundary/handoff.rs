//! The handoff note's text and record (CH1, H3): T-CB-19 [U].

use serde_json::{Value, json};
use svapna_agent::history::{HANDOFF_PATHS, handoff_note};
use svapna_agent::task;

use crate::support::handoff;

fn files(rows: &[(&str, &str)]) -> Value {
    json!(
        rows.iter()
            .map(|(p, s)| json!({ "path": p, "status": s }))
            .collect::<Vec<_>>()
    )
}

/// The note a task with these `files` gets, as stored.
fn note(files: &Value) -> Value {
    serde_json::to_value(task::handoff_note("t1", files)).expect("event")
}

/// T-CB-19 a (CB-A4): the 7 Dec task 1 record's 14 paths, in record order.
#[test]
fn t19a_seven_dec_paths() {
    let paths = [
        ".gitignore",
        "README.md",
        "openapi.json",
        "package.json",
        "scripts/generate-schema.js",
        "src/calculator.js",
        "src/docs-html.js",
        "src/errors.js",
        "src/index.js",
        "src/openapi.js",
        "src/parser.js",
        "src/rational.js",
        "src/server.js",
        "test/calculator.test.js",
    ];
    let rows: Vec<(&str, &str)> = paths.iter().map(|p| (*p, "added")).collect();
    let n = note(&files(&rows));
    assert_eq!(
        n["text"],
        json!(handoff(
            "\".gitignore\", \"README.md\", \"openapi.json\", \"package.json\", \"scripts/generate-schema.js\", \"src/calculator.js\", \"src/docs-html.js\", \"src/errors.js\", \"src/index.js\", \"src/openapi.js\", \"src/parser.js\", \"src/rational.js\", \"src/server.js\", \"test/calculator.test.js\""
        ))
    );
    assert_eq!(n["type"], "harnessNote");
    assert_eq!(n["kind"], "handoff");
    assert_eq!(n["taskId"], "t1");
    assert!(n.get("author").is_none() && n.get("spans").is_none(), "{n}");
    assert!(!n["text"].as_str().unwrap_or_default().contains('\r'));
}

/// T-CB-19 b, c: a deleted path is marked; no changes reads `none`.
#[test]
fn t19bc_deleted_and_none() {
    let b = files(&[
        ("src/a.txt", "modified"),
        ("src/old.txt", "deleted"),
        ("src/new.txt", "added"),
    ]);
    assert_eq!(
        note(&b)["text"],
        json!(handoff(
            "\"src/a.txt\", \"src/old.txt\" (deleted), \"src/new.txt\""
        ))
    );
    assert_eq!(note(&json!([]))["text"], json!(handoff("none")));
    assert!(
        handoff_note(Vec::<(&str, bool)>::new()).contains("Files it changed: none."),
        "c"
    );
}

/// T-CB-19 d (H3): 50 paths are all listed; after 50, `, and N more`.
#[test]
fn t19d_fifty_and_more() {
    assert_eq!(HANDOFF_PATHS, 50);
    let names: Vec<String> = (1..=120).map(|i| format!("p{i}")).collect();
    let quoted = |n: usize| {
        names[..n]
            .iter()
            .map(|p| format!("\"{p}\""))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let text = |n: usize| handoff_note(names[..n].iter().map(|p| (p.as_str(), false)));
    assert_eq!(text(50), handoff(&quoted(50)));
    assert_eq!(text(51), handoff(&format!("{}, and 1 more", quoted(50))));
    assert_eq!(text(120), handoff(&format!("{}, and 70 more", quoted(50))));
}

/// T-CB-19 e (H3): each path JSON-quoted as `serde_json` writes it, non-ASCII kept as raw UTF-8.
#[test]
fn t19e_quoting() {
    let text = handoff_note([
        ("dir with space/a b.txt", false),
        ("q\"uote.txt", false),
        ("back\\slash.txt", false),
        ("ünï.txt", false),
        ("日本.txt", true),
    ]);
    assert_eq!(
        text,
        handoff(
            "\"dir with space/a b.txt\", \"q\\\"uote.txt\", \"back\\\\slash.txt\", \"ünï.txt\", \"日本.txt\" (deleted)"
        )
    );
}

/// T-CB-25 [S] (CH5, H5): `handoff` on the wire and in both generated TypeScript copies; protocol 8.
#[test]
fn t25_wire_name_and_protocol() {
    assert_eq!(
        svapna_protocol::PROTOCOL_VERSION,
        21,
        "H5: 7 on c9b01d4, plus one; A3 PR3 raised it to 9, O1 P7 to 10, M4 WT5 to 11, UI-2 to 12, issue 302 to 13, AO3 to 14, issue 304 to 15, V2.5 D3 to 16, the catch-up to 17, V2.5 D9 and D6 to 18, V2.5 D5 to 19, V2.5 D10a to 20, D10b to 21"
    );
    assert_eq!(
        serde_json::to_value(svapna_protocol::HarnessNoteKind::Handoff).expect("kind"),
        json!("handoff")
    );
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    for rel in [
        "crates/protocol/bindings/HarnessNoteKind.ts",
        "app/src/generated/HarnessNoteKind.ts",
    ] {
        let text = std::fs::read_to_string(root.join(rel)).expect("bindings");
        assert!(text.contains("\"handoff\""), "{rel}");
    }
}
