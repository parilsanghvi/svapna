//! Whether a call's input fits its tool's description (V2.6 MCP3 part 3, step 6). The description is a server's text, so its work is bounded before it is used.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

/// How often a description may look at one and the same value, through references and "all, any, one of".
const MAX_WEIGHT: u64 = 100_000;
/// The longest chain of references that is followed.
const MAX_CHAIN: usize = 500;
/// The deepest input.
const MAX_INPUT_DEPTH: usize = 64;
/// How deep a check may go: every level of the input can start the longest chain again.
const MAX_CHECK_DEPTH: usize = 4_000;
/// The check calls itself for each of those levels, so it has a stack of its own.
const STACK_BYTES: usize = 64 * 1024 * 1024;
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
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn_scoped(scope, || check_here(schema, input))
            .ok()
            .and_then(|check| check.join().ok())
            .unwrap_or(Err(InputFault::CannotBeChecked))
    })
}

fn check_here(schema: &Map<String, Value>, input: &Map<String, Value>) -> Result<(), InputFault> {
    let input = Value::Object(input.clone());
    let depth = (0..=MAX_INPUT_DEPTH)
        .find(|levels| !is_deeper_than(&input, *levels))
        .ok_or(InputFault::CannotBeChecked)?;
    let mut schema = Value::Object(schema.clone());
    drop_unknown_patterns(&mut schema);
    let longest = MAX_CHAIN.min(MAX_CHECK_DEPTH / depth.max(1));
    let weight = Weights::check(&schema, longest).ok_or(InputFault::CannotBeChecked)?;
    let validator = jsonschema::options()
        .with_pattern_options(jsonschema::PatternOptions::regex().size_limit(MAX_PATTERN_BYTES))
        .build(&schema)
        .map_err(|_| InputFault::CannotBeChecked)?;
    // The library collects every fault before it gives the first, so a large input gets only one.
    let found: Vec<_> = if values_in(&input).saturating_mul(weight) <= MAX_WEIGHT {
        validator.iter_errors(&input).take(MAX_FAULTS).collect()
    } else {
        validator.validate(&input).err().into_iter().collect()
    };
    let faults: Vec<String> = found
        .iter()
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

/// Every schema directly inside another, to be changed.
fn inner_mut(map: &mut Map<String, Value>) -> Vec<&mut Value> {
    let mut found = Vec::new();
    for (key, value) in map {
        let key = key.as_str();
        if NAMED.contains(&key) {
            found.extend(value.as_object_mut().into_iter().flat_map(Map::values_mut));
        } else if SAME_ONE.contains(&key)
            || SAME_MANY.contains(&key)
            || PART_ONE.contains(&key)
            || key == "prefixItems"
        {
            match value {
                Value::Array(items) => found.extend(items),
                value => found.push(value),
            }
        }
    }
    found
}

/// Leaves a pattern that the engine doesn't know to the server, and with it every rule that would read its absence as a fault.
fn drop_unknown_patterns(schema: &mut Value) {
    const TURNING: [&str; 8] = [
        "not",
        "oneOf",
        "if",
        "then",
        "else",
        "maxContains",
        "unevaluatedItems",
        "unevaluatedProperties",
    ];
    if !drop_patterns(schema) {
        return;
    }
    let mut left = vec![schema];
    while let Some(schema) = left.pop() {
        if let Value::Object(map) = schema {
            for key in TURNING {
                map.remove(key);
            }
            left.extend(inner_mut(map));
        }
    }
}

/// Whether a pattern was dropped.
fn drop_patterns(schema: &mut Value) -> bool {
    let is_known = |pattern: &str| {
        regex::RegexBuilder::new(pattern)
            .size_limit(MAX_PATTERN_BYTES)
            .build()
            .is_ok()
    };
    let mut dropped = false;
    let mut left = vec![schema];
    while let Some(schema) = left.pop() {
        let Value::Object(map) = schema else { continue };
        let pattern = map.get("pattern").and_then(Value::as_str);
        if pattern.is_some_and(|pattern| !is_known(pattern)) {
            map.remove("pattern");
            dropped = true;
        }
        if let Some(Value::Object(named)) = map.get_mut("patternProperties") {
            let before = named.len();
            named.retain(|pattern, _| is_known(pattern));
            if named.len() < before {
                // Which names the lost pattern allows isn't known either.
                map.remove("additionalProperties");
                dropped = true;
            }
        }
        left.extend(inner_mut(map));
    }
    dropped
}

/// How many values an input holds, itself included.
fn values_in(value: &Value) -> u64 {
    let inside: u64 = match value {
        Value::Array(items) => items.iter().map(values_in).sum(),
        Value::Object(map) => map.values().map(values_in).sum(),
        _ => 0,
    };
    inside.saturating_add(1)
}

/// How often each schema looks at the value it is given.
struct Weights<'a> {
    root: &'a Value,
    /// By address, with the length of its longest chain; `None` while it is being counted, so a circle is seen.
    counted: HashMap<*const Value, Option<(u64, usize)>>,
    /// The longest chain that is followed.
    longest: usize,
}

impl<'a> Weights<'a> {
    /// The weight of the heaviest schema; `None` when one goes in a circle, is too heavy, or refers to something svapna doesn't follow.
    fn check(root: &'a Value, longest: usize) -> Option<u64> {
        let mut weights = Self {
            root,
            counted: HashMap::new(),
            longest,
        };
        let kind = root.get("$schema").and_then(Value::as_str);
        let is_draft_4 = kind.is_some_and(|kind| kind.contains("draft-04"));
        let address = if is_draft_4 { "id" } else { "$id" };
        let mut heaviest = 1;
        let mut seen = HashSet::new();
        let mut left = vec![root];
        while let Some(schema) = left.pop() {
            if !seen.insert(std::ptr::from_ref(schema)) {
                continue;
            }
            heaviest = heaviest.max(weights.of(schema, longest)?.0);
            if let Value::Object(map) = schema {
                let has_own_address = map.get(address).is_some_and(Value::is_string);
                if has_own_address && !std::ptr::eq(schema, root) {
                    return None;
                }
                left.extend(inner(map));
                if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
                    left.push(weights.target(reference)?);
                }
            }
        }
        Some(heaviest)
    }

    fn of(&mut self, schema: &'a Value, chain: usize) -> Option<(u64, usize)> {
        let Value::Object(map) = schema else {
            return Some((1, 1));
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
        let (mut weight, mut length): (u64, usize) = (1, 1);
        for schema in same {
            let (more, below) = self.of(schema, chain)?;
            weight = weight.checked_add(more)?;
            length = length.max(below + 1);
            if weight > MAX_WEIGHT || length > self.longest {
                return None;
            }
        }
        self.counted.insert(at, Some((weight, length)));
        Some((weight, length))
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
