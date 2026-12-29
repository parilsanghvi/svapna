//! Project memory on the wire (M4 WT, ST, RD, OC, WR, OP, CC, CN, ER), and M2's size limits for the app.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::DiffEntry;

/// The most characters of a memory's `title` (M2 SZ1).
pub const MEMORY_MAX_TITLE_CHARS: usize = 80;
/// The most characters of a memory's `summary` (M2 SZ1).
pub const MEMORY_MAX_SUMMARY_CHARS: usize = 200;
/// The most characters of a memory's `openWhen` (M2 SZ1).
pub const MEMORY_MAX_OPEN_WHEN_CHARS: usize = 160;
/// The most UTF-8 bytes of a memory's `body` (M2 SZ1).
pub const MEMORY_MAX_BODY_BYTES: usize = 3_000;
/// The most characters of an evidence item's `snippet` (M2 SZ1).
pub const MEMORY_MAX_SNIPPET_CHARS: usize = 300;
/// The most characters of a code reference's `path` (M2 SZ1).
pub const MEMORY_MAX_REF_PATH_CHARS: usize = 300;
/// The most characters of a code reference's `symbol` (M2 SZ1).
pub const MEMORY_MAX_REF_SYMBOL_CHARS: usize = 100;
/// The most characters of a code reference's `branch` (M2 SZ1).
pub const MEMORY_MAX_REF_BRANCH_CHARS: usize = 250;
/// The most characters of `model` and of `dreamLogic` (M2 SZ1).
pub const MEMORY_MAX_MODEL_CHARS: usize = 80;
/// The most `open` links a memory or a root has (M2 SZ2).
pub const MEMORY_MAX_OPEN_LINKS: usize = 20;
/// The most `conflicts` links a memory has (M2 SZ2).
pub const MEMORY_MAX_CONFLICT_LINKS: usize = 10;
/// The most evidence items a memory has (M2 SZ2).
pub const MEMORY_MAX_EVIDENCE: usize = 5;
/// The most code references a memory has (M2 SZ2).
pub const MEMORY_MAX_CODE_REFS: usize = 10;

/// Whose memory: the user's, or one project's (M4 WT1).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum MemoryScope {
    /// What svapna knows about the user.
    User,
    /// What svapna knows about one project.
    Project {
        /// The project.
        project_id: String,
    },
}

/// What a memory is about (M1 F4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryKind {
    /// It groups other memories.
    Index,
    /// How the user likes to work.
    UserPreference,
    /// How things are done in a project.
    ProjectConvention,
    /// Where something is in a project.
    ProjectPointer,
    /// How the user works; only a dream makes one (V2.5 D3 FM2).
    Behavior,
    /// Something the agent got wrong; only a dream makes one (V2.5 D3 FM2).
    AiFailure,
}

/// How a memory relates to one it links (M1 F4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryRel {
    /// The target is listed when this memory is opened.
    Open,
    /// The two may contradict each other.
    Conflicts,
}

/// Where a piece of evidence came from (M1 F5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemorySource {
    /// The user typed it.
    UserTyped,
    /// The user pasted it.
    UserPasted,
    /// A file in the project.
    Repo,
    /// A tool's output.
    ToolOutput,
    /// The user's short answer to the agent (V2.5 D3 FM3).
    UserReply,
    /// Something svapna recorded (V2.5 D3 FM3).
    HarnessFact,
}

/// Who wrote a memory (M1 F4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryAuthor {
    /// The user.
    User,
    /// A dream.
    Dream,
}

/// A link to another memory (M4 WT2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryLink {
    /// The target's id.
    pub to: String,
    /// How the two relate.
    pub rel: MemoryRel,
}

/// A place in the project's code (M4 WT2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryCodeRef {
    /// Relative to the project's root.
    pub path: String,
    /// A name inside the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// Absent for one made on a detached HEAD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The commit it was true at.
    pub commit: String,
}

/// What a learning rests on (M4 WT2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryEvidence {
    /// The day it was seen.
    pub date: String,
    /// A hash of the text it came from.
    pub hash: String,
    /// Where it came from.
    pub source: MemorySource,
    /// The project it was seen in.
    pub project_id: String,
    /// A short quote.
    pub snippet: String,
    /// What the agent had asked, for a `userReply` (V2.5 D3 FM3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub question: Option<String>,
}

/// One memory as a line of the graph (M4 WT2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryItem {
    /// Its id.
    pub id: String,
    /// Whose it is.
    pub scope: MemoryScope,
    /// Its title, as stored.
    pub title: String,
    /// What it is about.
    pub kind: MemoryKind,
    /// The memories it links, in order.
    pub links: Vec<MemoryLink>,
    /// The user asked that it is not forgotten.
    pub pinned: bool,
    /// A dream may not rewrite its text.
    pub protected: bool,
    /// How many code references it has.
    pub code_ref_count: u32,
}

