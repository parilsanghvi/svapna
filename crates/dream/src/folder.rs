//! One run's folder: its files, and what they say about the run (D1 R2, R3, C3).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use svapna_memory::CommitId;
use svapna_store::{RunId, parse_rfc3339};

use crate::change::Change;
use crate::error::{DreamError, Reason};
use crate::files::{Dir, Folders, object, temp_of, versioned};
use crate::items::{ITEMS_CAP, unreadable};
use crate::text;

pub(crate) const META: &str = "meta.json";
pub(crate) const NOTE: &str = "note.json";
pub(crate) const RESULT: &str = "result.json";
pub(crate) const APPLIED: &str = "applied";

/// The most `meta.json` and `applied` may hold, and `note.json` (F4).
const SMALL_CAP: u64 = 64 * 1024;
pub(crate) const NOTE_CAP: u64 = 1024 * 1024;

/// What started a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trigger {
    /// The night.
    Schedule,
    /// The user.
    Now,
}

/// Why a run ended without happening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EndReason {
    /// It was called off.
    Cancelled,
    /// It had nothing to change and nothing to say.
    Empty,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Ended {
    pub(crate) at: String,
    pub(crate) why: EndReason,
}

/// `meta.json` after its `v` (R2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Meta {
    #[serde(with = "text")]
    pub(crate) run: RunId,
    pub(crate) trigger: Trigger,
    pub(crate) started_at: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub(crate) ended: Option<Ended>,
}

/// `result.json` after its `v`: everything a run changes besides memory's files (C3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Outcome {
    #[serde(with = "text")]
    pub(crate) run: RunId,
    #[serde(with = "text")]
    pub(crate) base: CommitId,
    pub(crate) memory: bool,
    pub(crate) at: String,
    pub(crate) changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Applied {
    pub(crate) at: String,
}

/// What a run's folder means (R3).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Stage {
    /// Applied at this time.
    Done(String),
    /// Ended without happening.
    Dropped(Ended),
    /// It may have happened (X2).
    InDoubt(Box<Outcome>),
    /// Nothing changed yet.
    Open,
}

/// One run.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RunFolder {
    pub(crate) stage: Stage,
    /// `meta.json`, when it can be read.
    pub(crate) meta: Option<Meta>,
    /// Whether an applied run still has its `result.json` (C5).
    pub(crate) leftover: bool,
    /// Whether a cut left temporary files in it (F2).
    pub(crate) temps: bool,
}

fn read_as<T: DeserializeOwned>(
    folders: &Folders<'_>,
    dir: &Dir,
    name: &str,
    cap: u64,
) -> Result<Option<T>, DreamError> {
    folders
        .read_object(dir, name, cap)?
        .map(|object| {
            serde_json::from_value(Value::Object(object))
                .map_err(|_| DreamError::damaged(&folders.path(dir, name)))
        })
        .transpose()
}

impl RunFolder {
    /// Looks at a run's folder; `None` for what a cut `begin` leaves (R3).
    pub(crate) fn look(folders: &Folders<'_>, run: &RunId) -> Result<Option<Self>, DreamError> {
        let dir = Dir::Run(run.clone());
        let names = folders.list(&dir)?;
        let has = |name: &str| names.iter().any(|n| n == name);
        let damaged = |name: &str| DreamError::damaged(&folders.path(&dir, name));
        let meta = match read_as::<Meta>(folders, &dir, META, SMALL_CAP) {
            Ok(Some(meta)) if meta.run != *run || parse_rfc3339(&meta.started_at).is_none() => {
                Err(damaged(META))
            }
            Err(
                error @ DreamError::Unavailable {
                    reason: Reason::Damaged { .. },
                },
            ) => Err(error),
            Err(error) => return Err(error),
            Ok(meta) => Ok(meta),
        };
        let leftover = has(RESULT);
        let temps = names.iter().any(|name| temp_of(name).is_some());
        let folder = |stage, meta: Result<Option<Meta>, DreamError>| {
            Ok(Some(Self {
                stage,
                meta: meta.ok().flatten(),
                leftover,
                temps,
            }))
        };
        if has(APPLIED) {
            let applied: Option<Applied> = read_as(folders, &dir, APPLIED, SMALL_CAP)?;
            let at = applied.map(|applied| applied.at);
            let at = at.filter(|at| parse_rfc3339(at).is_some());
            return folder(Stage::Done(at.ok_or_else(|| damaged(APPLIED))?), meta);
        }
        if let Ok(Some(Meta {
            ended: Some(ended), ..
        })) = &meta
        {
            if parse_rfc3339(&ended.at).is_none() {
                return Err(damaged(META));
            }
            return folder(Stage::Dropped(ended.clone()), meta);
        }
        if leftover {
            let outcome: Option<Outcome> = read_as(folders, &dir, RESULT, ITEMS_CAP)?;
            let outcome = outcome.filter(|o| o.run == *run && parse_rfc3339(&o.at).is_some());
            let outcome = outcome.ok_or_else(|| damaged(RESULT))?;
            return folder(Stage::InDoubt(Box::new(outcome)), meta);
        }
        match meta? {
            Some(meta) => folder(Stage::Open, Ok(Some(meta))),
            None if names.iter().all(|name| temp_of(name) == Some(META)) => Ok(None),
            None => Err(damaged(META)),
        }
    }
}

pub(crate) fn write_meta(folders: &Folders<'_>, meta: &Meta) -> Result<(), DreamError> {
    let dir = Dir::Run(meta.run.clone());
    let bytes = versioned(&folders.path(&dir, META), meta)?;
    folders.write(&dir, META, &bytes)
}

/// `result.json`'s bytes, within its cap and readable again (C3, F4).
pub(crate) fn outcome_bytes(
    folders: &Folders<'_>,
    outcome: &Outcome,
) -> Result<Vec<u8>, DreamError> {
    let path = folders.path(&Dir::Run(outcome.run.clone()), RESULT);
    let bytes = versioned(&path, outcome)?;
    if bytes.len() as u64 > ITEMS_CAP {
        return Err(DreamError::TooLarge { path });
    }
    let read = object(&path, &bytes)
        .ok()
        .and_then(|object| serde_json::from_value::<Outcome>(Value::Object(object)).ok());
    if read.is_none() {
        return Err(unreadable());
    }
    Ok(bytes)
}
