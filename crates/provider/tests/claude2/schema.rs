//! What Claude takes as an answer's format (CL's check 10); the dream tests use it too.

use serde_json::{Map, Value, json};

/// The keywords of Claude's page on fixed answer formats.
const KEYWORDS: [&str; 14] = [
    "type",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "enum",
    "const",
    "anyOf",
    "allOf",
    "$ref",
    "$defs",
    "definitions",
    "title",
    "description",
];

fn is_object(schema: &Map<String, Value>) -> bool {
    schema.contains_key("properties")
        || match schema.get("type") {
            Some(Value::String(kind)) => kind == "object",
            Some(Value::Array(kinds)) => kinds.contains(&json!("object")),
            _ => false,
        }
}

/// Why Claude would refuse this format, in its own words where step 0 saw them.
pub fn fault(schema: &Value) -> Option<String> {
    let Some(fields) = schema.as_object() else {
        return Some(format!("not a schema: {schema}"));
    };
    let is_known = |keyword: &str| keyword == "minItems" || KEYWORDS.contains(&keyword);
    if let Some(keyword) = fields.keys().find(|keyword| !is_known(keyword)) {
        return Some(format!("property '{keyword}' is not supported"));
    }
    if is_object(fields) && fields.get("additionalProperties") != Some(&json!(false)) {
        return Some(
            "For 'object' type, 'additionalProperties' must be explicitly set to false".to_owned(),
        );
    }
    if let Some(least) = fields.get("minItems")
        && ![json!(0), json!(1)].contains(least)
    {
        return Some(format!(
            "For 'array' type, 'minItems' values other than 0 or 1 are not supported (got: {least})"
        ));
    }
    if let Some(to) = fields.get("$ref").and_then(Value::as_str)
        && !to.starts_with('#')
    {
        return Some(format!("'$ref' to {to} is not supported"));
    }
    let named = ["properties", "$defs", "definitions"]
        .into_iter()
        .filter_map(|keyword| fields.get(keyword)?.as_object())
        .flat_map(Map::values);
    let choices = ["anyOf", "allOf"]
        .into_iter()
        .filter_map(|keyword| fields.get(keyword)?.as_array())
        .flatten();
    named
        .chain(choices)
        .chain(fields.get("items"))
        .find_map(fault)
}
