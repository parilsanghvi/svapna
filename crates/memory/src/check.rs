//! The check every tree passes before memory uses it: the hook, what it is given, and what it finds (M1 W5).

mod checker;
mod content;
mod dream;
mod found;
mod graph;
mod names;
mod new_refs;
mod refs;
mod secrets;

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
#[cfg(feature = "test-support")]
use std::sync::{Mutex, PoisonError};

use svapna_store::ProjectId;
use svapna_store::git::modes::GitError;

use crate::error::{Limit, MemoryError};
use crate::ids::{Hash, NodeId};
use crate::layout::{MemoryPath, PathKind};
use crate::limits;
use crate::node::NodeFile;
use crate::read::{FileEntry, Subject, Tree};
use crate::text::{BadCharacter, TextKind, check_text};
use crate::tombstone::Tombstone;
use crate::trailers::Action;

use secrets::Secrets;

pub use checker::MemoryChecker;
pub use graph::title_key;
pub use new_refs::new_refs;
pub use refs::{RefResult, RefResults, Unchecked};
pub(crate) use refs::{commit_ok, is_branch, is_path, is_sound};

/// One thing wrong with a tree.
#[derive(Clone, PartialEq, Eq)]
pub struct Problem {
    /// Its name, such as `notCanonical`.
    pub code: &'static str,
    /// The file it is about; for a scope's count, the scope's folder.
    pub path: String,
    /// The node the file is, or was.
    pub id: Option<NodeId>,
    /// The node's title, only when it may be shown.
    pub title: Option<String>,
    /// The header key at fault, or `body`.
    pub field: Option<&'static str>,
    /// Which link, code ref or evidence item, from 0.
    pub index: Option<usize>,
    /// What else is known; never a node's text.
    pub detail: Detail,
}

/// What a [`Problem`] adds to its code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    /// Nothing.
    None,
    /// The first byte that isn't in svapna's form.
    Offset(usize),
    /// The cap it is over.
    Cap(Limit),
    /// A `tooLong` field or a `rootTooLarge` root.
    Size {
        /// The most allowed.
        limit: usize,
        /// What it has.
        actual: usize,
    },
    /// A `tooMany` list.
    TooMany {
        /// `open`, `conflicts`, `codeRefs`, `evidence` or `nodes`.
        what: &'static str,
        /// The most allowed.
        limit: usize,
        /// What it has.
        actual: usize,
    },
    /// An `openOutputTooLarge` node.
    OpenOutput {
        /// The project it is opened in; `None` for a view of the user's nodes alone.
        project: Option<ProjectId>,
        /// The most bytes allowed.
        limit: usize,
        /// Its bytes.
        actual: usize,
    },
    /// The first refused character of a field.
    Character(BadCharacter),
    /// The name of what a `secret` field holds.
    Secret(String),
    /// The node a refused link points at.
    Target(NodeId),
    /// The nodes that share a title.
    Ids(Vec<NodeId>),
    /// The files that share an id.
    Paths(Vec<String>),
    /// What the checkout said about a new code ref; `None` when it wasn't asked.
    Ref(Option<RefResult>),
    /// How many problems `moreProblems` stands for.
    More(usize),
}

impl fmt::Debug for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Problem")
            .field("code", &self.code)
            .field("path", &self.path)
            .field("id", &self.id)
            .field("field", &self.field)
            .field("index", &self.index)
            .field("detail", &self.detail)
            .finish_non_exhaustive()
    }
}

impl Problem {
    /// A problem with a file, nothing more said about it.
    #[must_use]
    pub fn new(code: &'static str, path: impl Into<String>) -> Self {
        let path = path.into();
        Self {
            code,
            id: MemoryPath::find(&path).map(|path| path.id().clone()),
            path,
            title: None,
            field: None,
            index: None,
            detail: Detail::None,
        }
    }

    /// The problem a file's own error is, or the error back when it isn't about the file.
    pub(crate) fn of(error: MemoryError) -> Result<Self, MemoryError> {
        let (code, path, detail) = match error {
            MemoryError::NotCanonical { path, offset } => {
                let detail = offset.map_or(Detail::None, Detail::Offset);
                ("notCanonical", path, detail)
            }
            MemoryError::NewerFormat { path } => ("newerFormat", path, Detail::None),
            MemoryError::InvalidPath { path } => ("invalidPath", path, Detail::None),
            MemoryError::TooLarge { path, what } => ("tooLarge", path, Detail::Cap(what)),
            other => return Err(other),
        };
        Ok(Self {
            detail,
            ..Self::new(code, path)
        })
    }
}

/// The values no memory may hold, each with its name, as they are now (P-S24).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct RedactionValues(Vec<(String, String)>);

impl RedactionValues {
    /// These names and their values.
    #[must_use]
    pub fn new(values: Vec<(String, String)>) -> Self {
        Self(values)
    }

