//! The `finish_task` declaration and the others beside it (3a, OQ7, O6 P9): T-O0P-08 to 10.

use serde_json::{Value, json};
use svapna_agent::tools::declarations;

use crate::texts::{DESCRIPTION, review_property};

/// Every declaration but `finish_task`'s as it was before O0-P, one JSON line each, recorded from that code.
const BEFORE: &str = include_str!("../fixtures/o0p/declarations-before.jsonl");

/// Every key anywhere in `v`.
fn keys(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, v) in m {
                out.push(k.clone());
                keys(v, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|v| keys(v, out)),
        _ => {}
    }
}

/// T-O0P-08, 09 (3a, OQ7, H4): the description, given once, and the whole parameters schema, with `review` a plain nested object.
#[test]
fn t08_t09_finish_task() {
    let all = declarations();
    let d = all.iter().find(|d| d.name == "finish_task").expect("it");
    assert_eq!(d.description, DESCRIPTION);
    assert_eq!(DESCRIPTION.len(), 598);
    assert_eq!(
        d.parameters,
        json!({
            "type": "object",
            "properties": {
                "summary": {
                    "type": "string",
                    "minLength": 1,
                    "maxLength": 2000,
                    "description": "A short account of what you did, for the user and the commit message: the first line is the commit's title. Never the only place an answer appears."
                },
                "review": review_property()
            },
            "required": ["summary"],
            "additionalProperties": false
        })
    );
    assert_eq!(
        d.parameters["properties"]["review"]["properties"]["level"]["enum"],
        json!(["approve", "inspect"])
    );
    let mut found = Vec::new();
    keys(&d.parameters, &mut found);
    for key in ["$ref", "$defs", "anyOf", "oneOf", "const", "title"] {
        assert!(!found.iter().any(|k| k == key), "{key}");
    }
    assert!(!d.parameters.to_string().contains("null"));
}

/// T-O0P-10 (OQ7): the same tools in the same order, with b7 PL1's `propose_plan` after them, and every other declaration byte for byte as before.
#[test]
fn t10_the_others_unchanged() {
    let all = declarations();
    let names: Vec<&str> = all.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "read_file",
            "list",
            "search",
            "edit_file",
            "write_file",
            "run_shell",
            "finish_task",
            "propose_plan"
        ]
    );
    let now: Vec<String> = all
        .iter()
        .filter(|d| !["finish_task", "propose_plan"].contains(&d.name.as_str()))
        .map(|d| json!([d.name, d.description, d.parameters]).to_string())
        .collect();
    let before: Vec<&str> = BEFORE.lines().collect();
    assert_eq!(now, before);
}
