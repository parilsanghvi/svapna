//! The engine's inputs other than the action and rules: folders, mounts, environment and the resolver (I1 to I4).

use serde::{Deserialize, Serialize};

/// How Git Bash's POSIX roots map to Windows paths (I3); `/tmp` never maps (P5), nor does anything `etc\fstab` changes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MountTable {
    /// Where `/` (with `/usr`, `/bin`, `/etc`, `/mingw64`) points: the Git for Windows install folder.
    pub git_root: String,
    /// Whether `/<letter>/…` maps to `<LETTER>:\…`: only when `etc\fstab` puts the drive prefix at `/`.
    #[serde(default = "drives_at_root")]
    pub drives_at_root: bool,
    /// POSIX mount points the engine can't map: every one `etc\fstab` names; a path at, under or above one (other than `/`) is unresolvable.
    #[serde(default)]
    pub unknown: Vec<String>,
}

const fn drives_at_root() -> bool {
    true
}

impl MountTable {
    /// Git for Windows' shipped table: drives at `/`, the rest under `git_root`.
    #[must_use]
    pub fn shipped(git_root: impl Into<String>) -> Self {
        Self {
            git_root: git_root.into(),
            drives_at_root: true,
            unknown: Vec::new(),
        }
    }
}

/// The values of the only environment variables the engine knows (I4).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvVars {
    /// `HOME`, for `~`, `$HOME` and `${HOME}`.
    #[serde(default)]
    pub home: Option<String>,
    /// `USERPROFILE`, for `$USERPROFILE` and `%USERPROFILE%`.
    #[serde(default)]
    pub user_profile: Option<String>,
}

/// Where the action happens (I1); every folder is a resolved final Windows path.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Context {
    /// The chat's workspace (T1).
    pub workspace: String,
    /// Where relative paths begin; the workspace when absent.
    #[serde(default)]
    pub start_folder: Option<String>,
    /// svapna's data folder (T2).
    pub svapna_home: String,
    /// The user profile folder, the base of `~/` patterns (R2).
    pub user_profile: String,
    /// The Git Bash mount table (I3).
    pub mounts: MountTable,
    /// The known environment values (I4).
    #[serde(default)]
    pub env: EnvVars,
}

/// What exists at a path.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    /// Nothing.
    #[default]
    Missing,
    /// A file, or anything else that is not a folder.
    File,
    /// A folder.
    Folder,
}

/// File-system facts about one absolute, lexically clean path (I2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathFacts {
    /// What exists there.
    pub kind: EntryKind,
    /// Whether it is a symlink, junction or other name surrogate.
    pub is_link: bool,
    /// Its final path, with links, junctions and 8.3 names resolved; only read when it exists.
    #[serde(default)]
    pub final_path: Option<String>,
    /// Whether any link on the way points to a remote or device target.
    pub remote_link: bool,
    /// Its hard-link count.
    pub hard_links: u32,
}

impl PathFacts {
    /// The facts of a path where nothing exists.
    #[must_use]
    pub fn missing() -> Self {
        Self::default()
    }

    /// Whether anything exists there.
    #[must_use]
    pub fn exists(&self) -> bool {
        self.kind != EntryKind::Missing
    }

    /// Whether it is a folder.
    #[must_use]
    pub fn is_folder(&self) -> bool {
        self.kind == EntryKind::Folder
    }
}

/// The resolver could not answer; the path counts as unresolvable (P5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResolveError;

/// The caller's view of the file system (I2); the engine itself does no I/O.
pub trait Resolver {
    /// Facts about `path`, an absolute, lexically clean Windows path such as `C:\repo\src`, or [`ResolveError`].
    #[expect(
        clippy::missing_errors_doc,
        reason = "the one-line doc names the error"
    )]
    fn facts(&self, path: &str) -> Result<PathFacts, ResolveError>;
}

/// The "changed by the agent" predicate of the scripts rule (S2), over normalised paths.
pub trait ChangedByAgent {
    /// Whether the agent created or changed `path` since the last accepted state.
    fn changed(&self, path: &str) -> bool;
}
