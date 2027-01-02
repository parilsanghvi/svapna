//! The diagnostics log (L5, K25): unbuffered JSON lines appended to `<svapna home>\logs\daemon.log` through `tracing`.

use std::fs::{File, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde_json::{Map, Number, Value};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Metadata, Subscriber};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::{FormatTime, SystemTime};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt as _};

/// Opens the log for appending and installs it as the global `tracing` subscriber at `INFO`.
/// # Errors
/// Fails if the file cannot be opened or a subscriber is already set.
pub fn init(path: &Path) -> io::Result<()> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let subscriber = tracing_subscriber::registry().with(JsonFileLayer {
        file: Mutex::new(file),
    });
    tracing::subscriber::set_global_default(subscriber)
        .map_err(|_| io::Error::other("a tracing subscriber is already set"))
}

/// Whether an event comes from `brush_parser`, whose events stay out of the diagnostics log (P2.4 L10).
#[must_use]
pub fn is_parser_target(target: &str) -> bool {
    target == "brush_parser" || target.starts_with("brush_parser::")
}

/// Whether an event comes from the MCP library or the sign-in library under it, whose events hold addresses, a server's own words, codes and tokens; all stay out of the diagnostics log (V2.6 MCP2 part 10, MCP6 W3).
#[must_use]
pub fn is_tool_library_target(target: &str) -> bool {
    let of = |library: &str| {
        let rest = target.strip_prefix(library);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
    };
    of("rmcp") || of("oauth2")
}

/// Writes each event as one JSON line.
struct JsonFileLayer {
    file: Mutex<File>,
}

impl<S: Subscriber> Layer<S> for JsonFileLayer {
    fn enabled(&self, metadata: &Metadata<'_>, _ctx: Context<'_, S>) -> bool {
        // P2.4 L10: the shell parser's own events can carry command text.
        *metadata.level() <= Level::INFO
            && !is_parser_target(metadata.target())
            && !is_tool_library_target(metadata.target())
    }

    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let meta = event.metadata();
        let mut map = Map::new();
        let mut timestamp = String::new();
        if SystemTime
            .format_time(&mut Writer::new(&mut timestamp))
            .is_ok()
        {
            map.insert("timestamp".to_owned(), Value::String(timestamp));
        }
        map.insert(
            "level".to_owned(),
            Value::String(meta.level().as_str().to_owned()),
        );
        map.insert("target".to_owned(), Value::String(meta.target().to_owned()));
        for field in meta.fields() {
            map.insert(field.name().to_owned(), Value::Null);
        }
        event.record(&mut JsonVisitor(&mut map));
        let Ok(mut line) = serde_json::to_vec(&Value::Object(map)) else {
            return;
        };
        line.push(b'\n');
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        // One write per line: appends from several daemons never interleave.
        let _ = file.write_all(&line);
    }
}

/// Records event fields into a JSON object.
struct JsonVisitor<'a>(&'a mut Map<String, Value>);

impl JsonVisitor<'_> {
    fn put(&mut self, field: &Field, value: Value) {
        self.0.insert(field.name().to_owned(), value);
    }
}

impl Visit for JsonVisitor<'_> {
    fn record_f64(&mut self, field: &Field, value: f64) {
        self.put(
            field,
            Number::from_f64(value).map_or(Value::Null, Value::Number),
        );
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.put(field, Value::Number(value.into()));
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.put(field, Value::Number(value.into()));
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.put(field, Value::Bool(value));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.put(field, Value::String(value.to_owned()));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.put(field, Value::String(format!("{value:?}")));
    }
}
