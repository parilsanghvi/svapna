//! Whether a call's input fits its tool's description (V2.6 MCP3 part 3, step 6). The description is a server's text, so its work is bounded before it is used.

use std::collections::HashMap;

use serde_json::{Map, Value};

/// How often a description may look at one and the same value, through references and "all, any, one of".
const MAX_WEIGHT: u64 = 100_000;
/// The longest chain of references that is followed.
const MAX_CHAIN: usize = 500;
/// The deepest input.
const MAX_INPUT_DEPTH: usize = 64;
/// The most a pattern may take once compiled, in bytes.
const MAX_PATTERN_BYTES: usize = 1024 * 1024;
const MAX_FAULTS: usize = 5;
const MAX_FAULT_CHARS: usize = 300;

/// Keywords whose value is one schema for the same value.
const SAME_ONE: [&str; 4] = ["not", "if", "then", "else"];
/// Keywords whose value is a list of schemas for the same value.
const SAME_MANY: [&str; 3] = ["allOf", "anyOf", "oneOf"];
/// Keywords whose value is one schema for a part of the value.
const PART_ONE: [&str; 8] = [
    "items",
    "additionalItems",
    "additionalProperties",
    "contains",
    "propertyNames",
    "unevaluatedItems",
    "unevaluatedProperties",
    "contentSchema",
];
/// Keywords whose value names schemas.
const NAMED: [&str; 6] = [
    "properties",
    "patternProperties",
    "$defs",
    "definitions",
    "dependentSchemas",
    "dependencies",
];

/// Why an input isn't sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputFault {
    /// It doesn't fit; the text names the first faults.
    DoesNotFit(String),
    /// The description or the input can't be checked.
    CannotBeChecked,
}

/// Checks an input against its tool's description. Blocking.
/// # Errors
/// What doesn't fit, or that it can't be checked.
pub fn check_input(
    schema: &Map<String, Value>,
    input: &Map<String, Value>,
) -> Result<(), InputFault> {
    let input = Value::Object(input.clone());
    if is_deeper_than(&input, MAX_INPUT_DEPTH) {
        return Err(InputFault::CannotBeChecked);
    }
    let mut schema = Value::Object(schema.clone());
    drop_unknown_patterns(&mut schema);
    Weights::check(&schema).ok_or(InputFault::CannotBeChecked)?;
    let validator = jsonschema::options()
        .with_pattern_options(jsonschema::PatternOptions::regex().size_limit(MAX_PATTERN_BYTES))
        .build(&schema)
        .map_err(|_| InputFault::CannotBeChecked)?;
    let faults: Vec<String> = validator
        .iter_errors(&input)
        .take(MAX_FAULTS)
        .map(|e| {
            let at = e.instance_path().to_string();
            let text = if at.is_empty() {
                e.to_string()
            } else {
                format!("at {at}: {e}")
            };
            super::text::one_line(&text, MAX_FAULT_CHARS)
        })
        .collect();
    if faults.is_empty() {
        Ok(())
    } else {
        Err(InputFault::DoesNotFit(faults.join("; ")))
    }
}

fn is_deeper_than(value: &Value, levels: usize) -> bool {
    let mut parts: Box<dyn Iterator<Item = &Value>> = match value {
        Value::Array(items) => Box::new(items.iter()),
        Value::Object(map) => Box::new(map.values()),
        _ => return false,
    };
    levels == 0 || parts.any(|part| is_deeper_than(part, levels - 1))
}

/// Every schema directly inside another; a property that is only named like a keyword isn't one.
fn inner(map: &Map<String, Value>) -> Vec<&Value> {
    let mut found = Vec::new();
    for (key, value) in map {
        let key = key.as_str();
        if SAME_ONE.contains(&key) || PART_ONE.contains(&key) {
            match value {
                Value::Array(items) => found.extend(items),
                value => found.push(value),
            }
        } else if SAME_MANY.contains(&key) || key == "prefixItems" {
            found.extend(value.as_array().into_iter().flatten());
        } else if NAMED.contains(&key) {
            found.extend(value.as_object().into_iter().flat_map(Map::values));
        }
    }
    found
}

