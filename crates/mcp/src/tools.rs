//! A server's tools as svapna keeps them (V2.6 MCP2 L2, L3): every page read with the limits, and a bad tool left out alone.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::fault::Fault;
use crate::server::sha256_hex;

/// The most tools of one server (L2).
pub const MAX_TOOLS: usize = 1_000;
/// The largest list of one server, as JSON (L2).
pub const MAX_LIST_JSON_BYTES: usize = 4 * 1024 * 1024;
/// The most pages of a list (L2).
pub const MAX_PAGES: usize = 100;
/// The longest name of a tool that can be used (L3).
pub const MAX_TOOL_NAME_CHARS: usize = 256;
/// How much of a tool's description is kept (L3).
pub const MAX_DESCRIPTION_CHARS: usize = 16_000;
/// How much of a tool's title is kept (L3).
pub const MAX_TITLE_CHARS: usize = 256;

/// One tool; every text but `name` is the server's own words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    /// The name a call uses.
    pub name: String,
    /// The server's title for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// What the server says it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The JSON schema of its input.
    pub input: Map<String, Value>,
    /// The hash of all the server said of it, uncut, which an approval compares (L3).
    pub version: String,
    /// The server's claim that it only reads, which decides nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_reads: Option<bool>,
}

/// A server's list.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolList {
    /// The tools that can be used, in the server's order.
    pub tools: Vec<Tool>,
    /// How many of the server's tools can't be used.
    pub left_out: u32,
}

impl ToolList {
    /// The tool with this name.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&Tool> {
        self.tools.iter().find(|tool| tool.name == name)
    }
}

/// Puts a list together from its pages.
#[derive(Debug, Default)]
pub(crate) struct Pages {
    tools: Vec<Tool>,
    left_out: usize,
    bytes: usize,
    pages: usize,
    marks: HashSet<String>,
}

impl Pages {
    /// Takes one page as the server sent it, and gives the mark of the next.
    pub(crate) fn take(&mut self, page: &Value) -> Result<Option<String>, Fault> {
        let tools = page
            .get("tools")
            .and_then(Value::as_array)
            .ok_or(Fault::NotAToolServer)?;
        self.pages += 1;
        self.bytes += serde_json::to_vec(tools).map_or(usize::MAX, |json| json.len());
        if self.bytes > MAX_LIST_JSON_BYTES
            || self.tools.len() + self.left_out + tools.len() > MAX_TOOLS
        {
            return Err(Fault::ListTooLong);
        }
        for tool in tools {
            match tool_of(tool) {
                Some(tool) => self.tools.push(tool),
                None => self.left_out += 1,
            }
        }
        let next = page.get("nextCursor").and_then(Value::as_str);
        let Some(next) = next else {
            return Ok(None);
        };
        if self.pages >= MAX_PAGES || !self.marks.insert(next.to_owned()) {
            return Err(Fault::ListTooLong);
        }
        Ok(Some(next.to_owned()))
    }

    /// The whole list; of tools with one name none can be called.
    pub(crate) fn finish(mut self, left_out_before: usize) -> ToolList {
        let mut seen = HashSet::new();
        let twice: HashSet<String> = self
            .tools
            .iter()
            .filter(|tool| !seen.insert(tool.name.as_str()))
            .map(|tool| tool.name.clone())
            .collect();
        let all = self.tools.len();
        self.tools.retain(|tool| !twice.contains(&tool.name));
        let left_out = left_out_before + self.left_out + all - self.tools.len();
        ToolList {
            tools: self.tools,
            left_out: u32::try_from(left_out).unwrap_or(u32::MAX),
        }
    }
}

fn tool_of(raw: &Value) -> Option<Tool> {
    let name = raw.get("name")?.as_str()?;
    let input = raw.get("inputSchema")?.as_object()?;
    let good_name = !name.trim().is_empty()
        && name.chars().count() <= MAX_TOOL_NAME_CHARS
        && !name.chars().any(char::is_control);
    if !good_name || !describes_an_object(input) || has_bad_header_note(input) {
        return None;
    }
    let text = |value: Option<&Value>, most: usize| {
        value
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .map(|text| text.chars().take(most).collect())
    };
    let notes = raw.get("annotations");
    let title = raw
        .get("title")
        .or_else(|| notes.and_then(|notes| notes.get("title")));
    Some(Tool {
        name: name.to_owned(),
        title: text(title, MAX_TITLE_CHARS),
        description: text(raw.get("description"), MAX_DESCRIPTION_CHARS),
        input: input.clone(),
        version: version_of(raw),
        only_reads: notes
            .and_then(|notes| notes.get("readOnlyHint"))
            .and_then(Value::as_bool),
    })
}

/// Over the parts a user is shown and the notes MCP knows; the order of keys doesn't count, and what the library drops or not doesn't either.
fn version_of(raw: &Value) -> String {
    let given = |of: &Value, part: &str| of.get(part).filter(|value| !value.is_null()).map(sorted);
    let mut parts: Vec<Option<Value>> = ["name", "title", "description", "inputSchema"]
        .into_iter()
        .map(|part| given(raw, part))
        .collect();
    let notes = raw.get("annotations").unwrap_or(&Value::Null);
    parts.extend(
        [
            "title",
            "readOnlyHint",
            "destructiveHint",
            "idempotentHint",
            "openWorldHint",
        ]
        .into_iter()
        .map(|note| given(notes, note)),
    );
    sha256_hex(&serde_json::to_vec(&parts).unwrap_or_default())
}

/// The value with the keys of every object in order.
fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut pairs: Vec<(&String, &Value)> = map.iter().collect();
            pairs.sort_by_key(|(key, _)| key.as_str());
            Value::Object(
                pairs
                    .into_iter()
                    .map(|(key, value)| (key.clone(), sorted(value)))
                    .collect(),
            )
        }
        Value::Array(items) => items.iter().map(sorted).collect(),
        value => value.clone(),
    }
}

fn describes_an_object(schema: &Map<String, Value>) -> bool {
    schema
        .get("type")
        .is_none_or(|kind| kind.as_str() == Some("object"))
        && schema.get("properties").is_none_or(Value::is_object)
}

const HEADER_NOTE: &str = "x-mcp-header";

/// Whether an input wants to be sent as a header in a way the specification forbids (L3).
pub(crate) fn has_bad_header_note(schema: &Map<String, Value>) -> bool {
    schema.contains_key(HEADER_NOTE) || !notes_are_good(schema, &mut HashSet::new())
}

fn notes_are_good(schema: &Map<String, Value>, seen: &mut HashSet<String>) -> bool {
    schema.iter().all(|(key, value)| match key.as_str() {
        HEADER_NOTE => {
            let name = value.as_str().unwrap_or_default();
            let simple = schema.get("type").and_then(Value::as_str);
            !name.is_empty()
                && name.bytes().all(is_header_name_byte)
                && seen.insert(name.to_ascii_lowercase())
                && matches!(simple, Some("string" | "integer" | "boolean"))
        }
        "properties" => value.as_object().is_none_or(|properties| {
            properties
                .values()
                .all(|p| p.as_object().is_none_or(|p| notes_are_good(p, seen)))
        }),
        "default" | "const" | "enum" | "examples" => true,
        _ => !mentions_note(value),
    })
}

fn mentions_note(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.contains_key(HEADER_NOTE) || map.values().any(mentions_note),
        Value::Array(items) => items.iter().any(mentions_note),
        _ => false,
    }
}

const fn is_header_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}
