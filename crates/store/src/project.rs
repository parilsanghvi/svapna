//! Project identity: project files, remembered answers in `projects\folders.json`, and the folder resolver (P1 to P4, R3-4, S15 to S18, S24 to S28, S30 to S34, S39).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use svapna_ipc::home::normalize_final_path;

use crate::chat::whole_file_json;
use crate::clock::rfc3339_utc;
use crate::error::StoreError;
use crate::fsx;
use crate::git::run::Cancel;
use crate::git::{self, GIT_TIMEOUT, Git, Probe, Until};
use crate::ids::{ProjectId, new_uuid_v7};
use crate::jsonl::SCHEMA_VERSION;
use crate::layout::{
    CONFIG_STATE_SUFFIX, FOLDERS_FILE, PREFERENCES_SUFFIX, folders_path, project_path, projects_dir,
};
use crate::store::Store;

/// A project file, `projects\<projectId>.json` (D, P4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    /// The id; never changes once created (P4).
    pub project_id: ProjectId,
    /// Root commits seen so far (S24); empty for a path-keyed project.
    pub root_commits: BTreeSet<String>,
    /// Where svapna last saw it, for display (S18, S31).
    pub last_known_path: String,
    /// When it was created, RFC 3339 in UTC.
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectFile {
    v: u64,
    project_id: String,
    root_commits: Vec<String>,
    last_known_path: String,
    created_at: String,
}

fn decode_project(file: &Path, id: &ProjectId, bytes: &[u8]) -> Result<Project, StoreError> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|_| StoreError::damaged(file, "not valid JSON"))?;
    match value.get("v").and_then(Value::as_u64) {
        Some(v) if v > SCHEMA_VERSION => {
            return Err(StoreError::NewerFormat {
                file: file.to_path_buf(),
                version: v,
            });
        }
        Some(v) if v >= 1 => {}
        _ => return Err(StoreError::damaged(file, "missing or invalid v")),
    }
    let raw: ProjectFile = serde_json::from_value(value)
        .map_err(|_| StoreError::damaged(file, "a field is missing or has the wrong type"))?;
    let project_id = ProjectId::parse(&raw.project_id)
        .ok()
        .filter(|p| p == id)
        .ok_or_else(|| StoreError::damaged(file, "projectId does not match its file name"))?;
    Ok(Project {
        project_id,
        root_commits: raw.root_commits.into_iter().collect(),
        last_known_path: raw.last_known_path,
        created_at: raw.created_at,
    })
}

/// One remembered answer (S16, S25).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FolderAnswer {
    project_id: String,
    /// The folder's root commits when the answer was given.
    roots: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct FoldersFile {
    v: u64,
    /// Keyed by the folder's canonical form.
    folders: BTreeMap<String, FolderAnswer>,
}

impl Store {
    /// Loads one project file (S6).
    /// # Errors
    /// [`StoreError::Damaged`] when it is missing, invalid or misnamed; [`StoreError::NewerFormat`] for a higher `v`.
    pub fn load_project(&self, id: &ProjectId) -> Result<Project, StoreError> {
        let file = project_path(self.root(), id);
        let bytes = fsx::read_file(&file)?.ok_or_else(|| StoreError::damaged(&file, "missing"))?;
        decode_project(&file, id, &bytes)
    }

