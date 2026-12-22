//! One read's objects: sizes first, every one hashed against its id, and E5's caps (M1 E2, E5).

use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant, SystemTime};

use svapna_store::git::modes::GitError;

use super::session::{Object, ObjectKind, Reply, Request};
use super::{MAX_KEPT_FOLDER, MAX_REWRITES, MemoryReader, locked};
use crate::error::{Limit, MemoryError, Unreadable};
use crate::ids::{CommitId, Hash};
use crate::lock::Hold;
use crate::node::MAX_FILE;
use crate::state::UnavailableReason;

const MAX_COMMIT: u64 = 64 * 1024;
const MAX_TREE: u64 = 8 * 1024 * 1024;
/// The most content one read of an outside commit fetches (E5).
const MAX_TOTAL: u64 = 64 * 1024 * 1024;

/// What a commit is to memory, which decides what a broken object in it means (E2, B7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stance {
    /// The commit reads are served from.
    Trusted,
    /// A commit nobody accepted.
    Outside,
    /// svapna's own, but not trusted yet: broken, it is given up with no harm to memory (K7, W4).
    Untried,
    /// Any other, such as an older one a task holds.
    Other,
}

/// Why an object can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Broken {
    Missing,
    WrongType,
    /// Its bytes aren't what its id says, or aren't what its type says.
    Corrupt,
    /// git died on it twice.
    Died,
}

pub(super) enum Fault {
    Broken(Broken),
    Capped(Limit),
    /// `config` has to be written, which this read's own hold on the lock prevents.
    Rewrite,
    Stopped(MemoryError),
}

impl From<Broken> for Fault {
    fn from(broken: Broken) -> Self {
        Self::Broken(broken)
    }
}

impl From<MemoryError> for Fault {
    fn from(error: MemoryError) -> Self {
        Self::Stopped(error)
    }
}

/// One read, up to its deadline.
pub(super) struct Job<'a> {
    reader: &'a MemoryReader,
    stance: Stance,
    deadline: Instant,
    /// How much content may still be fetched, when that is bounded.
    left: Option<u64>,
    /// The caller's own hold on the repo lock, kept for the whole read.
    hold: Option<Hold>,
}

impl<'a> Job<'a> {
    pub(super) fn new(reader: &'a MemoryReader, stance: Stance, deadline: Instant) -> Self {
        Self {
            reader,
            stance,
            deadline,
            left: (stance == Stance::Outside).then_some(MAX_TOTAL),
            hold: None,
        }
    }

    pub(super) fn holding(mut self, hold: Hold) -> Self {
        self.hold = Some(hold);
        self
    }

