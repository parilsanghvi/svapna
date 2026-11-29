//! The store handle.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use crate::chat::ChatSlot;
use crate::clock::{Clock, SystemClock};
use crate::fsx;
use crate::ids::{ChatId, Provider};
use crate::jsonl::Checked;
use crate::usage::UsageTotals;

/// How old a leftover temp file must be before start-up deletes it (S21).
pub const STALE_TEMP_AGE: Duration = Duration::from_hours(24);

/// svapna's plain-file store, rooted at an explicit folder: svapna home for
/// the daemon, any folder for tests. Nothing is written outside it (N1).
///
/// The daemon is the only writer under the root (D6). One `Store` per root
/// serialises the writes that must not interleave: the records of one chat
/// (R2) and the usage meter.
pub struct Store {
    root: PathBuf,
    clock: Arc<dyn Clock>,
    pub(crate) checked: Checked,
    pub(crate) chats: Mutex<HashMap<ChatId, Arc<Mutex<ChatSlot>>>>,
    pub(crate) usage: Mutex<HashMap<Provider, UsageTotals>>,
    pub(crate) usage_listener: Mutex<Option<crate::usage::UsageListener>>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl Store {
    /// A store rooted at `root`, with the system clock. Nothing is created
    /// until something is written.
    #[must_use]
    pub fn open(root: impl Into<PathBuf>) -> Self {
        Self::with_clock(root, Arc::new(SystemClock))
    }

    /// A store rooted at `root`, with an injected clock and local-offset
    /// source (S10).
    #[must_use]
    pub fn with_clock(root: impl Into<PathBuf>, clock: Arc<dyn Clock>) -> Self {
        Self {
            root: root.into(),
            clock,
            checked: Checked::default(),
            chats: Mutex::new(HashMap::new()),
            usage: Mutex::new(HashMap::new()),
            usage_listener: Mutex::new(None),
        }
    }

    /// The root folder.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The store's clock.
    #[must_use]
    pub fn clock(&self) -> &dyn Clock {
        self.clock.as_ref()
    }

    pub(crate) fn now(&self) -> SystemTime {
        self.clock.now()
    }

    /// Deletes leftover whole-file temp files (`<file>.tmp.<pid>.<random>`)
    /// older than a day anywhere under the root (S21, S38). The daemon calls
    /// this when it starts. Returns how many were deleted.
    pub fn clean_stale_temp_files(&self) -> usize {
        fsx::clean_temp_files(&self.root, self.now(), STALE_TEMP_AGE)
    }

    pub(crate) fn chat_slot(&self, id: &ChatId) -> Arc<Mutex<ChatSlot>> {
        let mut chats = self.chats.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(chats.entry(id.clone()).or_default())
    }
}
