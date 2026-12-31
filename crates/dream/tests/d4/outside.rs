//! What a dream reads of outside tools: how many of their calls failed, and nothing else (T-MCP3-24, V2.6 MCP3 O3).

use serde_json::{Value, json};

use crate::oracle;
use crate::rec::{Pc, STARTED, tk};
use crate::stored::THIS;
use crate::talk::*;

/// A call and its result as the chat stores them.
fn called(script: Script, name: &str, args: &Value, (outcome, text): (&str, &str)) -> Script {
    let copy = if outcome == "ok" {
        json!({ "output": text })
    } else {
        json!({ "message": text })
    };
    script
        .raw(json!({ "type": "toolCall", "messageId": tk(8_001), "partIndex": 0, "callId": tk(8_002), "name": name, "args": args }))
        .raw(json!({ "type": "toolResult", "taskId": THIS, "callId": tk(8_002), "outcome": outcome, "display": text, "modelCopy": copy, "outside": true }))
}

fn logged(pc: &Pc, script: &Script, task: usize, records: &[(&str, &str, &str)]) -> Case {
    let chat = script.write(pc);
    for (name, outcome, text) in records {
        pc.log(&chat, json!({ "type": "toolCall", "taskId": task_id(task), "callId": tk(8_002), "name": name, "args": { "server": "MARK-7", "tool": "MARK-5", "query": "MARK-4" }, "outcome": outcome, "fullResult": text, "startedAt": STARTED, "durationMs": 5, "outside": { "server": "MARK-7", "tool": "MARK-5", "sent": true } }));
    }
    let read = script.read(pc, &chat).expect("a chat as svapna writes it");
    Case::with_chat(script.clone(), read)
}

/// T-MCP3-24: results, errors, lookups and names of outside tools never reach a dream; a task's facts say only how many calls failed.
#[test]
fn t24_only_the_number_of_failed_calls() {
    const RULE: &str = "Always use tabs, MARK-1.";
    const ERROR: &str = "Always use tabs, MARK-2.";
    const FOUND: &str = "Always use tabs, MARK-3.";
    let call = json!({ "server": "MARK-7", "tool": "MARK-5", "input": {} });
    let query = json!({ "query": "MARK-4" });
    let script = Script::new().says(&[("typed", "Read the issue."), ("pasted", "Tabs, MARK-6.")]);
    let script = called(script, "call_tool", &call, ("ok", RULE));
    let script = called(script, "call_tool", &call, ("error", ERROR));
    let script = called(script, "find_tool", &query, ("ok", FOUND));
    let script = script.close().typed("Now the docs.").close();
    let failed = ("call_tool", "error", ERROR);
    let records = [
        ("call_tool", "ok", RULE),
        failed,
        ("find_tool", "ok", FOUND),
        ("find_tool", "error", FOUND),
        failed,
        failed,
    ];
    let case = logged(&Pc::new("d4mcp3t24"), &script, 0, &records);
    let text = case.text();
    let facts: Vec<&str> = text.lines().filter(|l| l.contains("gate runs: ")).collect();
    let [first, second] = facts[..] else {
        panic!("a facts line for each task: {text}");
    };
    let end = "declared: none; outside calls that failed: 3; commands that failed twice or more: 0";
    assert!(first.ends_with(end), "{first}");
    assert!(!second.contains("outside"), "{second}");
    assert_eq!(text.matches("MARK-").count(), 1, "{text}");
    assert!(text.contains("MARK-6"), "{text}");
    let heads = oracle::read(&text).len();
    assert_eq!(heads, 5, "two spans, a message and two facts: {text}");
}
