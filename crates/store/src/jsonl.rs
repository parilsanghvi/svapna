//! Append-only JSONL files (R1 to R4, R3-1, S2 to S5, S29, S36).
//!
//! Reading: blank lines (only spaces or tabs) are skipped and a CRLF ending
//! is accepted. Every record is a JSON object with an integer `v`. The last
//! non-blank line is "torn" when it is not a valid JSON object; it is
//! skipped, with a diagnostics warning naming the file. Any other bad line
//! fails the whole file with its 1-based line number. A higher `v` than
//! known fails as "newer format".
//!
//! Appending: before the first append to a file in this process (and again
//! whenever the file changed behind the store's back), the whole file is
//! checked as above, so an append to a corrupt or newer-format file fails
//! with the same error. A torn last line is cut: its bytes go to
//! `<file>.torn` after a header line with the UTC time, then the file is
//! truncated to the last good newline. A valid last record missing only
//! its `\n` gets it first. Each append writes one complete line ending in
//! `\n` and hands it to the operating system before returning.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use serde_json::{Map, Value};

use crate::clock::rfc3339_utc;
use crate::error::StoreError;
use crate::fsx::{self, Op, retry};

/// The schema version every record and whole file written by this build
/// carries (R1).
pub const SCHEMA_VERSION: u64 = 1;

/// One record and its 1-based line number.
#[derive(Debug, Clone)]
pub(crate) struct Line {
    pub(crate) number: usize,
    pub(crate) record: Map<String, Value>,
}

/// How a file ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tail {
    /// Empty, or the last line ends in `\n`.
    Clean,
    /// The last record is valid but has no `\n`.
    MissingNewline,
    /// The last non-blank line is torn; the good content ends at this byte.
    Torn { good_len: usize },
}

/// A parsed file.
#[derive(Debug, Clone)]
pub(crate) struct Parsed {
    pub(crate) lines: Vec<Line>,
    pub(crate) tail: Tail,
}

fn is_blank(line: &[u8]) -> bool {
    line.iter().all(|&b| b == b' ' || b == b'\t' || b == b'\r')
}

/// Checks a record's `v` (R1). `Err(None)` means the line is not a record.
fn check_version(record: &Map<String, Value>) -> Result<(), Option<u64>> {
    match record.get("v").and_then(Value::as_u64) {
        Some(v) if v > SCHEMA_VERSION => Err(Some(v)),
        Some(v) if v >= 1 => Ok(()),
        _ => Err(None),
    }
}

/// Parses the bytes of `file`.
pub(crate) fn parse(file: &Path, bytes: &[u8]) -> Result<Parsed, StoreError> {
    // (start, end without the newline) of every line.
    let mut spans = Vec::new();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            spans.push((start, i));
            start = i + 1;
        }
    }
    if start < bytes.len() {
        spans.push((start, bytes.len()));
    }
    let last = spans.iter().rposition(|&(s, e)| !is_blank(&bytes[s..e]));
    let mut lines = Vec::new();
    let mut tail = if bytes.last().is_none_or(|&b| b == b'\n') {
        Tail::Clean
    } else {
        Tail::MissingNewline
    };
    for (index, &(s, e)) in spans.iter().enumerate() {
        let raw = &bytes[s..e];
        if is_blank(raw) {
            continue;
        }
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        let number = index + 1;
        let record = match serde_json::from_slice::<Value>(raw) {
            Ok(Value::Object(map)) => map,
            _ if Some(index) == last => {
                tail = Tail::Torn { good_len: s };
                break;
            }
            _ => {
                return Err(StoreError::CorruptLine {
                    file: file.to_path_buf(),
                    line: number,
                });
            }
        };
        match check_version(&record) {
            Ok(()) => {}
            Err(Some(version)) => {
                return Err(StoreError::NewerFormat {
                    file: file.to_path_buf(),
                    version,
                });
            }
            Err(None) => {
                return Err(StoreError::CorruptLine {
                    file: file.to_path_buf(),
                    line: number,
                });
            }
        }
        lines.push(Line { number, record });
    }
    Ok(Parsed { lines, tail })
}

