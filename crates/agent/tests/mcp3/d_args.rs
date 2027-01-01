//! What the two tools are and take, and a server that still has a placeholder: T-MCP3-01, 07, 09, 36 and 43.

use serde_json::{Map, Value, json};
use svapna_agent::tools::outside_tools::{
    Find, call_args, declarations, find_args, still_to_fill_in,
};
use svapna_protocol::ToolServerSetup;

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        value => panic!("no object: {value}"),
    }
}

/// T-MCP3-01: the two tools, with the words of the paid test.
#[test]
fn t01_the_words_of_the_paid_test() {
    let own: Vec<Value> = declarations()
        .iter()
        .map(|tool| {
            json!({ "name": tool.name, "description": tool.description, "schema": tool.parameters })
        })
        .collect();
    let tested: Vec<Value> =
        serde_json::from_str(include_str!("two-tools.json")).expect("the fixture");
    assert_eq!(own, tested);
}

/// T-MCP3-43: each way to ask, and the mixtures that say two things.
#[test]
fn t43_what_find_tool_takes() {
    let find = |args: Value| find_args(&object(args));
    let tools = |query: &str| Ok(Find::Tools(query.to_owned()));
    assert_eq!(
        find(json!({ "query": "read an issue" })),
        tools("read an issue")
    );
    for empty in [
        json!({}),
        json!({ "query": "  " }),
        json!({ "query": null }),
    ] {
        assert_eq!(find(empty), tools(""));
    }
    let (result, query) = ("r1".to_owned(), "MARK".to_owned());
    let search = find(json!({ "result": "r1", "query": "MARK" }));
    assert_eq!(search, Ok(Find::Search { result, query }));
    for (args, position) in [
        (json!({ "result": "r1", "position": 4000 }), 4_000),
        (json!({ "result": "r1", "position": 0 }), 0),
        (json!({ "result": "r1" }), 0),
    ] {
        let result = "r1".to_owned();
        assert_eq!(find(args), Ok(Find::Read { result, position }));
    }
    for (args, named) in [
        (json!({ "position": 5 }), "id"),
        (json!({ "query": "x", "position": 5 }), "id"),
        (
            json!({ "result": "r1", "query": "x", "position": 5 }),
            "not both",
        ),
        (json!({ "result": "r1", "position": -1 }), "position"),
        (json!({ "result": "r1", "position": "5" }), "position"),
        (json!({ "result": 1 }), "result"),
        (json!({ "query": ["x"] }), "query"),
    ] {
        let error = find(args.clone()).expect_err("it says two things or none");
        assert!(error.contains(named), "{args}: {error}");
    }
}

/// T-MCP3-08 and 09: a call names its server and tool as texts and its input as an object, and nothing else.
#[test]
fn t09_what_call_tool_takes() {
    let good = json!({ "server": "GitHub", "tool": "Read_Issue", "input": { "number": 1 } });
    let args = call_args(&object(good.clone())).expect("a call");
    assert_eq!(
        (args.server.as_str(), args.tool.as_str()),
        ("GitHub", "Read_Issue")
    );
    assert_eq!(Value::from(args.input), good["input"]);
    for (field, value, named) in [
        ("server", Value::Null, "server"),
        ("tool", json!(7), "tool"),
        ("input", json!("{\"number\":1}"), "input"),
        ("input", json!([1]), "input"),
        ("input", Value::Null, "input"),
        ("number", json!(1), "number"),
    ] {
        let mut args = object(good.clone());
        args.insert(field.to_owned(), value);
        let error = call_args(&args).expect_err(field);
        assert!(error.contains(named), "{error}");
        args.remove(field);
        assert_eq!(call_args(&args).is_ok(), field == "number", "{field}");
    }
}

fn setup(own: Value) -> ToolServerSetup {
    serde_json::from_value(own).expect("a setup")
}

/// T-MCP3-36: a placeholder of a vendor's docs in any plain field is seen; ordinary text and a kept value aren't.
#[test]
fn t36_placeholders() {
    let program = |command: &str, arg: Value, env: Value| {
        setup(json!({
            "kind": "program", "command": command, "args": [{ "text": "-y" }, arg],
            "env": [{ "name": "TOKEN", "value": env }],
        }))
    };
    let service = |address: &str| {
        setup(json!({
            "kind": "service", "address": address, "addressSecret": false,
            "header": "Authorization",
        }))
    };
    let plain = |text: &str| json!({ "text": text });
    let with_header = |value: Value| {
        setup(json!({
            "kind": "service", "address": "https://example.test/mcp", "addressSecret": false,
            "header": "Authorization", "headers": [{ "name": "X-Team", "value": value }],
        }))
    };
    let kept = json!({ "kept": { "valueId": "x", "state": "saved" } });
    for (setup, named) in [
        (program("<path to node>", plain("a"), plain("b")), "command"),
        (
            program("npx", plain("--key=${API_KEY}"), plain("b")),
            "argument 2",
        ),
        (program("npx", plain("a"), plain("<YOUR TOKEN>")), "TOKEN"),
        (
            program("npx", plain("--key=$API_KEY"), plain("b")),
            "argument 2",
        ),
        (service("https://example.test/<team>/mcp"), "address"),
        (service("https://example.test/%3Cteam%3E/mcp"), "address"),
        (service("https://example.test/${TEAM}"), "address"),
        (with_header(plain("team-${TEAM}")), "X-Team"),
    ] {
        assert_eq!(still_to_fill_in(&setup), [named], "{setup:?}");
    }
    for setup in [
        program("npx", plain("a < b > 3"), kept.clone()),
        program("npx", kept.clone(), plain("cost: $5")),
        service("https://example.test/mcp?a=1"),
        with_header(plain("blue")),
        with_header(kept),
    ] {
        assert_eq!(still_to_fill_in(&setup), Vec::<String>::new(), "{setup:?}");
    }
}
