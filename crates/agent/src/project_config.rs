//! Each project's config file, `projects/<projectId>.config.toml`, and its state file: read when it changes, held until acknowledged when changed outside, and written only by `set` (O1 C, H, W, I).

mod changes;
mod edit;
mod file;
mod summary;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use serde_json::{Map, Value, json};
use svapna_protocol::{
    ConfigProblem, ConfigProblemKind, ProjectConfig, ProjectConfigGetResult, ProjectConfigState,
    ProjectConfigStatusParams,
};
use svapna_store::{
    ProjectId, StoreError, layout, read_whole_file_capped, remove_whole_file, rfc3339_utc,
    write_file_whole,
};

use crate::rules::sha256_hex;
use file::{BOM, MAX_FILE_BYTES, Parsed, wire_name};

pub use summary::{CUT_MARKER, project_config_summary};

/// The state file's format version (H2).
const STATE_VERSION: u64 = 1;

/// The largest state file read (H2).
const MAX_STATE_BYTES: usize = 3 * 1024 * 1024;

/// Why a project's config changed (I3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectConfigCause {
    /// The app wrote it.
    Set,
    /// The user accepted an outside change.
    Acknowledged,
    /// A read found another state or hash.
    Read,
}

impl ProjectConfigCause {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Set => "set",
            Self::Acknowledged => "acknowledged",
            Self::Read => "read",
        }
    }
}

/// One change of a project's config (I3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectConfigEvent {
    /// The project.
    pub project_id: ProjectId,
    /// Why it changed.
    pub cause: ProjectConfigCause,
    /// The state now.
    pub state: ProjectConfigState,
    /// The file's hash now.
    pub hash: Option<String>,
    /// Whether a `set` changed what the gate runs or judges by; false for the other causes (O3-P1).
    pub gate_config_changed: bool,
}

/// Told of every change (I3), under the project's lock, so it must not call the book back.
pub type ProjectConfigListener = Arc<dyn Fn(&ProjectConfigEvent) + Send + Sync>;

/// Given each `projectConfig.status` to send (P4), under the project's lock, so it must not call the book back.
pub type ProjectConfigStatusListener = Arc<dyn Fn(&ProjectConfigStatusParams) + Send + Sync>;

/// A project's config as its readers see it (I1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectConfigView {
    /// The config's state.
    pub state: ProjectConfigState,
    /// Whether the file is there.
    pub exists: bool,
    /// The file's hash.
    pub hash: Option<String>,
    /// The file's values with defaults filled in; `None` while unreadable.
    pub current: Option<ProjectConfig>,
    /// The values svapna last wrote or the user last acknowledged; `None` when nothing is recorded.
    pub acknowledged: Option<ProjectConfig>,
}

/// Why a config change was refused.
#[derive(Debug)]
pub enum ProjectConfigError {
    /// The file changed outside the app and waits for an acknowledge (W3).
    Held,
    /// The file can't be used (W3, P3).
    Unreadable,
    /// The file's hash is not the one given (W4, P3).
    HashMismatch,
    /// A value breaks a rule, or without a field, the file would be over 1 MiB (W5).
    Invalid {
        /// The first failing field.
        field: Option<String>,
    },
    /// The edited text would not read back as the values sent, so it wasn't written.
    Edit,
    /// The file couldn't be written; it is as it was (P5).
    Store(StoreError),
}

impl std::fmt::Display for ProjectConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Held => f.write_str("the project config changed outside svapna"),
            Self::Unreadable => f.write_str("the project config can't be used"),
            Self::HashMismatch => f.write_str("the project config changed"),
            Self::Invalid { field: Some(field) } => write!(f, "{field} is not valid"),
            Self::Invalid { field: None } => f.write_str("the project config is too large"),
            Self::Edit => f.write_str("the project config could not be edited"),
            Self::Store(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ProjectConfigError {}

/// The file as svapna last wrote it or the user last acknowledged it (H2).
#[derive(Debug, Clone)]
struct Recorded {
    hash: String,
    config: ProjectConfig,
}

/// What a read of the file found.
#[derive(Debug, Clone)]
enum Content {
    Missing,
    Unreadable {
        problem: ConfigProblem,
        exists: bool,
    },
    Usable(Parsed),
}

/// The file's size and modification time (H3).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stamp {
    Missing,
    /// Never up to date, so the next read reads the bytes.
    Unknown,
    Known {
        len: u64,
        modified: SystemTime,
    },
}

#[derive(Debug, Clone)]
struct Snapshot {
    stamp: Stamp,
    hash: Option<String>,
    content: Content,
}

