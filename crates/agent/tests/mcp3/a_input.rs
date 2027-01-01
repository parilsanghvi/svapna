//! An input against its tool's description, hostile ones included: T-MCP3-09 and 10.

use std::net::TcpListener;
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use svapna_agent::tools::input_check::{InputFault, check_input};

/// Set in the process of its own that a hostile case runs in.
const APART: &str = "SVAPNA_MCP3_APART";
/// The stack of one of tokio's threads for blocking work.
const STACK: usize = 2 * 1024 * 1024;

fn object(value: &Value) -> &Map<String, Value> {
    value.as_object().expect("an object")
}

fn check(schema: &Value, input: &Value) -> Result<(), InputFault> {
    check_input(object(schema), object(input))
}

/// Runs `work` in a process of its own, since a description that svapna can't bound could end the process or never end.
fn apart(test: &str, work: fn()) {
    if std::env::var_os(APART).is_some() {
        let thread = std::thread::Builder::new().stack_size(STACK).spawn(work);
        if let Err(panic) = thread.expect("a thread").join() {
            std::panic::resume_unwind(panic);
        }
        return;
    }
    let own = std::env::current_exe().expect("own path");
    let mut child = Command::new(own)
        .args(["--exact", test, "--nocapture"])
        .env(APART, "1")
        .spawn()
        .expect("a process of its own");
    let since = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("its state") {
            break status;
        }
        if since.elapsed() > Duration::from_secs(120) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{test}: a check never ended");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success(), "{test}: it ended with {status}");
}

/// `levels` objects inside each other, the outermost counted.
fn nested(levels: usize, name: &str) -> Value {
    (1..levels).fold(json!({}), |inner, _| json!({ name: inner }))
}

/// The rows whose outcome isn't `want`.
fn not_as(want: Option<&InputFault>, rows: &[(&str, Value, Value)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (row, schema, input) in rows {
        let began = Instant::now();
        let found = check(schema, input);
        if found.as_ref().err() != want {
            wrong.push(format!("{row}: {found:?}"));
        }
        if began.elapsed() > Duration::from_secs(20) {
            wrong.push(format!("{row}: it took {:?}", began.elapsed()));
        }
    }
    wrong
}

/// T-MCP3-09: what doesn't fit is named; what fits passes.
#[test]
fn t09_wrong_inputs() {
    let schema = json!({
        "type": "object", "required": ["number"], "additionalProperties": false,
        "properties": {
            "number": { "type": "integer" },
            "state": { "enum": ["open", "closed"] },
            "labels": { "type": "array", "items": {
                "type": "object", "properties": { "id": { "type": "integer" } },
            } },
        },
    });
    let good = json!({ "number": 139, "state": "open", "labels": [{ "id": 1 }] });
    assert_eq!(check(&schema, &good), Ok(()));
    let rows = [
        (json!({}), "number"),
        (json!({ "number": "139" }), "number"),
        (json!({ "number": null }), "number"),
        (json!({ "number": 1, "state": "gone" }), "state"),
        (json!({ "number": 1, "colour": "red" }), "colour"),
        (
            json!({ "number": 1, "labels": [{ "id": 1 }, { "id": "x" }] }),
            "/labels/1/id",
        ),
    ];
    for (input, named) in rows {
        match check(&schema, &input) {
            Err(InputFault::DoesNotFit(text)) => {
                assert!(text.contains(named), "{input}: {text}");
                assert!(!text.contains('\n'), "{text}");
            }
            other => panic!("{input}: {other:?}"),
        }
    }
    assert_eq!(check(&json!({}), &good), Ok(()), "no rules");
}

/// T-MCP3-10: a description that names another place, or goes in a circle for one value, can't be checked, and nothing is fetched.
#[test]
fn t10_references() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    listener.set_nonblocking(true).expect("no waiting");
    let address = listener.local_addr().expect("its address");
    let input = json!({ "v": { "w": 1 } });
    let v = |schema: &Value| json!({ "properties": { "v": schema } });
    let mut rows = vec![
        (
            "a service",
            v(&json!({ "$ref": format!("http://{address}/x") })),
            input.clone(),
        ),
        (
            "a file",
            v(&json!({ "$ref": "file:///C:/Windows/win.ini" })),
            input.clone(),
        ),
        ("beside it", v(&json!({ "$ref": "x.json" })), input.clone()),
        (
            "nowhere",
            v(&json!({ "$ref": "#/$defs/none" })),
            input.clone(),
        ),
        ("the whole", json!({ "$ref": "#" }), input.clone()),
    ];
    let to_a = json!({ "$ref": "#/$defs/a" });
    let circles = [
        ("a reference", to_a.clone()),
        ("allOf", json!({ "allOf": [to_a] })),
        ("anyOf", json!({ "anyOf": [{ "type": "string" }, to_a] })),
        ("oneOf", json!({ "oneOf": [to_a] })),
        ("not", json!({ "not": to_a })),
        ("if", json!({ "if": to_a })),
        ("then", json!({ "if": {}, "then": to_a })),
        ("else", json!({ "if": { "type": "string" }, "else": to_a })),
        (
            "dependentSchemas",
            json!({ "dependentSchemas": { "w": to_a } }),
        ),
        ("dependencies", json!({ "dependencies": { "w": to_a } })),
    ];
    for (row, a) in circles {
        let schema = json!({ "$defs": { "a": a }, "properties": { "v": to_a } });
        rows.push((row, schema, input.clone()));
    }
    let wrong = not_as(Some(&InputFault::CannotBeChecked), &rows);
    assert!(wrong.is_empty(), "{wrong:#?}");

    let foreign = json!({ "$schema": format!("http://{address}/schema"), "type": "object" });
    let _ = check(&foreign, &input);
    let asked = listener.accept().map(|(_, from)| from);
    assert!(asked.is_err(), "svapna asked the address: {asked:?}");
}

