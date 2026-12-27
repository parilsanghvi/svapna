//! The words of a deleted chat in what the nights wrote down (V2.5 D10a CD3).

use serde_json::Value;
use svapna_memory::Date;
use svapna_store::{ChatId, RunId, torn_path};

use crate::DreamState;
use crate::change::ItemStore;
use crate::desk::Desk;
use crate::error::{DreamError, Reason};
use crate::files::{Dir, Folders, versioned};
use crate::folder::{RESULT, Stage};
use crate::night::{end_key, night_of};
use crate::run::{Answer, Trace};

/// What a line of a trace is to a chat.
enum Line {
    /// It rests on it.
    Theirs,
    /// It doesn't.
    Others,
    /// Nobody can tell.
    Unreadable,
}

fn look(line: &[u8], chat: &ChatId) -> Result<Line, u64> {
    let Ok(Value::Object(line)) = serde_json::from_slice(line) else {
        return Ok(Line::Unreadable);
    };
    match line.get("v").and_then(Value::as_u64) {
        Some(1) => {}
        Some(newer) if newer > 1 => return Err(newer),
        _ => return Ok(Line::Unreadable),
    }
    let Some(Value::Array(chats)) = line.get("chats") else {
        return Ok(Line::Unreadable);
    };
    let is_theirs = chats.iter().any(|one| one.as_str() == Some(chat.as_str()));
    Ok(if is_theirs {
        Line::Theirs
    } else {
        Line::Others
    })
}

/// A trace without a chat.
struct Rest {
    bytes: Vec<u8>,
    is_changed: bool,
    /// A whole line that can't be read had to go too.
    has_lost: bool,
}

fn rest(bytes: &[u8], chat: &ChatId) -> Result<Rest, u64> {
    let mut rest = Rest {
        bytes: Vec::with_capacity(bytes.len()),
        is_changed: false,
        has_lost: false,
    };
    for line in bytes.split_inclusive(|byte| *byte == b'\n') {
        match look(line, chat)? {
            Line::Others => rest.bytes.extend_from_slice(line),
            Line::Theirs => rest.is_changed = true,
            Line::Unreadable => {
                rest.is_changed = true;
                // A line without its end is what a cut leaves, and never counted.
                rest.has_lost |= line.ends_with(b"\n");
            }
        }
    }
    Ok(rest)
}

/// How many lines of all nights rest on the chat.
pub(crate) fn count(state: &DreamState, chat: &ChatId) -> Result<usize, DreamError> {
    let folders = Folders::new(&state.shared.disk);
    let mut lines = 0;
    for name in folders.list(&Dir::Runs)? {
        let Ok(run) = RunId::parse(&name) else {
            continue;
        };
        let dir = Dir::Run(run);
        for trace in Trace::ALL {
            let Some((bytes, _)) = folders.read(&dir, trace.file(), u64::MAX - 1)? else {
                continue;
            };
            let all = bytes.split(|byte| *byte == b'\n');
            lines += all
                .filter(|line| matches!(look(line, chat), Ok(Line::Theirs)))
                .count();
        }
        folders.let_go(&dir);
    }
    Ok(lines)
}

impl Desk<'_> {
    /// Takes the chat's lines out of every run, and deletes what cuts left anywhere in dream state.
    pub(super) fn clean_folders(&mut self, chat: &ChatId) -> Result<(), DreamError> {
        self.clear_cut()?;
        self.folders.drop_temps(&Dir::Dreams)?;
        for store in [ItemStore::Candidates, ItemStore::Pending] {
            self.folders.drop_temps(&Dir::Items(store))?;
        }
        let night = night_of(&*self.shared.clock, self.time());
        let counted = match &night {
            Some(night) => self.counted_in(night)?,
            None => Vec::new(),
        };
        let runs: Vec<RunId> = self.held()?.runs.keys().cloned().collect();
        for run in runs {
            let dir = Dir::Run(run.clone());
            self.folders.drop_temps(&dir)?;
            let end = night.as_ref().filter(|_| counted.contains(&run));
            let stage = self.held()?.runs.get(&run).map(|folder| &folder.stage);
            let is_open = matches!(stage, Some(Stage::Open));
            for trace in Trace::ALL {
                self.clean_trace((&run, trace, is_open), chat, end)?;
                let torn = torn_path(trace.file().as_ref());
                self.folders.delete(&dir, &torn.to_string_lossy())?;
            }
            let held = self.held()?;
            if let Some(folder) = held.runs.get_mut(&run)
                && folder.leftover
                && matches!(folder.stage, Stage::Done(_))
            {
                self.folders.delete(&dir, RESULT)?;
                if let Some(folder) = self.held()?.runs.get_mut(&run) {
                    folder.leftover = false;
                }
            }
            self.folders.let_go(&dir);
        }
        Ok(())
    }

    /// `end` is tonight for a run whose costs count in it: with a line lost nobody knows them any more.
    fn clean_trace(
        &self,
        (run, trace, is_open): (&RunId, Trace, bool),
        chat: &ChatId,
        end: Option<&Date>,
    ) -> Result<(), DreamError> {
        let dir = Dir::Run(run.clone());
        let Some((bytes, _)) = self.folders.read(&dir, trace.file(), u64::MAX - 1)? else {
            return Ok(());
        };
        let path = self.folders.path(&dir, trace.file());
        let newer = |_| DreamError::Unavailable {
            reason: Reason::NewerFormat { path: path.clone() },
        };
        let mut rest = rest(&bytes, chat).map_err(newer)?;
        if !rest.is_changed {
            return Ok(());
        }
        if is_open && rest.has_lost {
            return Err(DreamError::damaged(&path));
        }
        if let Some(night) = end.filter(|_| rest.has_lost) {
            let line = versioned(&path, &Answer::bare(end_key(night)))?;
            if rest.bytes.last().is_some_and(|last| *last != b'\n') {
                rest.bytes.push(b'\n');
            }
            rest.bytes.extend(line);
            rest.bytes.push(b'\n');
        }
        if rest.bytes.is_empty() {
            self.folders.delete(&dir, trace.file())
        } else {
            self.folders.write(&dir, trace.file(), &rest.bytes)
        }
    }
}