#[derive(Debug, Default)]
struct Project {
    recorded_read: bool,
    /// Why the state file can't be opened, so the record is unknown (H2).
    record_problem: Option<ConfigProblemKind>,
    recorded: Option<Recorded>,
    snapshot: Option<Snapshot>,
    /// The state and hash last told, or first found `ok`.
    told: Option<(ProjectConfigState, Option<String>)>,
}

impl Project {
    /// How the file stands against the recorded one (H4).
    fn state(&self) -> ProjectConfigState {
        if self.record_problem.is_some() {
            return ProjectConfigState::Unreadable;
        }
        match (self.snapshot.as_ref(), self.recorded.as_ref()) {
            (
                None
                | Some(Snapshot {
                    content: Content::Unreadable { .. },
                    ..
                }),
                _,
            ) => ProjectConfigState::Unreadable,
            (Some(s), None) if matches!(s.content, Content::Missing) => ProjectConfigState::Ok,
            (Some(s), Some(r)) if s.hash.as_ref() == Some(&r.hash) => ProjectConfigState::Ok,
            _ => ProjectConfigState::ChangedOutside,
        }
    }

    fn hash(&self) -> Option<String> {
        self.snapshot.as_ref().and_then(|s| s.hash.clone())
    }

    /// The file's values with defaults filled in, all defaults without a file (C9); `None` while unreadable.
    fn current(&self) -> Option<ProjectConfig> {
        if self.record_problem.is_some() {
            return None;
        }
        match &self.snapshot.as_ref()?.content {
            Content::Missing => Some(ProjectConfig::default()),
            Content::Unreadable { .. } => None,
            Content::Usable(parsed) => Some(parsed.config.clone()),
        }
    }

    fn exists(&self) -> bool {
        match self.snapshot.as_ref().map(|s| &s.content) {
            None | Some(Content::Missing) => false,
            Some(Content::Unreadable { exists, .. }) => *exists,
            Some(Content::Usable(_)) => true,
        }
    }
}

/// Every project's config, read lazily and shared by all its readers (I1).
pub struct ProjectConfigBook {
    home: PathBuf,
    projects: Mutex<HashMap<ProjectId, Arc<Mutex<Project>>>>,
    status_listener: Mutex<Option<ProjectConfigStatusListener>>,
    listeners: Mutex<Vec<ProjectConfigListener>>,
}

