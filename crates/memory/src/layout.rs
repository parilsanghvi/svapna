//! The paths and refs `memory.git` may hold (M1 L2, L3).

use std::fmt;

use svapna_store::ProjectId;

use crate::error::MemoryError;
use crate::ids::NodeId;

/// The only branch the wake reads (L3).
pub const LIVE_REF: &str = "refs/heads/live";
/// Where old trusted tips are kept, each under its number (L3, X3).
pub const KEPT_REFS: &str = "refs/svapna/kept/";
/// Where reverted outside commits are kept, each under its number (L3, X4).
pub const REJECTED_REFS: &str = "refs/svapna/rejected/";
/// The id that names no object (L3).
pub const ZERO_ID: &str = "0000000000000000000000000000000000000000000000000000000000000000";

words! {
    /// Which kind of scope a node says it is in (F4).
    ScopeKind {
        /// What svapna knows about the user.
        User = "user",
        /// What svapna knows about one project.
        Project = "project",
    }
}

/// One folder of memory: the user's, or one project's.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scope {
    /// `user/`.
    User,
    /// `projects/<id>/`.
    Project(ProjectId),
}

impl Scope {
    /// Its kind.
    #[must_use]
    pub fn kind(&self) -> ScopeKind {
        match self {
            Self::User => ScopeKind::User,
            Self::Project(_) => ScopeKind::Project,
        }
    }

    pub(crate) fn folder(&self) -> String {
        match self {
            Self::User => "user".to_owned(),
            Self::Project(id) => format!("projects/{id}"),
        }
    }
}

/// Which of L2's files a path names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PathKind {
    /// `root.md`.
    Root,
    /// `nodes/<id>.md`.
    Node,
    /// `bench/<id>.md`.
    Bench,
    /// `tombstones/<id>.toml`.
    Tombstone,
}

/// A file path L2 allows; paths compare by their bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MemoryPath {
    text: String,
    scope: Scope,
    kind: PathKind,
    id: NodeId,
}

impl MemoryPath {
    /// A scope's `root.md`.
    #[must_use]
    pub fn root(scope: Scope) -> Self {
        Self {
            text: format!("{}/root.md", scope.folder()),
            scope,
            kind: PathKind::Root,
            id: NodeId::root(),
        }
    }

    /// A node's file; the id `root` gives the scope's `root.md`.
    #[must_use]
    pub fn node(scope: Scope, id: NodeId) -> Self {
        if id.is_root() {
            return Self::root(scope);
        }
        Self {
            text: format!("{}/nodes/{id}.md", scope.folder()),
            scope,
            kind: PathKind::Node,
            id,
        }
    }

    /// A benched node's file; `None` for `root`, which is never benched.
    #[must_use]
    pub fn bench(scope: Scope, id: NodeId) -> Option<Self> {
        (!id.is_root()).then(|| Self {
            text: format!("{}/bench/{id}.md", scope.folder()),
            scope,
            kind: PathKind::Bench,
            id,
        })
    }

    /// A deleted node's tombstone; `None` for `root`, which is never deleted.
    #[must_use]
    pub fn tombstone(scope: Scope, id: NodeId) -> Option<Self> {
        (!id.is_root()).then(|| Self {
            text: format!("{}/tombstones/{id}.toml", scope.folder()),
            scope,
            kind: PathKind::Tombstone,
            id,
        })
    }

    /// Validates a path, byte for byte.
    /// # Errors
    /// [`MemoryError::InvalidPath`] for any path L2 doesn't list.
    pub fn parse(path: &str) -> Result<Self, MemoryError> {
        Self::find(path).ok_or_else(|| MemoryError::InvalidPath {
            path: path.to_owned(),
        })
    }

    pub(crate) fn find(path: &str) -> Option<Self> {
        let (scope, rest) = scoped(path)?;
        let rest = rest?;
        if rest == "root.md" {
            return Some(Self::root(scope));
        }
        let (folder, file) = rest.split_once('/')?;
        let stem = |suffix: &str| NodeId::parse(file.strip_suffix(suffix)?);
        match folder {
            "nodes" => stem(".md")
                .filter(|id| !id.is_root())
                .map(|id| Self::node(scope, id)),
            "bench" => Self::bench(scope, stem(".md")?),
            "tombstones" => Self::tombstone(scope, stem(".toml")?),
            _ => None,
        }
    }

    /// The path as git has it, `/` separated.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The scope whose folder it is in.
    #[must_use]
    pub fn scope(&self) -> &Scope {
        &self.scope
    }

    /// Which file it is.
    #[must_use]
    pub fn kind(&self) -> PathKind {
        self.kind
    }

    /// The id the file name gives; `root` for a `root.md`.
    #[must_use]
    pub fn id(&self) -> &NodeId {
        &self.id
    }
}

impl fmt::Display for MemoryPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// A path's first name, and what follows it.
fn first(path: &str) -> (&str, Option<&str>) {
    match path.split_once('/') {
        Some((name, rest)) => (name, Some(rest)),
        None => (path, None),
    }
}

/// The scope a path is in, and what follows its folder.
fn scoped(path: &str) -> Option<(Scope, Option<&str>)> {
    match first(path) {
        ("user", rest) => Some((Scope::User, rest)),
        ("projects", Some(rest)) => {
            let (id, rest) = first(rest);
            Some((Scope::Project(ProjectId::parse(id).ok()?), rest))
        }
        _ => None,
    }
}

/// Whether L2 has a folder at this path.
pub(crate) fn is_folder(path: &str) -> bool {
    path == "projects"
        || matches!(
            scoped(path),
            Some((_, None | Some("nodes" | "bench" | "tombstones")))
        )
}