    /// Every project, in id order; files that are not `<projectId>.json` are skipped, a project's config state file without a warning (O1 C1).
    /// # Errors
    /// As for [`Store::load_project`], for any project file.
    pub fn list_projects(&self) -> Result<Vec<Project>, StoreError> {
        let dir = projects_dir(self.root());
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(StoreError::io(&dir, e)),
        };
        let mut ids = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(".json")) else {
                continue;
            };
            let is_beside = [CONFIG_STATE_SUFFIX, PREFERENCES_SUFFIX].iter().any(|end| {
                name.to_str()
                    .and_then(|n| n.strip_suffix(end))
                    .is_some_and(|id| ProjectId::parse(id).is_ok())
            });
            if name == FOLDERS_FILE || is_beside || !entry.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            match ProjectId::parse(stem) {
                Ok(id) => ids.push(id),
                Err(_) => {
                    tracing::warn!(file = %entry.path().display(), "skipped a file under projects that is not a project id");
                }
            }
        }
        ids.sort();
        ids.iter().map(|id| self.load_project(id)).collect()
    }

    fn write_project(&self, p: &Project) -> Result<(), StoreError> {
        let file = ProjectFile {
            v: SCHEMA_VERSION,
            project_id: p.project_id.as_str().to_owned(),
            root_commits: p.root_commits.iter().cloned().collect(),
            last_known_path: p.last_known_path.clone(),
            created_at: p.created_at.clone(),
        };
        fsx::write_whole_file(
            &project_path(self.root(), &p.project_id),
            &whole_file_json(&file),
        )
    }

    fn create_project(
        &self,
        roots: &BTreeSet<String>,
        last_known_path: &str,
    ) -> Result<Project, StoreError> {
        let now = self.now();
        let project = Project {
            project_id: ProjectId::generate(now).map_err(|e| StoreError::io(self.root(), e))?,
            root_commits: roots.clone(),
            last_known_path: last_known_path.to_owned(),
            created_at: rfc3339_utc(now),
        };
        self.write_project(&project)?;
        Ok(project)
    }

    /// A damaged file is ignored with a warning and treated as empty (S30).
    fn load_folders(&self) -> FoldersFile {
        let file = folders_path(self.root());
        let bytes = match fsx::read_file(&file) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return FoldersFile::default(),
            Err(e) => {
                tracing::warn!(error = %e, "projects/folders.json unreadable; treated as empty");
                return FoldersFile::default();
            }
        };
        match serde_json::from_slice::<FoldersFile>(&bytes) {
            Ok(f) if (1..=SCHEMA_VERSION).contains(&f.v) => f,
            _ => {
                tracing::warn!(file = %file.display(), "projects/folders.json damaged or newer; treated as empty");
                FoldersFile::default()
            }
        }
    }

    fn write_folders(&self, folders: &FoldersFile) -> Result<(), StoreError> {
        fsx::write_whole_file(&folders_path(self.root()), &whole_file_json(folders))
    }
}

/// Fully resolved and case-insensitive when it exists, else its text (S18; P1.1 K14, K30).
#[must_use]
pub fn canonical_path(path: &str) -> String {
    let p = path.replace('/', "\\");
    match fs::canonicalize(&p) {
        Ok(resolved) => normalize_final_path(&resolved.to_string_lossy()),
        Err(_) => normalize_final_path(&p),
    }
}

/// How git fared for a resolved folder (S28, S33, S39).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitStatus {
    /// git answered (the folder may or may not be in a repo).
    Ok,
    /// No git binary: the folder is path-keyed.
    Missing,
    /// git refused the folder, failed, or timed out, so it is path-keyed.
    Refused {
        /// A call hit its 10-second timeout (S33).
        timeout: bool,
    },
    /// The folder's git data isn't all local, so git was not asked and it is path-keyed.
    NotLocal,
}

/// A candidate of an ask (P3, S1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// The candidate's id.
    pub project_id: ProjectId,
    /// Where svapna last saw it.
    pub last_known_path: String,
}

/// Held until answered; survives a dropped connection, not a daemon restart (P3, S17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The ask's id.
    pub ask_id: String,
    /// The folder as first picked.
    pub folder: String,
    /// The candidate projects; "new project" is always also an option.
    pub candidates: Vec<Candidate>,
}

/// What a pick resolved to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// The folder's project.
    Project {
        /// The project.
        project_id: ProjectId,
        /// How git fared.
        git: GitStatus,
    },
    /// The user must choose first; picking the same folder again gives the same ask (P2, S17).
    Ask {
        /// The ask.
        ask: Ask,
        /// How git fared.
        git: GitStatus,
    },
}

/// Whose folder [`ProjectResolver::owner`] found it to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    /// This project's.
    Project(ProjectId),
    /// No project's, or the user would be asked which.
    Nobody,
    /// git failed, or the time ran out first.
    Unknown,
}

/// A pick's project with its file not yet written (O7 G2).
#[derive(Debug, Clone)]
pub struct Unwritten {
    project_id: Option<ProjectId>,
    key: Key,
}

impl Unwritten {
    /// The matched project; `None` when settling creates one.
    #[must_use]
    pub const fn project_id(&self) -> Option<&ProjectId> {
        self.project_id.as_ref()
    }
}

