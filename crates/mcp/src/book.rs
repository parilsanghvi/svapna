//! The list of tool servers in use (MCP1 R1 to R7, K5 to K7): the accepted list, what changed outside svapna, and every change in one order.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use svapna_protocol::{
    NewToolServer, Secret, TOOL_SERVERS_MISSING, ToolServerChange, ToolServerChangeKind,
    ToolServerKeyState, ToolServerProblem as Problem, ToolServerView, ToolServersFault as Fault,
    ToolServersListResult, ToolServersState, ToolServersStatus,
};
use svapna_provider::keychain::KeyStore;
use svapna_store::{
    Op, ProjectId, StoreError, layout, read_whole_file_capped, retry, rfc3339_utc, write_file_whole,
};

use crate::build::{self, NewValue, Origin};
use crate::check::{self, Refused};
use crate::file::{self, EMPTY_LIST, MAX_LIST_BYTES, MAX_SERVERS};
use crate::hides::Seen;
use crate::kept::{KeptId, KeptValues, NoValue};
use crate::parts;
use crate::record::{Record, Unfinished};
use crate::server::{Arg, Place, Server, Setup, sha256_hex};
use crate::signin::{Entry, Kept, Places, SignInEntry, SignInFault};

const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_DELETE: u32 = 4;

/// How often off and remove start again when the file changes while they write (R4).
const TRIES: usize = 3;

/// Told of each new status: once of a change outside svapna, and after each change in the app (R2).
pub type StatusListener = Arc<dyn Fn(&ToolServersStatus) + Send + Sync>;

/// Why a request about tool servers was refused; never with a kept value.
#[derive(Debug)]
pub enum ToolServerError {
    /// The list file can't be read (L3).
    Unreadable,
    /// The list changed outside svapna, and this server is part of it (R4).
    Held,
    /// The accepted list has no such server.
    UnknownServer,
    /// The server isn't there, isn't in this project or is off.
    OffOrGone,
    /// The entry is another one by now.
    OutOfDate,
    /// The file isn't the one the user was shown (R3, R7).
    HashMismatch,
    /// There is no accepted list to put back (R7).
    NotOffered,
    /// A field breaks a rule (C5).
    Refused(Refused),
    /// The kept value of this field can't be used for it (K4, K6).
    EnterKeyAgain(String),
    /// The key store didn't take a value, so nothing changed (K5).
    KeyNotStored,
    /// The key store can't be read now (K3).
    KeyUnavailable,
    /// It is a program, which has no sign-in (V2.6 MCP6 S1).
    NotAService,
    /// It has an `Authorization` header, so it takes no sign-in (V2.6 MCP6 S1).
    HasKey,
    /// A file couldn't be read or written.
    Store(StoreError),
}

impl fmt::Display for ToolServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable => f.write_str("the list of MCP servers can't be read"),
            Self::Held => f.write_str("the list of MCP servers changed outside svapna"),
            Self::UnknownServer => f.write_str("no such MCP server"),
            Self::OffOrGone => f.write_str("the MCP server is off or gone"),
            Self::OutOfDate => f.write_str("the MCP server was changed meanwhile"),
            Self::HashMismatch => f.write_str("the list of MCP servers changed again"),
            Self::NotOffered => f.write_str("there is no list to put back"),
            Self::Refused(refused) => write!(f, "{} can't be used", refused.field),
            Self::EnterKeyAgain(field) => write!(f, "{field} has to be entered again"),
            Self::KeyNotStored => f.write_str("the key couldn't be stored"),
            Self::KeyUnavailable => f.write_str("the key store can't be read"),
            Self::NotAService => f.write_str("the MCP server is a program"),
            Self::HasKey => f.write_str("the MCP server has an Authorization header"),
            Self::Store(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ToolServerError {}

/// Why a renewed sign-in wasn't kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeepFault {
    /// The accepted entry doesn't name its places any more.
    Gone,
    /// The key store didn't take it.
    NotStored,
}

/// A server as it is used: its values are read, and only for it (K7).
#[derive(Debug, Clone)]
pub struct ReadyServer {
    /// Its id.
    pub server_id: String,
    /// The name the user typed.
    pub name: String,
    /// What an approval names: new after every change but the switch (R5).
    pub fingerprint: String,
    /// What to connect to or start.
    pub setup: ReadySetup,
    /// Its kept values with the parts of them that are secret alone, to blank out of what it sends.
    pub hidden: Vec<Secret>,
    /// Where its sign-in is kept (V2.6 MCP6).
    pub(crate) sign_in: Option<Places>,
}

/// What to connect to or start.
#[derive(Debug, Clone)]
pub enum ReadySetup {
    /// A service.
    Service {
        /// The whole address.
        address: Secret,
        /// Its headers: the one with the key first, if there is one.
        headers: Vec<(String, Secret)>,
    },
    /// A program.
    Program {
        /// A bare name or a full path.
        command: String,
        /// Its arguments, in order.
        args: Vec<Secret>,
        /// The environment values entered for it.
        env: Vec<(String, Secret)>,
    },
}

/// A step of a change that is over (R6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The record says what is about to be written.
    Recorded,
    /// The new values are in the key store.
    ValuesKept,
    /// The list file is written.
    ListWritten,
    /// The record says that it is done.
    Done,
    /// The dropped values are deleted.
    Dropped,
}

/// Test-only: called after each step.
#[cfg(feature = "test-support")]
pub type StepHook = Arc<dyn Fn(Step) + Send + Sync>;

/// The file's size and time, compared before each use (R2).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
}

fn stamp_now(path: &Path) -> Option<Stamp> {
    std::fs::metadata(path).ok().map(|m| Stamp {
        len: m.len(),
        modified: m.modified().ok(),
    })
}

/// How old a file must be before its size and time stand for its content: two writes close together can share one time.
const SETTLED_AGE: Duration = Duration::from_secs(2);

impl Stamp {
    fn is_settled(&self) -> bool {
        self.modified
            .and_then(|m| SystemTime::now().duration_since(m).ok())
            .is_some_and(|age| age >= SETTLED_AGE)
    }
}

/// A list's text with the servers in it.
#[derive(Debug, Clone)]
struct List {
    text: String,
    servers: Vec<Server>,
}

impl List {
    fn find(&self, id: &str) -> Option<&Server> {
        self.servers.iter().find(|s| s.id == id)
    }
}

/// What a read of the file found.
#[derive(Debug, Clone)]
enum Content {
    Missing,
    Unreadable(Fault),
    List(List),
}

#[derive(Debug, Clone)]
struct Snapshot {
    /// `None` when the file is missing or too new for its time to be trusted.
    stamp: Option<Stamp>,
    /// `None` when the file can't be opened.
    hash: Option<String>,
    content: Content,
}

impl Snapshot {
    /// A file that can't be opened now.
    const fn closed() -> Self {
        Self {
            stamp: None,
            hash: None,
            content: Content::Unreadable(Fault::CannotOpen),
        }
    }

    /// Whether the file is surely still as it was read.
    fn holds(&self, path: &Path) -> bool {
        match self.content {
            Content::Missing => stamp_now(path).is_none(),
            Content::Unreadable(_) => false,
            Content::List(_) => self.stamp.is_some() && self.stamp == stamp_now(path),
        }
    }
}

