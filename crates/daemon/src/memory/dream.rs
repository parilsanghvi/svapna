//! What a dream reads of memory and of the projects' folders (V2.5 D4 IN6, OUT6).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use svapna_dream::DreamError;
use svapna_dream::grouping::{Learned, Library, Rejection, Texts};
use svapna_dream::reading::{Kind, Known, Memories};
use svapna_memory::{Checkout, Kind as MemoryKind, MemoryError, NodeFile, NodeId, PathKind, Scope};
use svapna_store::ProjectId;
use svapna_store::git::modes::GuardedGit;
use svapna_store::git::run::Cancel;

use super::MemoryHub;
use super::checkout::folder_by;
use crate::conn::Shared;

/// How long one read may take.
const READ_LIMIT: Duration = Duration::from_secs(10);

impl MemoryHub {
    /// The git that reads projects; `None` once the daemon is stopping.
    pub fn git(&self) -> Option<Arc<GuardedGit>> {
        self.memory().map(|memory| memory.git)
    }

    /// What each project's tasks could have seen, as memory is now; `None` once the daemon is stopping. Blocking.
    /// # Errors
    /// Memory can't be read.
    pub fn seen_by(
        &self,
        projects: impl IntoIterator<Item = ProjectId>,
    ) -> Result<Option<BTreeMap<ProjectId, Memories>>, DreamError> {
        let Some(memory) = self.memory() else {
            return Ok(None);
        };
        let empty = |project: ProjectId| {
            let known = BTreeMap::new();
            (project.clone(), Memories { project, known })
        };
        let mut all: BTreeMap<_, _> = projects.into_iter().map(empty).collect();
        let soon = || Instant::now() + READ_LIMIT;
        let reader = &memory.reader;
        let Some(commit) = reader.trusted_commit(soon())? else {
            return Ok(Some(all));
        };
        let tree = reader.read_tree(commit, soon())?;
        let paths = tree.whole()?.files.keys();
        for path in paths.filter(|path| path.kind() == PathKind::Node) {
            let (scope, id) = (path.scope(), path.id());
            if matches!(scope, Scope::Project(project) if !all.contains_key(project)) {
                continue;
            }
            let read = reader.read_node(commit, scope.clone(), id.clone(), soon());
            let Some(node) = readable(id, read)? else {
                continue;
            };
            let known = Known {
                title: node.title,
                summary: node.summary,
                hint: node.open_when,
            };
            for (project, memories) in &mut all {
                if matches!(scope, Scope::Project(of) if of != project) {
                    continue;
                }
                memories.known.insert(id.clone(), known.clone());
            }
        }
        Ok(Some(all))
    }

    /// What memory holds that new observations may match, as it is now; `None` once the daemon is stopping. Blocking.
    /// # Errors
    /// Memory can't be read.
    pub fn library(&self) -> Result<Option<Library>, DreamError> {
        let Some(memory) = self.memory() else {
            return Ok(None);
        };
        let soon = || Instant::now() + READ_LIMIT;
        let reader = &memory.reader;
        let mut library = Library::default();
        let Some(commit) = reader.trusted_commit(soon())? else {
            return Ok(Some(library));
        };
        let tree = reader.read_tree(commit, soon())?;
        let paths = tree.whole()?.files.keys();
        let mut scopes = BTreeSet::new();
        for path in paths {
            let (scope, id) = (path.scope(), path.id());
            scopes.insert(scope.clone());
            let read = match path.kind() {
                PathKind::Node => reader.read_node(commit, scope.clone(), id.clone(), soon()),
                PathKind::Bench => reader.read_bench(commit, scope.clone(), id.clone(), soon()),
                PathKind::Root | PathKind::Tombstone => continue,
            };
            let Some(node) = readable(id, read)? else {
                continue;
            };
            let Some(kind) = observed_kind(node.kind) else {
                continue;
            };
            library.learned.push(Learned {
                scope: scope.clone(),
                id: node.id,
                benched: path.kind() == PathKind::Bench,
                kind,
                title: node.title,
                summary: node.summary,
                hint: node.open_when,
                paths: node.code_refs.into_iter().map(|code| code.path).collect(),
                created: node.created.as_str().to_owned(),
            });
        }
        for scope in scopes {
            for stone in reader.read_tombstones(commit, &scope, soon())? {
                let Some((summary, kind)) = stone.told else {
                    continue;
                };
                library
                    .rejected
                    .extend(observed_kind(kind).map(|kind| Rejection {
                        scope: scope.clone(),
                        id: stone.id,
                        kind,
                        title: stone.title,
                        summary,
                        at: stone.deleted.as_str().to_owned(),
                    }));
            }
        }
        Ok(Some(library))
    }

    /// A live memory's texts, as they are now; none for one that is gone or can't be read. Blocking.
    pub fn texts_of(&self, scope: &Scope, id: &NodeId) -> Option<Texts> {
        let memory = self.memory()?;
        let soon = || Instant::now() + READ_LIMIT;
        let reader = &memory.reader;
        let commit = reader.trusted_commit(soon()).ok()??;
        let node = reader.read_node(commit, scope.clone(), id.clone(), soon());
        let node = node.ok()?;
        Some(Texts {
            title: node.title,
            summary: node.summary,
            open_when: node.open_when,
            body: node.body,
        })
    }

    /// Whether the project's default branch has something at `path`; not when that can't be told. Blocking.
    pub fn is_on_default_branch(
        &self,
        checkout: &Checkout,
        path: &str,
        given_up: &dyn Cancel,
    ) -> bool {
        self.memory().is_some_and(|memory| {
            memory
                .resolver
                .is_on_default_branch(checkout, path, given_up)
        })
    }
}

/// The memory; none when its own file is the trouble.
fn readable(
    id: &NodeId,
    read: Result<NodeFile, MemoryError>,
) -> Result<Option<NodeFile>, DreamError> {
    match read {
        Ok(node) => Ok(Some(node)),
        Err(
            error @ (MemoryError::NotCanonical { .. }
            | MemoryError::NewerFormat { .. }
            | MemoryError::TooLarge { .. }
            | MemoryError::Unreadable { .. }),
        ) => {
            tracing::warn!(%id, %error, "a memory can't be read, so a dream doesn't show it");
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

/// The kind of observation that such a memory comes from; an index comes from none.
const fn observed_kind(kind: MemoryKind) -> Option<Kind> {
    Some(match kind {
        MemoryKind::UserPreference => Kind::Preference,
        MemoryKind::Behavior => Kind::Behavior,
        MemoryKind::ProjectConvention => Kind::Convention,
        MemoryKind::ProjectPointer => Kind::Pointer,
        MemoryKind::AiFailure => Kind::AiFailure,
        MemoryKind::Index => return None,
    })
}

/// Where the project's code is now; none when that can't be told. Blocking.
pub fn checkout(
    shared: &Shared,
    project: &ProjectId,
    given_up: &Arc<dyn Cancel + Send + Sync>,
) -> Option<Checkout> {
    match shared.store.load_project(project) {
        Ok(record) if !record.root_commits.is_empty() => {
            folder_by(shared, record, Instant::now() + READ_LIMIT, given_up)
        }
        _ => Some(Checkout::None),
    }
}