/// What [`ProjectResolver::plan`] found.
#[derive(Debug, Clone)]
pub enum Planned {
    /// The folder's project, written once settled.
    Project {
        /// The project.
        project: Unwritten,
        /// How git fared.
        git: GitStatus,
    },
    /// The user must choose first, as for [`Resolution::Ask`].
    Ask {
        /// The ask.
        ask: Ask,
        /// How git fared.
        git: GitStatus,
    },
}

/// Why a pick failed (S18, S37).
#[derive(Debug)]
pub enum ResolveError {
    /// The path does not exist (or is not absolute). Nothing was created.
    FolderNotFound,
    /// The path is a file, not a folder. Nothing was created.
    NotAFolder,
    /// A store file could not be read or written.
    Store(StoreError),
}

/// Why an answer failed (S37).
#[derive(Debug)]
pub enum AnswerError {
    /// No pending ask has that id.
    UnknownAsk,
    /// The choice is neither a candidate's id nor `"new"`.
    InvalidChoice,
    /// A store file could not be read or written.
    Store(StoreError),
}

impl From<StoreError> for ResolveError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

impl From<StoreError> for AnswerError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

/// The `choice` that asks for a new project.
pub const NEW_PROJECT_CHOICE: &str = "new";

/// What a pick is matched on.
#[derive(Debug, Clone)]
struct Key {
    /// The path shown and stored as `lastKnownPath` (S31).
    display: String,
    /// Its canonical form.
    canonical: String,
    /// Reliable root commits, if any.
    roots: Option<BTreeSet<String>>,
    /// A linked worktree (S26).
    linked: bool,
}

#[derive(Debug, Clone)]
struct PendingAsk {
    ask: Ask,
    key: Key,
}

#[derive(Debug, Default)]
struct Pending {
    by_id: HashMap<String, PendingAsk>,
    /// Ask id by canonical folder key.
    by_folder: HashMap<String, String>,
}

/// Resolves picked folders to projects, holding pending asks; no git path means git is missing (P1 to P3, S17, S34).
pub struct ProjectResolver {
    store: Arc<Store>,
    git: Option<Git>,
    pending: Mutex<Pending>,
}

impl std::fmt::Debug for ProjectResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectResolver")
            .field("git", &self.git)
            .finish_non_exhaustive()
    }
}

enum Decision {
    Use(ProjectId),
    Create,
    Ask(Vec<ProjectId>),
}

enum Answered {
    Use(ProjectId),
    /// Its project's roots are no longer the folder's.
    Stale,
    No,
}

fn overlaps(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    a.iter().any(|x| b.contains(x))
}

impl ProjectResolver {
    /// `None` treats git as missing; git runs with the store's root as its working folder.
    #[must_use]
    pub fn new(store: Arc<Store>, git: Option<PathBuf>) -> Self {
        let work_dir = store.root().to_path_buf();
        Self {
            git: git.map(|exe| Git {
                exe,
                work_dir,
                timeout: GIT_TIMEOUT,
                until: None,
            }),
            store,
            pending: Mutex::new(Pending::default()),
        }
    }

    /// Sets the per-call git timeout (10 seconds by default, S27).
    #[must_use]
    pub fn with_git_timeout(mut self, timeout: Duration) -> Self {
        if let Some(git) = &mut self.git {
            git.timeout = timeout;
        }
        self
    }

    /// The git binary in use, if any.
    #[must_use]
    pub fn git_path(&self) -> Option<&Path> {
        self.git.as_ref().map(|g| g.exe.as_path())
    }

    /// The pending asks.
    #[must_use]
    pub fn pending_asks(&self) -> Vec<Ask> {
        let pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        pending.by_id.values().map(|p| p.ask.clone()).collect()
    }

    /// Whose folder this is, by the matching of [`ProjectResolver::resolve`], with nothing written or asked and no call past `deadline` (M4 CO2).
    /// # Errors
    /// As for [`ProjectResolver::resolve`].
    pub fn owner(
        &self,
        folder: &str,
        deadline: Instant,
        cancel: Arc<dyn Cancel + Send + Sync>,
    ) -> Result<Owner, ResolveError> {
        let until = Some(Until { deadline, cancel });
        let git = self.git.clone().map(|git| Git { until, ..git });
        let (key, status) = Self::key_with(git.as_ref(), folder)?;
        if matches!(status, GitStatus::Refused { .. }) {
            return Ok(Owner::Unknown);
        }
        let projects = self.store.list_projects()?;
        let id = match Self::decide(&key, &projects) {
            Decision::Use(id) => Some(id),
            Decision::Create => None,
            Decision::Ask(candidates) => {
                let folders = self.store.load_folders();
                match Self::answered(&folders, &key, &candidates, &projects) {
                    Answered::Use(id) => Some(id),
                    Answered::Stale | Answered::No => None,
                }
            }
        };
        Ok(id.map_or(Owner::Nobody, Owner::Project))
    }