    pub(super) fn reader(&self) -> &'a MemoryReader {
        self.reader
    }

    pub(super) fn stance(&self) -> Stance {
        self.stance
    }

    /// The object's size, once git says it is there and of this type.
    pub(super) fn size(&self, id: Hash, kind: ObjectKind) -> Result<u64, Fault> {
        let object = self.ask(id, None)?;
        if object.kind == kind {
            Ok(object.size)
        } else {
            Err(Broken::WrongType.into())
        }
    }

    /// The object's content, checked against its id (E2).
    pub(super) fn object(&mut self, id: Hash, kind: ObjectKind) -> Result<Vec<u8>, Fault> {
        let (cap, limit) = match kind {
            ObjectKind::Commit | ObjectKind::Tag => (MAX_COMMIT, Limit::Commit),
            ObjectKind::Tree => (MAX_TREE, Limit::Tree),
            ObjectKind::Blob => (MAX_FILE as u64, Limit::File),
        };
        let size = self.size(id, kind)?;
        if size > cap {
            return Err(Fault::Capped(limit));
        }
        if let Some(left) = &mut self.left {
            *left = left.checked_sub(size).ok_or(Fault::Capped(Limit::Total))?;
        }
        let object = self.ask(id, Some(cap))?;
        if object.kind == kind && Hash::of_object(kind.as_str(), &object.bytes) == id {
            Ok(object.bytes)
        } else {
            Err(Broken::Corrupt.into())
        }
    }

    pub(super) fn commit(&mut self, id: CommitId) -> Result<Commit, Fault> {
        let bytes = self.object(id.0, ObjectKind::Commit)?;
        Commit::parse(bytes).ok_or(Fault::Broken(Broken::Corrupt))
    }

    /// A commit's root folder, kept from an earlier read when there was one (E1).
    pub(super) fn root(&mut self, id: CommitId) -> Result<Hash, Fault> {
        if let Some(root) = locked(&self.reader.roots).get(id) {
            return Ok(root);
        }
        let root = self.commit(id)?.tree;
        locked(&self.reader.roots).keep(id, root);
        Ok(root)
    }

    /// A folder's content, kept from an earlier read when there was one (E1).
    pub(super) fn folder(&mut self, id: Hash) -> Result<Arc<[u8]>, Fault> {
        if let Some(bytes) = locked(&self.reader.folders).get(id) {
            return Ok(bytes);
        }
        let bytes: Arc<[u8]> = self.object(id, ObjectKind::Tree)?.into();
        if bytes.len() <= MAX_KEPT_FOLDER {
            locked(&self.reader.folders).keep(id, Arc::clone(&bytes));
        }
        Ok(bytes)
    }

    /// Asks the reader, starting its process when needed and asking once more after a death or a `missing` (E2, E3).
    fn ask(&self, id: Hash, content: Option<u64>) -> Result<Object, Fault> {
        let mut hold = None;
        let mut newer_than = None;
        let mut rewrites = 0;
        loop {
            self.reader.state.trusted()?;
            let given = self.hold.clone().or(hold.take());
            match self.send(id, content, newer_than, given)? {
                Reply::Object(object) => return Ok(object),
                Reply::Missing(number) | Reply::Died(number) if newer_than.is_none() => {
                    newer_than = Some(number);
                }
                Reply::Missing(_) => return Err(Broken::Missing.into()),
                Reply::Died(_) => return Err(Broken::Died.into()),
                Reply::NeedsHold => {
                    let shared = self.reader.lock.shared(self.deadline);
                    hold = Some(Hold::Shared(shared.ok_or(MemoryError::DEADLINE)?));
                }
                Reply::NeedsExclusive if self.hold.is_some() => return Err(Fault::Rewrite),
                Reply::NeedsExclusive if rewrites < MAX_REWRITES => {
                    rewrites += 1;
                    self.reader.rewrite_config(self.deadline)?;
                }
                Reply::NeedsExclusive => {
                    return Err(self.reader.git_failed(GitError::NeedsExclusive).into());
                }
                Reply::Failed(error) => return Err(error.into()),
            }
        }
    }

    fn send(
        &self,
        id: Hash,
        content: Option<u64>,
        newer_than: Option<u64>,
        hold: Option<Hold>,
    ) -> Result<Reply, MemoryError> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(MemoryError::DEADLINE);
        }
        let (reply, answer) = sync_channel(1);
        self.reader.worker.ask(Request {
            id,
            content,
            newer_than,
            hold,
            deadline: self.deadline,
            reply,
        });
        match answer.recv_timeout(left) {
            Ok(reply) => Ok(reply),
            Err(RecvTimeoutError::Disconnected) if Instant::now() < self.deadline => {
                Err(self.reader.state.fail(UnavailableReason::ReaderFailed))
            }
            Err(_) => Err(MemoryError::DEADLINE),
        }
    }

    /// What a failure to read the commit itself means (E2, B7).
    pub(super) fn commit_error(&self, id: CommitId, fault: Fault) -> MemoryError {
        let gone = matches!(fault, Fault::Broken(Broken::Missing | Broken::WrongType));
        let unreadable = match self.stance {
            Stance::Trusted => false,
            Stance::Outside | Stance::Untried => true,
            Stance::Other => gone,
        };
        self.error(fault, unreadable, &id.to_string(), Unreadable::Commit(id))
    }

    /// What a failure below a commit that exists means (E2, B7).
    pub(super) fn path_error(&self, path: &str, fault: Fault) -> MemoryError {
        let unreadable = matches!(self.stance, Stance::Outside | Stance::Untried);
        self.error(fault, unreadable, path, Unreadable::Path(path.to_owned()))
    }

    fn error(&self, fault: Fault, unreadable: bool, path: &str, what: Unreadable) -> MemoryError {
        match fault {
            Fault::Broken(_) if unreadable => MemoryError::Unreadable { what },
            Fault::Broken(_) => self.reader.corrupt(),
            Fault::Capped(what) => MemoryError::TooLarge {
                path: path.to_owned(),
                what,
            },
            Fault::Rewrite => self.reader.git_failed(GitError::NeedsExclusive),
            Fault::Stopped(error) => error,
        }
    }
}