/// One memory in full (M4 WT2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryNode {
    /// Its id.
    pub id: String,
    /// Whose it is.
    pub scope: MemoryScope,
    /// Its title, as stored.
    pub title: String,
    /// What it is about.
    pub kind: MemoryKind,
    /// One line on what it holds.
    pub summary: String,
    /// When an agent should open it.
    pub open_when: String,
    /// The memories it links, in order.
    pub links: Vec<MemoryLink>,
    /// The code it points at, in order.
    pub code_refs: Vec<MemoryCodeRef>,
    /// The user asked that it is not forgotten.
    pub pinned: bool,
    /// A dream may not rewrite its text.
    pub protected: bool,
    /// Who wrote it.
    pub author: MemoryAuthor,
    /// For a dream: the model it ran on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// For a dream: the version of its logic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dream_logic: Option<String>,
    /// When it was first written.
    pub created: String,
    /// When it last changed.
    pub updated: String,
    /// What it rests on, in order.
    pub evidence: Vec<MemoryEvidence>,
    /// The Markdown body, as stored.
    pub body: String,
}

/// What the user types for a memory (M4 WT2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryDraft {
    /// Its title.
    pub title: String,
    /// What it is about.
    pub kind: MemoryKind,
    /// One line on what it holds.
    pub summary: String,
    /// When an agent should open it.
    pub open_when: String,
    /// The memories it links, in order.
    pub links: Vec<MemoryLink>,
    /// The code it points at, in order.
    pub code_refs: Vec<MemoryCodeRef>,
    /// The user asks that it is not forgotten.
    pub pinned: bool,
    /// The Markdown body.
    pub body: String,
}

/// Which memory is meant, with what the app needs to name it (M4 WT2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryRef {
    /// Whose it is.
    pub scope: MemoryScope,
    /// Its id; `root` for a root.
    pub id: String,
    /// Its title, as stored; absent for a root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The project's last known folder; absent with no readable record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_path: Option<String>,
}

/// What memory's `live` holds (M1 E8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum MemoryLive {
    /// A commit.
    At {
        /// Its full id.
        commit: String,
    },
    /// Nothing.
    Absent,
    /// Anything that is no readable commit.
    Foreign,
}

/// Whether memory can be used (M4 ST1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryState {
    /// The start steps are still running.
    Starting,
    /// Reads and writes both work.
    Ok,
    /// It was changed outside svapna; reads give the last accepted commit.
    Held,
    /// Neither works.
    Unavailable,
}

/// Why memory can't be used (M1 S3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryReasonKind {
    /// git is missing or doesn't run.
    GitMissing,
    /// git is too old.
    GitTooOld,
    /// A check on the repo failed.
    GuardFailed,
    /// svapna recorded a commit, but the repo is gone.
    RepoMissing,
    /// The repo or a file in it is from a newer svapna.
    NewerFormat,
    /// An object the accepted commit needs is missing or damaged.
    CorruptObject,
    /// The reader died too often.
    ReaderFailed,
    /// The accepted commit failed the check at start.
    StartCheckFailed,
    /// A file or git call needed at start failed.
    IoFailed,
}

/// Which check on the repo failed (M1 G5, G6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryGuardCheck {
    /// The folders are real folders.
    #[serde(rename = "1")]
    Folders,
    /// Nothing inside the repo redirects git.
    #[serde(rename = "3")]
    Contents,
    /// `HEAD` names svapna's branch.
    #[serde(rename = "4")]
    Head,
    /// `config` is svapna's own.
    #[serde(rename = "5")]
    Config,
    /// `config` changed while git ran.
    ConfigChangedDuringCall,
    /// The template folder is a real, empty folder.
    Template,
}

/// What a check found in the memory folder (M1 G5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryGuardFound {
    /// An entry that may not be there.
    Extra,
    /// A link.
    Link,
    /// A file with a second hard link.
    Shared,
}

/// Why memory can't be used, in full (M4 ST1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryReason {
    /// Which reason.
    pub kind: MemoryReasonKind,
    /// For `guardFailed`: the check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<MemoryGuardCheck>,
    /// For `newerFormat`: the file. For `guardFailed` with `found`: the whole path, as text from outside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// For `guardFailed`: what is at `path`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<MemoryGuardFound>,
    /// Whether `path` isn't the whole name as it is on disk; sent only when true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_cut: Option<bool>,
    /// For `startCheckFailed`: what is wrong, with no titles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problems: Option<Vec<MemoryProblem>>,
    /// For `startCheckFailed`: how many problems were left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<u32>,
}

/// Memory's status: params of `memory.status` and the result of `memory.getStatus` (M4 ST1 to ST3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryStatus {
    /// Which state.
    pub state: MemoryState,
    /// Why, when `unavailable`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<MemoryReason>,
    /// The commit reads use, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// What `live` holds, when `held`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<MemoryLive>,
    /// Whether the outside change can be undone.
    pub can_revert: bool,
    /// Whether the outside change can be accepted, if it passes the check.
    pub can_acknowledge: bool,
    /// Whether this memory can be set aside for an empty one.
    pub can_start_fresh: bool,
    /// svapna's data folder, while `canStartFresh`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_folder: Option<String>,
}