#[derive(Debug, Default)]
struct Inner {
    record: Option<Record>,
    /// The record's accepted text, taken apart.
    accepted: Option<List>,
    snapshot: Option<Snapshot>,
    /// Whether the values on the delete list were tried since the start.
    swept: bool,
    keys_left: u32,
    last_sent: Option<ToolServersStatus>,
    /// The secrets seen in this run, each with its name, which stay secret once they are replaced or removed.
    seen: Vec<(String, Secret)>,
}

/// The tool servers of one svapna home, read lazily and shared by all chats. Every method blocks.
pub struct ToolServerBook {
    list_path: PathBuf,
    record_path: PathBuf,
    keys: KeptValues,
    inner: Mutex<Inner>,
    listener: Mutex<Option<StatusListener>>,
    seen: Mutex<HashMap<String, Seen>>,
    #[cfg(feature = "test-support")]
    hook: Mutex<Option<StepHook>>,
}

impl fmt::Debug for ToolServerBook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ToolServerBook")
            .field("list", &self.list_path)
            .finish_non_exhaustive()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A change on its way: both new texts, and the values it brings.
struct Change {
    accepted: String,
    /// The file's new text; `None` when the file isn't written.
    file: Option<String>,
    values: Vec<(KeptId, NewValue, String)>,
}

fn no_value(e: NoValue, field: &str) -> ToolServerError {
    match e {
        NoValue::Unavailable => ToolServerError::KeyUnavailable,
        NoValue::EnterAgain => ToolServerError::EnterKeyAgain(field.to_owned()),
    }
}

fn kept_ids(servers: &[Server]) -> HashSet<KeptId> {
    servers
        .iter()
        .flat_map(|s| s.kept().into_iter().map(|(value, _)| kept_id(s, value)))
        .collect()
}

fn kept_id(server: &Server, value: &str) -> KeptId {
    KeptId {
        server: server.id.clone(),
        value: value.to_owned(),
    }
}

/// The added, removed and changed servers between two lists.
fn changes(before: &[Server], after: &[Server]) -> Vec<ToolServerChange> {
    let shown = |s: &Server| s.view(|_, _| None);
    let one = |change, before: Option<&Server>, after: Option<&Server>| {
        let kept = |s: Option<&Server>| s.map(|s| kept_ids(std::slice::from_ref(s)));
        let (old, new) = (
            kept(before).unwrap_or_default(),
            kept(after).unwrap_or_default(),
        );
        ToolServerChange {
            change,
            server_id: after.or(before).map_or_else(String::new, |s| s.id.clone()),
            before: before.map(shown),
            after: after.map(shown),
            project_folder: None,
            deletes_keys: !old.is_subset(&new),
        }
    };
    let find = |list: &'_ [Server], id: &str| list.iter().position(|s| s.id == id);
    let mut out: Vec<ToolServerChange> = after
        .iter()
        .filter_map(|new| match find(before, &new.id).map(|i| &before[i]) {
            None => Some(one(ToolServerChangeKind::Added, None, Some(new))),
            Some(old) if old != new => {
                Some(one(ToolServerChangeKind::Changed, Some(old), Some(new)))
            }
            Some(_) => None,
        })
        .collect();
    out.extend(
        before
            .iter()
            .filter(|old| find(after, &old.id).is_none())
            .map(|old| one(ToolServerChangeKind::Removed, Some(old), None)),
    );
    out
}

impl Inner {
    /// New after every change but the switch (R5).
    fn fingerprint(&self, server: &Server) -> String {
        let revision = self
            .record
            .as_ref()
            .and_then(|r| r.revisions.get(&server.id))
            .map_or("", String::as_str);
        sha256_hex(format!("{revision}\n{}", server.hash()).as_bytes())
    }

    /// Adds what is secret of a kept value, with its name.
    fn see(&mut self, kept: &Secret, place: Place<'_>, name: &str) {
        for part in parts::of(kept, place, name) {
            if !self.seen.iter().any(|(_, seen)| *seen == part) {
                self.seen.push((parts::name(place).to_owned(), part));
            }
        }
    }

    fn record(&mut self) -> &mut Record {
        self.record.get_or_insert_with(Record::default)
    }

    fn accepted_servers(&self) -> &[Server] {
        self.accepted.as_ref().map_or(&[], |a| a.servers.as_slice())
    }

    fn accepted_text(&self) -> &str {
        self.accepted.as_ref().map_or(EMPTY_LIST, |a| &a.text)
    }

    fn file_list(&self) -> Option<&List> {
        match self.snapshot.as_ref().map(|s| &s.content) {
            Some(Content::List(list)) => Some(list),
            _ => None,
        }
    }

    /// How the file stands against the accepted list (L3, R2).
    fn state(&self) -> ToolServersState {
        match self.snapshot.as_ref().map(|s| &s.content) {
            None | Some(Content::Unreadable(_)) => ToolServersState::Unreadable,
            Some(Content::Missing) if self.accepted_servers().is_empty() => ToolServersState::Ok,
            Some(Content::List(list))
                if self.accepted.as_ref().is_some_and(|a| a.text == list.text) =>
            {
                ToolServersState::Ok
            }
            Some(Content::Missing | Content::List(_)) => ToolServersState::ChangedOutside,
        }
    }

    fn accept(&mut self, text: String) {
        self.accepted = file::parse(&text)
            .ok()
            .map(|servers| List { text, servers });
    }

    /// Whether a server is the same in the file as in the accepted list (R4).
    fn is_untouched(&self, server: &Server) -> bool {
        self.state() == ToolServersState::Ok
            || self.file_list().and_then(|l| l.find(&server.id)) == Some(server)
    }
}

impl ToolServerBook {
    /// The tool servers under `home`, with their keys in `keys` under the home's hash (K1).
    #[must_use]
    pub fn new(home: &Path, home_hash: String, keys: Arc<dyn KeyStore>) -> Self {
        Self {
            list_path: layout::tool_servers_path(home),
            record_path: layout::tool_servers_record_path(home),
            keys: KeptValues::new(keys, home_hash),
            inner: Mutex::new(Inner::default()),
            listener: Mutex::new(None),
            seen: Mutex::default(),
            #[cfg(feature = "test-support")]
            hook: Mutex::new(None),
        }
    }

    /// Sets what is told of each new status (R2).
    pub fn set_listener(&self, listener: StatusListener) {
        *lock(&self.listener) = Some(listener);
    }

    /// Test-only: calls `hook` after each step of a change.
    #[cfg(feature = "test-support")]
    pub fn set_step_hook(&self, hook: StepHook) {
        *lock(&self.hook) = Some(hook);
    }

    #[cfg(feature = "test-support")]
    fn reached(&self, step: Step) {
        let hook = lock(&self.hook).clone();
        if let Some(hook) = hook {
            hook(step);
        }
    }

    #[cfg(not(feature = "test-support"))]
    #[expect(clippy::unused_self, reason = "the test build has a hook here")]
    const fn reached(&self, _: Step) {}

    fn read_file(&self) -> Snapshot {
        let cap = u64::try_from(MAX_LIST_BYTES).unwrap_or(u64::MAX);
        // Taken before the read, so a write during it is seen the next time.
        let stamp = stamp_now(&self.list_path).filter(Stamp::is_settled);
        let bytes = match read_whole_file_capped(&self.list_path, cap) {
            Ok(bytes) => bytes,
            Err(e) => {
                tracing::warn!(error = %e, "the list of tool servers could not be read");
                return Snapshot::closed();
            }
        };
        let Some(bytes) = bytes else {
            return Snapshot {
                stamp: None,
                hash: Some(TOOL_SERVERS_MISSING.to_owned()),
                content: Content::Missing,
            };
        };
        let hash = Some(sha256_hex(&bytes));
        let content = match String::from_utf8(bytes) {
            Err(_) => Content::Unreadable(Fault::NotToml),
            Ok(text) => match file::parse(&text) {
                Ok(servers) => Content::List(List { text, servers }),
                Err(fault) => Content::Unreadable(fault),
            },
        };
        Snapshot {
            stamp,
            hash,
            content,
        }
    }

