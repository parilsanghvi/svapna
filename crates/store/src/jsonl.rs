//! Append-only JSONL: a torn last line is skipped on read and cut to `<file>.torn` before an append; other bad lines fail (R1 to R4, S2 to S5, S29, S36).

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead as _, BufReader, Read as _, Seek as _, SeekFrom, Write as _};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use serde_json::{Map, Value};

use crate::clock::rfc3339_utc;
use crate::error::StoreError;
use crate::fsx::{self, Op, retry};

/// The schema version this build writes (R1).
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

/// A JSON object on line `number` whose `v` is not this build's is `NewerFormat` or `CorruptLine` (R1, R4).
fn check_record(file: &Path, number: usize, record: &Map<String, Value>) -> Result<(), StoreError> {
    match check_version(record) {
        Ok(()) => Ok(()),
        Err(Some(version)) => Err(StoreError::NewerFormat {
            file: file.to_path_buf(),
            version,
        }),
        Err(None) => Err(StoreError::CorruptLine {
            file: file.to_path_buf(),
            line: number,
        }),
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
        check_record(file, number, &record)?;
        lines.push(Line { number, record });
    }
    Ok(Parsed { lines, tail })
}

/// How much a streaming pass reads at a time.
const STREAM_CHUNK: usize = 64 * 1024;

/// What a streaming pass found: how the file ends and how many bytes it read.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Streamed {
    pub(crate) tail: Tail,
    pub(crate) len: u64,
}

/// [`parse`]'s rules, errors and line numbers, one line in memory at a time; `visit` gets each record with its line number. A missing file is `Ok(None)`.
pub(crate) fn stream(
    file: &Path,
    mut visit: impl FnMut(usize, Map<String, Value>),
) -> Result<Option<Streamed>, StoreError> {
    let handle = match retry(Op::Open, || File::open(file)) {
        Ok(handle) => handle,
        Err(e) if e.is_not_found() => return Ok(None),
        Err(e) => return Err(e.into_store(file)),
    };
    let mut reader = BufReader::with_capacity(STREAM_CHUNK, handle);
    let mut line = Vec::new();
    let mut number = 0;
    let mut offset = 0;
    let mut ends_in_newline = true;
    // A non-object line is torn if it is the last non-blank one, else corrupt: (line number, start byte).
    let mut torn: Option<(usize, usize)> = None;
    loop {
        line.clear();
        let read = reader
            .read_until(b'\n', &mut line)
            .map_err(|e| StoreError::io(file, e))?;
        if read == 0 {
            break;
        }
        let start = offset;
        offset += read;
        number += 1;
        let raw = line.strip_suffix(b"\n");
        ends_in_newline = raw.is_some();
        let raw = raw.unwrap_or(&line[..]);
        if is_blank(raw) {
            continue;
        }
        if let Some((at, _)) = torn {
            return Err(StoreError::CorruptLine {
                file: file.to_path_buf(),
                line: at,
            });
        }
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        let Ok(Value::Object(record)) = serde_json::from_slice::<Value>(raw) else {
            torn = Some((number, start));
            continue;
        };
        check_record(file, number, &record)?;
        visit(number, record);
    }
    let tail = match torn {
        Some((_, good_len)) => Tail::Torn { good_len },
        None if ends_in_newline => Tail::Clean,
        None => Tail::MissingNewline,
    };
    Ok(Some(Streamed {
        tail,
        len: u64::try_from(offset).unwrap_or(u64::MAX),
    }))
}

/// Gives `visit` each record that can be read until it breaks, one line in memory at a time, and answers how many can't be; a missing file has none.
pub(crate) fn scan_readable(
    file: &Path,
    mut visit: impl FnMut(Map<String, Value>) -> ControlFlow<()>,
) -> Result<usize, StoreError> {
    let handle = match retry(Op::Open, || File::open(file)) {
        Ok(handle) => handle,
        Err(e) if e.is_not_found() => return Ok(0),
        Err(e) => return Err(e.into_store(file)),
    };
    let mut reader = BufReader::with_capacity(STREAM_CHUNK, handle);
    let mut line = Vec::new();
    let mut unreadable = 0;
    loop {
        line.clear();
        let read = reader
            .read_until(b'\n', &mut line)
            .map_err(|e| StoreError::io(file, e))?;
        if read == 0 {
            return Ok(unreadable);
        }
        let raw = line.strip_suffix(b"\n").unwrap_or(&line[..]);
        if is_blank(raw) {
            continue;
        }
        match serde_json::from_slice::<Value>(raw) {
            Ok(Value::Object(record)) if check_version(&record).is_ok() => {
                if visit(record).is_break() {
                    return Ok(unreadable);
                }
            }
            _ => unreadable += 1,
        }
    }
}

/// A missing file is empty; a failed load forgets the checked length so the next append fails the same way (R3, S5).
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

/// Per file, the length the store last left it at, so the full check runs only first and after outside changes.
#[derive(Debug, Default)]
pub(crate) struct Checked {
    lens: Mutex<HashMap<PathBuf, u64>>,
    #[cfg(feature = "test-support")]
    tail_checks: Mutex<HashMap<PathBuf, u64>>,
}

impl Checked {
    pub(crate) fn get(&self, file: &Path) -> Option<u64> {
        self.lens
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(file)
            .copied()
    }

    fn set(&self, file: &Path, len: Option<u64>) {
        let mut map = self.lens.lock().unwrap_or_else(PoisonError::into_inner);
        match len {
            Some(len) => map.insert(file.to_path_buf(), len),
            None => map.remove(file),
        };
    }

    /// Holds `file` as checked at `len` bytes, after a load found it clean (R3-1).
    pub(crate) fn mark(&self, file: &Path, len: u64) {
        self.set(file, Some(len));
    }

    /// Forgets `file` (it was deleted).
    pub(crate) fn forget(&self, file: &Path) {
        self.set(file, None);
    }

    #[cfg(feature = "test-support")]
    fn count_tail_check(&self, file: &Path) {
        *self
            .tail_checks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(file.to_path_buf())
            .or_default() += 1;
    }

    /// How many full checks appends ran on `file` (test-only).
    #[cfg(feature = "test-support")]
    pub(crate) fn tail_checks(&self, file: &Path) -> u64 {
        self.tail_checks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(file)
            .copied()
            .unwrap_or_default()
    }
}

/// Appends one line, creating the file and folder if missing, after the full check when needed; a checked file's folder is not checked again (D6).
pub(crate) fn append(
    checked: &Checked,
    file: &Path,
    record: &impl serde::Serialize,
    now: SystemTime,
) -> Result<(), StoreError> {
    let mut line =
        serde_json::to_vec(record).map_err(|e| StoreError::io(file, std::io::Error::other(e)))?;
    line.push(b'\n');
    let held = checked.get(file);
    if held.is_none()
        && let Some(dir) = file.parent()
    {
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
    if held != Some(len) {
        checked.forget(file);
        #[cfg(feature = "test-support")]
        checked.count_tail_check(file);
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

/// Written before the main file is truncated, so a crash in between at worst duplicates bytes (S4).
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
