//! The O1 book harness: a book on a temporary home with recorders for its statuses and events, and outside edits of a project's two files.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use svapna_agent::{
    ProjectConfigBook, ProjectConfigCause, ProjectConfigError, ProjectConfigEvent,
    ProjectConfigView,
};
use svapna_protocol::{
    ConfigChange, ConfigChangeKind, ConfigProblem, ConfigProblemKind, ProjectConfig,
    ProjectConfigGetResult, ProjectConfigState, ProjectConfigStatusParams,
};
use svapna_store::ProjectId;

use crate::fixture::Root;
pub use crate::texts::*;

/// H(bytes), computed here and not by the code under test.
pub fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn problem(kind: ConfigProblemKind, field: Option<&str>) -> ConfigProblem {
    ConfigProblem {
        kind,
        field: field.map(str::to_owned),
    }
}

/// A change entry from `field`, `check/attribute`, the kind and the two values.
pub fn change(
    field: &str,
    check: Option<&str>,
    attribute: Option<&str>,
    kind: ConfigChangeKind,
    before: Option<&str>,
    after: Option<&str>,
) -> ConfigChange {
    let own = |s: Option<&str>| s.map(str::to_owned);
    ConfigChange {
        field: field.to_owned(),
        check: own(check),
        attribute: own(attribute),
        change: kind,
        before: own(before),
        after: own(after),
    }
}

fn guard<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A book on a temporary home, its statuses and events recorded, with P's two files.
pub struct B {
    _root: Root,
    pub home: PathBuf,
    pub p: ProjectId,
    pub book: Arc<ProjectConfigBook>,
    statuses: Arc<Mutex<Vec<ProjectConfigStatusParams>>>,
    events: Arc<Mutex<Vec<ProjectConfigEvent>>>,
}

impl B {
    pub fn new(label: &str) -> Self {
        let root = lab(label);
        let home = root.dir("home");
        std::fs::create_dir_all(home.join("projects")).expect("projects");
        let statuses = Arc::new(Mutex::new(Vec::new()));
        let events = Arc::new(Mutex::new(Vec::new()));
        Self {
            _root: root,
            p: ProjectId::parse(P).expect("project id"),
            book: open(&home, &statuses, &events),
            home,
            statuses,
            events,
        }
    }

    /// A home whose config is `text` and acknowledged, with the recorders emptied.
    pub fn acked(label: &str, text: &str) -> Self {
        let b = Self::new(label);
        b.put(text);
        b.ack();
        b.clear();
        b
    }

    /// A new book on the same home, as after a daemon restart.
    pub fn restart(&mut self) {
        self.clear();
        self.book = open(&self.home, &self.statuses, &self.events);
    }

    pub fn cfg(&self) -> PathBuf {
        self.home.join("projects").join(format!("{P}.config.toml"))
    }

    pub fn st(&self) -> PathBuf {
        self.home
            .join("projects")
            .join(format!("{P}.config.state.json"))
    }

    /// OUT-EDIT: the config written as an editor outside the app would.
    pub fn put(&self, bytes: impl AsRef<[u8]>) {
        std::fs::write(self.cfg(), bytes).expect("write the config");
    }

    /// OUT-EDIT with restore mtime; the caller keeps the size.
    pub fn put_unseen(&self, bytes: impl AsRef<[u8]>) {
        let before = std::fs::metadata(self.cfg()).expect("meta");
        assert_eq!(before.len(), bytes.as_ref().len() as u64, "keep size");
        self.put(bytes);
        self.touch(before.modified().expect("mtime"));
    }

    pub fn touch(&self, at: SystemTime) {
        std::fs::OpenOptions::new()
            .write(true)
            .open(self.cfg())
            .and_then(|f| f.set_modified(at))
            .expect("set the last-write time");
    }

    pub fn remove(&self) {
        std::fs::remove_file(self.cfg()).expect("remove the config");
    }

    pub fn bytes(&self) -> Vec<u8> {
        std::fs::read(self.cfg()).expect("read the config")
    }

    pub fn text(&self) -> String {
        String::from_utf8(self.bytes()).expect("utf-8")
    }

    /// H of the config on disk, `None` with no file.
    pub fn hash(&self) -> Option<String> {
        std::fs::read(self.cfg()).ok().map(|b| sha(&b))
    }

