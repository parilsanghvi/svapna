//! Answer formats as Claude takes them (Claude C2 Q13): the rules left out are checked on the answer by the caller's own parser.

use crate::json::Json;

/// A format for Claude, and the keywords this translation doesn't know, which it left out; a test keeps that list empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Translated {
    /// The schema.
    pub schema: Json,
    /// Each unknown keyword.
    pub unknown: Vec<String>,
}

/// Translates one of svapna's JSON schemas.
/// # Errors
/// When `schema` isn't JSON.
pub fn translate(schema: &str) -> serde_json::Result<Translated> {
    let mut unknown = Vec::new();
    let schema = one(serde_json::from_str(schema)?, &mut unknown);
    Ok(Translated { schema, unknown })
}

fn one(schema: Json, unknown: &mut Vec<String>) -> Json {
    let Json::Object(fields) = schema else {
        return schema;
    };
    let mut kept = Vec::with_capacity(fields.len() + 1);
    let mut is_object = false;
    for (keyword, value) in fields {
        let value = match keyword.as_str() {
            "type" => {
                is_object |= names_object(&value);
                value
            }
            "required" | "enum" | "const" | "title" | "description" => value,
            "properties" => {
                is_object = true;
                named(value, unknown)
            }
            "$defs" | "definitions" => named(value, unknown),
            "items" => one(value, unknown),
            "anyOf" | "allOf" => match value {
                Json::List(choices) => {
                    Json::List(choices.into_iter().map(|c| one(c, unknown)).collect())
                }
                other => other,
            },
            "$ref" if is_inside(&value) => value,
            "minItems" if is_at_most_one(&value) => value,
            "minItems" | "maxItems" | "minimum" | "maximum" | "additionalProperties" => continue,
            _ => {
                unknown.push(keyword);
                continue;
            }
        };
        kept.push((keyword, value));
    }
    if is_object {
        kept.push(("additionalProperties".to_owned(), Json::Plain(false.into())));
    }
    Json::Object(kept)
}

fn named(schemas: Json, unknown: &mut Vec<String>) -> Json {
    match schemas {
        Json::Object(fields) => Json::Object(
            fields
                .into_iter()
                .map(|(name, schema)| (name, one(schema, unknown)))
                .collect(),
        ),
        other => other,
    }
}

fn names_object(kind: &Json) -> bool {
    match kind {
        Json::Plain(name) => name == "object",
        Json::List(names) => names.iter().any(names_object),
        Json::Object(_) => false,
    }
}

fn is_inside(reference: &Json) -> bool {
    matches!(reference, Json::Plain(to) if to.as_str().is_some_and(|to| to.starts_with('#')))
}

fn is_at_most_one(count: &Json) -> bool {
    matches!(count, Json::Plain(n) if n.as_u64().is_some_and(|n| n <= 1))
}
