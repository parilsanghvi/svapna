//! Append-only JSONL: a torn last line is skipped on read and cut to `<file>.torn` before an append; other bad lines fail (R1 to R4, S2 to S5, S29, S36).

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead as _, BufReader, Read, Seek as _, SeekFrom, Write as _};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use serde_json::{Map, Value};

use crate::clock::rfc3339_utc;
use crate::error::StoreError;
use crate::fsx::{self, Op, retry};
#[cfg(feature = "test-support")]
use crate::seams::{self, FileStep};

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
pub enum Tail {
    /// Empty, or the last line ends in `\n`.
    Clean,
    /// The last record is valid but has no `\n`.
    MissingNewline,
    /// The last non-blank line is torn; the good content ends at this byte.
    Torn {
        /// Where the good content ends.
        good_len: usize,
    },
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

/// What a streaming pass found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Streamed {
    /// How the file ends.
    pub tail: Tail,
    /// How many bytes were read.
    pub len: u64,
}

/// One record that [`read_lines`] read.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonlLine {
    /// Its line number, 1 for the first line read.
    pub number: usize,
    /// How many bytes were read up to its end, its line end included.
    pub end: u64,
    /// The record.
    pub record: Map<String, Value>,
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
    read_lines(handle, file, usize::MAX, |line| {
        visit(line.number, line.record);
    })
    .map(Some)
}

/// Gives `visit` each record from where `reader` stands, by [`parse`]'s rules, holding one line of at most `cap` bytes without its line end; `file` is only for the errors (V2.5 D1 MA4).
/// # Errors
/// [`StoreError`], `LineTooLong` for a line over `cap`, the last one included.
pub fn read_lines(
    reader: impl Read,
    file: &Path,
    cap: usize,
    mut visit: impl FnMut(JsonlLine),
) -> Result<Streamed, StoreError> {
    let most = u64::try_from(cap).unwrap_or(u64::MAX).saturating_add(2);
    let mut reader = BufReader::with_capacity(STREAM_CHUNK, reader);
    let mut line = Vec::new();
    let mut number = 0;
    let mut offset = 0;
    let mut ends_in_newline = true;
    // A non-object line is torn if it is the last non-blank one, else corrupt: (line number, start byte).
    let mut torn: Option<(usize, usize)> = None;
    loop {
        line.clear();
        let read = reader
            .by_ref()
            .take(most)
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
        let too_long = raw.strip_suffix(b"\r").unwrap_or(raw).len() > cap;
        if !too_long && is_blank(raw) {
            continue;
        }
        if let Some((at, _)) = torn {
            return Err(StoreError::CorruptLine {
                file: file.to_path_buf(),
                line: at,
            });
        }
        if too_long {
            return Err(StoreError::LineTooLong {
                file: file.to_path_buf(),
                line: number,
            });
        }
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        let Ok(Value::Object(record)) = serde_json::from_slice::<Value>(raw) else {
            torn = Some((number, start));
            continue;
        };
        check_record(file, number, &record)?;
        visit(JsonlLine {
            number,
            end: u64::try_from(offset).unwrap_or(u64::MAX),
            record,
        });
    }
    let tail = match torn {
        Some((_, good_len)) => Tail::Torn { good_len },
        None if ends_in_newline => Tail::Clean,
        None => Tail::MissingNewline,
    };
    Ok(Streamed {
        tail,
        len: u64::try_from(offset).unwrap_or(u64::MAX),
    })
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
    append_with(checked, file, record, now, false)
}

