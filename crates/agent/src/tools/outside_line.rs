//! What a window gets of a use of an outside tool, read from what the log keeps of it: the line in the chat, and what was sent and came back (V2.6 MCP5 D4, D5).

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use svapna_mcp::{LeftOut, Part};
use svapna_policy::plain_name;
use svapna_protocol::{
    OutsideCut, OutsideHow, OutsideLeftOut, OutsideLine, OutsideResult, OutsideSignIn,
    ToolServerFaultKind as FaultKind,
};

use super::text::one_line;
use crate::records::OUTSIDE_FIELD;

/// The facts of a use, as its log record keeps them.
pub type Facts = Map<String, Value>;

/// The most of a name or a query on a line.
/// The largest whole number a window holds exactly.
const MAX_WINDOW_NUMBER: u64 = (1 << 53) - 1;
const MAX_LINE_CHARS: usize = 200;

/// Notes how a use ended, in the words of the wire.
pub fn ended(facts: &mut Facts, how: OutsideHow) {
    let how = serde_json::to_value(how).unwrap_or_default();
    facts.insert("how".to_owned(), how);
}

/// Notes what went wrong: svapna's own sentence, and the server's words apart from it.
pub fn told(facts: &mut Facts, fault: &str, theirs: Option<&str>) {
    facts.insert("fault".to_owned(), Value::from(fault));
    if let Some(theirs) = theirs {
        facts.insert("serverText".to_owned(), Value::from(theirs));
    }
}

/// Whether a fault is about the sign-in at a service, and whether a new sign-in would help (V2.6 MCP6 part 8).
const fn about_sign_in(fault: FaultKind) -> (bool, bool) {
    match fault {
        FaultKind::NeedsSignIn | FaultKind::SignInAgain | FaultKind::NeedsMoreRights => {
            (true, true)
        }
        FaultKind::NotPermitted => (true, false),
        _ => (false, false),
    }
}

/// Notes that a call ended for its sign-in.
pub fn refused_call(facts: &mut Facts, fault: FaultKind, server_id: &str, server: &str) {
    if about_sign_in(fault).0 {
        let fault = serde_json::to_value(fault).unwrap_or_default();
        facts.insert("faultKind".to_owned(), fault);
    }
    needs_sign_in(facts, fault, server_id, server);
}

/// Notes a server that a sign-in would help, each once.
pub fn needs_sign_in(facts: &mut Facts, fault: FaultKind, server_id: &str, server: &str) {
    if !about_sign_in(fault).1 {
        return;
    }
    let mut servers: Vec<OutsideSignIn> = as_wire(facts, "signIn").unwrap_or_default();
    servers.push(OutsideSignIn {
        server_id: server_id.to_owned(),
        server: server.to_owned(),
    });
    let servers = serde_json::to_value(servers).unwrap_or_default();
    facts.insert("signIn".to_owned(), servers);
}

/// Notes what the agent didn't get of an answer.
pub fn missing(facts: &mut Facts, parts: &[Part], cut: Option<OutsideCut>, is_empty: bool) {
    let mut left_out = OutsideLeftOut::default();
    for part in parts {
        match part {
            Part::Text(_) => {}
            Part::LeftOut { what, .. } => match what {
                LeftOut::Picture => left_out.pictures += 1,
                LeftOut::Sound => left_out.sounds += 1,
                LeftOut::File => left_out.files += 1,
            },
        }
    }
    if left_out != OutsideLeftOut::default() {
        let left_out = serde_json::to_value(left_out).unwrap_or_default();
        facts.insert("leftOut".to_owned(), left_out);
    }
    if let Some(cut) = cut {
        facts.insert(
            "cut".to_owned(),
            serde_json::to_value(cut).unwrap_or_default(),
        );
    }
    if is_empty {
        facts.insert("isEmpty".to_owned(), Value::Bool(true));
    }
}

/// How a use that never reached the server ended (the table of D4).
#[must_use]
pub fn how_of(fault: FaultKind) -> OutsideHow {
    match fault {
        FaultKind::OffOrGone
        | FaultKind::ChangedWhileWaiting
        | FaultKind::UnknownTool
        | FaultKind::NeedsSignIn
        | FaultKind::SignInAgain => OutsideHow::NotSent,
        FaultKind::ListUnreadable
        | FaultKind::KeyUnavailable
        | FaultKind::EnterKeyAgain
        | FaultKind::NeedsMoreRights
        | FaultKind::NotPermitted
        | FaultKind::SignInNotReached => OutsideHow::Failed,
        FaultKind::NotAllowed => OutsideHow::Denied,
        FaultKind::Stopped => OutsideHow::Stopped,
        _ => OutsideHow::NotStarted,
    }
}

