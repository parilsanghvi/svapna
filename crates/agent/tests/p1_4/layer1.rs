//! Layer 1 units (P1.4 V1, R1): T-P1.4-19 to 21, 30, 31; the re-ask flow runs in the daemon tests.

use serde_json::{Value, json};
use svapna_agent::tools::{declarations, schema, validate};

use crate::support::obj;

/// T-P1.4-31: strict object schemas with R1's bounds, the same ones layer 1 checks; P2.4 T1 adds the three coding tools and P2.5 F1 `finish_task`, b7 PL1 `propose_plan`.
#[test]
fn t31_declarations() {
    let decls = declarations();
    let names: Vec<&str> = decls.iter().map(|d| d.name.as_str()).collect();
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
    for d in &decls {
        let p = &d.parameters;
        assert!(!d.description.is_empty(), "{}", d.name);
        assert_eq!(p["type"], json!("object"), "{}: {p}", d.name);
        assert_eq!(p["additionalProperties"], json!(false), "{}: {p}", d.name);
        assert_eq!(Some(p), schema(&d.name), "{}", d.name);
    }
    let prop = |tool: &str, arg: &str| schema(tool).expect("schema")["properties"][arg].clone();
    assert_eq!(schema("read_file").expect("s")["required"], json!(["path"]));
    assert_eq!(schema("search").expect("s")["required"], json!(["pattern"]));
    assert!(
        schema("list")
            .expect("s")
            .get("required")
            .is_none_or(|r| r == &json!([]))
    );
    for (tool, arg, min, max) in [
        ("read_file", "offset", 1, None),
        ("read_file", "limit", 1, Some(2000)),
        ("list", "maxEntries", 1, Some(2000)),
        ("search", "maxMatches", 1, Some(1000)),
    ] {
        let p = prop(tool, arg);
        assert_eq!(p["type"], json!("integer"), "{tool}.{arg}: {p}");
        assert_eq!(p["minimum"], json!(min), "{tool}.{arg}: {p}");
        if let Some(max) = max {
            assert_eq!(p["maximum"], json!(max), "{tool}.{arg}: {p}");
        }
    }
    for (tool, arg) in [
        ("list", "includeIgnored"),
        ("search", "includeIgnored"),
        ("search", "caseSensitive"),
    ] {
        assert_eq!(prop(tool, arg)["type"], json!("boolean"), "{tool}.{arg}");
    }
}

/// T-P1.4-18 (unit): unknown names, near misses included.
#[test]
fn t18_unknown_tools() {
    for name in [
        "finish_Task",
        "finishTask",
        "Read_File",
        "readFile",
        "read_file ",
        "glob",
        "shell",
        "",
    ] {
        let e = validate(name, &obj(&json!({ "path": "README.md" }))).expect_err(name);
        assert!(e.starts_with("unknown tool"), "{name:?}: {e}");
    }
}

/// T-P1.4-19, 21 and 30: schema failures and unknown arguments fail with the validator's own text.
#[test]
fn t19_t21_t30_schema_failures() {
    let rows: Vec<(&str, Value)> = vec![
        ("read_file", json!({})),
        ("read_file", json!({ "path": 5 })),
        ("read_file", json!({ "path": null })),
        ("read_file", json!({ "path": "a", "offset": 0 })),
        ("read_file", json!({ "path": "a", "offset": -1 })),
        ("read_file", json!({ "path": "a", "limit": 0 })),
        ("read_file", json!({ "path": "a", "limit": 2001 })),
        ("read_file", json!({ "path": "a", "limit": 1.5 })),
        ("read_file", json!({ "path": "a", "limit": "5" })),
        ("read_file", json!({ "path": "a", "limit": 1e30 })),
        ("list", json!({ "maxEntries": 0 })),
        ("list", json!({ "maxEntries": 2001 })),
        ("list", json!({ "includeIgnored": "yes" })),
        ("list", json!({ "glob": 3 })),
        ("search", json!({})),
        ("search", json!({ "pattern": 1 })),
        ("search", json!({ "pattern": "x", "maxMatches": 0 })),
        ("search", json!({ "pattern": "x", "maxMatches": 1001 })),
        ("search", json!({ "pattern": "x", "caseSensitive": "true" })),
        ("read_file", json!({ "path": "a", "encoding": "utf8" })),
        ("read_file", json!({ "Path": "a" })),
        ("list", json!({ "recursive": true })),
        ("search", json!({ "pattern": "x", "regex": true })),
        ("read_file", json!({ "path": "a", "": 1 })),
    ];
    for (tool, args) in rows {
        let e = validate(tool, &obj(&args)).expect_err(&format!("{tool} {args}"));
        assert!(
            e.starts_with(&format!("invalid arguments for {tool}: ")),
            "{e}"
        );
        let validator =
            jsonschema::validator_for(schema(tool).expect("schema")).expect("validator");
        let instance = Value::Object(obj(&args));
        let own: Vec<String> = validator
            .iter_errors(&instance)
            .map(|x| x.to_string())
            .collect();
        assert!(!own.is_empty(), "{tool} {args}: the schema accepts it");
        for text in own {
            assert!(e.contains(&text), "{tool} {args}: {e:?} lacks {text:?}");
        }
    }
}

/// T-P1.4-20: the range boundaries pass.
#[test]
fn t20_boundaries_pass() {
    for (tool, args) in [
        ("read_file", json!({ "path": "a", "offset": 1, "limit": 1 })),
        ("read_file", json!({ "path": "a", "limit": 2000 })),
        ("read_file", json!({ "path": "a" })),
        ("list", json!({ "maxEntries": 1 })),
        ("list", json!({ "maxEntries": 2000 })),
        ("list", json!({})),
        (
            "list",
            json!({ "path": "src", "glob": "*.rs", "includeIgnored": true }),
        ),
        ("search", json!({ "pattern": "x", "maxMatches": 1 })),
        ("search", json!({ "pattern": "x", "maxMatches": 1000 })),
        (
            "search",
            json!({ "pattern": "x", "path": "a", "glob": "*", "includeIgnored": false, "caseSensitive": true }),
        ),
    ] {
        validate(tool, &obj(&args)).unwrap_or_else(|e| panic!("{tool} {args}: {e}"));
    }
}
