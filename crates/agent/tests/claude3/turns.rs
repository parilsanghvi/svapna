//! Answers CL gives and requests in a few words; shared with the daemon's C3 tests.

use serde_json::{Value, json};

use crate::cl::{self, Reply, Step, seal};

/// The reasoning blocks of a request, by their signatures.
pub fn seals(body: &Value) -> Vec<String> {
    let seals = cl::blocks(body).filter_map(|(_, block)| seal(block));
    seals.map(str::to_owned).collect()
}

/// Each block of a request's messages in a few words.
pub fn shape(body: &Value) -> Vec<String> {
    let messages = cl::blocks(body).filter(|(holder, _)| ["user", "assistant"].contains(holder));
    let words = messages.map(|(role, block)| {
        let field = |name: &str| block[name].as_str().unwrap_or("?").to_owned();
        let what = match block["type"].as_str() {
            Some("text") => field("text"),
            Some("tool_use") => format!("call {}", field("id")),
            Some("tool_result") => format!("{}: {}", field("tool_use_id"), field("content")),
            _ => format!("reasoning {}", seal(block).unwrap_or("?")),
        };
        format!("{role} {what}")
    });
    words.collect()
}

/// An answer whose last events never come.
pub fn cut(blocks: &[Value]) -> Reply {
    let all = cl::events(blocks, "end_turn");
    cl::stream(&all[..all.len() - 2]).then([Step::Stall])
}

/// Claude declines after these blocks.
pub fn refusal(blocks: &[Value], why: Option<&str>) -> Reply {
    let details = why.map_or(
        Value::Null,
        |why| json!({ "type": "refusal", "category": "cyber", "explanation": why }),
    );
    let mut all = cl::events(blocks, "refusal");
    let at = all.len() - 2;
    all[at] = cl::ending("refusal", &details, &cl::usage(10, 0, 0, 5));
    cl::stream(&all)
}

/// A turn that thinks and reads one file.
pub fn reads(seal: &str, id: &str, path: &str) -> Reply {
    cl::answer(&[cl::thinking("", seal), cl::read(id, path)], "tool_use")
}

/// Claude is overloaded and says not to try again.
pub fn down() -> Reply {
    cl::overloaded().headers(&[("x-should-retry", "false")])
}

/// A turn whose call ends in the middle of its input.
pub fn broken(id: &str) -> Reply {
    let call = cl::call(id, "read_file", &json!("{\"path\": \"a.t"));
    cl::answer(&[call], "tool_use")
}

pub fn finish(id: &str) -> Reply {
    let call = cl::call(id, "finish_task", &json!({ "summary": "All of it." }));
    cl::answer(&[call], "tool_use")
}