fn as_wire<T: DeserializeOwned>(facts: &Facts, field: &str) -> Option<T> {
    serde_json::from_value(facts.get(field)?.clone()).ok()
}

fn text(record: &Facts, field: &str) -> Option<String> {
    Some(record.get(field)?.as_str()?.to_owned())
}

fn is_true(facts: &Facts, field: &str) -> bool {
    facts.get(field) == Some(&Value::Bool(true))
}

/// The line of a use in the chat.
#[must_use]
pub fn line_of(facts: &Facts) -> OutsideLine {
    let how = as_wire(facts, "how").unwrap_or_default();
    let shown = |field: &str| text(facts, field).map(|text| one_line(&text, MAX_LINE_CHARS));
    let has = |field: &str| facts.contains_key(field);
    OutsideLine {
        how,
        server: shown("server"),
        tool: shown("tool").map(|tool| plain_name(&tool)),
        query: shown("query"),
        sent: is_true(facts, "sent"),
        by_rule: has("rule") && !has("answer") && how != OutsideHow::Blocked,
        left_out: as_wire(facts, "leftOut"),
        cut: as_wire(facts, "cut"),
        is_empty: is_true(facts, "isEmpty"),
        fault: as_wire(facts, "faultKind"),
        sign_in: as_wire(facts, "signIn"),
    }
}

/// An input as the window gets it: a whole number too large for a window's numbers goes as its digits, so that it isn't shown as another one.
#[must_use]
pub fn exact(value: Value) -> Value {
    match value {
        Value::Number(number) => {
            let size = number
                .as_u64()
                .or_else(|| number.as_i64().map(i64::unsigned_abs));
            if size.is_some_and(|size| size > MAX_WINDOW_NUMBER) {
                Value::String(number.to_string())
            } else {
                Value::Number(number)
            }
        }
        Value::Array(list) => list.into_iter().map(exact).collect(),
        Value::Object(fields) => fields
            .into_iter()
            .map(|(name, value)| (name, exact(value)))
            .collect(),
        other => other,
    }
}

/// The line of a call that svapna's end cut off, from the note that it began.
#[must_use]
pub fn line_of_cut(began: &Facts, user_stop: bool) -> OutsideLine {
    let mut facts = began.clone();
    facts.insert("sent".to_owned(), Value::Bool(true));
    ended(
        &mut facts,
        if user_stop {
            OutsideHow::Stopped
        } else {
            OutsideHow::CutByRestart
        },
    );
    line_of(&facts)
}

/// What a use sent and got; the kept text only with `with_kept`. A call that was cut off has only the note that it began.
#[must_use]
pub fn result_of(log: &[Facts], call_id: &str, with_kept: bool) -> OutsideResult {
    let of_kind = |kind: &str| {
        let mut own = log.iter().rev();
        own.find(|record| {
            record.get("type").and_then(Value::as_str) == Some(kind)
                && record.get("callId").and_then(Value::as_str) == Some(call_id)
        })
    };
    let input = |args: Option<&Value>| args.filter(|input| input.is_object()).cloned().map(exact);
    let Some(record) = of_kind("toolCall") else {
        return OutsideResult {
            input: input(of_kind("started").and_then(|began| began.get("input"))),
            ..OutsideResult::default()
        };
    };
    let facts = record.get(OUTSIDE_FIELD).and_then(Value::as_object);
    let noted = |field: &str| facts.and_then(|facts| text(facts, field));
    let is_answer = facts.and_then(|facts| as_wire(facts, "how")) == Some(OutsideHow::Done);
    let is_ok = record.get("outcome").and_then(Value::as_str) == Some("ok");
    OutsideResult {
        input: input(record.get("args").and_then(|args| args.get("input"))),
        fault: noted("fault"),
        server_text: noted("serverText"),
        // What a lookup gave holds svapna's own sentences and marks.
        kept: text(record, "fullResult").filter(|_| with_kept && is_ok && is_answer),
    }
}
