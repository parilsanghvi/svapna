//! Trial nights: dreams that work on a copy of memory, which no window and no agent ever sees (V2.5 D6 T).

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use svapna_dream::view::Lens;
use svapna_dream::{DreamError, DreamState};
use svapna_protocol::Secret;
use svapna_provider::keychain::validate_key;
use svapna_provider::{KeyStore as _, KeyStoreError, MemoryKeyStore, Providers};
use svapna_store::{DreamSettings, ProjectId, RunId, load_config};

use super::steps::{name_of, values};
use super::{DreamSeams, Dreams, locked};
use crate::conn::Shared;
use crate::memory::MemoryHub;

/// Set to `1` for the daemon of a developer who judges the first nights (T1).
const VARIABLE: &str = "SVAPNA_DREAM_TRIAL";
/// The copy's folder in svapna home (T2).
const FOLDER: &str = "dream-trial";
/// Where it is made until it is whole.
const UNFINISHED: &str = "dream-trial.new";
/// The owner's yes for the trial and its settings, in the form of `config.toml`, whose own `[dreams]` it stands in for (T6).
const SETTINGS: &str = "dream-trial.toml";
/// The most tokens a trial night may use, so that ten nights stay below six dollars.
const NIGHTLY_TOKENS: u64 = 80_000;
/// Holds the key that only the trial's dreams use.
const KEY_VARIABLE: &str = "GEMINI_API_KEY";
/// How long the pages of a night may take to read what they show.
const PAGES_LIMIT: Duration = Duration::from_secs(30);

impl DreamSeams {
    /// What the environment says of a trial; `var` is handed in, since only the program's `main` reads variables.
    pub fn from_environment(var: impl Fn(&str) -> Option<OsString>) -> Self {
        let key = || validate_key(var(KEY_VARIABLE)?.to_str()?).ok();
        let is_wanted = var(VARIABLE).is_some_and(|value| value == "1");
        Self {
            trial: is_wanted,
            trial_key: is_wanted.then(key).flatten(),
            ..Self::default()
        }
    }
}

/// What `dream-trial.toml` says, within the trial's cap; without the file there is no yes.
pub(super) fn settings(home: &Path) -> DreamSettings {
    let mut settings = load_config(&home.join(SETTINGS)).config.dreams().clone();
    settings.nightly_tokens = settings.nightly_tokens.min(NIGHTLY_TOKENS);
    settings
}

/// The copy, once there is one.
pub(super) struct Trial {
    key: Secret,
    home: PathBuf,
    unfinished: PathBuf,
    open: OnceLock<Copy>,
}

/// Dream state, and what keeps its folder svapna's own.
type Opened = (Arc<DreamState>, Box<dyn Send + Sync>);

struct Copy {
    memory: MemoryHub,
    /// Taken when the daemon stops, so that the copy's memory can close.
    dreams: Mutex<Option<Opened>>,
}

impl Trial {
    pub(super) fn new(home: &Path, key: Secret) -> Self {
        Self {
            key,
            home: home.join(FOLDER),
            unfinished: home.join(UNFINISHED),
            open: OnceLock::new(),
        }
    }

    /// The copy's memory; `None` before there is one.
    pub(super) fn memory(&self) -> Option<&MemoryHub> {
        self.open.get().map(|copy| &copy.memory)
    }

    /// Opens the copy of an earlier night, and takes away what a cut left of one that was being made. Blocking.
    pub(super) fn open_earlier(&self, shared: &Shared) {
        match std::fs::remove_dir_all(&self.unfinished) {
            Ok(()) => tracing::info!("an unfinished copy of memory was removed"),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => tracing::warn!(%error, "an unfinished copy of memory stays"),
        }
        if self.home.is_dir() {
            self.open(shared);
        }
    }

    /// Makes the copy and opens it; whether it is there now (T2). Blocking.
    pub(super) fn make(&self, shared: &Shared) -> bool {
        match self.copy(shared) {
            Ok(()) => {
                self.open(shared);
                self.open.get().is_some()
            }
            Err(error) => {
                tracing::warn!(%error, "no copy of memory for the trial nights could be made");
                false
            }
        }
    }

