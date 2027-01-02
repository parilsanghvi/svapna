//! `messages.jsonl` records: one event plus stored-only fields that are never sent (P1.4 M5, M6, G1).

use serde_json::{Map, Value};
use svapna_protocol::ChatEvent;

/// The stored-only provider value of a `partEnd` or `toolCall` record (P1.3 I2).
pub const PROVIDER_FIELD: &str = "provider";
/// The stored-only full text of a `partEnd` record (F6, H13).
pub const TEXT_FIELD: &str = "text";
/// The stored-only field of a `toolResult` record: the result exactly as given to the model (G1).
pub const MODEL_COPY_FIELD: &str = "modelCopy";
/// The stored-only field of a failed `toolResult` record: whether the user's Stop ended it (P1.5 S3).
pub const STOPPED_FIELD: &str = "stoppedByUser";
/// The stored-only field of a `messageEnded` record: what its `finishReason` means (Claude C1 N9); a record without it is Gemini's.
pub const FINISH_KIND_FIELD: &str = "finishKind";
/// The stored-only field of a `messageStarted` record: the model that was called (Claude C3 M4).
pub const MODEL_FIELD: &str = "model";
/// The field of a `modelCall` log record and a task's open record: the thinking level sent, null for a model without any (TH11, TH12).
pub const THINKING_FIELD: &str = "thinkingLevel";
/// The `finishReason` of a message whose model declined to answer (Claude C3 D2).
pub const DECLINED: &str = "declined";
/// The `finishReason` of a message dropped for another model before anything of it came (Claude C4 S3).
pub const MODEL_LEFT: &str = "modelChanged";
/// The stored-only field of a `userMessage` record (P1.2 R7).
pub const AUTHOR_FIELD: &str = "author";
/// The field of a `toolResult` whose text came from outside, and of its log records; dreams never read one (V2.6 MCP3 O3).
pub const OUTSIDE_FIELD: &str = "outside";
/// The `type` of a `/remember`'s record; nothing that builds a context may read one (V2.5 D9 M1).
pub const REMEMBERED_TYPE: &str = "remembered";
/// The stored-only field of a `remembered` record: the chat's latest task then (V2.5 D9 W5).
pub const REMEMBERED_TASK_FIELD: &str = "taskId";

/// The stored-only fields of a record type (G1, H13).
#[must_use]
pub fn stored_only_fields(record_type: &str) -> &'static [&'static str] {
    match record_type {
        "partEnd" => &[PROVIDER_FIELD, TEXT_FIELD],
        "toolCall" => &[PROVIDER_FIELD],
        "messageStarted" => &[MODEL_FIELD],
        "messageEnded" => &[FINISH_KIND_FIELD],
        "toolResult" => &[
            MODEL_COPY_FIELD,
            STOPPED_FIELD,
            crate::auto::book::ACTION_FIELD,
            crate::gate::GATE_FIELD,
            crate::gate::GATE_FAILURE_FIELD,
            crate::memory::MEMORY_FIELD,
            crate::memory::AT_FIELD,
        ],
        "gateStarted" => &crate::gate::STARTED_FIELDS,
        "gateCardAnswered" => &crate::gate::ANSWERED_FIELDS,
        "autoVerdict" => &[
            crate::auto::book::VERDICT_KEY_FIELD,
            crate::auto::book::VERDICT_SUMMARY_FIELD,
        ],
        "userMessage" => &[AUTHOR_FIELD, svapna_store::QUEUE_ID_FIELD],
        "taskFinished" | "taskDiscarded" => &[crate::task::MIRROR_FIELD],
        "reviewCard" => &[crate::workspace::review::RISKY_PATHS_FIELD],
        "harnessNote" => &crate::workspace::NOTE_FIELDS,
        "planProposed" => &[crate::plan::CALL_FIELD],
        "historySummarised" => &[
            crate::summary::WORDS_FIELD,
            crate::summary::TASK_START_FIELD,
        ],
        REMEMBERED_TYPE => &[REMEMBERED_TASK_FIELD],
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

/// The event a stored record carries, without `v`, `seq` and stored-only fields (M6, G1).
#[must_use]
pub fn event_of_record(record: &Map<String, Value>) -> Option<ChatEvent> {
    event_of_record_owned(record.clone())
}

/// As [`event_of_record`], taking the record so nothing is cloned.
#[must_use]
pub fn event_of_record_owned(mut record: Map<String, Value>) -> Option<ChatEvent> {
    record.remove("v");
    record.remove("seq");
    record.remove(svapna_store::STORED_AT_FIELD);
    let stored_only = stored_only_fields(
        record
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    );
    for field in stored_only {
        record.remove(*field);
    }
    serde_json::from_value(Value::Object(record)).ok()
}

/// When the record was stored (UI-2 TM1); `None` in one from before that.
#[must_use]
pub fn stored_at_of_record(record: &Map<String, Value>) -> Option<String> {
    record
        .get(svapna_store::STORED_AT_FIELD)
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// The record's `seq`.
#[must_use]
pub fn seq_of_record(record: &Map<String, Value>) -> Option<u64> {
    record.get("seq").and_then(Value::as_u64)
}