/// As [`append`], with the line on the disk itself when `flushed`; then a line that can't be written or flushed is taken back, or the error is `LeftBehind` (V2.5 D9 M1, issue 340 FS2).
pub(crate) fn append_with(
    checked: &Checked,
    file: &Path,
    record: &impl serde::Serialize,
    now: SystemTime,
    flushed: bool,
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
    let end = handle.seek(SeekFrom::End(0)).map_err(io_err)?;
    let mut out = Vec::with_capacity(prefix.len() + line.len());
    out.extend_from_slice(prefix);
    out.extend_from_slice(&line);
    let written = write_out(&mut handle, file, &out);
    if !flushed {
        written.map_err(io_err)?;
    } else if let Err(e) = written.and_then(|()| flush(&handle, file)) {
        checked.forget(file);
        return Err(match take_back(&handle, file, end) {
            Ok(()) => io_err(e),
            Err(left) => {
                tracing::error!(file = %file.display(), error = %left, "a line that couldn't be flushed is still in its file");
                StoreError::LeftBehind {
                    file: file.to_path_buf(),
                    source: e,
                }
            }
        });
    }
    let new_len = handle.stream_position().map_err(io_err)?;
    checked.set(file, Some(new_len));
    Ok(())
}

#[cfg_attr(
    not(feature = "test-support"),
    expect(unused_variables, reason = "only the test hook names the file")
)]
fn write_out(handle: &mut File, file: &Path, out: &[u8]) -> std::io::Result<()> {
    #[cfg(feature = "test-support")]
    if let Some(fault) = seams::file_step(file, FileStep::Write(out)) {
        handle.write_all(&out[..fault.written.min(out.len())])?;
        return Err(fault.error);
    }
    handle.write_all(out)?;
    #[cfg(feature = "test-support")]
    let _ = seams::file_step(file, FileStep::Written(out));
    Ok(())
}

/// Puts what was written to `file` on the disk.
#[cfg_attr(
    not(feature = "test-support"),
    expect(unused_variables, reason = "only the test hook names the file")
)]
fn flush(handle: &File, file: &Path) -> std::io::Result<()> {
    #[cfg(feature = "test-support")]
    if let Some(fault) = seams::file_step(file, FileStep::Flush) {
        return Err(fault.error);
    }
    handle.sync_data()?;
    #[cfg(feature = "test-support")]
    let _ = seams::file_step(file, FileStep::Flushed);
    Ok(())
}

/// Cuts `file` back to its first `end` bytes, on the disk too.
#[cfg_attr(
    not(feature = "test-support"),
    expect(unused_variables, reason = "only the test hook names the file")
)]
fn take_back(handle: &File, file: &Path, end: u64) -> std::io::Result<()> {
    #[cfg(feature = "test-support")]
    if let Some(fault) = seams::file_step(file, FileStep::TakeBack) {
        return Err(fault.error);
    }
    handle.set_len(end)?;
    handle.sync_data()?;
    #[cfg(feature = "test-support")]
    let _ = seams::file_step(file, FileStep::TakenBack);
    Ok(())
}

/// Puts everything appended to `file` so far on the disk; a file that isn't there has nothing to flush.
pub(crate) fn flush_file(file: &Path) -> Result<(), StoreError> {
    let handle = match retry(Op::Open, || OpenOptions::new().append(true).open(file)) {
        Ok(handle) => handle,
        Err(e) if e.is_not_found() => return Ok(()),
        Err(e) => return Err(e.into_store(file)),
    };
    flush(&handle, file).map_err(|e| StoreError::io(file, e))
}