/// T-MCP3-10: too many parts for one value, an input that is too deep, and a broken description can't be checked.
#[test]
fn t10_too_much() {
    apart("a_input::t10_too_much", || {
        let mut doubled = Map::new();
        for n in 0..20 {
            let next = json!({ "$ref": format!("#/$defs/d{}", n + 1) });
            doubled.insert(format!("d{n}"), json!({ "allOf": [next, next] }));
        }
        doubled.insert("d20".to_owned(), json!({ "type": "object" }));
        let doubled = json!({ "$defs": doubled, "$ref": "#/$defs/d0" });
        let many = json!({ "anyOf": vec![json!({ "type": "object" }); 100_001] });
        let rows = [
            ("20 doublings", doubled, json!({})),
            ("100,001 forms", many, json!({})),
            ("65 levels", json!({}), nested(65, "a")),
            ("no such kind", json!({ "type": 12 }), json!({})),
        ];
        let wrong = not_as(Some(&InputFault::CannotBeChecked), &rows);
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert_eq!(check(&json!({}), &nested(64, "a")), Ok(()), "64 levels");
    });
}

/// T-MCP3-10: a circle is seen wherever a reference leads, also outside the usual places and past the older `id`.
#[test]
fn t10_circles_in_odd_places() {
    apart("a_input::t10_circles_in_odd_places", || {
        let input = json!({ "v": { "w": 1 } });
        let hidden = json!({
            "properties": { "v": { "$ref": "#/x/a" } },
            "x": {
                "a": { "properties": { "w": { "$ref": "#/x/b" } } },
                "b": { "allOf": [{ "$ref": "#/x/b" }] },
            },
        });
        let old = json!({
            "$schema": "http://json-schema.org/draft-04/schema#",
            "definitions": { "a": { "type": "object" } },
            "properties": { "v": {
                "id": "http://example.test/inner",
                "definitions": { "a": { "allOf": [{ "$ref": "#/definitions/a" }] } },
                "allOf": [{ "$ref": "#/definitions/a" }],
            } },
        });
        let mut doubled = Map::new();
        doubled.insert(
            "a".to_owned(),
            json!({ "properties": { "w": { "$ref": "#/x/d0" } } }),
        );
        for n in 0..18 {
            let next = json!({ "$ref": format!("#/x/d{}", n + 1) });
            doubled.insert(format!("d{n}"), json!({ "allOf": [next, next] }));
        }
        doubled.insert("d18".to_owned(), json!({ "type": "string" }));
        let doubled = json!({ "properties": { "v": { "$ref": "#/x/a" } }, "x": doubled });
        let rows = [
            ("a place without a name", hidden, input.clone()),
            ("an older id", old, input.clone()),
            ("18 doublings", doubled, input),
        ];
        let wrong = not_as(Some(&InputFault::CannotBeChecked), &rows);
        assert!(wrong.is_empty(), "{wrong:#?}");
    });
}