/// What a memory's problem is (M1 Z26, M2 Errors).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryProblemCode {
    /// Not in svapna's one form.
    NotCanonical,
    /// From a newer svapna.
    NewerFormat,
    /// Not a path memory has.
    InvalidPath,
    /// Over a cap.
    TooLarge,
    /// Can't be read.
    Unreadable,
    /// Two files share an id.
    DuplicateId,
    /// A link to nothing.
    LinkTargetMissing,
    /// A link to a root.
    LinkToRoot,
    /// A link to a benched memory.
    LinkToBench,
    /// A link to a deleted memory.
    LinkToTombstone,
    /// A link to another project's memory.
    LinkToOtherProject,
    /// A user memory that links to a project's.
    UserLinksToProject,
    /// A memory that links to itself.
    SelfLink,
    /// The same link twice.
    DuplicateLink,
    /// A root with a link that isn't `open`.
    RootLinkKind,
    /// A memory no link reaches.
    Orphan,
    /// Two memories share a title.
    DuplicateTitle,
    /// A scope with memories and no root.
    RootMissing,
    /// A root that was removed.
    RootRemoved,
    /// A memory that went with no tombstone.
    IdVanished,
    /// An id that moved to another scope.
    IdMoved,
    /// A tombstone that was changed or removed.
    TombstoneChanged,
    /// A tombstone that doesn't match its memory.
    TombstoneMismatch,
    /// A text over its limit.
    TooLong,
    /// A list over its limit.
    TooMany,
    /// A text that says nothing.
    Empty,
    /// What opening the memory gives is over its limit.
    OpenOutputTooLarge,
    /// A root's entries are over their limit.
    RootTooLarge,
    /// A character memory doesn't take.
    BadCharacter,
    /// A file in a scope it doesn't say it is in.
    WrongScope,
    /// Evidence from another project.
    ForeignEvidence,
    /// A user memory a dream wrote.
    UserScopeNeedsUser,
    /// A dream's memory with no evidence.
    EvidenceMissing,
    /// A dream's memory without the evidence its kind needs.
    EvidenceKind,
    /// A dream's standing rule that the user never typed.
    StatedNeedsUser,
    /// A key only a dream's index may have.
    HoldsNotAllowed,
    /// A dream that changed a memory's text.
    DreamChangedText,
    /// A dream that moved or deleted what the user wrote or pinned.
    DreamTouchedKept,
    /// A dream that wrote something in the user's name.
    DreamWroteOther,
    /// A field no memory may set yet.
    ReservedField,
    /// It holds a secret.
    Secret,
    /// A code reference on a user memory.
    CodeRefOnUserNode,
    /// A code reference's path isn't one.
    BadRefPath,
    /// A code reference's branch isn't one.
    BadRefBranch,
    /// A code reference's commit isn't one.
    BadRefCommit,
    /// A code reference to a file that holds secrets.
    SecretRefPath,
    /// The same code reference twice.
    DuplicateRef,
    /// A code reference that wasn't found at its commit.
    CodeRefNotFound,
}

/// What a checkout said about a code reference (M2 GR6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryRefResult {
    /// It is there.
    Present,
    /// Not the commit.
    CommitMissing,
    /// Not the path.
    PathMissing,
    /// A folder, which can't hold the symbol.
    SymbolOnFolder,
    /// The file without the symbol.
    SymbolMissing,
    /// Not known; `cause` says why.
    Unchecked,
}

/// Why a code reference couldn't be checked (M2 GR6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryUncheckedCause {
    /// The project has no folder or no git repo.
    NoCheckout,
    /// The folder now belongs to another project.
    Mismatched,
    /// The folder has no `.git`.
    NotGit,
    /// No git was found.
    GitMissing,
    /// The git found is too old.
    GitTooOld,
    /// Its time ran out first.
    TimedOut,
    /// It was given up.
    Cancelled,
    /// The file was never downloaded.
    PartialClone,
    /// The reference itself breaks a rule.
    Invalid,
    /// The project's git data leads somewhere svapna doesn't follow.
    NotLocal,
    /// git failed.
    GitFailed,
    /// Its branch is gone and there is no default one to look at instead.
    NoDefaultBranch,
    /// Its commit isn't in this checkout.
    CommitMissing,
}

/// One thing wrong with memory (M4 ER4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryProblem {
    /// What is wrong.
    pub code: MemoryProblemCode,
    /// The file or folder it is about, at most 1,024 bytes of it.
    pub path: String,
    /// Whose file it is, when `path` is one memory has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<MemoryScope>,
    /// The memory's id, when `path` is one memory has; `root` for a root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The memory's title, only when it may be shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The field at fault.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// Which link, code reference or evidence item, from 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<u32>,
    /// The most allowed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// What it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual: Option<u32>,
    /// The refused character's code point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_point: Option<u32>,
    /// Where it is wrong, in UTF-8 bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
    /// The name of the secret it holds, never its value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What a checkout said about the code reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<MemoryRefResult>,
    /// Why the code reference couldn't be checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<MemoryUncheckedCause>,
    /// The list or the cap that is over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    /// The other memories it is about, at most 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<String>>,
    /// The files that share an id, at most 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<String>>,
    /// Whether a path here was cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_cut: Option<bool>,
    /// The last known folder of the project the memory is opened in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_path: Option<String>,
    /// How many there are in all, when `ids` or `paths` was cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
}