/// Leaves a pattern that the engine doesn't know to the server.
fn drop_unknown_patterns(schema: &mut Value) {
    let Value::Object(map) = schema else { return };
    let is_known = |pattern: &str| {
        regex::RegexBuilder::new(pattern)
            .size_limit(MAX_PATTERN_BYTES)
            .build()
            .is_ok()
    };
    if map
        .get("pattern")
        .and_then(Value::as_str)
        .is_some_and(|pattern| !is_known(pattern))
    {
        map.remove("pattern");
    }
    if let Some(Value::Object(named)) = map.get_mut("patternProperties") {
        let before = named.len();
        named.retain(|pattern, _| is_known(pattern));
        if named.len() < before {
            // Which names the lost pattern allows isn't known either.
            map.remove("additionalProperties");
            map.remove("unevaluatedProperties");
        }
    }
    for (key, value) in map.iter_mut() {
        let key = key.as_str();
        if NAMED.contains(&key) {
            let named = value.as_object_mut().into_iter().flatten();
            named.for_each(|(_, schema)| drop_unknown_patterns(schema));
        } else if SAME_ONE.contains(&key)
            || SAME_MANY.contains(&key)
            || PART_ONE.contains(&key)
            || key == "prefixItems"
        {
            match value {
                Value::Array(items) => items.iter_mut().for_each(drop_unknown_patterns),
                value => drop_unknown_patterns(value),
            }
        }
    }
}

/// How often each schema looks at the value it is given.
struct Weights<'a> {
    root: &'a Value,
    /// By address; `None` while it is being counted, so a circle is seen.
    counted: HashMap<*const Value, Option<u64>>,
}

impl<'a> Weights<'a> {
    /// `None` when a schema goes in a circle, is too heavy, or refers to something svapna doesn't follow.
    fn check(root: &'a Value) -> Option<()> {
        let mut weights = Self {
            root,
            counted: HashMap::new(),
        };
        let mut left = vec![root];
        while let Some(schema) = left.pop() {
            weights.of(schema, MAX_CHAIN)?;
            if let Value::Object(map) = schema {
                let has_own_address = map.get("$id").is_some_and(Value::is_string);
                if has_own_address && !std::ptr::eq(schema, root) {
                    return None;
                }
                left.extend(inner(map));
            }
        }
        Some(())
    }

    fn of(&mut self, schema: &'a Value, chain: usize) -> Option<u64> {
        let Value::Object(map) = schema else {
            return Some(1);
        };
        let at = std::ptr::from_ref(schema);
        if let Some(counted) = self.counted.get(&at) {
            return *counted;
        }
        let chain = chain.checked_sub(1)?;
        self.counted.insert(at, None);
        let mut same: Vec<&'a Value> = Vec::new();
        for (key, value) in map {
            let key = key.as_str();
            match key {
                "$ref" => same.push(self.target(value.as_str()?)?),
                "$dynamicRef" | "$recursiveRef" => return None,
                "dependentSchemas" | "dependencies" => {
                    same.extend(value.as_object().into_iter().flat_map(Map::values));
                }
                key if SAME_ONE.contains(&key) => same.push(value),
                key if SAME_MANY.contains(&key) => {
                    same.extend(value.as_array().into_iter().flatten());
                }
                _ => {}
            }
        }
        let mut weight: u64 = 1;
        for schema in same {
            weight = weight.checked_add(self.of(schema, chain)?)?;
            if weight > MAX_WEIGHT {
                return None;
            }
        }
        self.counted.insert(at, Some(weight));
        Some(weight)
    }

    /// The schema a reference inside the same description names.
    fn target(&self, reference: &str) -> Option<&'a Value> {
        let pointer = reference.strip_prefix('#')?;
        if pointer.is_empty() {
            return Some(self.root);
        }
        let pointer = super::input_paths::percent_decoded(pointer)?;
        self.root.pointer(&pointer)
    }
}