/// T-MCP3-10: a tree that holds itself is checked as deep as the input goes, and a long chain of references ends no process.
#[test]
fn t10_a_tree() {
    apart("a_input::t10_a_tree", || {
        let node = json!({
            "type": "object",
            "properties": {
                "name": { "type": "string" },
                "children": { "type": "array", "items": { "$ref": "#/$defs/node" } },
            },
        });
        let tree = json!({ "$defs": { "node": node }, "properties": { "top": { "$ref": "#/$defs/node" } } });
        let of = |name: Value| {
            let leaf = json!({ "name": name });
            let top = (0..25).fold(leaf, |inner, _| json!({ "name": "x", "children": [inner] }));
            json!({ "top": top })
        };
        assert_eq!(check(&tree, &of(json!("leaf"))), Ok(()));
        let deep = check(&tree, &of(json!(7)));
        assert!(matches!(&deep, Err(InputFault::DoesNotFit(_))), "{deep:?}");

        let mut chain = Map::new();
        for n in 0..400 {
            chain.insert(
                format!("c{n}"),
                json!({ "$ref": format!("#/$defs/c{}", n + 1) }),
            );
        }
        chain.insert(
            "c400".to_owned(),
            json!({ "type": "object", "properties": { "a": { "$ref": "#/$defs/c0" } } }),
        );
        let chain = json!({ "$defs": chain, "$ref": "#/$defs/c0" });
        let outcome = check(&chain, &nested(64, "a"));
        assert!(
            matches!(outcome, Ok(()) | Err(InputFault::CannotBeChecked)),
            "{outcome:?}"
        );
    });
}

/// T-MCP3-10: a slow pattern gives its answer at once, and names that only look like rules are names.
#[test]
fn t10_patterns_and_names() {
    let slow = json!({ "properties": { "v": { "type": "string", "pattern": "^(a+)+$" } } });
    let long = "a".repeat(40);
    let rows = [
        ("a slow pattern", slow.clone(), json!({ "v": long })),
        (
            "names like rules",
            json!({ "properties": {
                "$ref": { "type": "string" }, "allOf": { "type": "integer" },
                "pattern": { "type": "string" }, "$id": { "type": "string" },
            } }),
            json!({ "$ref": "x", "allOf": 1, "pattern": "(?=x)", "$id": "y" }),
        ),
        (
            "rules as plain data",
            json!({ "properties": { "v": {
                "default": { "$ref": "http://example.test/x" },
                "enum": [{ "$ref": "#/none" }, "a"],
            } } }),
            json!({ "v": "a" }),
        ),
    ];
    let wrong = not_as(None, &rows);
    assert!(wrong.is_empty(), "{wrong:#?}");
    let not = check(&slow, &json!({ "v": format!("{long}!") }));
    assert!(matches!(&not, Err(InputFault::DoesNotFit(_))), "{not:?}");
}

/// T-MCP3-10: a pattern the engine doesn't know is left to the server, and the rest is still checked.
#[test]
fn t10_unknown_patterns() {
    let look = "^(?=.*x)[a-z]+$";
    let text = json!({ "type": "string", "pattern": look });
    let schema = json!({ "properties": { "v": text, "n": { "type": "integer" } } });
    assert_eq!(check(&schema, &json!({ "v": "yyy", "n": 1 })), Ok(()));
    let rest = check(&schema, &json!({ "v": "yyy", "n": "1" }));
    assert!(matches!(&rest, Err(InputFault::DoesNotFit(_))), "{rest:?}");
    let named = json!({ "patternProperties": { look: {} }, "additionalProperties": false });
    assert_eq!(check(&named, &json!({ "yyy": 1 })), Ok(()));
}

/// T-MCP3-10: the same where a missing pattern would turn the rule around: no input is refused for a pattern svapna didn't look at.
#[test]
fn t10_unknown_patterns_turned_around() {
    let look = json!({ "pattern": "^(?=.*x)[a-z]+$" });
    let other = json!({ "pattern": "^(?!.*x)[a-z]+$" });
    let v = |schema: Value| json!({ "properties": { "v": schema } });
    let rows = [
        ("not", v(json!({ "not": look })), json!({ "v": "yyy" })),
        (
            "oneOf",
            v(json!({ "oneOf": [look, other] })),
            json!({ "v": "yyy" }),
        ),
        (
            "if",
            v(json!({ "if": look, "then": { "maxLength": 1 } })),
            json!({ "v": "yyy" }),
        ),
    ];
    let wrong = not_as(None, &rows);
    assert!(wrong.is_empty(), "{wrong:#?}");
}