/// Why a memory method was refused (M4 ER2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryRefusal {
    /// Memory was changed outside svapna.
    Held,
    /// Memory can't be used.
    Unavailable,
    /// No answer in time; asking again may work.
    NotReady,
    /// Too many memory methods are running.
    Busy,
    /// The daemon is stopping.
    ShuttingDown,
    /// Memory moved on since the change was begun.
    StaleBase,
    /// Memory moved on since the page was read.
    StaleView,
    /// The outside change isn't the one that was shown.
    StaleChange,
    /// There is no outside change.
    NotHeld,
    /// There is nothing to go back to.
    NoLast,
    /// Not in this state.
    NotAllowed,
    /// No such memory.
    UnknownMemory,
    /// The memory was deleted.
    DeletedMemory,
    /// No such version of this memory.
    UnknownVersion,
    /// Not a file of the outside change.
    UnknownPath,
    /// The parent can't take it.
    BadParent,
    /// The entries can't be moved.
    BadEntries,
    /// The body can't be used.
    BadBody,
    /// Other memories would be left unreachable.
    WouldOrphan,
    /// One change would touch too many files.
    TooManyChanges,
    /// Over a cap.
    TooLarge,
    /// It breaks memory's rules.
    CheckFailed,
    /// The outside change can't be read.
    OutsideUnreadable,
    /// The outside change is from a newer svapna.
    OutsideNewer,
    /// The values memory must not hold can't be listed.
    SecretsUnavailable,
    /// The project's current position can't be read.
    NoHead,
    /// The project has no commits yet.
    NoCommits,
    /// It was cancelled.
    Cancelled,
}

/// What of an outside change can't be read (M4 ER2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryOutsideFault {
    /// `live` holds no commit.
    Live,
    /// The commit is missing or damaged.
    Commit,
    /// The file or folder is missing or damaged.
    Path,
    /// The file or folder is over a cap.
    TooLarge,
    /// The path is none memory has.
    InvalidPath,
}

/// `data` of -32011, "Memory refused" (M4 ER1, ER2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryRefusedData {
    /// Why.
    pub reason: MemoryRefusal,
    /// Memory's status now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<MemoryStatus>,
    /// Where memory is now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// For `wouldOrphan`: how many.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    /// For `checkFailed`: what is wrong.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problems: Option<Vec<MemoryProblem>>,
    /// For `checkFailed`: how many problems were left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<u32>,
    /// The file or folder it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// For `outsideUnreadable`: what can't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<MemoryOutsideFault>,
    /// For `noHead`: why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<MemoryUncheckedCause>,
}

/// Params of `memory.getStatus`: the empty object `{}` (M4 ST3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MemoryGetStatusParams {}

/// Params of `memory.scopes`: the empty object `{}` (M4 RD2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MemoryScopesParams {}

/// One scope that memory holds (M4 RD2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryScopeInfo {
    /// Whose.
    pub scope: MemoryScope,
    /// The project's last known folder; absent with no readable record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_path: Option<String>,
    /// How many memories it has.
    pub memories: u32,
    /// How many deleted ones.
    pub deleted: u32,
}

/// Result of `memory.scopes` (M4 RD2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryScopesResult {
    /// The commit it was read at; absent when nothing is accepted yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// The user's first, then each project by id; at most 1,000.
    pub scopes: Vec<MemoryScopeInfo>,
    /// How many were left out.
    pub more: u32,
}

/// Params of `memory.graph` (M4 RD3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryGraphParams {
    /// Whose memories.
    pub scope: MemoryScope,
}

/// Result of `memory.graph` (M4 RD3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryGraphResult {
    /// The commit it was read at; absent when nothing is accepted yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Whose memories.
    pub scope: MemoryScope,
    /// The root's links, in order.
    pub root: Vec<MemoryLink>,
    /// Every memory of the scope, by id.
    pub items: Vec<MemoryItem>,
    /// For a project: each user memory its links reach, by id.
    pub linked: Vec<MemoryItem>,
}

/// Params of `memory.node` (M4 RD4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryNodeParams {
    /// Whose memory.
    pub scope: MemoryScope,
    /// Its id.
    pub id: String,
}

/// One link to a memory (M4 RD4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryLinkedFrom {
    /// The memory or root that links to it.
    pub from: MemoryRef,
    /// How the two relate.
    pub rel: MemoryRel,
}

/// Result of `memory.node` (M4 RD4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryNodeResult {
    /// The commit it was read at.
    pub commit: String,
    /// The memory.
    pub node: MemoryNode,
    /// The links to it from any scope, the user's first, then by project and id; at most 200.
    pub linked_from: Vec<MemoryLinkedFrom>,
    /// How many were left out.
    pub linked_from_more: u32,
}

/// Params of `memory.history` (M4 RD5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryHistoryParams {
    /// Whose memory.
    pub scope: MemoryScope,
    /// Its id.
    pub id: String,
}

