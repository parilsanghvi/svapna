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

/// svapna's plain-file store; the daemon is the only writer and one `Store` per root serialises a chat's records and the meter (N1, D6, R2).
pub struct Store {
    root: PathBuf,
    clock: Arc<dyn Clock>,
    pub(crate) checked: Checked,
    pub(crate) chats: Mutex<HashMap<ChatId, Arc<Mutex<ChatSlot>>>>,
    pub(crate) usage: Mutex<HashMap<Provider, UsageTotals>>,
    pub(crate) usage_listener: Mutex<Option<crate::usage::UsageListener>>,
    pub(crate) pending_lock: Mutex<()>,
    /// Held while `config.toml` is read, edited and written, so that no change undoes another.
    pub(crate) config_lock: Mutex<()>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl Store {
    /// Nothing is created until something is written.
    #[must_use]
    pub fn open(root: impl Into<PathBuf>) -> Self {
        Self::with_clock(root, Arc::new(SystemClock))
    }

    /// With an injected clock and local-offset source (S10).
    #[must_use]
    pub fn with_clock(root: impl Into<PathBuf>, clock: Arc<dyn Clock>) -> Self {
        Self {
            root: root.into(),
            clock,
            checked: Checked::default(),
            chats: Mutex::new(HashMap::new()),
            usage: Mutex::new(HashMap::new()),
            usage_listener: Mutex::new(None),
            pending_lock: Mutex::new(()),
            config_lock: Mutex::new(()),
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

    /// The same clock, for whoever has to agree with the store on the time.
    #[must_use]
    pub fn shared_clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.clock)
    }

    pub(crate) fn now(&self) -> SystemTime {
        self.clock.now()
    }

    /// Deletes temp files older than a day under the root; the daemon calls this at start (S21, S38).
    pub fn clean_stale_temp_files(&self) -> usize {
        fsx::clean_temp_files(&self.root, self.now(), STALE_TEMP_AGE)
    }

    pub(crate) fn chat_slot(&self, id: &ChatId) -> Arc<Mutex<ChatSlot>> {
        let mut chats = self.chats.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(chats.entry(id.clone()).or_default())
    }
}