    /// Brings the state up to date: the record once, the file when it changed, or always with `anew` (R2).
    fn refresh(&self, inner: &mut Inner, anew: bool) {
        if inner.record.is_none() {
            let read = Record::read(&self.record_path, |text| file::parse(text).is_ok());
            let record = match read {
                Ok(record) => record,
                Err(e) => {
                    tracing::warn!(error = %e, "the record of the tool servers could not be read");
                    inner.snapshot = Some(Snapshot::closed());
                    self.notify(inner);
                    return;
                }
            };
            if let Some(text) = record.accepted.clone() {
                inner.accept(text);
            }
            inner.record = Some(record);
        }
        let stale = anew
            || inner
                .snapshot
                .as_ref()
                .is_none_or(|s| !s.holds(&self.list_path));
        if stale {
            inner.snapshot = Some(self.read_file());
        }
        self.settle(inner);
        if !inner.swept && inner.state() != ToolServersState::Unreadable {
            self.sweep(inner);
        }
        self.notify(inner);
    }

    /// Finishes or drops a change that was cut off (R6).
    fn settle(&self, inner: &mut Inner) {
        let Some(unfinished) = inner.record().unfinished.clone() else {
            return;
        };
        let happened = match (
            &unfinished.file,
            inner.snapshot.as_ref().map(|s| &s.content),
        ) {
            (None, _) => true,
            (Some(_), None | Some(Content::Unreadable(_))) => return,
            (Some(text), Some(Content::List(list))) => *text == list.text,
            (Some(_), Some(Content::Missing)) => false,
        };
        tracing::info!(happened, "a change to the tool servers was cut off");
        let record = inner.record();
        record.unfinished = None;
        if happened {
            record.accepted = Some(unfinished.accepted.clone());
            record.revisions = unfinished.revisions;
            record.delete_later(unfinished.dropped);
            inner.accept(unfinished.accepted);
        } else {
            record.delete_later(unfinished.added);
        }
        inner.swept = false;
        self.write_record(inner);
    }