    /// Probes `path` and writes its `project probe timing` line (perf Z0.3).
    fn timed_probe(git: Option<&Git>, path: &Path) -> Probe {
        let start = Instant::now();
        let before = git::starts();
        let probe = git.map_or(Probe::Missing, |g| g.probe(path));
        let duration_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        let result = match probe {
            Probe::NotRepo => "notRepo",
            Probe::Bare => "bare",
            Probe::Refused { .. } => "refused",
            Probe::Missing => "missing",
            Probe::NotLocal => "notLocal",
            Probe::Repo { .. } => "repo",
        };
        tracing::info!(
            duration_ms,
            git_calls = git::starts() - before,
            result,
            "project probe timing"
        );
        probe
    }

    /// Resolves a picked folder, writing nothing inside it and blocking up to the git timeout (P1, P2, S15 to S18, S24 to S28, S31, S39, N1).
    /// # Errors
    /// [`ResolveError::FolderNotFound`] or [`ResolveError::NotAFolder`] before anything is created (S18); [`ResolveError::Store`] for a damaged or unwritable file.
    pub fn resolve(&self, folder: &str) -> Result<Resolution, ResolveError> {
        let (key, git) = self.key_of(folder)?;
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let projects = self.store.list_projects()?;
        let decision = Self::decide(&key, &projects);
        let id = match decision {
            Decision::Use(id) => id,
            Decision::Create => {
                let roots = key.roots.clone().unwrap_or_default();
                return Ok(Resolution::Project {
                    project_id: self.store.create_project(&roots, &key.display)?.project_id,
                    git,
                });
            }
            Decision::Ask(candidates) => {
                if let Some(id) = self.remembered(&key, &candidates, &projects) {
                    id
                } else {
                    let ask = self.ask(&mut pending, folder, &key, &candidates, &projects)?;
                    return Ok(Resolution::Ask { ask, git });
                }
            }
        };
        // A matched or remembered project: drop any stale ask for the folder.
        if let Some(ask_id) = pending.by_folder.remove(&key.canonical) {
            pending.by_id.remove(&ask_id);
        }
        drop(pending);
        self.adopt(&id, &key)?;
        Ok(Resolution::Project {
            project_id: id,
            git,
        })
    }

    /// As [`ProjectResolver::resolve`], but a project file is neither created nor updated until [`ProjectResolver::settle`] (O7 G2).
    /// # Errors
    /// As for [`ProjectResolver::resolve`].
    pub fn plan(&self, folder: &str) -> Result<Planned, ResolveError> {
        let (key, git) = self.key_of(folder)?;
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let projects = self.store.list_projects()?;
        let project_id = match Self::decide(&key, &projects) {
            Decision::Use(id) => Some(id),
            Decision::Create => None,
            Decision::Ask(candidates) => {
                if let Some(id) = self.remembered(&key, &candidates, &projects) {
                    Some(id)
                } else {
                    let ask = self.ask(&mut pending, folder, &key, &candidates, &projects)?;
                    return Ok(Planned::Ask { ask, git });
                }
            }
        };
        Ok(Planned::Project {
            project: Unwritten { project_id, key },
            git,
        })
    }

    /// Writes what a [`ProjectResolver::plan`] left unwritten and gives the project; a new one is matched again first, in case another pick made it since.
    /// # Errors
    /// [`StoreError`] for a damaged or unwritable file.
    pub fn settle(&self, project: &Unwritten) -> Result<ProjectId, StoreError> {
        let key = &project.key;
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let id = match &project.project_id {
            Some(id) => id.clone(),
            None => match Self::decide(key, &self.store.list_projects()?) {
                Decision::Use(id) => id,
                Decision::Create | Decision::Ask(_) => {
                    let roots = key.roots.clone().unwrap_or_default();
                    return Ok(self.store.create_project(&roots, &key.display)?.project_id);
                }
            },
        };
        if let Some(ask_id) = pending.by_folder.remove(&key.canonical) {
            pending.by_id.remove(&ask_id);
        }
        drop(pending);
        self.adopt(&id, key)?;
        Ok(id)
    }