/// Who made a commit of memory (M1 C2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryActor {
    /// The user, in the app.
    User,
    /// A dream.
    Dream,
    /// svapna itself.
    Svapna,
}

/// What a commit of memory did (M1 C2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryAction {
    /// Made the repo.
    Init,
    /// Added a memory.
    Create,
    /// Changed one.
    Edit,
    /// Deleted one.
    Delete,
    /// Brought one back.
    Restore,
    /// Pinned or unpinned one.
    Pin,
    /// Moved links between memories.
    Relink,
    /// Accepted a change made outside svapna.
    Acknowledge,
    /// What one dream changed.
    Dream,
    /// Undid what one dream changed.
    Undo,
}

/// What a commit has of a memory (M4 RD5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryVersionState {
    /// A version that can be opened.
    Present,
    /// Nothing: the memory was deleted.
    Removed,
    /// Something that can't be read.
    Unreadable,
}

/// One commit that changed a memory (M4 RD5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryVersion {
    /// The commit.
    pub commit: String,
    /// When it was made; absent when it can't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// Who made it; absent when `outside` or unreadable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<MemoryActor>,
    /// What it did; absent when `outside` or unreadable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<MemoryAction>,
    /// Whether what it did was about this memory; absent as `action` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<bool>,
    /// It came from outside svapna, in a change the user accepted.
    pub outside: bool,
    /// What it has of the memory.
    pub state: MemoryVersionState,
}

/// Result of `memory.history` (M4 RD5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryHistoryResult {
    /// The commit it was read at.
    pub commit: String,
    /// Newest first, at most 200.
    pub versions: Vec<MemoryVersion>,
    /// Whether there are more.
    pub more: bool,
}

/// Params of `memory.version` (M4 RD6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryVersionParams {
    /// Whose memory.
    pub scope: MemoryScope,
    /// Its id.
    pub id: String,
    /// The version's commit, one `memory.history` gave as `present`.
    pub commit: String,
}

/// Result of `memory.version` (M4 RD6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryVersionResult {
    /// The commit reads used, which a write sends back as its base.
    pub commit: String,
    /// The memory as it was at the version asked for.
    pub node: MemoryNode,
}

/// Params of `memory.deleted` (M4 RD7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryDeletedParams {
    /// Whose memories.
    pub scope: MemoryScope,
    /// Only this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// One deleted memory (M4 RD7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryDeletedItem {
    /// Its id.
    pub id: String,
    /// Its title, as stored.
    pub title: String,
    /// When it was deleted.
    pub deleted: String,
}

/// Result of `memory.deleted` (M4 RD7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryDeletedResult {
    /// The commit it was read at; absent when nothing is accepted yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// The last deleted first, then by id; at most 1,000.
    pub items: Vec<MemoryDeletedItem>,
    /// Whether there are more.
    pub more: bool,
}

/// Params of `memory.outsideChange` (M4 OC1).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryOutsideChangeParams {
    /// List only the files after this path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

/// What an outside change did to a file (M4 OC1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryFileChange {
    /// Not in the last accepted commit.
    Added,
    /// No longer there.
    Removed,
    /// Other content.
    Changed,
}

/// What a file of memory is (M4 OC1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryFileKind {
    /// A memory.
    Memory,
    /// A scope's root.
    Root,
    /// A deleted memory's entry.
    DeletedEntry,
    /// A benched memory, which svapna doesn't use.
    Bench,
}

/// One file of an outside change (M4 OC1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryOutsideEntry {
    /// The file.
    pub path: String,
    /// What was done to it.
    pub change: MemoryFileChange,
    /// What it is.
    pub what: MemoryFileKind,
    /// Whose it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<MemoryScope>,
    /// The memory's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Its title, only when it may be shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// An entry memory has no place for (M4 OC1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryUnexpected {
    /// Its path, for display only.
    pub path: String,
    /// Whether the path was cut.
    pub cut: bool,
}

/// The cap a read of an outside change stopped at (M1 E5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryCap {
    /// One file's size.
    File,
    /// The commit's size.
    Commit,
    /// One folder's size.
    Tree,
    /// How many entries there are.
    Entries,
    /// How much was read in all.
    Total,
}

/// Result of `memory.outsideChange` (M4 OC1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryOutsideChangeResult {
    /// The last accepted commit, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// What `live` holds now.
    pub live: MemoryLive,
    /// The files that differ, the user scope's first, then by path; at most 1,000.
    pub files: Vec<MemoryOutsideEntry>,
    /// How many files after these were left out.
    pub more: u32,
    /// Set when the change was read only in part; `files` then covers that part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capped: Option<MemoryCap>,
    /// The entries memory has no place for; at most 100.
    pub unexpected: Vec<MemoryUnexpected>,
    /// How many of those were left out.
    pub unexpected_more: u32,
}

/// Params of `memory.outsideFile` (M4 OC3, OC6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryOutsideFileParams {
    /// `live` as the user was shown it.
    pub live: MemoryLive,
    /// `last` as the user was shown it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// One of the change's files.
    pub path: String,
    /// How many entries to leave out at the start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip: Option<u32>,
}

