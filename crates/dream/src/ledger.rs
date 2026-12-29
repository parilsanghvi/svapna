//! The ledger file, its snapshot, and which keys it holds (D1 L1, L2, L6 to L8).

use std::collections::HashSet;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest as _, Sha256};
use svapna_store::{JsonlLine, RunId, Tail, parse_rfc3339};

use crate::change::{Event, Left};
use crate::error::{DreamError, Reason};
use crate::files::{Dir, Folders, LINE_CAP, object, versioned};
use crate::state::LedgerState;
use crate::text::Text as _;

pub(crate) const LEDGER: &str = "ledger.jsonl";
pub(crate) const SNAPSHOT: &str = "ledger.snapshot.json";

/// The most the snapshot may hold (F4).
const SNAPSHOT_CAP: u64 = 64 * 1024 * 1024;

type KeyHash = [u8; 16];

fn hash(key: &str) -> KeyHash {
    let mut short = KeyHash::default();
    short.copy_from_slice(&Sha256::digest(key.as_bytes())[..16]);
    short
}

/// One line (L1).
#[derive(Debug, Serialize)]
pub(crate) struct Line<'a> {
    v: u64,
    key: &'a str,
    at: &'a str,
    by: &'a str,
    event: &'a Event,
}

/// The snapshot file's fields after `v` (L6); `lines` numbers the lines that follow it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot<S> {
    len: u64,
    lines: usize,
    key: String,
    state: S,
}

/// How far the ledger is read, and what it holds.
#[derive(Debug, Default)]
pub(crate) struct Ledger {
    len: u64,
    lines: usize,
    last_key: Option<String>,
    /// Whether the last line has its line end.
    ended: bool,
    /// Every key's hash, once the whole file was read (L8).
    keys: Option<HashSet<KeyHash>>,
}

/// A line's key, time, writer and event, when every field is as svapna writes it.
fn read_line(mut record: Map<String, Value>) -> Option<(String, String, String, Event)> {
    let mut text = |name| match record.remove(name)? {
        Value::String(text) => Some(text),
        _ => None,
    };
    let (key, at, by) = (text("key")?, text("at")?, text("by")?);
    let event: Event = serde_json::from_value(record.remove("event")?).ok()?;
    let known = by == "user" || by == "svapna" || RunId::read(&by).is_some();
    let whole = known && event.fault(&key, &by).is_none() && parse_rfc3339(&at).is_some();
    whole.then_some((key, at, by, event))
}

impl Ledger {
    /// Reads the ledger, from its snapshot on when that fits (L6).
    pub(crate) fn load(folders: &Folders<'_>) -> Result<(Self, LedgerState), DreamError> {
        let snapshot = read_snapshot(folders)?;
        if let Some((mut ledger, mut state)) = snapshot {
            ledger.read_on(folders, &mut state)?;
            return Ok((ledger, state));
        }
        Self::load_whole(folders)
    }

    fn load_whole(folders: &Folders<'_>) -> Result<(Self, LedgerState), DreamError> {
        let mut state = LedgerState::default();
        let mut ledger = Self {
            keys: Some(HashSet::new()),
            ended: true,
            ..Self::default()
        };
        ledger.read_on(folders, &mut state)?;
        Ok((ledger, state))
    }

    /// Reads what follows `len`; of two lines with one key the first counts (L2).
    fn read_on(
        &mut self,
        folders: &Folders<'_>,
        state: &mut LedgerState,
    ) -> Result<(), DreamError> {
        let path = folders.path(&Dir::Dreams, LEDGER);
        let from = (self.len, self.lines);
        let read = folders.lines(&Dir::Dreams, LEDGER, from, |line: JsonlLine| {
            let (key, at, by, event) = read_line(line.record)
                .ok_or_else(|| DreamError::damaged_at(&path, Some(line.number)))?;
            (self.len, self.lines) = (line.end, line.number);
            if self
                .keys
                .as_mut()
                .is_none_or(|keys| keys.insert(hash(&key)))
            {
                state.written(&by, &at);
                state.add(&key, event, &at);
            }
            self.last_key = Some(key);
            Ok(())
        })?;
        self.ended = read.is_none_or(|read| read.tail != Tail::MissingNewline);
        Ok(())
    }

    /// Refuses a file that lost lines since they were read, which new ones would hide (F6).
    pub(crate) fn check_whole(&self, folders: &Folders<'_>) -> Result<(), DreamError> {
        let there = folders.stamp(&Dir::Dreams, LEDGER)?;
        if there.map_or(0, |ledger| ledger.len) < self.len {
            return Err(DreamError::damaged(&folders.path(&Dir::Dreams, LEDGER)));
        }
        Ok(())
    }

    /// Reads the whole file once, so that every key is known (L8).
    pub(crate) fn know_keys(&mut self, folders: &Folders<'_>) -> Result<(), DreamError> {
        self.check_whole(folders)?;
        if self.keys.is_none() {
            (*self, _) = Self::load_whole(folders)?;
        }
        Ok(())
    }

    /// Shows every line's key, time and event to `visit`, in file order; of two lines with one key only the first (L2). It changes nothing.
    pub(crate) fn each(
        folders: &Folders<'_>,
        mut visit: impl FnMut(String, String, Event),
    ) -> Result<(), DreamError> {
        let path = folders.path(&Dir::Dreams, LEDGER);
        let mut keys = HashSet::new();
        folders.lines(&Dir::Dreams, LEDGER, (0, 0), |line: JsonlLine| {
            let (key, at, _, event) = read_line(line.record)
                .ok_or_else(|| DreamError::damaged_at(&path, Some(line.number)))?;
            if keys.insert(hash(&key)) {
                visit(key, at, event);
            }
            Ok(())
        })?;
        Ok(())
    }

