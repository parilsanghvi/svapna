//! `messages.jsonl` records and the events they carry (P1.4 M5, M6, G1,
//! H13).
//!
//! One stored record is one event: the event's JSON (tagged with `type`)
//! plus the fields that are stored but never sent: `partEnd.provider`,
//! `partEnd.text`, `toolCall.provider`, `toolResult.modelCopy` and
//! `userMessage.author`. The store adds `v` and `seq`.

use serde_json::{Map, Value};
use svapna_protocol::ChatEvent;

/// The stored-only provider value of a `partEnd` or `toolCall` record
/// (P1.3 I2).
pub const PROVIDER_FIELD: &str = "provider";
/// The stored-only full text of a `partEnd` record (F6, H13).
pub const TEXT_FIELD: &str = "text";
/// The stored-only field of a `toolResult` record: the result exactly as
/// given to the model (G1).
pub const MODEL_COPY_FIELD: &str = "modelCopy";
/// The stored-only field of a `userMessage` record (P1.2 R7).
pub const AUTHOR_FIELD: &str = "author";

/// The stored-only fields of a record type (G1, H13).
#[must_use]
pub fn stored_only_fields(record_type: &str) -> &'static [&'static str] {
    match record_type {
        "partEnd" => &[PROVIDER_FIELD, TEXT_FIELD],
        "toolCall" => &[PROVIDER_FIELD],
        "toolResult" => &[MODEL_COPY_FIELD],
        "userMessage" => &[AUTHOR_FIELD, svapna_store::QUEUE_ID_FIELD],
        _ => &[],
    }
}

/// The record body for `event`, with `stored_only` fields added.
#[must_use]
pub fn record_body(event: &ChatEvent, stored_only: Map<String, Value>) -> Map<String, Value> {
    let mut body = match serde_json::to_value(event) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    body.extend(stored_only);
    body
}

/// The event a stored record carries, with `v`, `seq` and its stored-only
/// fields removed (M6, G1). `None` for a record that is not an event this
/// build knows.
#[must_use]
pub fn event_of_record(record: &Map<String, Value>) -> Option<ChatEvent> {
    let mut body = record.clone();
    body.remove("v");
    body.remove("seq");
    let kind = body
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    for field in stored_only_fields(&kind) {
        body.remove(*field);
    }
    serde_json::from_value(Value::Object(body)).ok()
}

/// The record's `seq`.
#[must_use]
pub fn seq_of_record(record: &Map<String, Value>) -> Option<u64> {
    record.get("seq").and_then(Value::as_u64)
}