    /// The pick's match key and how git fared, with nothing written (S18, S24 to S28, S31).
    fn key_of(&self, folder: &str) -> Result<(Key, GitStatus), ResolveError> {
        Self::key_with(self.git.as_ref(), folder)
    }

    fn key_with(git: Option<&Git>, folder: &str) -> Result<(Key, GitStatus), ResolveError> {
        let path = Path::new(folder);
        if !path.is_absolute() {
            return Err(ResolveError::FolderNotFound);
        }
        match fs::metadata(path) {
            Ok(m) if m.is_dir() => {}
            Ok(_) => return Err(ResolveError::NotAFolder),
            Err(_) => return Err(ResolveError::FolderNotFound),
        }
        let probe = Self::timed_probe(git, path);
        let plain = |git| {
            (
                Key {
                    display: folder.to_owned(),
                    canonical: canonical_path(folder),
                    roots: None,
                    linked: false,
                },
                git,
            )
        };
        let (key, git) = match probe {
            Probe::NotRepo | Probe::Bare => plain(GitStatus::Ok),
            Probe::Missing => plain(GitStatus::Missing),
            Probe::NotLocal => plain(GitStatus::NotLocal),
            Probe::Refused { timeout } => plain(GitStatus::Refused { timeout }),
            Probe::Repo {
                key_path,
                linked_worktree,
                roots,
            } => (
                Key {
                    canonical: canonical_path(&key_path),
                    display: key_path,
                    roots,
                    linked: linked_worktree,
                },
                GitStatus::Ok,
            ),
        };
        Ok((key, git))
    }

    /// The P2 outcome, before remembered answers.
    fn decide(key: &Key, projects: &[Project]) -> Decision {
        let path_matches: Vec<&Project> = projects
            .iter()
            .filter(|p| canonical_path(&p.last_known_path) == key.canonical)
            .collect();
        let commit_matches: Vec<&Project> = key.roots.as_ref().map_or_else(Vec::new, |roots| {
            projects
                .iter()
                .filter(|p| overlaps(&p.root_commits, roots))
                .collect()
        });
        let ids = |v: &[&Project]| v.iter().map(|p| p.project_id.clone()).collect::<Vec<_>>();
        let union = || {
            let mut all = ids(&commit_matches);
            for p in &path_matches {
                if !all.contains(&p.project_id) {
                    all.push(p.project_id.clone());
                }
            }
            all
        };
        if commit_matches.is_empty() {
            return match path_matches[..] {
                [] => Decision::Create,
                // Non-git, shallow or empty repo, or roots seen first on a path-keyed project (R3-4, S15).
                [p] if key.roots.is_none() || p.root_commits.is_empty() => {
                    Decision::Use(p.project_id.clone())
                }
                // The repo at that path was replaced, or several path matches.
                _ => Decision::Ask(ids(&path_matches)),
            };
        }
        let in_commit = |p: &&&Project| commit_matches.iter().any(|c| c.project_id == p.project_id);
        if let [only] = commit_matches[..]
            && path_matches.iter().all(|p| p.project_id == only.project_id)
        {
            return Decision::Use(only.project_id.clone());
        }
        let both: Vec<&&Project> = path_matches.iter().filter(in_commit).collect();
        if commit_matches.len() > 1
            && let [one] = both[..]
        {
            return Decision::Use(one.project_id.clone());
        }
        Decision::Ask(union())
    }

    /// A remembered answer that still applies; one whose roots no longer overlap is dropped (S16, S25, S30).
    fn remembered(
        &self,
        key: &Key,
        candidates: &[ProjectId],
        projects: &[Project],
    ) -> Option<ProjectId> {
        let folders = self.store.load_folders();
        match Self::answered(&folders, key, candidates, projects) {
            Answered::Use(id) => Some(id),
            Answered::Stale => {
                self.drop_answer(folders, &key.canonical);
                None
            }
            Answered::No => None,
        }
    }

