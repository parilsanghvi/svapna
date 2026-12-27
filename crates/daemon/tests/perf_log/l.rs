//! The diagnostics log this binary installs, read from a mark, and the field checks every case uses.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use serde_json::Value;

pub const WORKSPACE: &str = "workspace timing";
pub const PROBE: &str = "project probe timing";
pub const MODEL: &str = "model call timing";

static LOG: OnceLock<PathBuf> = OnceLock::new();
static SERIAL: Mutex<()> = Mutex::new(());

/// The real log (`log::init`), installed once for this process.
pub fn log_path() -> &'static Path {
    LOG.get_or_init(|| {
        let dir =
            std::env::temp_dir().join(format!("svapna-perf-log-{}", crate::fixture::unique()));
        std::fs::create_dir_all(dir.join("logs")).expect("log folder");
        let path = dir.join("logs").join("daemon.log");
        svapna_daemon_lib::log::init(&path).expect("diagnostics log");
        path
    })
}

/// One case at a time, so the lines after a mark are that case's own.
pub fn serial() -> MutexGuard<'static, ()> {
    let guard = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = log_path();
    guard
}

/// A place in the log.
pub struct Mark(usize);

impl Mark {
    pub fn now() -> Self {
        Self(std::fs::metadata(log_path()).map_or(0, |m| usize::try_from(m.len()).unwrap_or(0)))
    }

    /// Every line written since the mark.
    pub fn all(&self) -> Vec<Value> {
        let bytes = std::fs::read(log_path()).unwrap_or_default();
        String::from_utf8_lossy(&bytes[self.0.min(bytes.len())..])
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).unwrap_or_else(|_| panic!("not a JSON line: {l}")))
            .collect()
    }

    /// The lines since the mark with this message.
    pub fn lines(&self, message: &str) -> Vec<Value> {
        self.all()
            .into_iter()
            .filter(|v| v["message"] == message)
            .collect()
    }
}

/// A line's own fields: everything but the envelope log.rs adds.
pub fn keys(line: &Value) -> BTreeSet<String> {
    line.as_object()
        .expect("a JSON object")
        .keys()
        .filter(|k| !["timestamp", "level", "target", "message"].contains(&k.as_str()))
        .cloned()
        .collect()
}

/// The line holds exactly these fields, at INFO.
pub fn exact_keys(line: &Value, want: &[&str]) {
    let want: BTreeSet<String> = want.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(keys(line), want, "{line}");
    assert_eq!(line["level"], "INFO", "{line}");
}

/// A field as an integer, panicking otherwise.
pub fn int(line: &Value, field: &str) -> u64 {
    line[field]
        .as_u64()
        .unwrap_or_else(|| panic!("{field} is not an integer: {line}"))
}

/// Whether a `slowest_git` is a subcommand's shape: a to z and `-` only.
pub fn is_subcommand(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
}

/// Milliseconds since `start`, rounded up.
pub fn wall_ms(start: std::time::Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX) + 1
}