/// Result of `memory.outsideFile` (M4 OC3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryOutsideFileResult {
    /// The line diff, from the entry asked for.
    pub entries: Vec<DiffEntry>,
    /// Whether entries remain after these.
    pub cut: bool,
    /// Either version isn't text; there are no entries.
    pub binary: bool,
    /// The two versions differ only in their line ends.
    pub line_endings_only: bool,
}

/// Params of `memory.checkOutside` (M4 OC5, OC6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryCheckOutsideParams {
    /// `live` as the user was shown it.
    pub live: MemoryLive,
    /// `last` as the user was shown it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// The app's own name for this check: 1 to 64 ASCII letters, digits or `-`.
    pub check_id: String,
}

/// Result of `memory.checkOutside`: what accepting the change would be refused for (M4 OC5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryCheckOutsideResult {
    /// What is wrong, at most 200.
    pub problems: Vec<MemoryProblem>,
    /// How many problems were left out.
    pub more: u32,
}

/// Params of `memory.create` (M4 OP1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryCreateParams {
    /// The commit the view came from.
    pub base: String,
    /// Whose memory it becomes.
    pub scope: MemoryScope,
    /// The memory of that scope it goes under, or `root`.
    pub parent: String,
    /// What the user typed.
    pub draft: MemoryDraft,
}

/// Params of `memory.edit` (M4 OP2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryEditParams {
    /// The commit the view came from.
    pub base: String,
    /// Whose memory.
    pub scope: MemoryScope,
    /// Its id.
    pub id: String,
    /// Every value as the user sees it, changed or not; `kind` is the stored one.
    pub draft: MemoryDraft,
}

/// Params of `memory.pin` (M4 OP3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryPinParams {
    /// The commit the view came from.
    pub base: String,
    /// Whose memory.
    pub scope: MemoryScope,
    /// Its id.
    pub id: String,
    /// What the pin becomes.
    pub pinned: bool,
}

/// The new links of one memory or root (M4 OP4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryRelink {
    /// Whose memory.
    pub scope: MemoryScope,
    /// Its id; `root` for the root.
    pub id: String,
    /// All its links, in order; at most 30.
    pub links: Vec<MemoryLink>,
}

/// Params of `memory.relink` (M4 OP4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryRelinkParams {
    /// The commit the view came from.
    pub base: String,
    /// 1 to 50, each memory once.
    pub changes: Vec<MemoryRelink>,
}

/// Params of `memory.group` (M4 OP5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryGroupParams {
    /// The commit the view came from.
    pub base: String,
    /// Whose memories.
    pub scope: MemoryScope,
    /// The memory or `root` whose entries are moved.
    pub from: String,
    /// The new memory's title.
    pub title: String,
    /// The new memory's summary.
    pub summary: String,
    /// When an agent should open the new memory.
    pub open_when: String,
    /// 1 to 20 memories that `from` links to with `open`.
    pub entries: Vec<String>,
}

/// Params of `memory.deletePreview` (M4 OP6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryDeletePreviewParams {
    /// Whose memory.
    pub scope: MemoryScope,
    /// Its id.
    pub id: String,
}

/// Result of `memory.deletePreview` (M4 OP6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryDeletePreviewResult {
    /// The commit it was read at.
    pub commit: String,
    /// The links the delete removes, as in `memory.node`; at most 200.
    pub linked_from: Vec<MemoryLinkedFrom>,
    /// How many of those were left out.
    pub linked_from_more: u32,
    /// The memories only this one leads to, by id; at most 200.
    pub orphans: Vec<MemoryRef>,
    /// How many of those were left out.
    pub orphans_more: u32,
    /// Where the orphans would go, unless the user picks another place; absent with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_under: Option<String>,
}

/// What a delete does with the memories only the deleted one leads to (M4 OP7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum MemoryOrphans {
    /// They stay, linked from another place.
    Keep {
        /// A memory of the scope, or `root`.
        under: String,
    },
    /// They are deleted too.
    Delete {
        /// How many the user was shown there are.
        count: u32,
    },
}

/// Params of `memory.delete` (M4 OP7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryDeleteParams {
    /// The commit the view came from.
    pub base: String,
    /// Whose memory.
    pub scope: MemoryScope,
    /// Its id.
    pub id: String,
    /// Needed when the delete leaves orphans.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orphans: Option<MemoryOrphans>,
}

/// Params of `memory.restorePreview` (M4 OP8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryRestorePreviewParams {
    /// Whose memory.
    pub scope: MemoryScope,
    /// Its id.
    pub id: String,
    /// The version's commit; the last `present` one when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

/// A link a restored version had and can't have now (M4 OP8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryDroppedLink {
    /// The target's id.
    pub to: String,
    /// How the two related.
    pub rel: MemoryRel,
    /// The title the target had when it was deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// Result of `memory.restorePreview` (M4 OP8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryRestorePreviewResult {
    /// The commit it was read at.
    pub commit: String,
    /// The version's commit.
    pub from: String,
    /// The version, without the dropped links.
    pub draft: MemoryDraft,
    /// The links whose targets are no longer memories.
    pub dropped_links: Vec<MemoryDroppedLink>,
    /// Whether the memory is deleted now.
    pub deleted: bool,
    /// For a deleted memory: what linked to it then and is still there, the nearest to the root first.
    pub parents: Vec<MemoryRef>,
}