impl std::fmt::Debug for ProjectConfigBook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectConfigBook")
            .field("home", &self.home)
            .finish_non_exhaustive()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn stamp_of(path: &Path) -> Stamp {
    match std::fs::metadata(path) {
        Ok(m) => m
            .modified()
            .map_or(Stamp::Unknown, |modified| Stamp::Known {
                len: m.len(),
                modified,
            }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Stamp::Missing,
        Err(_) => Stamp::Unknown,
    }
}

/// Reads a file of at most `max` bytes; a longer one comes back longer than `max`.
fn read_capped(path: &Path, max: usize) -> Result<Option<Vec<u8>>, StoreError> {
    read_whole_file_capped(path, u64::try_from(max).unwrap_or(u64::MAX))
}

/// Reads a state file; anything that isn't exactly one svapna wrote counts as nothing recorded (H2, Z6, Z23).
fn recorded_of(bytes: &[u8]) -> Option<Recorded> {
    if bytes.len() > MAX_STATE_BYTES {
        return None;
    }
    let value: Value = serde_json::from_slice(bytes).ok()?;
    if value.get("v")?.as_u64() != Some(STATE_VERSION) {
        return None;
    }
    value.get("at")?.as_str()?;
    let hash = value.get("hash")?.as_str()?;
    let text = value.get("text")?.as_str()?.as_bytes();
    if sha256_hex(text) != hash {
        return None;
    }
    Some(Recorded {
        hash: hash.to_owned(),
        config: file::parse(text).ok()?.config,
    })
}

fn state_bytes(hash: &str, text: &str) -> Vec<u8> {
    let mut bytes = serde_json::to_vec(&json!({
        "v": STATE_VERSION,
        "hash": hash,
        "text": text,
        "at": rfc3339_utc(SystemTime::now()),
    }))
    .unwrap_or_default();
    bytes.push(b'\n');
    bytes
}

/// The first rule `config` breaks as a new file, its size included, as `set` checks it (W5; O7 T4).
pub(crate) fn new_file_problem(config: &ProjectConfig) -> Option<ConfigProblem> {
    file::parse(file::new_file(config).as_bytes()).err()
}

/// The file's new text for `config`, checked to read back as it (W5, W6, Z5).
fn new_text(
    bytes: Option<&[u8]>,
    current: &ProjectConfig,
    config: &ProjectConfig,
) -> Result<(String, Parsed), ProjectConfigError> {
    let text = match bytes {
        None => file::new_file(config),
        Some(bytes) => {
            let text = std::str::from_utf8(bytes).map_err(|_| ProjectConfigError::Edit)?;
            let (bom, body) = match text.strip_prefix(BOM) {
                Some(body) => (BOM, body),
                None => ("", text),
            };
            let edited = edit::edit(body, current, config).ok_or(ProjectConfigError::Edit)?;
            format!("{bom}{edited}")
        }
    };
    match file::parse(text.as_bytes()) {
        Ok(parsed) if parsed.config == *config => Ok((text, parsed)),
        Err(p) if p.kind == ConfigProblemKind::TooLarge => {
            Err(ProjectConfigError::Invalid { field: None })
        }
        _ => Err(ProjectConfigError::Edit),
    }
}

/// Whether a value the gate runs or judges by differs (O3 W3).
fn gate_config_differs(a: &ProjectConfig, b: &ProjectConfig) -> bool {
    a.test != b.test
        || a.constraint != b.constraint
        || a.criteria != b.criteria
        || a.test_files != b.test_files
        || a.check_config != b.check_config
}

fn invalid(problem: ConfigProblem) -> ProjectConfigError {
    ProjectConfigError::Invalid {
        field: problem.field,
    }
}

/// The config of a `projectConfig.set` as sent (W5).
/// # Errors
/// [`ProjectConfigError::Invalid`] with the first field, in C3's order, that is missing, of another type or breaks a rule.
pub fn config_from_wire(config: &Map<String, Value>) -> Result<ProjectConfig, ProjectConfigError> {
    file::from_wire(config).map_err(invalid)
}

impl ProjectConfigBook {
    /// The configs of the projects under `home`.
    #[must_use]
    pub fn new(home: PathBuf) -> Self {
        Self {
            home,
            projects: Mutex::new(HashMap::new()),
            status_listener: Mutex::new(None),
            listeners: Mutex::new(Vec::new()),
        }
    }

    /// Sets what sends each `projectConfig.status` (P4).
    pub fn set_status_listener(&self, listener: ProjectConfigStatusListener) {
        *lock(&self.status_listener) = Some(listener);
    }

    /// Adds a reader told of every change (I3).
    pub fn add_listener(&self, listener: ProjectConfigListener) {
        lock(&self.listeners).push(listener);
    }

    /// The project's config file (I4).
    #[must_use]
    pub fn file(&self, project: &ProjectId) -> PathBuf {
        layout::project_config_path(&self.home, project)
    }

    /// The project's state file (I4).
    #[must_use]
    pub fn state_file(&self, project: &ProjectId) -> PathBuf {
        layout::project_config_state_path(&self.home, project)
    }

    fn project(&self, project: &ProjectId) -> Arc<Mutex<Project>> {
        Arc::clone(lock(&self.projects).entry(project.clone()).or_default())
    }

    /// The `projectConfig.status` of a project as last read (P4).
    fn status(&self, project: &ProjectId, p: &Project) -> ProjectConfigStatusParams {
        let state = p.state();
        let changes = (state == ProjectConfigState::ChangedOutside).then(|| {
            let defaults = ProjectConfig::default();
            let before = p.recorded.as_ref().map_or(&defaults, |r| &r.config);
            changes::changes(before, &p.current().unwrap_or_default())
        });
        let (problem, unknown_keys) = match p.snapshot.as_ref().map(|s| &s.content) {
            Some(Content::Unreadable { problem, .. }) => (Some(problem.clone()), Vec::new()),
            _ if p.record_problem.is_some() => (p.record_problem.map(file::problem), Vec::new()),
            Some(Content::Usable(parsed)) => (None, parsed.unknown_keys.clone()),
            None | Some(Content::Missing) => (None, Vec::new()),
        };
        ProjectConfigStatusParams {
            project_id: project.as_str().to_owned(),
            state,
            exists: p.exists(),
            hash: p.hash(),
            file: self.file(project).to_string_lossy().into_owned(),
            changes,
            problem,
            unknown_keys,
        }
    }

    /// Tells and logs a write, an acknowledge, or a read that found another state or hash; a first `ok` is not told (I3, P4, R2).
    fn notify(
        &self,
        project: &ProjectId,
        p: &mut Project,
        cause: ProjectConfigCause,
        gate_config_changed: bool,
    ) {
        let now = (p.state(), p.hash());
        let told = match &p.told {
            _ if cause != ProjectConfigCause::Read => true,
            None => now.0 != ProjectConfigState::Ok,
            Some(last) => *last != now,
        };
        let last = p.told.replace(now.clone());
        if !told {
            return;
        }
        let (state, hash) = now;
        tracing::info!(
            project = %project,
            cause = cause.as_str(),
            state = wire_name(&state),
            old_hash = last.and_then(|(_, hash)| hash),
            new_hash = hash,
            "project config"
        );
        let listener = lock(&self.status_listener).clone();
        if let Some(listener) = listener {
            listener(&self.status(project, p));
        }
        let listeners = lock(&self.listeners).clone();
        let event = ProjectConfigEvent {
            project_id: project.clone(),
            cause,
            state,
            hash,
            gate_config_changed,
        };
        for listener in listeners {
            listener(&event);
        }
    }

    /// Reads the state file once; while it can't be opened the record is unknown, and every read tries again (H2).
    fn load_recorded(&self, project: &ProjectId, p: &mut Project) {
        if p.recorded_read {
            return;
        }
        let read = read_capped(&self.state_file(project), MAX_STATE_BYTES);
        let found = read.as_ref().err().map(|e| match e {
            StoreError::Locked { .. } => ConfigProblemKind::Locked,
            _ => ConfigProblemKind::Io,
        });
        let before = std::mem::replace(&mut p.record_problem, found);
        match read {
            Ok(bytes) => {
                p.recorded_read = true;
                p.recorded = bytes.as_deref().and_then(recorded_of);
            }
            Err(e) if before != found => {
                tracing::warn!(project = %project, error = %e, "the project config's state file could not be opened");
            }
            Err(_) => {}
        }
    }

    /// Reads the file's bytes whatever its size and time say, tells any change, and returns the bytes of a usable file (H3, H8).
    fn reread(&self, project: &ProjectId, p: &mut Project) -> Option<Vec<u8>> {
        self.load_recorded(project, p);
        let path = self.file(project);
        // Taken before the read, so a write in between makes the next read read again.
        let stamp = stamp_of(&path);
        let unreadable = |kind, exists| Content::Unreadable {
            problem: file::problem(kind),
            exists,
        };
        let read = read_capped(&path, MAX_FILE_BYTES);
        let (hash, content) = match &read {
            Ok(None) => (None, Content::Missing),
            Ok(Some(bytes)) if bytes.len() > MAX_FILE_BYTES => {
                (None, unreadable(ConfigProblemKind::TooLarge, true))
            }
            Ok(Some(bytes)) => (
                Some(sha256_hex(bytes)),
                match file::parse(bytes) {
                    Ok(parsed) => Content::Usable(parsed),
                    Err(problem) => Content::Unreadable {
                        problem,
                        exists: true,
                    },
                },
            ),
            Err(StoreError::Locked { .. }) => (None, unreadable(ConfigProblemKind::Locked, true)),
            Err(_) => (
                None,
                unreadable(
                    ConfigProblemKind::Io,
                    std::fs::symlink_metadata(&path).is_ok(),
                ),
            ),
        };
        p.snapshot = Some(Snapshot {
            stamp,
            hash,
            content,
        });
        self.notify(project, p, ProjectConfigCause::Read, false);
        read.ok().flatten()
    }

    /// Reads the file again when its size or time changed or it was unreadable (H3).
    fn refresh(&self, project: &ProjectId, p: &mut Project) {
        let stamp = stamp_of(&self.file(project));
        let fresh = p.recorded_read
            && stamp != Stamp::Unknown
            && p.snapshot.as_ref().is_some_and(|s| {
                s.stamp == stamp && !matches!(s.content, Content::Unreadable { .. })
            });
        if !fresh {
            self.reread(project, p);
        }
    }

    /// The project's config as its readers see it, the file read again if it changed (I1). Blocking.
    pub fn view(&self, project: &ProjectId) -> ProjectConfigView {
        let slot = self.project(project);
        let mut p = lock(&slot);
        self.refresh(project, &mut p);
        ProjectConfigView {
            state: p.state(),
            exists: p.exists(),
            hash: p.hash(),
            current: p.current(),
            acknowledged: p.recorded.as_ref().map(|r| r.config.clone()),
        }
    }

    /// `projectConfig.get` (P1): the status and values, the file's bytes always read again. Blocking.
    pub fn get(&self, project: &ProjectId) -> ProjectConfigGetResult {
        let slot = self.project(project);
        let mut p = lock(&slot);
        self.reread(project, &mut p);
        ProjectConfigGetResult {
            status: self.status(project, &p),
            config: p.current(),
        }
    }

    /// The status of every project read so far whose state isn't `ok`, for a new connection (P4). Blocking.
    #[must_use]
    pub fn known_not_ok(&self) -> Vec<ProjectConfigStatusParams> {
        let projects: Vec<(ProjectId, Arc<Mutex<Project>>)> = lock(&self.projects)
            .iter()
            .map(|(id, slot)| (id.clone(), Arc::clone(slot)))
            .collect();
        projects
            .iter()
            .filter_map(|(id, slot)| {
                let p = lock(slot);
                (p.snapshot.is_some() && p.state() != ProjectConfigState::Ok)
                    .then(|| self.status(id, &p))
            })
            .collect()
    }

    /// Records the file as svapna's own or the user's, `None` for no file; a state file that can't follow is only logged, and the next start holds the file (W2, H7, Z13).
    fn record(&self, project: &ProjectId, p: &mut Project, file: Option<(Recorded, &str)>) {
        let path = self.state_file(project);
        let (recorded, written) = match file {
            None => (None, remove_whole_file(&path)),
            Some((recorded, text)) => {
                let written = write_file_whole(&path, &state_bytes(&recorded.hash, text));
                (Some(recorded), written)
            }
        };
        if let Err(e) = written {
            tracing::warn!(project = %project, error = %e, "the project config's state file could not be updated");
        }
        p.recorded = recorded;
        p.recorded_read = true;
    }

    /// `projectConfig.set` (P2, W): writes the final values and returns the file's hash. Blocking.
    /// # Errors
    /// In order: a value that breaks a rule, a held or unreadable file, a stale `base_hash`, a file over 1 MiB, or a failed write; nothing is written.
    pub fn set(
        &self,
        project: &ProjectId,
        base_hash: Option<&str>,
        config: &ProjectConfig,
    ) -> Result<String, ProjectConfigError> {
        file::validate(config).map_err(invalid)?;
        let config = ProjectConfig {
            criteria: file::lf(&config.criteria),
            ..config.clone()
        };
        let slot = self.project(project);
        let mut p = lock(&slot);
        let bytes = self.reread(project, &mut p);
        match p.state() {
            ProjectConfigState::ChangedOutside => return Err(ProjectConfigError::Held),
            ProjectConfigState::Unreadable => return Err(ProjectConfigError::Unreadable),
            ProjectConfigState::Ok => {}
        }
        let hash = p.hash();
        if hash.as_deref() != base_hash {
            return Err(ProjectConfigError::HashMismatch);
        }
        let current = p.current().unwrap_or_default();
        if let Some(hash) = hash
            && current == config
        {
            return Ok(hash);
        }
        let (text, parsed) = new_text(bytes.as_deref(), &current, &config)?;
        write_file_whole(&self.file(project), text.as_bytes())
            .map_err(ProjectConfigError::Store)?;
        let gate_config_changed = gate_config_differs(&current, &config);
        let hash = sha256_hex(text.as_bytes());
        let recorded = Recorded {
            hash: hash.clone(),
            config,
        };
        self.record(project, &mut p, Some((recorded, &text)));
        p.snapshot = Some(Snapshot {
            stamp: Stamp::Unknown,
            hash: Some(hash.clone()),
            content: Content::Usable(parsed),
        });
        self.notify(
            project,
            &mut p,
            ProjectConfigCause::Set,
            gate_config_changed,
        );
        Ok(hash)
    }

    /// `projectConfig.acknowledge` (P3): records the file as it is, only if its hash is `hash`, `None` for no file. Blocking.
    /// # Errors
    /// [`ProjectConfigError::Unreadable`], or [`ProjectConfigError::HashMismatch`] when the file's hash is another; nothing is recorded.
    pub fn acknowledge(
        &self,
        project: &ProjectId,
        hash: Option<&str>,
    ) -> Result<(), ProjectConfigError> {
        let slot = self.project(project);
        let mut p = lock(&slot);
        let bytes = self.reread(project, &mut p);
        let Some(config) = p.current() else {
            return Err(ProjectConfigError::Unreadable);
        };
        if p.hash().as_deref() != hash {
            return Err(ProjectConfigError::HashMismatch);
        }
        if p.state() == ProjectConfigState::Ok {
            return Ok(());
        }
        let text = bytes
            .as_deref()
            .and_then(|b| std::str::from_utf8(b).ok())
            .unwrap_or_default();
        let file = p.hash().map(|hash| (Recorded { hash, config }, text));
        self.record(project, &mut p, file);
        self.notify(project, &mut p, ProjectConfigCause::Acknowledged, false);
        Ok(())
    }
}
