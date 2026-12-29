//! BODY: no request of any role holds a field or a value that UI-2 made for the window.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::support::Req;

/// The new fields by their names on the wire and on disk.
pub const NEW: [&str; 5] = [
    "storedAt",
    "label",
    "failedOutput",
    "unknownCalls",
    "filesMore",
];

/// Every request has none of the new keys, a call's own arguments aside, and no label or stored time from `records`.
#[track_caller]
pub fn body(requests: &[Req], records: &[Value]) {
    assert!(!requests.is_empty(), "BODY: no request to look at");
    let made = made(records);
    assert!(!made.is_empty(), "BODY: the records hold no time");
    for (i, r) in requests.iter().enumerate() {
        clean(&r.body, &made, &format!("BODY: request {i} to {}", r.path));
    }
}

/// The labels and stored times of `records`.
pub fn made(records: &[Value]) -> BTreeSet<String> {
    records
        .iter()
        .flat_map(|r| [&r["label"], &r["storedAt"]])
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

#[track_caller]
pub fn clean(v: &Value, made: &BTreeSet<String>, at: &str) {
    match v {
        Value::Object(map) => {
            for (key, item) in map {
                assert!(!NEW.contains(&key.as_str()), "{at}: the key {key}: {v}");
                if key == "functionCall" {
                    continue;
                }
                clean(item, made, at);
            }
        }
        Value::Array(items) => items.iter().for_each(|i| clean(i, made, at)),
        Value::String(s) => {
            let held = made.iter().find(|m| s.contains(m.as_str()));
            assert_eq!(held, None, "{at}: {s}");
        }
        _ => {}
    }
}
