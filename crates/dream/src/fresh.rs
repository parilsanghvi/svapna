//! Setting damaged dream files aside, unread and undeleted, and starting empty ones (D1 SF).

use std::path::PathBuf;
use std::time::SystemTime;

use svapna_memory::{CommitId, Date};
use svapna_store::layout::{compact_time, dreams_broken_dir, dreams_dir, parse_compact_time};
use svapna_store::rfc3339_utc;
use svapna_winsys::fswrite::rename_no_replace;

use crate::DreamState;
use crate::change::{By, Event};
use crate::desk::{Desk, Held, Permit};
use crate::error::{DreamError, Reason};
use crate::files::{Dir, Folders, Step};
use crate::ledger::LEDGER;
use crate::night::days_between;
use crate::recover::has_way_out;

/// How many calendar days a set-aside folder stays (D1-P2).
const KEEP_DAYS: i32 = 30;

/// What a set-aside folder's name starts with (SF2).
const SET_ASIDE: &str = "dreams.broken-";

/// A folder's time and, for more than one in a second, its number.
fn set_aside_time(name: &str) -> Option<(SystemTime, u32)> {
    let rest = name.strip_prefix(SET_ASIDE)?;
    let (time, repeat) = match rest.split_once('-') {
        Some((time, repeat)) => (time, repeat.parse().ok().filter(|n| *n > 1)?),
        None => (rest, 1),
    };
    Some((parse_compact_time(time)?, repeat))
}

impl Folders<'_> {
    pub(crate) fn set_aside(&self) -> Result<Vec<(SystemTime, u32, PathBuf)>, DreamError> {
        let home = &self.disk.home;
        let entries = match std::fs::read_dir(home) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(DreamError::io(home)),
        };
        let mut found = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|_| DreamError::io(home))?;
            if let Some((time, repeat)) = entry.file_name().to_str().and_then(set_aside_time) {
                found.push((time, repeat, entry.path()));
            }
        }
        Ok(found)
    }

    /// The time of the newest folder that a fresh start set aside.
    pub(crate) fn newest_set_aside(&self) -> Result<Option<SystemTime>, DreamError> {
        let newest = self.set_aside()?.into_iter().max();
        Ok(newest.map(|(time, ..)| time))
    }
}

impl DreamState {
    /// Sets the dream files aside and starts empty ones, only for `seen`, the reason dream state is unavailable for (SF1, SF2).
    /// # Errors
    /// `NotAllowed` in any other state, `Busy`, `Memory` unless memory is `ok`, `Io` with nothing changed, or `Unapplied` when only the first line is missing, which the next call writes.
    pub fn start_fresh(&self, seen: &Reason) -> Result<(), DreamError> {
        let _permit = Permit::take(&self.shared)?;
        self.shared.call("start fresh", |desk| {
            *desk.held = None;
            match desk.held() {
                Err(DreamError::Unavailable { reason }) if reason == *seen => {
                    if !has_way_out(&reason) {
                        return Err(DreamError::NotAllowed);
                    }
                }
                _ => return Err(DreamError::NotAllowed),
            }
            let base = desk.memory_ok()?;
            let time = desk.set_aside_all()?;
            self.shared.clean_again();
            *desk.held = Some(Held::owing(time));
            desk.publish();
            desk.write_fresh_line(time, base)
        })
    }
}

impl Desk<'_> {
    /// Renames `dreams\` to a name nothing else has, and says with which time.
    fn set_aside_all(&mut self) -> Result<SystemTime, DreamError> {
        self.folders.release();
        let home = &self.shared.disk.home;
        let from = dreams_dir(home);
        let now = self.time();
        let mut repeat = 1;
        let to = loop {
            let to = dreams_broken_dir(home, now, repeat);
            match to.symlink_metadata() {
                Ok(_) => repeat += 1,
                Err(_) => break to,
            }
        };
        self.folders.rename(&from, &to, rename_no_replace)?;
        tracing::warn!(folder = %to.display(), "dream state was set aside");
        self.shared.disk.step(&Step::SetAside(to));
        parse_compact_time(&compact_time(now)).ok_or_else(|| DreamError::io(&from))
    }

    /// Writes the line that says dream state was started fresh at `time`, the ledger's first (SF3).
    pub(crate) fn write_fresh_line(
        &mut self,
        time: SystemTime,
        base: CommitId,
    ) -> Result<(), DreamError> {
        let ledger = self.folders.path(&Dir::Dreams, LEDGER);
        let day = Date::parse(&self.shared.clock.local_day(time))
            .ok_or_else(|| DreamError::io(&ledger))?;
        let key = format!("fresh:{}", compact_time(time));
        let events = [(key, Event::Fresh { day, base })];
        let (now, at) = (self.time(), rfc3339_utc(time));
        self.held()?;
        let (folders, held) = (&self.folders, self.held.get_or_insert_default());
        let by = By::User.as_str();
        if let Err(error) = held.ledger.append(folders, &events, by, &at, now) {
            tracing::warn!(%error, "a fresh start isn't finished yet");
            return Err(DreamError::Unapplied { run: None });
        }
        let [(key, event)] = events;
        let state = std::sync::Arc::make_mut(&mut held.state);
        state.ledger.add(&key, event, &at);
        held.owed = None;
        if let Err(error) = held.ledger.write_snapshot(folders, &state.ledger) {
            tracing::warn!(%error, "the dream ledger's snapshot isn't written");
        }
        self.publish();
        tracing::info!("dream state was started fresh");
        Ok(())
    }

    /// Deletes each folder that was set aside 30 or more calendar days ago (SF6).
    pub(crate) fn drop_set_aside(&self, now: SystemTime) -> Result<(), DreamError> {
        for (time, _, path) in self.folders.set_aside()? {
            if days_between(&*self.shared.clock, time, now) >= KEEP_DAYS {
                self.folders.remove_set_aside(&path)?;
                tracing::info!(folder = %path.display(), "an old set-aside folder was deleted");
            }
        }
        Ok(())
    }
}