    pub fn st_json(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.st()).expect("state file")).expect("json")
    }

    /// Seeds ST as svapna would have written it for `text`.
    pub fn seed_state(&self, text: &str) {
        self.put_state(state_of(text).to_string());
    }

    pub fn put_state(&self, bytes: impl AsRef<[u8]>) {
        std::fs::write(self.st(), bytes).expect("write the state file");
    }

    pub fn view(&self) -> ProjectConfigView {
        self.book.view(&self.p)
    }

    pub fn get(&self) -> ProjectConfigGetResult {
        self.book.get(&self.p)
    }

    /// Acknowledges the file as it is, which must work.
    pub fn ack(&self) {
        self.book
            .acknowledge(&self.p, self.hash().as_deref())
            .expect("acknowledge");
    }

    pub fn set(
        &self,
        base: Option<&str>,
        config: &ProjectConfig,
    ) -> Result<String, ProjectConfigError> {
        self.book.set(&self.p, base, config)
    }

    /// `set` based on the file as it is, which must work.
    pub fn set_ok(&self, config: &ProjectConfig) -> String {
        let hash = self
            .set(self.hash().as_deref(), config)
            .unwrap_or_else(|e| panic!("set: {e:?}"));
        assert_eq!(Some(&hash), self.hash().as_ref(), "the hash returned");
        hash
    }

    pub fn statuses(&self) -> Vec<ProjectConfigStatusParams> {
        guard(&self.statuses).clone()
    }

    pub fn events(&self) -> Vec<ProjectConfigEvent> {
        guard(&self.events).clone()
    }

    pub fn clear(&self) {
        guard(&self.statuses).clear();
        guard(&self.events).clear();
    }

    /// The causes and states recorded since the last call, checked to match the statuses one to one.
    pub fn told(&self) -> Vec<(ProjectConfigCause, ProjectConfigState)> {
        let statuses = std::mem::take(&mut *guard(&self.statuses));
        let events = std::mem::take(&mut *guard(&self.events));
        let of_status: Vec<_> = statuses.iter().map(|s| (s.state, s.hash.clone())).collect();
        let of_event: Vec<_> = events.iter().map(|e| (e.state, e.hash.clone())).collect();
        assert_eq!(of_status, of_event, "each change is told both ways");
        assert!(events.iter().all(|e| e.project_id == self.p));
        events.iter().map(|e| (e.cause, e.state)).collect()
    }

    /// NW's and NT's view of P's two files.
    pub fn files(&self) -> (Kept, Kept) {
        (kept(&self.cfg()), kept(&self.st()))
    }

    /// The names in `projects`, for NT.
    pub fn names(&self) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(self.home.join("projects"))
            .expect("projects")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        out.sort();
        out
    }

    /// NT: no temporary file is left.
    #[track_caller]
    pub fn no_temp(&self) {
        assert!(
            self.names().iter().all(|n| !n.contains(".tmp")),
            "{:?}",
            self.names()
        );
    }

    /// `parse_config`: the values and unknown keys of `bytes`, or the problem; the file is never half used.
    #[track_caller]
    pub fn parse(
        &self,
        bytes: impl AsRef<[u8]>,
    ) -> Result<(ProjectConfig, Vec<String>), ConfigProblem> {
        self.put(bytes);
        let got = self.get();
        assert!(got.status.exists);
        match got.status.problem {
            Some(p) => {
                assert_eq!(got.status.state, ProjectConfigState::Unreadable);
                assert_eq!(got.config, None, "N2: no values while unreadable");
                assert_eq!(got.status.unknown_keys, Vec::<String>::new());
                assert_eq!(got.status.changes, None);
                Err(p)
            }
            None => Ok((got.config.expect("values"), got.status.unknown_keys)),
        }
    }

    /// The values of a file that must read.
    #[track_caller]
    pub fn reads(&self, text: &str) -> ProjectConfig {
        match self.parse(text) {
            Ok((config, _)) => config,
            Err(p) => panic!("{p:?} for\n{text}"),
        }
    }

    /// `list_changes(before, after)` over two files, the first one acknowledged.
    #[track_caller]
    pub fn changes(&self, before: &str, after: &str) -> Vec<ConfigChange> {
        self.put(before);
        self.ack();
        self.put(after);
        let status = self.get().status;
        if before == after {
            assert_eq!(status.state, ProjectConfigState::Ok);
            return Vec::new();
        }
        assert_eq!(status.state, ProjectConfigState::ChangedOutside, "{after}");
        status.changes.expect("changes")
    }

    /// `edit_file(old, config)`: the bytes after a `set` on an acknowledged file, checked to read back as `config`.
    #[track_caller]
    pub fn edit(&self, old: &str, config: &ProjectConfig) -> String {
        self.put(old);
        self.ack();
        self.set_ok(config);
        let got = self.get();
        assert_eq!(got.status.state, ProjectConfigState::Ok);
        assert_eq!(got.config.as_ref(), Some(config), "{}", self.text());
        self.text()
    }
}

fn open(
    home: &Path,
    statuses: &Arc<Mutex<Vec<ProjectConfigStatusParams>>>,
    events: &Arc<Mutex<Vec<ProjectConfigEvent>>>,
) -> Arc<ProjectConfigBook> {
    let book = ProjectConfigBook::new(home.to_path_buf());
    let sink = Arc::clone(statuses);
    book.set_status_listener(Arc::new(move |s| guard(&sink).push(s.clone())));
    let sink = Arc::clone(events);
    book.add_listener(Arc::new(move |e| guard(&sink).push(e.clone())));
    Arc::new(book)
}

/// The field a `set` based on the file as it is was refused for.
#[track_caller]
pub fn refused(b: &B, config: &ProjectConfig) -> Option<String> {
    match b.set(b.hash().as_deref(), config) {
        Err(ProjectConfigError::Invalid { field }) => field,
        got => panic!("not refused as invalid: {got:?}"),
    }
}

/// The state file svapna writes for `text`.
pub fn state_of(text: &str) -> Value {
    json!({ "v": 1, "hash": sha(text.as_bytes()), "text": text, "at": "2026-12-18T09:00:00Z" })
}
