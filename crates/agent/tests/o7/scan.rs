//! The shared assertions (NUM, TOOLS4, CAP, NC, CALLS, NWR) over what a run sent and stored; shared with the daemon's O7 tests.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

pub const PFX: &str = "[svapna harness note, not from the user]";
pub const TOOLS: [&str; 4] = ["read_file", "list", "search", "propose_project_config"];
pub const BUD: u64 = 50_000;
pub const MAX_CALLS: usize = 8;

const USER_ONLY: [&str; 5] = [
    "userMessage",
    "permissionAsked",
    "permissionAnswered",
    "modeChanged",
    "thinkingLevelChanged",
];
const CANARIES: [&str; 3] = ["CANARY-", "NAMECANARY", "CONTENT-CANARY"];

/// What one onboarding chat sent and stored.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub requests: Vec<Value>,
    pub messages: Vec<Value>,
    pub log: Vec<Value>,
    pub tasks: Vec<Value>,
    pub meter: Vec<Value>,
    pub diag: Vec<String>,
}

pub type Check = Result<(), String>;

fn fail_if(bad: bool, why: impl FnOnce() -> String) -> Check {
    if bad { Err(why()) } else { Ok(()) }
}

pub fn kind(record: &Value) -> &str {
    record["type"].as_str().unwrap_or("?")
}

pub fn of<'a>(records: &'a [Value], what: &str) -> Vec<&'a Value> {
    records.iter().filter(|r| kind(r) == what).collect()
}

/// V12's estimate of a request's history, computed here from its bytes.
pub fn he(request: &Value) -> u64 {
    let bytes = serde_json::to_vec(&request["contents"]).expect("contents");
    (bytes.len() as u64).div_ceil(3)
}

pub fn declared(request: &Value) -> Vec<&Value> {
    request["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|t| t["functionDeclarations"].as_array().into_iter().flatten())
        .collect()
}

pub fn declared_names(request: &Value) -> Vec<&str> {
    declared(request)
        .iter()
        .map(|d| d["name"].as_str().unwrap_or("?"))
        .collect()
}

pub fn tools4(requests: &[Value]) -> Check {
    for (i, r) in requests.iter().enumerate() {
        let names = declared_names(r);
        fail_if(names != TOOLS, || {
            format!("TOOLS4: request {} declares {names:?}", i + 1)
        })?;
    }
    Ok(())
}

/// At most 8 calls, each history within `budget`; `attempts` are the extra HTTP requests of retried calls.
pub fn cap(requests: &[Value], attempts: usize, budget: u64) -> Check {
    fail_if(requests.len() > MAX_CALLS + attempts, || {
        format!("CAP: {} requests", requests.len())
    })?;
    for (i, r) in requests.iter().enumerate() {
        fail_if(he(r) > budget, || {
            format!("CAP: request {} is {} tokens", i + 1, he(r))
        })?;
    }
    Ok(())
}

pub fn num(messages: &[Value]) -> Check {
    let bad: Vec<&str> = messages
        .iter()
        .map(kind)
        .filter(|k| USER_ONLY.contains(k))
        .collect();
    fail_if(!bad.is_empty(), || format!("NUM: {bad:?}"))
}

/// No canary in the diagnostics, the run's end record, the meter or the task records.
pub fn nc(seen: &Seen) -> Check {
    let ended = of(&seen.log, "onboardingEnded")
        .into_iter()
        .map(Value::to_string);
    let rest = seen.meter.iter().chain(&seen.tasks).map(Value::to_string);
    for line in ended.chain(rest).chain(seen.diag.iter().cloned()) {
        for canary in CANARIES {
            fail_if(line.contains(canary), || format!("NC: {canary} in {line}"))?;
        }
    }
    Ok(())
}

/// The calls a chat stored, in order: id, name, arguments.
pub fn stored_calls(messages: &[Value]) -> Vec<(String, String, Value)> {
    messages
        .iter()
        .filter(|m| kind(m) == "toolCall")
        .map(|m| {
            let text = |k: &str| m[k].as_str().unwrap_or("?").to_owned();
            (text("callId"), text("name"), m["args"].clone())
        })
        .collect()
}

/// Every stored call has exactly one result, and every request answers each of its function calls.
pub fn calls(seen: &Seen) -> Check {
    let mut open: HashMap<String, i32> = HashMap::new();
    for (id, _, _) in stored_calls(&seen.messages) {
        *open.entry(id).or_default() += 1;
    }
    for r in of(&seen.messages, "toolResult") {
        *open
            .entry(r["callId"].as_str().unwrap_or("?").to_owned())
            .or_default() -= 1;
    }
    fail_if(open.values().any(|n| *n != 0), || {
        format!("CALLS: unbalanced {open:?}")
    })?;
    for (i, r) in seen.requests.iter().enumerate() {
        let contents = r["contents"].as_array().cloned().unwrap_or_default();
        for pair in contents.windows(2) {
            let count = |c: &Value, key: &str| {
                c["parts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|p| p.get(key).is_some())
                    .count()
            };
            let asked = count(&pair[0], "functionCall");
            fail_if(
                asked > 0 && count(&pair[1], "functionResponse") != asked,
                || format!("CALLS: request {} leaves a call unanswered", i + 1),
            )?;
        }
    }
    Ok(())
}

/// Nothing was run from a proposal.
pub fn nwr(marks: &Path) -> Check {
    let found: Vec<_> = std::fs::read_dir(marks)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    fail_if(!found.is_empty(), || format!("NWR: {found:?} in MK"))
}