    /// Each name with its value.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(name, value)| (&**name, &**value))
    }

    /// The names of the values that `text` holds, each once; `private key` for the start of one (SE).
    #[must_use]
    pub fn names_in(&self, text: &str) -> Vec<&str> {
        Secrets::new(self).names_in(text)
    }

    /// Whether `title` may be shown outside its own memory: one clean line within its limit that holds none of these values (M4 OC1).
    #[must_use]
    pub fn allow_title(&self, title: &str) -> bool {
        title.chars().count() <= limits::TITLE
            && check_text(title, TextKind::Line).is_ok()
            && Secrets::new(self).names_in(title).is_empty()
    }
}

impl fmt::Debug for RedactionValues {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|(name, _)| name))
            .finish()
    }
}

/// What the caller of a write or an acknowledge gathered for the check (I5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WriteInputs {
    /// The values to refuse.
    pub values: RedactionValues,
    /// The code refs' results.
    pub refs: Option<RefResults>,
}

/// A parsed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    /// A root, a node or a benched node.
    Node(NodeFile),
    /// A tombstone.
    Tombstone(Tombstone),
}

impl Record {
    /// Parses the file at `path` as what the path says it is (F9).
    /// # Errors
    /// As for [`NodeFile::parse`] and [`Tombstone::parse`].
    pub fn parse(path: &MemoryPath, bytes: &[u8]) -> Result<Self, MemoryError> {
        if path.kind() == PathKind::Tombstone {
            Tombstone::parse(path, bytes).map(Self::Tombstone)
        } else {
            NodeFile::parse(path, bytes).map(Self::Node)
        }
    }
}

/// One tree as the hook sees it; a changed file is not in the repo yet.
pub trait TreeView {
    /// Every file, with its blob's id and size.
    fn files(&self) -> &BTreeMap<MemoryPath, FileEntry>;

    /// A file's bytes.
    /// # Errors
    /// [`MemoryError`], `NotFound` for a path that isn't in the tree.
    fn bytes(&self, path: &MemoryPath) -> Result<Vec<u8>, MemoryError>;

    /// A file parsed; `None` when it doesn't parse.
    /// # Errors
    /// As for [`TreeView::bytes`].
    fn record(&self, path: &MemoryPath) -> Result<Option<Record>, MemoryError>;
}

/// Decides whether memory may hold a tree; [`MemoryChecker`] is the real one.
pub trait CheckHook: Send + Sync {
    /// Everything wrong with `candidate`; an empty list accepts it. Only svapna's own write has an `action` (V2.5 D3 CK5).
    fn check(
        &self,
        candidate: &dyn TreeView,
        base: Option<&dyn TreeView>,
        values: &RedactionValues,
        refs: Option<&RefResults>,
        action: Option<Action>,
    ) -> Vec<Problem>;
}

/// A hook that finds what it is told to and counts its calls (test-only).
#[cfg(feature = "test-support")]
#[derive(Debug, Default)]
pub struct StubHook(Mutex<(Vec<Problem>, usize)>);

#[cfg(feature = "test-support")]
impl StubHook {
    /// What every later check finds.
    pub fn find(&self, problems: Vec<Problem>) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).0 = problems;
    }

    /// How often it was called.
    #[must_use]
    pub fn calls(&self) -> usize {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).1
    }
}

#[cfg(feature = "test-support")]
impl CheckHook for StubHook {
    fn check(
        &self,
        _: &dyn TreeView,
        _: Option<&dyn TreeView>,
        _: &RedactionValues,
        _: Option<&RefResults>,
        _: Option<Action>,
    ) -> Vec<Problem> {
        let mut stub = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        stub.1 += 1;
        stub.0.clone()
    }
}

/// A commit's tree, with any files whose bytes are at hand on top.
pub(crate) struct View<'a> {
    pub(crate) files: BTreeMap<MemoryPath, FileEntry>,
    subject: Subject<'a>,
    at_hand: HashMap<MemoryPath, Cow<'a, [u8]>>,
    /// What was parsed already; `None` for a file that doesn't parse.
    records: HashMap<MemoryPath, Option<Record>>,
    /// Why a read was given up with nothing wrong with the file; the hook can only name the file.
    given_up: Cell<Option<MemoryError>>,
}

impl<'a> View<'a> {
    pub(crate) fn new(files: BTreeMap<MemoryPath, FileEntry>, subject: Subject<'a>) -> Self {
        Self {
            files,
            subject,
            at_hand: HashMap::new(),
            records: HashMap::new(),
            given_up: Cell::new(None),
        }
    }

    pub(crate) fn put(&mut self, path: &MemoryPath, bytes: &'a [u8]) {
        let entry = FileEntry {
            id: Hash::of_object("blob", bytes),
            size: Some(bytes.len() as u64),
        };
        self.files.insert(path.clone(), entry);
        self.at_hand.insert(path.clone(), Cow::Borrowed(bytes));
    }

    /// Fails when a read was given up, so the hook's answer isn't one (X3a).
    pub(crate) fn finished(&self) -> Result<(), MemoryError> {
        self.given_up.take().map_or(Ok(()), Err)
    }