/// A commit's fields that memory uses.
pub(crate) struct Commit {
    pub(crate) tree: Hash,
    pub(crate) parents: Vec<CommitId>,
    /// The committer's time, when it is one.
    pub(crate) time: Option<SystemTime>,
    pub(crate) message: Vec<u8>,
}

impl Commit {
    fn parse(mut bytes: Vec<u8>) -> Option<Self> {
        let end = bytes.windows(2).position(|pair| pair == b"\n\n")?;
        let message = bytes.split_off(end + 2);
        let mut lines = bytes[..end].split(|b| *b == b'\n').peekable();
        let tree = Hash::from_hex(lines.next()?.strip_prefix(b"tree ")?)?;
        let mut parents = Vec::new();
        while let Some(parent) = lines.peek().and_then(|l| l.strip_prefix(b"parent ")) {
            parents.push(CommitId(Hash::from_hex(parent)?));
            lines.next();
        }
        let time = lines
            .find_map(|line| line.strip_prefix(b"committer "))
            .and_then(time_of);
        Some(Self {
            tree,
            parents,
            time,
            message,
        })
    }
}

/// The time in `<name> <<email>> <seconds> <zone>`.
fn time_of(committer: &[u8]) -> Option<SystemTime> {
    let seconds = committer.rsplit(|b| *b == b' ').nth(1)?;
    let seconds = std::str::from_utf8(seconds).ok()?.parse().ok()?;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}

/// One entry of a tree object.
#[derive(Clone, Copy)]
pub(super) struct Entry<'a> {
    mode: &'a [u8],
    pub(super) name: &'a [u8],
    pub(super) id: Hash,
}

impl Entry<'_> {
    pub(super) fn is_folder(&self) -> bool {
        self.mode == b"40000"
    }

    /// Whether it is a regular file that isn't executable (L2).
    pub(super) fn is_file(&self) -> bool {
        self.mode == b"100644"
    }

    /// Its name as git sorts it, a folder's ending in a slash.
    fn sort_key(&self) -> impl Iterator<Item = u8> {
        let slash = self.is_folder().then_some(b'/');
        self.name.iter().copied().chain(slash)
    }
}

/// A tree object's entries, read in place; one that isn't in git's strict order, and so could name a file twice, is corrupt.
pub(super) struct Entries<'a> {
    rest: &'a [u8],
    last: Option<Entry<'a>>,
}

impl<'a> Entries<'a> {
    pub(super) fn new(tree: &'a [u8]) -> Self {
        Self {
            rest: tree,
            last: None,
        }
    }

    fn entry(&mut self) -> Option<Entry<'a>> {
        let space = self.rest.iter().position(|b| *b == b' ')?;
        let (mode, rest) = (&self.rest[..space], &self.rest[space + 1..]);
        let nul = rest.iter().position(|b| *b == 0)?;
        let (name, rest) = (&rest[..nul], &rest[nul + 1..]);
        let (id, rest) = rest.split_first_chunk::<32>()?;
        self.rest = rest;
        let entry = Entry {
            mode,
            name,
            id: Hash::from_bytes(*id),
        };
        let ordered = self
            .last
            .is_none_or(|last| last.sort_key().lt(entry.sort_key()));
        self.last = Some(entry);
        (ordered && !name.is_empty()).then_some(entry)
    }
}

impl<'a> Iterator for Entries<'a> {
    type Item = Result<Entry<'a>, Broken>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let entry = self.entry().ok_or(Broken::Corrupt);
        if entry.is_err() {
            self.rest = &[];
        }
        Some(entry)
    }
}