/// Loads `file`. A missing file is empty. A torn last line is skipped with
/// a diagnostics warning naming the file (R3). A load that fails on a bad
/// record makes the store forget the file's checked length, so the next
/// append checks it in full and fails the same way (S5).
pub(crate) fn load(checked: &Checked, file: &Path) -> Result<Parsed, StoreError> {
    let Some(bytes) = fsx::read_file(file)? else {
        return Ok(Parsed {
            lines: Vec::new(),
            tail: Tail::Clean,
        });
    };
    let parsed = parse(file, &bytes).inspect_err(|_| checked.forget(file))?;
    if matches!(parsed.tail, Tail::Torn { .. }) {
        tracing::warn!(file = %file.display(), "skipped a torn last line");
    }
    Ok(parsed)
}

/// The `.torn` file kept next to `file` (R3-1, S4).
#[must_use]
pub fn torn_path(file: &Path) -> PathBuf {
    let mut name = file
        .file_name()
        .map_or_else(std::ffi::OsString::new, std::ffi::OsStr::to_os_string);
    name.push(".torn");
    file.with_file_name(name)
}

/// Remembers, per file, the length the store last left it at, so the full
/// check runs only before the first append and after outside changes.
#[derive(Debug, Default)]
pub(crate) struct Checked(Mutex<HashMap<PathBuf, u64>>);

impl Checked {
    fn get(&self, file: &Path) -> Option<u64> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(file)
            .copied()
    }

    fn set(&self, file: &Path, len: Option<u64>) {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match len {
            Some(len) => map.insert(file.to_path_buf(), len),
            None => map.remove(file),
        };
    }

    /// Forgets `file` (it was deleted).
    pub(crate) fn forget(&self, file: &Path) {
        self.set(file, None);
    }
}

/// Appends `record` (serialised as one line) to `file`, creating it and its
/// folder if missing, after the checks described in the module docs.
pub(crate) fn append(
    checked: &Checked,
    file: &Path,
    record: &impl serde::Serialize,
    now: SystemTime,
) -> Result<(), StoreError> {
    let mut line =
        serde_json::to_vec(record).map_err(|e| StoreError::io(file, std::io::Error::other(e)))?;
    line.push(b'\n');
    if let Some(dir) = file.parent() {
        fsx::create_dir_all(dir)?;
    }
    let mut handle = retry(Op::Open, || {
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(file)
    })
    .map_err(|e| e.into_store(file))?;
    let io_err = |e| StoreError::io(file, e);
    let len = handle.metadata().map_err(io_err)?.len();
    let mut prefix: &[u8] = b"";
    if checked.get(file) != Some(len) {
        checked.forget(file);
        let mut bytes = Vec::new();
        handle.read_to_end(&mut bytes).map_err(io_err)?;
        let parsed = parse(file, &bytes)?;
        match parsed.tail {
            Tail::Clean => {}
            Tail::MissingNewline => prefix = b"\n",
            Tail::Torn { good_len } => {
                keep_torn_bytes(file, &bytes[good_len..], now)?;
                handle
                    .set_len(u64::try_from(good_len).unwrap_or(u64::MAX))
                    .map_err(io_err)?;
                tracing::warn!(file = %file.display(), "cut a torn last line before appending");
            }
        }
    }
    handle.seek(SeekFrom::End(0)).map_err(io_err)?;
    let mut out = Vec::with_capacity(prefix.len() + line.len());
    out.extend_from_slice(prefix);
    out.extend_from_slice(&line);
    handle.write_all(&out).map_err(io_err)?;
    let new_len = handle.stream_position().map_err(io_err)?;
    checked.set(file, Some(new_len));
    Ok(())
}

/// Appends cut bytes to `<file>.torn` after a header line with the UTC time
/// (S4). Written before the main file is truncated, so a crash in between
/// at worst duplicates bytes there.
fn keep_torn_bytes(file: &Path, cut: &[u8], now: SystemTime) -> Result<(), StoreError> {
    let torn = torn_path(file);
    let mut out = format!("torn at {}\n", rfc3339_utc(now)).into_bytes();
    out.extend_from_slice(cut);
    if !cut.ends_with(b"\n") {
        out.push(b'\n');
    }
    retry(Op::Open, || {
        let mut f = OpenOptions::new().append(true).create(true).open(&torn)?;
        f.write_all(&out)?;
        f.sync_all()
    })
    .map_err(|e| e.into_store(&torn))
}