    /// What a remembered answer says about the folder now, with nothing written.
    fn answered(
        folders: &FoldersFile,
        key: &Key,
        candidates: &[ProjectId],
        projects: &[Project],
    ) -> Answered {
        let Some(answer) = folders.folders.get(&key.canonical) else {
            return Answered::No;
        };
        let Ok(id) = ProjectId::parse(&answer.project_id) else {
            return Answered::No;
        };
        let Some(project) = projects.iter().find(|p| p.project_id == id) else {
            return Answered::No;
        };
        if !candidates.contains(&id) {
            return Answered::No;
        }
        let seen: BTreeSet<String> = answer.roots.iter().cloned().collect();
        let still = match &key.roots {
            None => seen.is_empty(),
            Some(now) if !overlaps(now, &project.root_commits) => return Answered::Stale,
            Some(now) => overlaps(now, &seen),
        };
        if still {
            Answered::Use(id)
        } else {
            Answered::No
        }
    }

    /// A failed write is logged; the answer is ignored either way (S25).
    fn drop_answer(&self, mut folders: FoldersFile, canonical: &str) {
        folders.folders.remove(canonical);
        if let Err(e) = self.store.write_folders(&folders) {
            tracing::warn!(error = %e, "a stale remembered answer could not be dropped");
        }
    }

    fn ask(
        &self,
        pending: &mut Pending,
        folder: &str,
        key: &Key,
        candidates: &[ProjectId],
        projects: &[Project],
    ) -> Result<Ask, StoreError> {
        if let Some(existing) = pending
            .by_folder
            .get(&key.canonical)
            .and_then(|id| pending.by_id.get(id))
        {
            return Ok(existing.ask.clone());
        }
        let ask_id =
            new_uuid_v7(self.store.now()).map_err(|e| StoreError::io(self.store.root(), e))?;
        let ask = Ask {
            ask_id: ask_id.clone(),
            folder: folder.to_owned(),
            candidates: candidates
                .iter()
                .filter_map(|id| projects.iter().find(|p| &p.project_id == id))
                .map(|p| Candidate {
                    project_id: p.project_id.clone(),
                    last_known_path: p.last_known_path.clone(),
                })
                .collect(),
        };
        pending
            .by_folder
            .insert(key.canonical.clone(), ask_id.clone());
        pending.by_id.insert(
            ask_id,
            PendingAsk {
                ask: ask.clone(),
                key: key.clone(),
            },
        );
        Ok(ask)
    }

    /// The folder's roots join the project's; `lastKnownPath` moves unless it is a linked worktree (S24, S26, S32).
    fn adopt(&self, id: &ProjectId, key: &Key) -> Result<(), StoreError> {
        let mut project = self.store.load_project(id)?;
        let mut changed = false;
        if let Some(roots) = &key.roots {
            for r in roots {
                changed |= project.root_commits.insert(r.clone());
            }
        }
        if !key.linked && project.last_known_path != key.display {
            project.last_known_path.clone_from(&key.display);
            changed = true;
        }
        if changed {
            self.store.write_project(&project)?;
        }
        Ok(())
    }

    /// Answers a pending ask with a candidate's id or `"new"`, remembered with the roots seen (P3, S1, S25, S32).
    /// # Errors
    /// [`AnswerError::UnknownAsk`], [`AnswerError::InvalidChoice`], or [`AnswerError::Store`].
    pub fn answer(&self, ask_id: &str, choice: &str) -> Result<ProjectId, AnswerError> {
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = pending.by_id.get(ask_id).ok_or(AnswerError::UnknownAsk)?;
        let key = entry.key.clone();
        let id = if choice == NEW_PROJECT_CHOICE {
            let roots = key.roots.clone().unwrap_or_default();
            self.store.create_project(&roots, &key.display)?.project_id
        } else {
            let id = ProjectId::parse(choice).map_err(|_| AnswerError::InvalidChoice)?;
            if !entry.ask.candidates.iter().any(|c| c.project_id == id) {
                return Err(AnswerError::InvalidChoice);
            }
            self.adopt(&id, &key)?;
            id
        };
        let mut folders = self.store.load_folders();
        folders.v = SCHEMA_VERSION;
        folders.folders.insert(
            key.canonical.clone(),
            FolderAnswer {
                project_id: id.as_str().to_owned(),
                roots: key.roots.iter().flatten().cloned().collect(),
            },
        );
        self.store.write_folders(&folders)?;
        pending.by_id.remove(ask_id);
        pending.by_folder.remove(&key.canonical);
        Ok(id)
    }
}
