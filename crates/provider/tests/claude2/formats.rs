//! How an answer's format is translated (T-C2-20); the dream tests translate every format svapna has.

use serde_json::{Value, json};
use svapna_provider::claude::format::translate;

use crate::cl::says;
use crate::rig::{R, simple};
use crate::schema::fault;

/// The translation, which knew every keyword.
fn known(schema: &str) -> String {
    let translated = translate(schema).expect("JSON");
    assert!(translated.unknown.is_empty(), "{:?}", translated.unknown);
    serde_json::to_string(&translated.schema).expect("json")
}

#[test]
fn t20_every_object_is_closed_wherever_it_stands() {
    let source = json!({
        "$defs": { "one": { "type": "object", "properties": { "a": { "type": "string" } } } },
        "definitions": { "two": { "properties": {}, "additionalProperties": true } },
        "type": "object",
        "properties": {
            "list": { "type": "array", "items": { "type": "object", "properties": {} } },
            "either": { "anyOf": [
                { "type": ["object", "null"], "properties": {} },
                { "allOf": [{ "type": "object" }, { "$ref": "#/$defs/one" }] },
            ] },
        },
    });
    let translated: Value = serde_json::from_str(&known(&source.to_string())).expect("json");
    assert_eq!(fault(&translated), None, "{translated}");
    let closed = translated.to_string();
    assert_eq!(closed.matches("\"additionalProperties\":false").count(), 6);
    assert!(!closed.contains("\"additionalProperties\":true"));
    let of_strings = known(r#"{"type":"array","items":{"type":"string"}}"#);
    assert_eq!(of_strings, r#"{"type":"array","items":{"type":"string"}}"#);
}

#[test]
fn t20_the_rules_claude_refuses_are_taken_out() {
    let translated = known(
        r#"{"type":"object","properties":{
            "z":{"type":"array","minItems":2,"maxItems":2,"items":{"type":"string"}},
            "b":{"minItems":1,"type":"array","items":{"type":"integer","minimum":1,"maximum":9}},
            "maximum":{"type":"array","minItems":0,"items":{"enum":["y","n"]}}
        },"required":["z","b","maximum"]}"#,
    );
    let want = concat!(
        r#"{"type":"object","properties":{"#,
        r#""z":{"type":"array","items":{"type":"string"}},"#,
        r#""b":{"minItems":1,"type":"array","items":{"type":"integer"}},"#,
        r#""maximum":{"type":"array","minItems":0,"items":{"enum":["y","n"]}}"#,
        r#"},"required":["z","b","maximum"],"additionalProperties":false}"#,
    );
    assert_eq!(translated, want, "the order of the fields is kept");
}

#[test]
fn t20_a_keyword_nobody_thought_of_is_named() {
    for (field, name) in [
        (r#""pattern":"^a$""#, "pattern"),
        (r#""$ref":"https://other.test/x.json""#, "$ref"),
        (r#""$ref":7"#, "$ref"),
        (r#""oneOf":[]"#, "oneOf"),
        (r#""maxLength":9"#, "maxLength"),
        (r#""exclusiveMinimum":0"#, "exclusiveMinimum"),
        (r#""invented":true"#, "invented"),
    ] {
        for (before, after) in [
            ("", ""),
            (r#""type":"object","properties":{"a":{"#, "}}"),
            (r#""type":"array","items":{"#, "}"),
            (r#""anyOf":[{"#, "}]"),
            (r#""$defs":{"a":{"#, "}}"),
        ] {
            let schema = format!("{{{before}{field}{after}}}");
            let translated = translate(&schema).expect("JSON");
            assert_eq!(translated.unknown, [name], "{schema}");
        }
    }
    assert!(translate("{\"type\":").is_err());
}

#[tokio::test(start_paused = true)]
async fn t20_the_format_goes_out_translated() {
    let r = R::new([says("{}")]);
    let mut asking = simple();
    asking.options.answer_schema =
        Some(r#"{"type":"object","properties":{"n":{"type":"integer","minimum":1}}}"#);
    r.run(asking).await;
    let sent = r.cl.seen()[0].text();
    let want = r#""format":{"type":"json_schema","schema":{"type":"object","properties":{"n":{"type":"integer"}},"additionalProperties":false}}}}"#;
    assert!(sent.ends_with(want), "{sent}");
}