    /// How many items left the waiting list after `since` because their source was gone (D9 C2).
    pub(crate) fn sources_gone(
        folders: &Folders<'_>,
        since: Option<SystemTime>,
    ) -> Result<usize, DreamError> {
        let mut gone = 0;
        Self::each(folders, |_, at, event| {
            let why = Left::SourceGone;
            if matches!(event, Event::PendingLeft { why: found, .. } if found == why)
                && parse_rfc3339(&at) > since
            {
                gone += 1;
            }
        })?;
        Ok(gone)
    }

    /// Whether the file has a line with this key; only once the keys are known.
    pub(crate) fn has(&self, key: &str) -> bool {
        self.keys
            .as_ref()
            .is_some_and(|keys| keys.contains(&hash(key)))
    }

    /// Adds the events in one write, each under its new key (L7).
    pub(crate) fn append(
        &mut self,
        folders: &Folders<'_>,
        events: &[(String, Event)],
        by: &str,
        at: &str,
        now: SystemTime,
    ) -> Result<(), DreamError> {
        let Some((last, _)) = events.last() else {
            return Ok(());
        };
        self.check_whole(folders)?;
        let lines: Vec<_> = events
            .iter()
            .map(|(key, event)| Line {
                v: 1,
                key,
                at,
                by,
                event,
            })
            .collect();
        self.len = folders.append(&Dir::Dreams, LEDGER, &lines, now)?;
        self.lines += events.len();
        self.last_key = Some(last.clone());
        self.ended = true;
        if let Some(keys) = &mut self.keys {
            keys.extend(events.iter().map(|(key, _)| hash(key)));
        }
        Ok(())
    }

    /// Writes the snapshot of `state`, which is all this ledger says (L6).
    pub(crate) fn write_snapshot(
        &self,
        folders: &Folders<'_>,
        state: &LedgerState,
    ) -> Result<(), DreamError> {
        let Some(key) = self.last_key.clone().filter(|_| self.ended) else {
            return Ok(());
        };
        let path = folders.path(&Dir::Dreams, SNAPSHOT);
        let (len, lines) = (self.len, self.lines);
        let snapshot = Snapshot {
            len,
            lines,
            key,
            state,
        };
        let bytes = versioned(&path, &snapshot)?;
        if bytes.len() as u64 > SNAPSHOT_CAP {
            return Err(DreamError::TooLarge { path });
        }
        folders.write(&Dir::Dreams, SNAPSHOT, &bytes)
    }
}

/// The snapshot when it can be used; a newer one, a link, and a ledger that lost lines the snapshot has are errors (F3, F5, F6).
fn read_snapshot(folders: &Folders<'_>) -> Result<Option<(Ledger, LedgerState)>, DreamError> {
    let ledger = folders.stamp(&Dir::Dreams, LEDGER)?;
    let lost = || DreamError::damaged(&folders.path(&Dir::Dreams, LEDGER));
    let found = match read_fields(folders) {
        Ok(None) => {
            if ledger.is_none() {
                return Ok(None);
            }
            None
        }
        Ok(Some(found)) => {
            if ledger.is_none_or(|ledger| ledger.len < found.len) {
                return Err(lost());
            }
            ends_at(folders, &found)?.then_some(found)
        }
        Err(DreamError::Unavailable {
            reason: Reason::Damaged { .. },
        }) if ledger.is_some() => None,
        Err(DreamError::Unavailable {
            reason: Reason::Damaged { .. },
        }) => return Err(lost()),
        Err(error) => return Err(error),
    };
    if found.is_none() {
        tracing::info!("the dream ledger's snapshot is built again");
    }
    Ok(found.map(|found| {
        let ledger = Ledger {
            len: found.len,
            lines: found.lines,
            last_key: Some(found.key),
            ended: true,
            keys: None,
        };
        (ledger, found.state)
    }))
}

fn read_fields(folders: &Folders<'_>) -> Result<Option<Snapshot<LedgerState>>, DreamError> {
    let path = folders.path(&Dir::Dreams, SNAPSHOT);
    let Some((bytes, _)) = folders.read(&Dir::Dreams, SNAPSHOT, SNAPSHOT_CAP)? else {
        return Ok(None);
    };
    serde_json::from_value(Value::Object(object(&path, &bytes)?))
        .map(Some)
        .map_err(|_| DreamError::damaged(&path))
}

/// Whether the ledger has a line that ends at the snapshot's `len` and has its key.
fn ends_at(folders: &Folders<'_>, snapshot: &Snapshot<LedgerState>) -> Result<bool, DreamError> {
    let most = LINE_CAP as u64 + 3;
    let start = snapshot.len.saturating_sub(most);
    let Some((mut file, _)) = folders.open(&Dir::Dreams, LEDGER, start)? else {
        return Ok(false);
    };
    let mut end = Vec::new();
    let read = file
        .seek(SeekFrom::Start(start))
        .and_then(|_| file.take(snapshot.len - start).read_to_end(&mut end));
    if read.is_err() {
        return Err(DreamError::io(&folders.path(&Dir::Dreams, LEDGER)));
    }
    let line = (end.len() as u64 == snapshot.len - start)
        .then(|| end.strip_suffix(b"\n"))
        .flatten()
        .and_then(|rest| match rest.iter().rposition(|b| *b == b'\n') {
            Some(before) => Some(&rest[before + 1..]),
            None => (start == 0).then_some(rest),
        });
    let record = line.and_then(|line| serde_json::from_slice::<Map<String, Value>>(line).ok());
    Ok(record
        .and_then(|record| record.get("key")?.as_str().map(|key| key == snapshot.key))
        .unwrap_or_default())
}