    /// Reads a file and keeps its bytes, so the hook's reads of it cost no budget (E5).
    fn fetch(&mut self, path: &MemoryPath) -> Result<(), MemoryError> {
        let bytes = self.bytes(path)?;
        self.at_hand.insert(path.clone(), Cow::Owned(bytes));
        Ok(())
    }

    /// Parses a file and keeps the outcome for the hook.
    pub(crate) fn parse(&mut self, path: &MemoryPath) -> Result<(), MemoryError> {
        let bytes = self.bytes(path)?;
        let parsed = Record::parse(path, &bytes);
        let (record, outcome) = match parsed {
            Ok(record) => (Some(record), Ok(())),
            Err(e) => (None, Err(e)),
        };
        self.records.insert(path.clone(), record);
        outcome
    }
}

impl TreeView for View<'_> {
    fn files(&self) -> &BTreeMap<MemoryPath, FileEntry> {
        &self.files
    }

    fn bytes(&self, path: &MemoryPath) -> Result<Vec<u8>, MemoryError> {
        if let Some(bytes) = self.at_hand.get(path) {
            return Ok(bytes.to_vec());
        }
        let file = self.files.get(path).ok_or_else(|| MemoryError::NotFound {
            path: path.to_string(),
        })?;
        self.subject.blob(path, file.id).inspect_err(|e| match e {
            MemoryError::NotNow { .. } => self.given_up.set(Some(MemoryError::DEADLINE)),
            MemoryError::Git(GitError::NeedsExclusive) => {
                let again = MemoryError::Git(GitError::NeedsExclusive);
                self.given_up.set(Some(again));
            }
            _ => {}
        })
    }

    fn record(&self, path: &MemoryPath) -> Result<Option<Record>, MemoryError> {
        if let Some(known) = self.records.get(path) {
            return Ok(known.clone());
        }
        match Record::parse(path, &self.bytes(path)?) {
            Ok(record) => Ok(Some(record)),
            Err(e) => Problem::of(e).map(|_| None),
        }
    }
}

/// What the start check of one whole commit found.
pub(crate) enum Verdict {
    /// Nothing wrong.
    Passed,
    /// A file from a newer svapna, whatever else is wrong (Z30).
    Newer(String),
    /// Something in the commit can't be read.
    Unreadable,
    /// Entries L2 doesn't allow and files that don't parse, by path, then what the hook found (MR26).
    Problems(Vec<Problem>),
}

/// Parses every file of a commit of svapna's own and runs the hook once over the whole tree (K7, K8).
pub(crate) fn check_commit(
    subject: Subject<'_>,
    hook: &dyn CheckHook,
) -> Result<Verdict, MemoryError> {
    let Tree {
        files,
        unexpected,
        outline,
    } = match subject.tree() {
        Ok(tree) => tree,
        Err(MemoryError::Unreadable { .. }) => return Ok(Verdict::Unreadable),
        Err(e) => return Err(e),
    };
    if let Some(outline) = outline {
        return Ok(Verdict::Problems(vec![Problem {
            detail: Detail::Cap(outline.what),
            ..Problem::new("tooLarge", outline.path)
        }]));
    }
    let mut problems: Vec<_> = unexpected
        .into_iter()
        .map(|entry| Problem::new("invalidPath", entry.path))
        .collect();
    let paths: Vec<_> = files.keys().cloned().collect();
    let mut view = View::new(files, subject);
    let mut unreadable = false;
    for path in &paths {
        match view.parse(path) {
            Ok(()) => {}
            Err(MemoryError::NewerFormat { path }) => return Ok(Verdict::Newer(path)),
            Err(MemoryError::Unreadable { .. }) => unreadable = true,
            Err(e) => problems.push(Problem::of(e)?),
        }
    }
    if unreadable {
        return Ok(Verdict::Unreadable);
    }
    problems.sort_by(|a, b| a.path.cmp(&b.path));
    problems.extend(hook.check(&view, None, &RedactionValues::default(), None, None));
    Ok(if problems.is_empty() {
        Verdict::Passed
    } else {
        Verdict::Problems(problems)
    })
}

/// Everything wrong with an outside commit's tree; one that can't be read whole, or that a newer svapna wrote, is an error (X3 steps 3 to 5).
pub(crate) fn check_outside(
    tree: &Tree,
    subject: Subject<'_>,
    base: Option<&dyn TreeView>,
    inputs: &WriteInputs,
    hook: &dyn CheckHook,
) -> Result<Vec<Problem>, MemoryError> {
    let files = &tree.whole()?.files;
    if let Some(entry) = tree.unexpected.first() {
        return Err(MemoryError::InvalidPath {
            path: entry.path.clone(),
        });
    }
    let mut view = View::new(files.clone(), subject);
    let mut problems = Vec::new();
    for path in files.keys() {
        view.fetch(path)?;
        match view.parse(path) {
            Ok(()) => {}
            Err(e @ MemoryError::NewerFormat { .. }) => return Err(e),
            Err(e) => problems.push(Problem::of(e)?),
        }
    }
    problems.extend(hook.check(&view, base, &inputs.values, inputs.refs.as_ref(), None));
    Ok(problems)
}