/// Params of `memory.restore` (M4 OP9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryRestoreParams {
    /// The commit the view came from.
    pub base: String,
    /// Whose memory.
    pub scope: MemoryScope,
    /// Its id.
    pub id: String,
    /// The version's commit.
    pub from: String,
    /// What to store; `kind` is the version's.
    pub draft: MemoryDraft,
    /// For a deleted memory only: the memory of the scope it goes under, or `root`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

/// Result of `memory.edit`, `memory.pin` and `memory.relink` (M4 WR4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryWritten {
    /// The commit memory is at now.
    pub commit: String,
}

/// Result of `memory.create`, `memory.group` and `memory.restore` (M4 WR4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryWrittenOne {
    /// The commit memory is at now.
    pub commit: String,
    /// The memory that was made or restored.
    pub id: String,
}

/// Result of `memory.delete` (M4 WR4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryWrittenMany {
    /// The commit memory is at now.
    pub commit: String,
    /// The memories that were deleted, by id.
    pub ids: Vec<String>,
}

/// Params of `memory.acknowledge` (M4 OP10, OC6); its result is `MemoryStatus`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryAcknowledgeParams {
    /// `live` as the user was shown it.
    pub live: MemoryLive,
    /// `last` as the user was shown it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
}

/// Params of `memory.revert` (M4 OP11, OC6); its result is `MemoryStatus`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryRevertParams {
    /// `live` as the user was shown it.
    pub live: MemoryLive,
    /// `last` as the user was shown it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
}

/// The state the user was shown (M4 OP12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemorySeen {
    /// Which state.
    pub state: MemoryState,
    /// Why, when `unavailable`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_kind: Option<MemoryReasonKind>,
}

/// Params of `memory.startFresh` (M4 OP12); its result is `MemoryStatus`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryStartFreshParams {
    /// What the user was shown.
    pub seen: MemorySeen,
}

/// Params of `memory.recheck`: the empty object `{}` (M4 OP13); its result is `MemoryStatus`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MemoryRecheckParams {}

/// Params of `memory.checkCodeRefs` (M4 CC1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryCheckCodeRefsParams {
    /// Whose memories.
    pub project_id: String,
    /// The commit the view shows; absent when nothing is accepted yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Only this memory, its symbols included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The app's own name for this check: 1 to 64 ASCII letters, digits or `-`.
    pub check_id: String,
}

/// What a checkout has of a code reference at its recorded commit (M2 ST6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryRefAtCommit {
    /// Its path.
    Present,
    /// Not the commit.
    CommitMissing,
    /// The commit without the path.
    PathMissing,
    /// Not known.
    Unchecked,
}

/// What a checkout has of a code reference at the tip (M2 ST6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryRefAtTip {
    /// The reference has no branch, so there is no tip.
    None,
    /// Its path.
    Present,
    /// Not the path.
    PathMissing,
    /// Not known.
    Unchecked,
}

/// What a checkout has of a code reference's symbol (M2 ST6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryRefSymbol {
    /// The reference has none.
    None,
    /// It is there.
    Present,
    /// It is gone.
    Missing,
    /// The file changed, and only the memory's own check looks inside.
    NotCheckedYet,
    /// Not known.
    Unchecked,
}

/// How one code reference stands (M4 CC2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryRefState {
    /// The memory's id.
    pub id: String,
    /// Which of the memory's code references, from 0.
    pub index: u32,
    /// Its path at its recorded commit.
    pub at_commit: MemoryRefAtCommit,
    /// Its path at the tip.
    pub at_tip: MemoryRefAtTip,
    /// Its symbol.
    pub symbol: MemoryRefSymbol,
    /// Which of `tips` it was checked at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip: Option<u32>,
    /// Why a part of it is `unchecked`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<MemoryUncheckedCause>,
    /// What it points at is gone.
    pub stale: bool,
    /// Its recorded commit isn't in this checkout.
    pub commit_gone: bool,
}

/// A branch's newest commit (M4 CC2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryRefTip {
    /// The full ref name.
    #[serde(rename = "ref")]
    pub name: String,
    /// The commit.
    pub commit: String,
}

/// Result of `memory.checkCodeRefs` (M4 CC1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryCheckCodeRefsResult {
    /// The commit the memories were read at; absent when nothing is accepted yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// By the memory's id, then `index`.
    pub refs: Vec<MemoryRefState>,
    /// The tips `refs` names.
    pub tips: Vec<MemoryRefTip>,
}

/// Params of `memory.cancelCheck` (M4 CC5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryCancelCheckParams {
    /// The check's own name, as the app gave it.
    pub check_id: String,
}

/// Result of `memory.cancelCheck`: the empty object `{}` (M4 CC5).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MemoryCancelCheckResult {}

