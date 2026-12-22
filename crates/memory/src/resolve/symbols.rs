//! Which symbols are in which files, kept for the daemon's life (M2 ST9).

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use svapna_store::ProjectId;

use crate::check::Unchecked;
use crate::resolve::git::Look;

/// The most answers kept; one more and all are dropped.
const MAX_KEPT: usize = 50_000;

#[derive(Default)]
pub(super) struct Symbols(Mutex<HashMap<(ProjectId, String, String), bool>>);

impl Symbols {
    fn kept(&self) -> MutexGuard<'_, HashMap<(ProjectId, String, String), bool>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the blob holds the symbol, when that is known.
    pub(super) fn known(&self, project: &ProjectId, blob: &str, symbol: &str) -> Option<bool> {
        let key = (project.clone(), blob.to_owned(), symbol.to_owned());
        self.kept().get(&key).copied()
    }

    /// As [`Symbols::known`], searching the blob, `commit`'s file at `path`, when it isn't.
    pub(super) fn find(
        &self,
        look: &Look<'_>,
        project: &ProjectId,
        blob: &str,
        symbol: &str,
        commit: &str,
        path: &str,
    ) -> Result<bool, Unchecked> {
        if let Some(known) = self.known(project, blob, symbol) {
            return Ok(known);
        }
        let found = look.has_symbol(commit, path, symbol)?;
        let mut kept = self.kept();
        if kept.len() >= MAX_KEPT {
            kept.clear();
        }
        kept.insert((project.clone(), blob.to_owned(), symbol.to_owned()), found);
        Ok(found)
    }
}
