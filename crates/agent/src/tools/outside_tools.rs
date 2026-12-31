//! `find_tool` and `call_tool` (V2.6 MCP3 T1 to T3): the words of the paid test, and what the system prompt says of the servers.

use std::fmt::Write as _;

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};
use svapna_protocol::{ToolServerArg, ToolServerSetup};
use svapna_provider::ToolDeclaration;

/// `find_tool`'s name.
pub const FIND_TOOL: &str = "find_tool";
/// `call_tool`'s name.
pub const CALL_TOOL: &str = "call_tool";

/// Both declarations, sent after every other of a task that has them.
#[must_use]
pub fn declarations() -> Vec<ToolDeclaration> {
    vec![
        ToolDeclaration {
            name: FIND_TOOL.to_owned(),
            description: "Look up tools of the outside servers, or search and read the rest of a large result. For tools: give a query that says in a few words what the tool should do, or a tool's exact name; the answer has the best matches with their inputs. For a kept result: give its id as result, and either a query to search it or a position to read from.".to_owned(),
            parameters: json!({"type": "object", "properties": {
                "query": {"type": "string", "description": "What the tool should do, or the words to look for in a kept result."},
                "result": {"type": "string", "description": "The id of a kept result."},
                "position": {"type": "integer", "description": "Read the kept result from this character on."}
            }}),
        },
        ToolDeclaration {
            name: CALL_TOOL.to_owned(),
            description: "Call one tool of an outside server, with the inputs its description from find_tool asks for.".to_owned(),
            parameters: json!({"type": "object", "properties": {
                "server": {"type": "string"},
                "tool": {"type": "string", "description": "The tool's exact name."},
                "input": {"type": "object", "description": "The tool's inputs, as its description says.", "additionalProperties": true}
            }, "required": ["server", "tool", "input"]}),
        },
    ]
}

/// A placeholder of a vendor's docs that nobody filled in, as the app's reader of a pasted block finds it (MCP1 B3).
static PLACEHOLDER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\$\{[^}]*\}|<[A-Za-z][^<>]*>|(^|[=:\s])\$[A-Za-z_]\w*").ok());

/// The plain fields of a server that still hold a placeholder; a kept value isn't looked at.
#[must_use]
pub fn still_to_fill_in(setup: &ToolServerSetup) -> Vec<String> {
    let has_one = |text: &str| PLACEHOLDER.as_ref().is_some_and(|p| p.is_match(text));
    let is_open = |arg: &ToolServerArg| matches!(arg, ToolServerArg::Text(text) if has_one(text));
    match setup {
        ToolServerSetup::Service {
            address, headers, ..
        } => {
            let address = super::input_paths::percent_decoded(address);
            let is_open_address = address.is_some_and(|address| has_one(&address));
            let headers = headers.iter().filter(|header| is_open(&header.value));
            is_open_address
                .then(|| "address".to_owned())
                .into_iter()
                .chain(headers.map(|header| header.name.clone()))
                .collect()
        }
        ToolServerSetup::Program { command, args, env } => {
            let args = args.iter().enumerate();
            let args = args.filter(|(_, arg)| is_open(arg));
            let env = env.iter().filter(|value| is_open(&value.value));
            has_one(command)
                .then(|| "command".to_owned())
                .into_iter()
                .chain(args.map(|(i, _)| format!("argument {}", i + 1)))
                .chain(env.map(|value| value.name.clone()))
                .collect()
        }
    }
}

/// What a `find_tool` call asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Find {
    /// Tools that fit these words.
    Tools(String),
    /// The places in a kept result that fit these words.
    Search { result: String, query: String },
    /// A kept result from this character on.
    Read { result: String, position: usize },
}

/// Reads a `find_tool` call; the error is the sentence for the agent (S6).
/// # Errors
/// An input of the wrong type, or a combination that says two things.
pub fn find_args(args: &Map<String, Value>) -> Result<Find, String> {
    let text = |name: &str| match args.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.trim().to_owned()).filter(|t| !t.is_empty())),
        Some(_) => Err(format!(
            "invalid arguments for {FIND_TOOL}: {name} must be a text"
        )),
    };
    let (query, result) = (text("query")?, text("result")?);
    let position = match args.get("position") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or_else(|| {
                    format!("invalid arguments for {FIND_TOOL}: position must be a whole number from 0 on")
                })?,
        ),
    };
    match (result, query, position) {
        (Some(_), Some(_), Some(_)) => {
            Err("Give either a query or a position for a kept result, not both.".to_owned())
        }
        (Some(result), Some(query), None) => Ok(Find::Search { result, query }),
        (Some(result), None, position) => Ok(Find::Read {
            result,
            position: position.unwrap_or(0),
        }),
        (None, _, Some(_)) => Err("A position needs the id of a kept result.".to_owned()),
        (None, query, None) => Ok(Find::Tools(query.unwrap_or_default())),
    }
}

/// A name in quotes that it can't end, with codes for what can't be seen (V2.6 MCP5 B2).
#[must_use]
pub fn quoted(name: &str) -> String {
    let mut seen = String::with_capacity(name.len());
    for c in name.chars() {
        if svapna_mcp::is_hidden(c) && !c.is_control() {
            let _ = write!(seen, "<U+{:04X}>", u32::from(c));
        } else {
            seen.push(c);
        }
    }
    Value::from(seen).to_string()
}

/// What a `call_tool` call asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct CallArgs {
    /// The server's name as the user typed it.
    pub server: String,
    /// The tool's exact name.
    pub tool: String,
    /// The tool's inputs.
    pub input: Map<String, Value>,
}

/// Reads a `call_tool` call; the error is the sentence for the agent.
/// # Errors
/// A missing input, one of the wrong type, or one that isn't known.
pub fn call_args(args: &Map<String, Value>) -> Result<CallArgs, String> {
    let bad = |what: &str| format!("invalid arguments for {CALL_TOOL}: {what}");
    if let Some(name) = args
        .keys()
        .find(|name| !matches!(name.as_str(), "server" | "tool" | "input"))
    {
        let name = quoted(&super::text::one_line(name, 80));
        return Err(bad(&format!(
            "{name} is not known here; a tool's own inputs go into input"
        )));
    }
    let text = |name: &str| {
        args.get(name)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| bad(&format!("{name} must be a text")))
    };
    let input = args
        .get("input")
        .and_then(Value::as_object)
        .ok_or_else(|| bad("input must be an object"))?;
    Ok(CallArgs {
        server: text("server")?,
        tool: text("tool")?,
        input: input.clone(),
    })
}