/// Appends `records` to the open `file` at `path` in one write and flushes it to disk, with at most `cap` bytes in a line; a torn last line first goes to the file `open_torn` gives, and nothing before the last line is checked (V2.5 D1 MA4).
/// # Errors
/// [`StoreError`], `LineTooLong` for a record over `cap` with nothing written, or what `open_torn` fails with.
pub fn append_lines<E: From<StoreError>>(
    file: &mut File,
    path: &Path,
    open_torn: impl FnOnce() -> Result<File, E>,
    records: &[impl serde::Serialize],
    cap: usize,
    now: SystemTime,
) -> Result<u64, E> {
    let io_err = |e| StoreError::io(path, e);
    let mut out = Vec::new();
    for (index, record) in records.iter().enumerate() {
        let start = out.len();
        serde_json::to_writer(&mut out, record).map_err(|e| io_err(e.into()))?;
        if out.len() - start > cap {
            return Err(E::from(StoreError::LineTooLong {
                file: path.to_path_buf(),
                line: index + 1,
            }));
        }
        out.push(b'\n');
    }
    let len = file.metadata().map_err(io_err)?.len();
    if out.is_empty() {
        return Ok(len);
    }
    if !ends_whole(file, len, cap).map_err(io_err)? {
        let (before, from) = last_line(file).map_err(io_err)?;
        file.seek(SeekFrom::Start(from)).map_err(io_err)?;
        let last = read_lines(&mut *file, path, cap, |_| {});
        match last.map_err(|error| error.lines_later(before))?.tail {
            Tail::Clean => {}
            Tail::MissingNewline => out.insert(0, b'\n'),
            Tail::Torn { good_len } => {
                let start = from + u64::try_from(good_len).unwrap_or(u64::MAX);
                file.seek(SeekFrom::Start(start)).map_err(io_err)?;
                let mut cut = Vec::new();
                file.read_to_end(&mut cut).map_err(io_err)?;
                let mut torn = open_torn()?;
                write_torn(&mut torn, &cut, now).map_err(|e| StoreError::io(torn_path(path), e))?;
                file.set_len(start).map_err(io_err)?;
                tracing::warn!(file = %path.display(), "cut a torn last line before appending");
            }
        }
    }
    let end = file.seek(SeekFrom::End(0)).map_err(io_err)?;
    file.write_all(&out).map_err(io_err)?;
    file.sync_all().map_err(io_err)?;
    Ok(end + u64::try_from(out.len()).unwrap_or(u64::MAX))
}

/// How many lines come before the last non-blank one, and the byte it starts at.
fn last_line(file: &mut File) -> std::io::Result<(usize, u64)> {
    file.rewind()?;
    let mut reader = BufReader::with_capacity(STREAM_CHUNK, file);
    let (mut last, mut line, mut at) = ((0, 0), (0, 0), 0);
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            return Ok(last);
        }
        for &byte in chunk {
            at += 1;
            if byte == b'\n' {
                line = (line.0 + 1, at);
            } else if !is_blank(&[byte]) {
                last = line;
            }
        }
        let read = chunk.len();
        reader.consume(read);
    }
}

/// Whether the file ends in a whole record of at most `cap` bytes and its line end.
fn ends_whole(file: &mut File, len: u64, cap: usize) -> std::io::Result<bool> {
    let most = u64::try_from(cap).unwrap_or(u64::MAX).saturating_add(3);
    let start = len.saturating_sub(most);
    file.seek(SeekFrom::Start(start))?;
    let mut end = Vec::new();
    Read::take(&mut *file, most).read_to_end(&mut end)?;
    let Some(rest) = end.strip_suffix(b"\n") else {
        return Ok(len == 0);
    };
    let line = match rest.iter().rposition(|b| *b == b'\n') {
        Some(before) => &rest[before + 1..],
        None if start == 0 => rest,
        None => return Ok(false),
    };
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let record = serde_json::from_slice::<Map<String, Value>>(line);
    Ok(line.len() <= cap && record.is_ok_and(|record| check_version(&record).is_ok()))
}

/// Written before the main file is truncated, so a crash in between at worst duplicates bytes (S4).
fn keep_torn_bytes(file: &Path, cut: &[u8], now: SystemTime) -> Result<(), StoreError> {
    let torn = torn_path(file);
    retry(Op::Open, || {
        let mut f = OpenOptions::new().append(true).create(true).open(&torn)?;
        write_torn(&mut f, cut, now)
    })
    .map_err(|e| e.into_store(&torn))
}

fn write_torn(torn: &mut File, cut: &[u8], now: SystemTime) -> std::io::Result<()> {
    let mut out = format!("torn at {}\n", rfc3339_utc(now)).into_bytes();
    out.extend_from_slice(cut);
    if !cut.ends_with(b"\n") {
        out.push(b'\n');
    }
    torn.write_all(&out)?;
    torn.sync_all()
}