/// Params of `memory.head` (M4 CC6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryHeadParams {
    /// The project.
    pub project_id: String,
}

/// Result of `memory.head` (M4 CC6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryHeadResult {
    /// Absent on a detached HEAD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The commit the checkout is at.
    pub commit: String,
}

/// Params of `memory.counts` (M4 CN1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryCountsParams {
    /// Whose memories.
    pub scope: MemoryScope,
}

/// How many of the counted tasks did each thing with one memory (M4 CN1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryCount {
    /// The memory.
    pub id: String,
    /// Had it in their Memory section.
    pub shown: u32,
    /// Opened a memory that lists it.
    pub listed: u32,
    /// Opened it.
    pub opened: u32,
    /// Said it shaped their work.
    pub declared: u32,
}

/// Result of `memory.counts` (M4 CN1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryCountsResult {
    /// How many finished tasks were counted.
    pub tasks: u32,
    /// The memories they used, by id; one with no use is left out.
    pub items: Vec<MemoryCount>,
}

/// Params of `memory.chatNotices` (M4 CN4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryChatNoticesParams {
    /// The chat.
    pub chat_id: String,
}

/// What memory was when a task opened, when the user is told of it (M4 CN4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryNoticeState {
    /// It was changed outside svapna; the task saw the last accepted commit.
    Held,
    /// The task ran without it.
    Unavailable,
}

/// The reason of a task open whose read failed with memory itself still usable (M3 PN6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryReadFailed {
    /// A read failed.
    ReadFailed,
}

/// Why a task ran without memory (M4 CN4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum MemoryNoticeReason {
    /// Memory was unavailable, for this reason.
    Memory(MemoryReasonKind),
    /// Its read failed.
    Read(MemoryReadFailed),
}

/// One task that opened while memory was held or unavailable (M4 CN4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryChatNotice {
    /// The task.
    pub task_id: String,
    /// What memory was.
    pub state: MemoryNoticeState,
    /// Why, when `unavailable`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_kind: Option<MemoryNoticeReason>,
}

/// Result of `memory.chatNotices` (M4 CN4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryChatNoticesResult {
    /// The tasks, newest first.
    pub notices: Vec<MemoryChatNotice>,
    /// How many were left out.
    pub more: u32,
}

#[cfg(test)]
mod tests {
    use super::{
        MEMORY_MAX_BODY_BYTES, MEMORY_MAX_CODE_REFS, MEMORY_MAX_CONFLICT_LINKS,
        MEMORY_MAX_EVIDENCE, MEMORY_MAX_MODEL_CHARS, MEMORY_MAX_OPEN_LINKS,
        MEMORY_MAX_OPEN_WHEN_CHARS, MEMORY_MAX_REF_BRANCH_CHARS, MEMORY_MAX_REF_PATH_CHARS,
        MEMORY_MAX_REF_SYMBOL_CHARS, MEMORY_MAX_SNIPPET_CHARS, MEMORY_MAX_SUMMARY_CHARS,
        MEMORY_MAX_TITLE_CHARS,
    };

    #[test]
    fn export_bindings_memory_constants() {
        let Some(dir) = std::env::var_os("TS_RS_EXPORT_DIR") else {
            return;
        };
        let lines = [
            ("MEMORY_MAX_TITLE_CHARS", MEMORY_MAX_TITLE_CHARS),
            ("MEMORY_MAX_SUMMARY_CHARS", MEMORY_MAX_SUMMARY_CHARS),
            ("MEMORY_MAX_OPEN_WHEN_CHARS", MEMORY_MAX_OPEN_WHEN_CHARS),
            ("MEMORY_MAX_BODY_BYTES", MEMORY_MAX_BODY_BYTES),
            ("MEMORY_MAX_SNIPPET_CHARS", MEMORY_MAX_SNIPPET_CHARS),
            ("MEMORY_MAX_REF_PATH_CHARS", MEMORY_MAX_REF_PATH_CHARS),
            ("MEMORY_MAX_REF_SYMBOL_CHARS", MEMORY_MAX_REF_SYMBOL_CHARS),
            ("MEMORY_MAX_REF_BRANCH_CHARS", MEMORY_MAX_REF_BRANCH_CHARS),
            ("MEMORY_MAX_MODEL_CHARS", MEMORY_MAX_MODEL_CHARS),
            ("MEMORY_MAX_OPEN_LINKS", MEMORY_MAX_OPEN_LINKS),
            ("MEMORY_MAX_CONFLICT_LINKS", MEMORY_MAX_CONFLICT_LINKS),
            ("MEMORY_MAX_EVIDENCE", MEMORY_MAX_EVIDENCE),
            ("MEMORY_MAX_CODE_REFS", MEMORY_MAX_CODE_REFS),
        ]
        .map(|(name, value)| format!("export const {name} = {value};"));
        let text = format!(
            "// Written by svapna-protocol's export_bindings_memory_constants test (M4 WT6). Do not edit.\n\n{}\n",
            lines.join("\n\n")
        );
        std::fs::write(std::path::Path::new(&dir).join("MemoryConstants.ts"), text)
            .expect("write MemoryConstants.ts");
    }
}