    fn copy(&self, shared: &Shared) -> io::Result<()> {
        match std::fs::remove_dir_all(&self.unfinished) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => std::fs::create_dir(&self.unfinished)?,
        }
        let copied = shared.memory.copy_to(&self.unfinished);
        let copied = copied.ok_or_else(|| io::Error::other("the daemon is stopping"))?;
        copied.map_err(|error| io::Error::other(error.to_string()))?;
        std::fs::rename(&self.unfinished, &self.home)
    }

    fn open(&self, shared: &Shared) {
        let clock = Arc::clone(&shared.services.clock);
        let store = &shared.store;
        let Some(memory) = shared.memory.open_copy(self.home.clone(), store, clock) else {
            return;
        };
        let dreams = memory.dreams(store);
        let dreams = dreams.map(|(dreams, held)| (Arc::new(dreams), held));
        let dreams = Mutex::new(dreams);
        let _ = self.open.set(Copy { memory, dreams });
    }

    /// Writes what the owner marks and reads of a night that is over (T5); a night doesn't fail for it. Blocking.
    pub(super) fn write_pages(&self, shared: &Shared, dreams: &DreamState, run: &RunId) {
        let written = self.pages(shared, dreams, run);
        if let Err(why) = written {
            tracing::warn!(%run, why, "the pages of a trial night couldn't be written");
        }
    }

    fn pages(&self, shared: &Shared, dreams: &DreamState, run: &RunId) -> Result<(), String> {
        let text = |error: DreamError| error.to_string();
        let deadline = Instant::now() + PAGES_LIMIT;
        let borrowed = self.memory().and_then(MemoryHub::lend);
        let reader = &*borrowed.as_ref().ok_or("memory is closed")?.reader;
        let head = reader.trusted_commit(deadline);
        let head = head.map_err(|error| error.to_string())?;
        let values = values(shared).ok();
        let lens = Lens {
            memory: head.map(|head| (reader, head)),
            values: values.as_ref(),
            deadline,
        };
        let view = dreams.view(lens).map_err(text)?;
        let name = |project: &ProjectId| name_of(shared, project);
        let pages = view.trial_pages(run, &name);
        let pages = pages.map_err(|why| format!("{why:?}"))?;
        dreams.keep_pages(run, &pages).map_err(text)
    }
}

impl Dreams {
    /// The key of the trial's dreams, which counts as one that svapna holds.
    pub fn trial_key(&self) -> Option<Secret> {
        self.trial.as_ref().map(|trial| trial.key.clone())
    }

    /// The providers that dreams ask: a trial has Gemini alone, which never sees the app's own key.
    pub(super) fn provider(&self, own: &Providers) -> Result<Providers, KeyStoreError> {
        let Some(trial) = &self.trial else {
            return Ok(own.clone());
        };
        let keys = MemoryKeyStore::new();
        let gemini = own.gemini();
        keys.set(gemini.key_entry(), &trial.key)?;
        Ok(Providers::new(gemini.with_key_store(Arc::new(keys))))
    }

    /// The memory that dreams work on; `None` in a trial that has no copy yet, so that nothing falls back to the real one.
    pub(super) fn memory<'a>(&'a self, shared: &'a Shared) -> Option<&'a MemoryHub> {
        match &self.trial {
            Some(trial) => trial.memory(),
            None => Some(&shared.memory),
        }
    }

    /// The state that dreams work on; `None` as for [`Dreams::memory`], and once the daemon is stopping.
    pub(super) fn state(&self, shared: &Shared) -> Option<Arc<DreamState>> {
        match &self.trial {
            Some(trial) => {
                let copy = trial.open.get()?;
                let dreams = locked(&copy.dreams);
                dreams.as_ref().map(|(dreams, _)| Arc::clone(dreams))
            }
            None => shared.pending.dreams(),
        }
    }

    /// Lets go of the copy, which waits at most `limit` for what is running on it.
    pub async fn close_copy(&self, limit: Duration) {
        let copy = self.trial.as_ref().and_then(|trial| trial.open.get());
        if let Some(copy) = copy {
            locked(&copy.dreams).take();
            copy.memory.close(limit).await;
        }
    }
}