    /// Whether the record is on the disk now.
    fn write_record(&self, inner: &mut Inner) -> bool {
        match inner.record().write(&self.record_path) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!(error = %e, "the record of the tool servers could not be written");
                false
            }
        }
    }

    /// Deletes the values on the delete list that neither list names (R6).
    fn sweep(&self, inner: &mut Inner) {
        inner.swept = true;
        let mut named = kept_ids(inner.accepted_servers());
        named.extend(
            inner
                .file_list()
                .map_or_else(Default::default, |l| kept_ids(&l.servers)),
        );
        let listed = std::mem::take(&mut inner.record().delete);
        let count = listed.len();
        let mut failed = 0;
        let mut left = Vec::new();
        for id in listed {
            if named.contains(&id) {
                left.push(id);
            } else if let Err(e) = self.keys.delete(&id) {
                tracing::warn!(server = %id.server, error = %e, "a key of a tool server could not be deleted");
                failed += 1;
                left.push(id);
            }
        }
        inner.keys_left = failed;
        let shrank = left.len() != count;
        inner.record().delete = left;
        if shrank {
            self.write_record(inner);
        }
    }

    fn status(&self, inner: &Inner) -> ToolServersStatus {
        let state = inner.state();
        let snapshot = inner.snapshot.as_ref();
        let hash = snapshot.and_then(|s| s.hash.clone());
        let fault = match snapshot.map(|s| &s.content) {
            Some(Content::Unreadable(fault)) => Some(*fault),
            _ => None,
        };
        let changes = (state == ToolServersState::ChangedOutside).then(|| {
            let after = inner.file_list().map_or(&[][..], |l| &l.servers);
            changes(inner.accepted_servers(), after)
        });
        ToolServersStatus {
            state,
            fault,
            can_put_back: state != ToolServersState::Ok
                && inner.accepted.is_some()
                && hash.is_some(),
            hash,
            file: self.list_path.to_string_lossy().into_owned(),
            changes,
            keys_left: inner.keys_left,
        }
    }

    /// Tells a status that differs from the last; a first one only when something is wrong (R2).
    fn notify(&self, inner: &mut Inner) {
        let status = self.status(inner);
        let is_news = |s: &ToolServersStatus| s.state != ToolServersState::Ok || s.keys_left > 0;
        let told = match &inner.last_sent {
            None => is_news(&status),
            Some(last) => {
                last.state != status.state
                    || last.keys_left != status.keys_left
                    || (is_news(&status) && *last != status)
            }
        };
        if told {
            self.tell(&status);
        }
        inner.last_sent = Some(status);
    }

    fn tell(&self, status: &ToolServersStatus) {
        let listener = lock(&self.listener).clone();
        if let Some(listener) = listener {
            listener(status);
        }
    }

    /// Reads list and record at the daemon's start, finishes what was cut off and deletes what is left over (R6).
    pub fn start(&self) {
        self.refresh(&mut lock(&self.inner), true);
    }

    /// What a new window has to know, the file read again if it changed; `None` also when every window was told just now.
    pub fn greeting(&self) -> Option<ToolServersStatus> {
        let mut inner = lock(&self.inner);
        let before = inner.last_sent.clone();
        self.refresh(&mut inner, false);
        if inner.last_sent != before {
            return None;
        }
        before.filter(|s| s.state != ToolServersState::Ok || s.keys_left > 0)
    }

    fn key_state(&self, server: &Server, value: &str, place: Place<'_>) -> ToolServerKeyState {
        match self
            .keys
            .read(&kept_id(server, value), &server.purpose(place))
        {
            Ok(_) => ToolServerKeyState::Saved,
            Err(NoValue::EnterAgain) => ToolServerKeyState::EnterAgain,
            Err(NoValue::Unavailable) => ToolServerKeyState::Unavailable,
        }
    }

    /// `toolServers.list`: the accepted servers of a project, with whether their keys can be used.
    pub fn list(&self, project: &ProjectId) -> ToolServersListResult {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        let servers: Vec<ToolServerView> = inner
            .accepted_servers()
            .iter()
            .filter(|s| s.shows_in(project.as_str()))
            .map(|s| s.view(|value, place| Some(self.key_state(s, value, place))))
            .collect();
        ToolServersListResult {
            status: self.status(&inner),
            servers,
        }
    }

    /// The names and ids of the servers a project's chats may use now, in the list's order.
    pub fn servers(&self, project: &ProjectId) -> Vec<(String, String)> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        if inner.state() == ToolServersState::Unreadable {
            return Vec::new();
        }
        inner
            .accepted_servers()
            .iter()
            .filter(|s| s.on && s.shows_in(project.as_str()))
            .map(|s| (s.id.clone(), s.name.clone()))
            .collect()
    }

    /// What an approval names of a server in use and whether it is a program, or `None` when it is off, gone or not in the project.
    #[must_use]
    pub fn fingerprint(&self, project: &ProjectId, server_id: &str) -> Option<(String, bool)> {
        self.entry_if(project, server_id, |server| server.on)
    }

    /// As [`ToolServerBook::fingerprint`], also of a server that is off.
    #[must_use]
    pub fn entry(&self, project: &ProjectId, server_id: &str) -> Option<(String, bool)> {
        self.entry_if(project, server_id, |_| true)
    }

    fn entry_if(
        &self,
        project: &ProjectId,
        server_id: &str,
        fits: fn(&Server) -> bool,
    ) -> Option<(String, bool)> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        if inner.state() == ToolServersState::Unreadable {
            return None;
        }
        let server = inner
            .accepted_servers()
            .iter()
            .find(|s| s.id == server_id && fits(s) && s.shows_in(project.as_str()))?;
        let is_program = matches!(server.setup, Setup::Program { .. });
        Some((inner.fingerprint(server), is_program))
    }

    /// The ids of all accepted servers, those that are off too; `None` while the list can't be read.
    #[must_use]
    pub fn ids(&self) -> Option<Vec<String>> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        (inner.state() != ToolServersState::Unreadable).then(|| {
            inner
                .accepted_servers()
                .iter()
                .map(|s| s.id.clone())
                .collect()
        })
    }

    /// The accepted servers a project has, by id and name, each with whether it is on; `None` while the list can't be read.
    #[must_use]
    pub fn of_project(&self, project: &ProjectId) -> Option<Vec<(String, String, bool)>> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        (inner.state() != ToolServersState::Unreadable).then(|| {
            let servers = inner.accepted_servers().iter();
            servers
                .filter(|s| s.shows_in(project.as_str()))
                .map(|s| (s.id.clone(), s.name.clone(), s.on))
                .collect()
        })
    }

    /// The ids and names of all accepted servers, and whether the list is as the user left it: it can be read and holds no change that waits.
    #[must_use]
    pub fn names(&self) -> (Vec<(String, String)>, bool) {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        let servers = inner.accepted_servers().iter();
        let names = servers.map(|s| (s.id.clone(), s.name.clone())).collect();
        (names, inner.state() == ToolServersState::Ok)
    }

    /// The services in use, each with the project it was added in.
    #[must_use]
    pub fn services(&self) -> Vec<(ProjectId, String)> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        if inner.state() == ToolServersState::Unreadable {
            return Vec::new();
        }
        let services = inner
            .accepted_servers()
            .iter()
            .filter(|s| s.on && matches!(s.setup, Setup::Service { .. }));
        services
            .filter_map(|s| Some((ProjectId::parse(&s.project).ok()?, s.id.clone())))
            .collect()
    }

    /// One server ready for use, the only way its values leave this crate (K7).
    /// # Errors
    /// [`ToolServerError::Unreadable`], [`ToolServerError::OffOrGone`], [`ToolServerError::KeyUnavailable`] or [`ToolServerError::EnterKeyAgain`].
    pub fn open(
        &self,
        project: &ProjectId,
        server_id: &str,
    ) -> Result<ReadyServer, ToolServerError> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        if inner.state() == ToolServersState::Unreadable {
            return Err(ToolServerError::Unreadable);
        }
        let server = inner
            .accepted_servers()
            .iter()
            .find(|s| s.id == server_id && s.on && s.shows_in(project.as_str()))
            .ok_or(ToolServerError::OffOrGone)?;
        self.ready_server(&inner, server)
    }

    fn ready_server(&self, inner: &Inner, server: &Server) -> Result<ReadyServer, ToolServerError> {
        let mut hidden = Vec::new();
        let setup = self.ready(server, &mut hidden)?;
        Ok(ReadyServer {
            server_id: server.id.clone(),
            name: server.name.clone(),
            fingerprint: inner.fingerprint(server),
            setup,
            hidden,
            sign_in: server.sign_in().cloned(),
        })
    }

    /// The kept values of every server the project has, on or off, with the parts of them that are secret alone; one that can't be read now is left out.
    #[must_use]
    pub fn values_to_hide(&self, project: &ProjectId) -> Vec<Secret> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        let mut hidden = Vec::new();
        for server in inner.accepted_servers() {
            if server.shows_in(project.as_str()) {
                for (value, place) in server.kept() {
                    if place != Place::SignIn {
                        let _ = self.kept_value(server, value, place, &mut hidden);
                    }
                }
                hidden.extend(self.sign_in_secrets(server));
            }
        }
        hidden
    }

    /// The secrets of a server's sign-in, the newest and those used since svapna started (V2.6 MCP6 U9).
    fn sign_in_secrets(&self, server: &Server) -> Vec<Secret> {
        let seen = self.seen(&server.id);
        let is_first = lock(&seen).all().is_empty();
        if let Some(places) = server.sign_in().filter(|_| is_first) {
            for place in places.both() {
                if let Ok(Some(kept)) = self.kept_sign_in(server, place) {
                    self.saw_secrets(&server.id, kept.secrets());
                }
            }
        }
        lock(&seen).all().to_vec()
    }

    /// The list of a server's secrets, which grows with each renewal.
    pub(crate) fn seen(&self, server_id: &str) -> Seen {
        let mut seen = lock(&self.seen);
        Arc::clone(seen.entry(server_id.to_owned()).or_default())
    }

    /// Notes secrets of a sign-in, before anything can repeat them.
    pub(crate) fn saw_secrets(&self, server_id: &str, secrets: Vec<Secret>) {
        lock(&self.seen(server_id)).note(secrets);
    }

    /// What one place holds of a sign-in; `None` when it is empty or broken.
    fn kept_sign_in(&self, server: &Server, place: &str) -> Result<Option<Kept>, NoValue> {
        let id = kept_id(server, place);
        match self.keys.read(&id, &server.purpose(Place::SignIn)) {
            Ok(text) => Ok(Kept::read(&text)),
            Err(NoValue::EnterAgain) => Ok(None),
            Err(NoValue::Unavailable) => Err(NoValue::Unavailable),
        }
    }

    /// The newest whole sign-in of these places, for the address it was made for; what is older, broken or for another address is emptied (V2.6 MCP6 K4, K5).
    pub(crate) fn read_sign_in(
        &self,
        server_id: &str,
        places: &Places,
    ) -> Result<Option<Kept>, NoValue> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        let accepted = inner.accepted_servers().iter();
        let Some(server) = accepted
            .filter(|s| s.id == server_id)
            .find(|s| s.sign_in() == Some(places))
        else {
            return Ok(None);
        };
        let address = self.whole_address(server)?;
        let mut newest: Option<Kept> = None;
        let mut places_read = Vec::with_capacity(2);
        for place in places.both() {
            let kept = self.kept_sign_in(server, place)?;
            if let Some(kept) = &kept {
                self.saw_secrets(server_id, kept.secrets());
            }
            let has_any = kept.is_some() || self.keys.has_any(&kept_id(server, place))?;
            let kept = kept.filter(|kept| {
                address.as_deref().is_some_and(|a| kept.is_for(a))
                    && places.at(kept.number) == place
            });
            places_read.push((place, kept.as_ref().map(|kept| kept.number), has_any));
            if let Some(kept) = kept
                && newest.as_ref().is_none_or(|n| n.number < kept.number)
            {
                newest = Some(kept);
            }
        }
        if inner.state() != ToolServersState::Unreadable {
            let number = newest.as_ref().map(|kept| kept.number);
            for (place, its, has_any) in places_read {
                if has_any && (its.is_none() || its != number) {
                    self.empty(server, place);
                }
            }
        }
        Ok(newest)
    }

    fn empty(&self, server: &Server, place: &str) -> bool {
        let emptied = self.keys.delete(&kept_id(server, place));
        if let Err(e) = &emptied {
            tracing::warn!(server = %server.id, error = %e, "an old sign-in of a tool server could not be deleted");
        }
        emptied.is_ok()
    }

    /// The address with its kept rest; `None` when that isn't there.
    fn whole_address(&self, server: &Server) -> Result<Option<String>, NoValue> {
        let Setup::Service { address, rest, .. } = &server.setup else {
            return Ok(None);
        };
        let rest = match rest {
            None => None,
            Some(id) => {
                let id = kept_id(server, id);
                match self.keys.read(&id, &server.purpose(Place::Rest)) {
                    Ok(rest) => Some(rest),
                    Err(NoValue::EnterAgain) => return Ok(None),
                    Err(NoValue::Unavailable) => return Err(NoValue::Unavailable),
                }
            }
        };
        let rest = rest.as_ref().map(Secret::expose);
        Ok(check::whole_address(address, rest))
    }

    /// Writes a renewed sign-in to the place whose turn it is, and empties the other (V2.6 MCP6 K4, K6).
    pub(crate) fn keep_sign_in(
        &self,
        server_id: &str,
        places: &Places,
        kept: &Kept,
    ) -> Result<(), KeepFault> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        let accepted = inner.accepted_servers().iter();
        let server = accepted
            .filter(|s| s.id == server_id)
            .find(|s| s.sign_in() == Some(places))
            .ok_or(KeepFault::Gone)?;
        let text = kept.text().ok_or(KeepFault::NotStored)?;
        let (place, other) = (places.at(kept.number), places.at(kept.number + 1));
        let (id, purpose) = (kept_id(server, place), server.purpose(Place::SignIn));
        let is_kept = self.empty(server, place)
            && self.keys.write(&id, &text, &purpose).is_ok()
            && self.keys.read(&id, &purpose).is_ok_and(|read| read == text);
        if !is_kept {
            tracing::warn!(
                server = server_id,
                "a renewed sign-in of a tool server could not be stored"
            );
            return Err(KeepFault::NotStored);
        }
        self.empty(server, other);
        Ok(())
    }

    /// The accepted entry for a sign-in, refused as an edit would be (V2.6 MCP6 S1).
    pub(crate) fn sign_in_entry(
        &self,
        project: &ProjectId,
        server_id: &str,
    ) -> Result<SignInEntry, ToolServerError> {
        let mut inner = lock(&self.inner);
        self.begin(&mut inner)?;
        let server = Self::find(&inner, server_id)?;
        let Setup::Service { hides_path, .. } = server.setup else {
            return Err(ToolServerError::NotAService);
        };
        if !server.shows_in(project.as_str()) {
            return Err(ToolServerError::UnknownServer);
        }
        if !server.on {
            return Err(ToolServerError::OffOrGone);
        }
        if server.has_authorization() {
            return Err(ToolServerError::HasKey);
        }
        if !inner.is_untouched(&server) {
            return Err(ToolServerError::Held);
        }
        Ok(SignInEntry {
            server: self.ready_server(&inner, &server)?,
            hides_path,
        })
    }

    /// An accepted service as its page needs it, also one that is off; `None` for one that takes no sign-in, an error when it has one and the key store can't be read.
    pub(crate) fn sign_in_of(&self, server_id: &str) -> Option<Result<SignInEntry, NoValue>> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        let server = Self::find(&inner, server_id).ok()?;
        let Setup::Service { hides_path, .. } = server.setup else {
            return None;
        };
        if server.has_authorization() {
            return None;
        }
        match self.ready_server(&inner, &server) {
            Ok(server) => Some(Ok(SignInEntry { server, hides_path })),
            Err(ToolServerError::KeyUnavailable) if server.sign_in().is_some() => {
                Some(Err(NoValue::Unavailable))
            }
            Err(_) => None,
        }
    }

    /// Where a server's sign-in is kept now.
    pub(crate) fn places_of(&self, server_id: &str) -> Option<Places> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        let server = Self::find(&inner, server_id).ok()?;
        server.sign_in().cloned()
    }

    /// Whether an entry is still as it was read.
    pub(crate) fn is_now(&self, server_id: &str, fingerprint: &str) -> bool {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        Self::find(&inner, server_id).is_ok_and(|server| inner.fingerprint(&server) == fingerprint)
    }

    /// What the sign-ins need to know of each accepted server; `None` while the list can't be read.
    pub(crate) fn entries(&self) -> Option<HashMap<String, Entry>> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        (inner.state() != ToolServersState::Unreadable).then(|| {
            let servers = inner.accepted_servers().iter();
            servers
                .map(|s| {
                    let entry = Entry {
                        fingerprint: inner.fingerprint(s),
                        is_on: s.on,
                        sign_in: s.sign_in().cloned(),
                    };
                    (s.id.clone(), entry)
                })
                .collect()
        })
    }

    /// Keeps a finished sign-in in two new places, if the entry is still the one the user pressed at (V2.6 MCP6 S10).
    pub(crate) fn finish_sign_in(
        &self,
        pressed: &ReadyServer,
        kept: &Kept,
    ) -> Result<(), SignInFault> {
        let mut inner = lock(&self.inner);
        let inner = &mut *inner;
        let changed = |_| SignInFault::Changed;
        self.begin(inner).map_err(changed)?;
        let old = Self::find(inner, &pressed.server_id).map_err(changed)?;
        let is_same = inner.fingerprint(&old) == pressed.fingerprint;
        if !is_same || !old.on || !inner.is_untouched(&old) {
            return Err(SignInFault::Changed);
        }
        let places = Places {
            first: build::new_id(),
            second: build::new_id(),
        };
        let value = NewValue {
            id: places.at(kept.number).to_owned(),
            value: kept.text().ok_or(SignInFault::NotStored)?,
        };
        let server = old.clone().with_sign_in(Some(places));
        let id = kept_id(&server, &value.id);
        let values = vec![(id, value, server.purpose(Place::SignIn))];
        let replaced = |text: &str| file::with_replaced(text, &server, &old);
        let accepted = replaced(inner.accepted_text());
        let file = Self::file_text(inner).and_then(replaced);
        let (Some(accepted), Some(file)) = (accepted, file) else {
            return Err(SignInFault::Changed);
        };
        let change = Change {
            accepted,
            file: Some(file),
            values,
        };
        self.commit(inner, change).map_err(|e| match e {
            ToolServerError::Held | ToolServerError::Unreadable => SignInFault::Changed,
            _ => SignInFault::NotStored,
        })?;
        tracing::info!(server = %old.id, change = "signIn", "the tool servers changed");
        Ok(())
    }

    /// `toolServers.signOut`: the places of the sign-in go, also while a change is held (V2.6 MCP6 O1).
    /// # Errors
    /// [`ToolServerError::UnknownServer`], [`ToolServerError::Unreadable`] or a file's error.
    pub fn sign_out(&self, server_id: &str) -> Result<(), ToolServerError> {
        let mut inner = lock(&self.inner);
        Self::again_if_held(|| {
            self.begin(&mut inner)?;
            if Self::find(&inner, server_id)?.sign_in().is_none() {
                return Ok(());
            }
            self.change_entry(&mut inner, server_id, |text| {
                file::without_sign_in(text, server_id)
            })
        })?;
        tracing::info!(
            server = server_id,
            change = "signOut",
            "the tool servers changed"
        );
        Ok(())
    }

    /// The old sign-in, if the edited entry keeps it: the same whole address and no `Authorization` header (V2.6 MCP6 O3).
    fn kept_by_edit(&self, old: &Server, new: &Server, entered: &[NewValue]) -> Option<Places> {
        let places = old.sign_in()?;
        let rest_of = |server: &Server| match &server.setup {
            Setup::Service { address, rest, .. } => Some((address.clone(), rest.clone())),
            Setup::Program { .. } => None,
        };
        let (before, after) = (rest_of(old)?, rest_of(new)?);
        let is_same = before == after || {
            let rest = after.1.map(|id| {
                let new = entered.iter().find(|value| value.id == id);
                new.map(|value| value.value.expose().to_owned())
            });
            let whole = match rest {
                None => check::whole_address(&after.0, None),
                Some(rest) => rest.and_then(|rest| check::whole_address(&after.0, Some(&rest))),
            };
            whole.is_some() && self.whole_address(old).ok().flatten() == whole
        };
        (is_same && !new.has_authorization()).then(|| places.clone())
    }

    /// The secrets of every server of every project, on or off, each with its name, for what may hold none of them. `None` while one can't be read; one that is gone for good has no text to look for.
    #[must_use]
    pub fn secrets(&self) -> Option<Vec<(String, Secret)>> {
        let mut inner = lock(&self.inner);
        self.refresh(&mut inner, false);
        inner.record.as_ref()?;
        self.see_those(&mut inner, |_, _, _| true).ok()?;
        let mut all = inner.seen.clone();
        // The tokens of a sign-in are kept apart, since each renewal brings new ones.
        for seen in lock(&self.seen).values() {
            let long = |secret: &&Secret| secret.expose().chars().count() >= parts::MIN_CHARS;
            let named = |secret: &Secret| (parts::name(Place::SignIn).to_owned(), secret.clone());
            all.extend(lock(seen).all().iter().filter(long).map(named));
        }
        Some(all)
    }

    /// Adds the secrets of these kept values of the accepted list to those seen in this run.
    fn see_those(
        &self,
        inner: &mut Inner,
        is_one: impl Fn(&Server, &KeptId, Place<'_>) -> bool,
    ) -> Result<(), NoValue> {
        let servers = inner.accepted_servers().to_vec();
        let mut outcome = Ok(());
        for server in &servers {
            for (value, place) in server.kept() {
                let id = kept_id(server, value);
                if !is_one(server, &id, place) {
                    continue;
                }
                match self.keys.read(&id, &server.purpose(place)) {
                    Ok(kept) if place == Place::SignIn => {
                        if let Some(kept) = Kept::read(&kept) {
                            self.saw_secrets(&server.id, kept.secrets());
                        }
                    }
                    Ok(kept) => inner.see(&kept, place, server.name_of(value, place)),
                    Err(NoValue::EnterAgain) => {}
                    Err(NoValue::Unavailable) => outcome = Err(NoValue::Unavailable),
                }
            }
        }
        outcome
    }

    /// One kept value; it goes to `hidden` too, with the parts of it that are secret alone.
    fn kept_value(
        &self,
        server: &Server,
        value: &str,
        place: Place<'_>,
        hidden: &mut Vec<Secret>,
    ) -> Result<Secret, NoValue> {
        let splits: &[char] = match place {
            Place::Rest => &['/', '?', '&', '=', '#'],
            Place::Argument => &['='],
            Place::Header(_) => &[' '],
            _ => &[],
        };
        let kept = self
            .keys
            .read(&kept_id(server, value), &server.purpose(place))?;
        let parts = kept.expose().split(splits);
        hidden.extend(parts.map(|part| Secret::new(part.to_owned())));
        hidden.push(kept.clone());
        Ok(kept)
    }

    fn ready(
        &self,
        server: &Server,
        hidden: &mut Vec<Secret>,
    ) -> Result<ReadySetup, ToolServerError> {
        let mut read = |value: &str, place: Place<'_>, field: &str| {
            self.kept_value(server, value, place, hidden)
                .map_err(|e| no_value(e, field))
        };
        match &server.setup {
            Setup::Service {
                address,
                rest,
                header,
                key,
                headers,
                ..
            } => {
                let rest = rest
                    .as_ref()
                    .map(|id| read(id, Place::Rest, "address"))
                    .transpose()?;
                let whole = check::whole_address(address, rest.as_ref().map(Secret::expose))
                    .ok_or_else(|| ToolServerError::EnterKeyAgain("address".to_owned()))?;
                let key = key
                    .as_ref()
                    .map(|id| read(id, Place::Key, "key"))
                    .transpose()?;
                let mut ready: Vec<(String, Secret)> = Vec::with_capacity(headers.len() + 1);
                if let Some(key) = key {
                    let value = check::header_value(header, key.expose());
                    ready.push((header.clone(), Secret::new(value)));
                }
                for (name, value) in headers {
                    let value = match value {
                        Arg::Text(text) => Secret::new(text.clone()),
                        Arg::Kept(id) => read(id, Place::Header(name), &format!("headers.{name}"))?,
                    };
                    ready.push((name.clone(), value));
                }
                Ok(ReadySetup::Service {
                    address: Secret::new(whole),
                    headers: ready,
                })
            }
            Setup::Program { command, args, env } => {
                let mut value = |arg: &Arg, place: Place<'_>, field: String| match arg {
                    Arg::Text(text) => Ok(Secret::new(text.clone())),
                    Arg::Kept(id) => read(id, place, &field),
                };
                Ok(ReadySetup::Program {
                    command: command.clone(),
                    args: args
                        .iter()
                        .enumerate()
                        .map(|(i, arg)| value(arg, Place::Argument, format!("args.{i}")))
                        .collect::<Result<_, _>>()?,
                    env: env
                        .iter()
                        .map(|(name, arg)| {
                            let value = value(arg, Place::Env(name), format!("env.{name}"))?;
                            Ok((name.clone(), value))
                        })
                        .collect::<Result<_, ToolServerError>>()?,
                })
            }
        }
    }

    /// Reads the file anew for a change, refused while it can't be read (L3).
    fn begin(&self, inner: &mut Inner) -> Result<ToolServersState, ToolServerError> {
        self.refresh(inner, true);
        match inner.state() {
            ToolServersState::Unreadable => Err(ToolServerError::Unreadable),
            state => Ok(state),
        }
    }

    /// The servers of a new text; one the file can't have because of a held change is `held` (R4).
    fn checked(text: &str, may_be_held: bool) -> Result<Vec<Server>, ToolServerError> {
        file::parse(text).map_err(|fault| match fault {
            _ if may_be_held => ToolServerError::Held,
            Fault::TooLarge => ToolServerError::Refused(Refused::new("file", Problem::TooLong)),
            _ => ToolServerError::Unreadable,
        })
    }

    /// New revisions for the servers that differ in anything but the switch (R5).
    fn revisions(inner: &Inner, after: &[Server]) -> BTreeMap<String, String> {
        let old = inner.record.as_ref().map(|r| &r.revisions);
        after
            .iter()
            .map(|server| {
                let kept = inner
                    .accepted_servers()
                    .iter()
                    .find(|s| s.id == server.id && s.hash() == server.hash())
                    .and_then(|s| old?.get(&s.id).cloned());
                (server.id.clone(), kept.unwrap_or_else(build::new_id))
            })
            .collect()
    }

    /// Makes a change in the five steps of R6; a refusal leaves everything as it was.
    fn commit(&self, inner: &mut Inner, change: Change) -> Result<(), ToolServerError> {
        let held = inner.state() == ToolServersState::ChangedOutside;
        let after = Self::checked(&change.accepted, false)?;
        let file = change
            .file
            .map(|text| Self::checked(&text, held).map(|servers| List { text, servers }))
            .transpose()?;
        // Once nothing but the wording differs, no change is left to hold.
        let accepted = file
            .as_ref()
            .or(inner.file_list())
            .filter(|l| l.servers == after)
            .map_or(change.accepted, |l| l.text.clone());
        let now = kept_ids(&after);
        // A value that this change drops stays secret.
        let _ = self.see_those(inner, |server, id, place| {
            // A sign-in goes with its address too, at the next read (K5).
            !now.contains(id) || (place == Place::SignIn && !after.contains(server))
        });
        let dropped = kept_ids(inner.accepted_servers())
            .difference(&now)
            .cloned()
            .collect();
        let revisions = Self::revisions(inner, &after);
        let added: Vec<KeptId> = change.values.iter().map(|(id, ..)| id.clone()).collect();
        inner.record().unfinished = Some(Unfinished {
            accepted: accepted.clone(),
            file: file.as_ref().map(|l| l.text.clone()),
            revisions: revisions.clone(),
            added,
            dropped,
        });
        if inner.record().bytes().is_none() {
            inner.record().unfinished = None;
            let refused = Refused::new("record", Problem::TooLong);
            return Err(ToolServerError::Refused(refused));
        }
        if let Err(e) = inner.record().write(&self.record_path) {
            inner.record().unfinished = None;
            return Err(ToolServerError::Store(e));
        }
        self.reached(Step::Recorded);
        for (id, value, purpose) in &change.values {
            if let Err(e) = self.keys.write(id, &value.value, purpose) {
                tracing::warn!(server = %id.server, error = %e, "a key of a tool server could not be stored");
                return Err(self.give_up(inner, ToolServerError::KeyNotStored));
            }
        }
        self.reached(Step::ValuesKept);
        if let Some(list) = file
            && let Err(e) = self.replace_file(inner, list)
        {
            return Err(self.give_up(inner, e));
        }
        self.reached(Step::ListWritten);
        let record = inner.record();
        let dropped = record.unfinished.take().map(|u| u.dropped);
        record.accepted = Some(accepted.clone());
        record.revisions = revisions;
        record.delete_later(dropped.unwrap_or_default());
        inner.accepted = Some(List {
            text: accepted,
            servers: after,
        });
        let is_done = self.write_record(inner);
        self.reached(Step::Done);
        // Without the record the next start does this change again, so its dropped values wait for that.
        if is_done {
            self.sweep(inner);
        }
        self.reached(Step::Dropped);
        self.told_anew(inner);
        Ok(())
    }

    /// Tells the status after a change in the app, whatever it is.
    fn told_anew(&self, inner: &mut Inner) {
        let status = self.status(inner);
        self.tell(&status);
        inner.last_sent = Some(status);
    }

    /// Drops a change that couldn't be made, with the values it wrote (R6, K5).
    fn give_up(&self, inner: &mut Inner, why: ToolServerError) -> ToolServerError {
        let record = inner.record();
        if let Some(unfinished) = record.unfinished.take() {
            record.delete_later(unfinished.added);
        }
        if self.write_record(inner) {
            self.sweep(inner);
        }
        self.refresh(inner, true);
        why
    }

    /// Keeps other programs from writing the list file until it is replaced, waiting briefly for one that does; `None` for no file.
    fn hold_file(&self) -> Result<Option<File>, ToolServerError> {
        let open = || {
            OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
                .open(&self.list_path)
        };
        match retry(Op::Open, open) {
            Ok(file) => Ok(Some(file)),
            Err(e) if e.is_not_found() => Ok(None),
            Err(e) => Err(ToolServerError::Store(e.into_store(&self.list_path))),
        }
    }

    /// Writes the list file, only over the bytes the new text was made from (R6 step 3).
    fn replace_file(&self, inner: &mut Inner, list: List) -> Result<(), ToolServerError> {
        let held_open = self.hold_file()?;
        let now = self.read_file();
        if now.hash.is_none() || now.hash != inner.snapshot.as_ref().and_then(|s| s.hash.clone()) {
            return Err(ToolServerError::Held);
        }
        write_file_whole(&self.list_path, list.text.as_bytes()).map_err(ToolServerError::Store)?;
        drop(held_open);
        inner.snapshot = Some(Snapshot {
            stamp: None,
            hash: Some(sha256_hex(list.text.as_bytes())),
            content: Content::List(list),
        });
        Ok(())
    }

    /// The values of a built server with what each is for, checked against the limit for one server (C4).
    fn values(
        &self,
        server: &Server,
        entered: Vec<NewValue>,
    ) -> Result<Vec<(KeptId, NewValue, String)>, ToolServerError> {
        if entered.is_empty() {
            return Ok(Vec::new());
        }
        let mut entered: BTreeMap<String, NewValue> =
            entered.into_iter().map(|v| (v.id.clone(), v)).collect();
        let mut chars = 0;
        let mut values = Vec::new();
        for (value, place) in server.kept() {
            if place == Place::SignIn {
                continue;
            }
            let id = kept_id(server, value);
            if let Some(new) = entered.remove(value) {
                chars += new.value.expose().chars().count();
                values.push((id, new, server.purpose(place)));
            } else {
                chars += match self.keys.length(&id) {
                    Ok(chars) => chars,
                    Err(NoValue::EnterAgain) => 0,
                    Err(NoValue::Unavailable) => return Err(ToolServerError::KeyUnavailable),
                };
            }
        }
        if chars > check::MAX_VALUES_CHARS {
            let refused = Refused::new("values", Problem::TooLong);
            return Err(ToolServerError::Refused(refused));
        }
        Ok(values)
    }

    fn check_name(inner: &Inner, server: &Server) -> Result<(), ToolServerError> {
        if inner
            .accepted_servers()
            .iter()
            .any(|s| s.clashes_with(server))
        {
            let refused = Refused::new("name", Problem::NameTaken);
            return Err(ToolServerError::Refused(refused));
        }
        Ok(())
    }

    /// The text of the file a change starts from; the accepted one where there is no difference.
    fn file_text(inner: &Inner) -> Option<&str> {
        match inner.state() {
            ToolServersState::Ok => Some(inner.accepted_text()),
            _ => inner.file_list().map(|l| l.text.as_str()),
        }
    }

    /// `toolServers.add`: a new server in `project`, on; gives its id.
    /// # Errors
    /// [`ToolServerError::Refused`], [`ToolServerError::Unreadable`], [`ToolServerError::Held`], [`ToolServerError::KeyNotStored`] or a file's error; then nothing changed.
    pub fn add(
        &self,
        project: &ProjectId,
        sent: &NewToolServer,
    ) -> Result<String, ToolServerError> {
        let mut inner = lock(&self.inner);
        let inner = &mut *inner;
        let state = self.begin(inner)?;
        if state != ToolServersState::Ok && inner.file_list().is_none() {
            return Err(ToolServerError::Held);
        }
        let origin = Origin {
            id: build::new_id(),
            project: project.as_str().to_owned(),
            created_at: rfc3339_utc(SystemTime::now()),
            on: true,
            old: None,
        };
        let (server, entered) = build::server(sent, origin)?;
        Self::check_name(inner, &server)?;
        if inner.accepted_servers().len() >= MAX_SERVERS {
            let refused = Refused::new("servers", Problem::TooMany);
            return Err(ToolServerError::Refused(refused));
        }
        let text = Self::file_text(inner).ok_or(ToolServerError::Held)?;
        let change = Change {
            accepted: file::with_added(inner.accepted_text(), &server)
                .ok_or(ToolServerError::Unreadable)?,
            file: Some(file::with_added(text, &server).ok_or(ToolServerError::Unreadable)?),
            values: self.values(&server, entered)?,
        };
        self.commit(inner, change)?;
        tracing::info!(server = %server.id, change = "add", "the tool servers changed");
        Ok(server.id)
    }

    /// `toolServers.edit`: the server's settings replaced, its switch kept.
    /// # Errors
    /// [`ToolServerError::UnknownServer`], [`ToolServerError::OutOfDate`], [`ToolServerError::EnterKeyAgain`], or as for [`ToolServerBook::add`]; then nothing changed.
    pub fn edit(
        &self,
        server_id: &str,
        base: &str,
        sent: &NewToolServer,
    ) -> Result<(), ToolServerError> {
        let mut inner = lock(&self.inner);
        let inner = &mut *inner;
        self.begin(inner)?;
        let old = Self::find(inner, server_id)?;
        if old.hash() != base {
            return Err(ToolServerError::OutOfDate);
        }
        if !inner.is_untouched(&old) {
            return Err(ToolServerError::Held);
        }
        let origin = Origin {
            id: old.id.clone(),
            project: old.project.clone(),
            created_at: old.created_at.clone(),
            on: old.on,
            old: Some(&old),
        };
        let (server, entered) = build::server(sent, origin)?;
        let sign_in = self.kept_by_edit(&old, &server, &entered);
        let server = server.with_sign_in(sign_in);
        if server == old {
            return Ok(());
        }
        Self::check_name(inner, &server)?;
        let replaced = |text: &str| {
            file::with_replaced(text, &server, &old).ok_or(ToolServerError::UnknownServer)
        };
        let text = Self::file_text(inner).ok_or(ToolServerError::Held)?;
        let change = Change {
            accepted: replaced(inner.accepted_text())?,
            file: Some(replaced(text)?),
            values: self.values(&server, entered)?,
        };
        self.commit(inner, change)?;
        tracing::info!(
            server = server_id,
            change = "edit",
            "the tool servers changed"
        );
        Ok(())
    }

    fn find(inner: &Inner, server_id: &str) -> Result<Server, ToolServerError> {
        inner
            .accepted
            .as_ref()
            .and_then(|a| a.find(server_id))
            .cloned()
            .ok_or(ToolServerError::UnknownServer)
    }

    /// Changes one entry in the accepted list, and in the file where it has that entry (R4).
    fn change_entry(
        &self,
        inner: &mut Inner,
        server_id: &str,
        edit: impl Fn(&str) -> Option<String>,
    ) -> Result<(), ToolServerError> {
        let accepted = edit(inner.accepted_text()).ok_or(ToolServerError::UnknownServer)?;
        let file = Self::file_text(inner)
            .filter(|_| {
                inner.state() == ToolServersState::Ok
                    || inner
                        .file_list()
                        .is_some_and(|l| l.find(server_id).is_some())
            })
            .and_then(edit);
        let change = Change {
            accepted,
            file,
            values: Vec::new(),
        };
        self.commit(inner, change)
    }

    /// `toolServers.setOn`: the switch; off works at once, also while a change is held (R4).
    /// # Errors
    /// [`ToolServerError::UnknownServer`], [`ToolServerError::Unreadable`], [`ToolServerError::Held`] when turned on, or a file's error.
    pub fn set_on(&self, server_id: &str, on: bool) -> Result<(), ToolServerError> {
        let mut inner = lock(&self.inner);
        Self::again_if_held(|| self.switch(&mut inner, server_id, on))?;
        tracing::info!(
            server = server_id,
            on,
            change = "switch",
            "the tool servers changed"
        );
        Ok(())
    }

    fn switch(&self, inner: &mut Inner, server_id: &str, on: bool) -> Result<(), ToolServerError> {
        self.begin(inner)?;
        let server = Self::find(inner, server_id)?;
        if on && !inner.is_untouched(&server) {
            return Err(ToolServerError::Held);
        }
        let in_file = inner.file_list().and_then(|l| l.find(server_id));
        if server.on == on && in_file.is_none_or(|s| s.on == on) {
            return Ok(());
        }
        self.change_entry(inner, server_id, |text| {
            file::with_switch(text, server_id, on)
        })
    }

    /// Runs off or remove again when the file changed under it (R4).
    fn again_if_held(
        mut change: impl FnMut() -> Result<(), ToolServerError>,
    ) -> Result<(), ToolServerError> {
        for _ in 1..TRIES {
            match change() {
                Err(ToolServerError::Held) => {}
                other => return other,
            }
        }
        change()
    }

    /// `toolServers.remove`: the server and its kept values, also while a change is held (R4).
    /// # Errors
    /// [`ToolServerError::UnknownServer`], [`ToolServerError::Unreadable`] or a file's error.
    pub fn remove(&self, server_id: &str) -> Result<(), ToolServerError> {
        let mut inner = lock(&self.inner);
        Self::again_if_held(|| {
            self.begin(&mut inner)?;
            Self::find(&inner, server_id)?;
            self.change_entry(&mut inner, server_id, |text| file::without(text, server_id))
        })?;
        tracing::info!(
            server = server_id,
            change = "remove",
            "the tool servers changed"
        );
        Ok(())
    }

    fn is_hash(inner: &Inner, hash: &str) -> bool {
        inner.snapshot.as_ref().and_then(|s| s.hash.as_deref()) == Some(hash)
    }

    /// `toolServers.acceptChange`: the file as shown becomes the accepted list (R3).
    /// # Errors
    /// [`ToolServerError::Unreadable`], [`ToolServerError::HashMismatch`] or a file's error.
    pub fn accept_change(&self, hash: &str) -> Result<(), ToolServerError> {
        let mut inner = lock(&self.inner);
        let inner = &mut *inner;
        let state = self.begin(inner)?;
        if !Self::is_hash(inner, hash) {
            return Err(ToolServerError::HashMismatch);
        }
        if state == ToolServersState::Ok {
            return Ok(());
        }
        let accepted = inner
            .file_list()
            .map_or_else(|| EMPTY_LIST.to_owned(), |l| l.text.clone());
        let change = Change {
            accepted,
            file: None,
            values: Vec::new(),
        };
        self.commit(inner, change)?;
        tracing::info!(change = "accept", "the tool servers changed");
        Ok(())
    }

    /// `toolServers.putBack`: the accepted list written over the file as shown, a file that can't be used included (R7).
    /// # Errors
    /// [`ToolServerError::HashMismatch`], [`ToolServerError::NotOffered`] or a file's error.
    pub fn put_back(&self, hash: &str) -> Result<(), ToolServerError> {
        let mut inner = lock(&self.inner);
        let inner = &mut *inner;
        self.refresh(inner, true);
        if !Self::is_hash(inner, hash) {
            return Err(ToolServerError::HashMismatch);
        }
        if inner.state() == ToolServersState::Ok {
            return Ok(());
        }
        let list = inner.accepted.clone().ok_or(ToolServerError::NotOffered)?;
        self.replace_file(inner, list).map_err(|e| match e {
            ToolServerError::Held => ToolServerError::HashMismatch,
            other => other,
        })?;
        inner.swept = false;
        self.refresh(inner, true);
        tracing::info!(change = "putBack", "the tool servers changed");
        Ok(())
    }
}
