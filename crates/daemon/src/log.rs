//! The diagnostics log (L5, K25): JSON lines appended to
//! `<svapna home>\logs\daemon.log`, written through `tracing`.
//!
//! Each event becomes one JSON object on one line, with `timestamp`,
//! `level`, `target`, `message`, and every field the event declares (a field
//! declared but not recorded, such as a `None`, is `null`). IPC lines carry
//! `conn`, `pid`, `dir`, `method` and `id`; the S3 line carries `reason`.
//! Every line is written to the file as it is logged (nothing is buffered in
//! the process), and the file is opened for appending, so no daemon
//! truncates it.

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

/// Opens the log for appending and installs it as the global `tracing`
/// subscriber. Events at `INFO` and above are written.
///
/// # Errors
///
/// Fails if the file cannot be opened or a subscriber is already set.
pub fn init(path: &Path) -> io::Result<()> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let subscriber = tracing_subscriber::registry().with(JsonFileLayer {
        file: Mutex::new(file),
    });
    tracing::subscriber::set_global_default(subscriber)
        .map_err(|_| io::Error::other("a tracing subscriber is already set"))
}

/// Writes each event as one JSON line.
struct JsonFileLayer {
    file: Mutex<File>,
}

impl<S: Subscriber> Layer<S> for JsonFileLayer {
    fn enabled(&self, metadata: &Metadata<'_>, _ctx: Context<'_, S>) -> bool {
        *metadata.level() <= Level::INFO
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
