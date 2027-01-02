//! Which connection belongs to which chat and task (V2.6 MCP2 part 8): opened at the first use, checked against the list before every use, ended with the chat, the task, the entry, or after a while without use.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, SystemTime};

use futures_util::FutureExt as _;
use futures_util::future::{BoxFuture, Shared};
use serde_json::{Map, Value};
use svapna_protocol::{
    Secret, ToolServerConnection, ToolServerFailure, ToolServerSignIn, ToolServerView,
};
use svapna_store::{ProjectId, rfc3339_utc};
use tokio::sync::{Mutex as AsyncMutex, watch};
use tokio::time::Instant;

use crate::book::{ReadyServer, ReadySetup, ToolServerBook};
use crate::fault::{CallFailure, Fault};
use crate::hides::Hides;
use crate::link::{Link, ToolResult, Why};
use crate::lists::{ListOf, SavedList, SavedLists};
use crate::program::{Admitted, Command, ProgramPlace, StartFiles};
use crate::service::ServiceClient;
use crate::signin::{Around, SignIns, Tell};
use crate::tools::ToolList;

/// The largest message taken from a server (part 6).
pub(crate) const MAX_MESSAGE_BYTES: usize = 8 * 1024 * 1024;

/// One reading of a service's list, and what came of it.
type Reading = Shared<BoxFuture<'static, Result<(), Fault>>>;

/// Told of a server whose saved list or failure is new.
pub type ListListener = Arc<dyn Fn(&str) + Send + Sync>;

/// How long things may take (part 6); tests use shorter ones.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// A program's start while svapna has no list of its tools.
    pub first_start: Duration,
    /// Any other start or connection, the list included.
    pub start: Duration,
    /// One call.
    pub call: Duration,
    /// How long a program runs after its last use.
    pub idle: Duration,
    /// Finding out where to sign in, all of it (V2.6 MCP6 S2).
    pub find: Duration,
    /// One answer of a sign-in server (V2.6 MCP6 A4).
    pub answer: Duration,
    /// How long svapna waits for the browser (V2.6 MCP6 S7).
    pub sign_in: Duration,
    /// One connection of the browser (V2.6 MCP6 S8).
    pub browser: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            first_start: Duration::from_mins(3),
            start: Duration::from_secs(30),
            call: Duration::from_mins(5),
            idle: Duration::from_mins(10),
            find: Duration::from_secs(30),
            answer: Duration::from_secs(30),
            sign_in: Duration::from_mins(10),
            browser: Duration::from_secs(5),
        }
    }
}

/// Who uses a server.
#[derive(Debug, Clone, Copy)]
pub struct Who<'a> {
    /// The chat's project.
    pub project: &'a ProjectId,
    /// The chat.
    pub chat: &'a str,
    /// The running task: a service's list is read once in each.
    pub task: &'a str,
    /// Where programs run; `None` when the chat has no copy of its own.
    pub place: Option<&'a ProgramPlace>,
    /// Values to blank out of what a server sends, besides its own.
    pub hidden: &'a [Secret],
}

/// A tool as a card showed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The [`Found::fingerprint`] of its server's entry.
    pub fingerprint: String,
    /// The tool's name.
    pub tool: String,
    /// The [`crate::Tool::version`] of the tool.
    pub version: String,
}

/// A connection that is ready for one call of a tool that is still the one shown.
pub struct Prepared {
    open: Arc<Open>,
    _using: Using,
    tool: String,
    limit: Duration,
}

impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prepared")
            .field("tool", &self.tool)
            .finish_non_exhaustive()
    }
}

impl Prepared {
    /// Sends the call once, on this connection; it never opens another (C1).
    /// # Errors
    /// What went wrong, and whether the call may have run.
    pub async fn send(self, input: Map<String, Value>) -> Result<ToolResult, CallFailure> {
        let result = self.open.link.call(&self.tool, input, self.limit).await;
        let broke_a_limit = result
            .as_ref()
            .is_err_and(|e| matches!(e.fault, Fault::TooLarge { .. }));
        if broke_a_limit {
            self.open.link.end(Why::Unused, false).await;
        }
        result
    }
}

/// A server's tools, as svapna knows them now.
#[derive(Debug, Clone)]
pub struct Found {
    /// The server's id.
    pub server_id: String,
    /// The name the user typed.
    pub server: String,
    /// The entry they belong to; a call gives it back.
    pub fingerprint: String,
    /// The tools.
    pub list: Arc<ToolList>,
}

/// [`Who`] for a task of its own, which goes on when the caller doesn't wait for it.
struct OwnedWho {
    project: ProjectId,
    chat: String,
    task: String,
    place: Option<ProgramPlace>,
    hidden: Vec<Secret>,
}

impl OwnedWho {
    fn of(who: &Who<'_>) -> Self {
        Self {
            project: who.project.clone(),
            chat: who.chat.to_owned(),
            task: who.task.to_owned(),
            place: who.place.cloned(),
            hidden: who.hidden.to_vec(),
        }
    }

    fn who(&self) -> Who<'_> {
        Who {
            project: &self.project,
            chat: &self.chat,
            task: &self.task,
            place: self.place.as_ref(),
            hidden: &self.hidden,
        }
    }
}

type Key = (String, String);

/// Turns true when nothing of an ended slot is left.
type Gone = watch::Receiver<bool>;

fn list_of(entry: &ReadyServer, project: &ProjectId) -> ListOf {
    let is_program = matches!(entry.setup, ReadySetup::Program { .. });
    ListOf {
        server_id: entry.server_id.clone(),
        fingerprint: entry.fingerprint.clone(),
        project: is_program.then(|| project.clone()),
    }
}

/// The place of one server in one chat, whether a connection is open or not.
#[derive(Debug)]
struct Slot {
    open: AsyncMutex<Option<Arc<Open>>>,
    /// The project and the entry of the last use, one that is still opening too.
    entry: Mutex<Option<(ProjectId, String)>>,
    ended: watch::Sender<Option<Why>>,
    /// Whether nothing of it is left after it ended.
    gone: watch::Sender<bool>,
    /// The one before it, which may still be ending in the same folder (P7).
    before: Option<Gone>,
}

impl Slot {
    async fn before_is_gone(&self) {
        if let Some(mut before) = self.before.clone() {
            let _ = before.wait_for(|gone| *gone).await;
        }
    }

    /// Waits until the slot is ended, and gives what a use of it then gets.
    async fn is_ended(&self) -> Fault {
        let mut ended = self.ended.subscribe();
        let why = ended.wait_for(Option::is_some).await;
        why.ok()
            .and_then(|why| *why)
            .map_or(Fault::Stopped, Why::fault)
    }

    /// `work`, given up when the slot is ended.
    async fn unless_ended<T>(&self, work: impl Future<Output = T>) -> Result<T, Fault> {
        tokio::select! {
            biased;
            fault = self.is_ended() => Err(fault),
            done = work => Ok(done),
        }
    }
}

#[derive(Debug)]
struct Open {
    link: Link,
    fingerprint: String,
    /// The task a service was opened for; `None` for a program.
    task: Option<String>,
    /// Whether its readings are saved for the whole project.
    saves: bool,
    running: AtomicUsize,
    last_use: Mutex<Instant>,
}

/// Counts a use of a program, so it doesn't end during one.
struct Using(Arc<Open>);

impl Using {
    fn new(open: &Arc<Open>) -> Self {
        open.running.fetch_add(1, Ordering::SeqCst);
        Self(Arc::clone(open))
    }
}

impl Drop for Using {
    fn drop(&mut self) {
        *lock(&self.0.last_use) = Instant::now();
        self.0.running.fetch_sub(1, Ordering::SeqCst);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every open connection to a tool server.
pub struct ToolConnections {
    book: Arc<ToolServerBook>,
    lists: SavedLists,
    pub(crate) limits: Limits,
    pub(crate) sign_ins: SignIns,
    slots: Mutex<HashMap<Key, Arc<Slot>>>,
    /// Slots that are ending.
    ending: Mutex<HashMap<Key, Gone>>,
    /// The entries whose list is being read for the first time.
    first_readings: Mutex<HashSet<String>>,
    /// The readings for a page that are going on, by server and entry.
    readings: Mutex<HashMap<(String, String), Reading>>,
    listener: Mutex<Option<ListListener>>,
}

impl std::fmt::Debug for ToolConnections {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolConnections").finish_non_exhaustive()
    }
}

/// What a server's page should say of this failure; `None` for one that isn't the server's.
fn to_save(fault: &Fault, server: &str) -> Option<ToolServerFailure> {
    let ours = matches!(
        fault,
        Fault::Stopped
            | Fault::NotAllowed
            | Fault::NeedsOwnCopy
            | Fault::OffOrGone
            | Fault::ChangedWhileWaiting
            | Fault::ListUnreadable
            | Fault::KeyUnavailable
    );
    (!ours).then(|| ToolServerFailure {
        kind: fault.kind(),
        text: fault.sentence(server),
        server_text: fault.server_text().map(str::to_owned),
    })
}

impl ToolConnections {
    /// The connections to the servers of `book`; their lists are saved in `home`.
    #[must_use]
    pub fn new(home: &Path, book: Arc<ToolServerBook>, limits: Limits) -> Arc<Self> {
        Self::with(home, book, limits, Around::default())
    }

    /// The same, with what a sign-in takes from the PC given.
    #[must_use]
    pub fn with(
        home: &Path,
        book: Arc<ToolServerBook>,
        limits: Limits,
        around: Around,
    ) -> Arc<Self> {
        Arc::new(Self {
            sign_ins: SignIns::new(Arc::clone(&book), around, limits.answer),
            book,
            lists: SavedLists::new(home),
            limits,
            slots: Mutex::default(),
            ending: Mutex::default(),
            first_readings: Mutex::default(),
            readings: Mutex::default(),
            listener: Mutex::default(),
        })
    }

    /// Sets who is told that a server's saved list is new.
    pub fn set_listener(&self, listener: ListListener) {
        *lock(&self.listener) = Some(listener);
    }

    pub(crate) fn book(&self) -> Arc<ToolServerBook> {
        Arc::clone(&self.book)
    }

    /// Tells that something of this server is new.
    pub(crate) fn tell(&self, server_id: &str) {
        let listener = lock(&self.listener).clone();
        if let Some(listener) = listener {
            listener(server_id);
        }
    }

    /// How a server's sign-in stands, for its page; it may read the key store, and it blocks (V2.6 MCP6 part 7).
    #[must_use]
    pub fn sign_in_view(
        &self,
        project: &ProjectId,
        server: &ToolServerView,
    ) -> Option<ToolServerSignIn> {
        let connection = self.connection(project, &server.server_id);
        let last = connection.and_then(|connection| Some(connection.failure?.kind));
        let entry = self.book.sign_in_of(&server.server_id)?;
        Some(match entry {
            Ok(entry) => self.sign_ins.view(&entry, &server.name, last)?,
            Err(_) => SignIns::unavailable(),
        })
    }

    /// Hears what a connection to this entry learns of its sign-in.
    fn hearing(self: &Arc<Self>, entry: &ReadyServer) -> Tell {
        let (me, id) = (Arc::downgrade(self), entry.server_id.clone());
        let fingerprint = entry.fingerprint.clone();
        Arc::new(move |news| {
            if let Some(me) = me.upgrade()
                && me.sign_ins.hear(&id, &fingerprint, news)
            {
                me.tell(&id);
            }
        })
    }

    /// What was saved of a server as it is now, and whether it is a program.
    fn saved(&self, project: &ProjectId, server_id: &str) -> Option<(Option<SavedList>, bool)> {
        let (fingerprint, is_program) = self.book.entry(project, server_id)?;
        let of = ListOf {
            server_id: server_id.to_owned(),
            fingerprint,
            project: is_program.then(|| project.clone()),
        };
        Some((self.lists.read(&of), is_program))
    }

    /// What a server's page shows of its last reading.
    #[must_use]
    pub fn connection(&self, project: &ProjectId, server_id: &str) -> Option<ToolServerConnection> {
        Some(self.saved(project, server_id)?.0?.connection())
    }

    /// The last list that was read of a server, also while it is off; it starts nothing and asks no server.
    #[must_use]
    pub fn saved_tools(&self, project: &ProjectId, server_id: &str) -> Option<ToolList> {
        self.saved(project, server_id)?.0?.list
    }

    async fn entry(
        self: &Arc<Self>,
        project: &ProjectId,
        server_id: &str,
    ) -> Result<ReadyServer, Fault> {
        let (me, project, id) = (Arc::clone(self), project.clone(), server_id.to_owned());
        let opened = tokio::task::spawn_blocking(move || {
            let entry = me.book.open(&project, &id).map_err(Fault::from)?;
            if let Some(sign_in) = me.sign_ins.of(&entry) {
                sign_in.load()?;
            }
            Ok(entry)
        });
        opened.await.unwrap_or(Err(Fault::ListUnreadable))
    }

    /// The tools of a server for a lookup: a program that isn't running answers from its saved list, and starts only when there is none.
    /// # Errors
    /// Why the list can't be read.
    pub async fn tools(self: &Arc<Self>, who: &Who<'_>, server_id: &str) -> Result<Found, Fault> {
        let entry = self.entry(who.project, server_id).await?;
        if matches!(entry.setup, ReadySetup::Program { .. })
            && who.place.is_some()
            && !self.is_running(who.chat, server_id)
            && let Some(list) = self
                .lists
                .read(&list_of(&entry, who.project))
                .and_then(|saved| saved.list)
        {
            return Ok(Found {
                server_id: entry.server_id,
                server: entry.name,
                fingerprint: entry.fingerprint,
                list: Arc::new(list),
            });
        }
        self.ready_for(who, entry).await
    }

    /// The tools of a server as they are now, for the card of a call: the program is started and asked first.
    /// # Errors
    /// Why it can't be used.
    pub async fn ready(self: &Arc<Self>, who: &Who<'_>, server_id: &str) -> Result<Found, Fault> {
        let entry = self.entry(who.project, server_id).await?;
        self.ready_for(who, entry).await
    }

    async fn ready_for(
        self: &Arc<Self>,
        who: &Who<'_>,
        entry: ReadyServer,
    ) -> Result<Found, Fault> {
        let server_id = entry.server_id.clone();
        let (server, fingerprint) = (entry.name.clone(), entry.fingerprint.clone());
        let open = self.open(who, entry).await?;
        Ok(Found {
            server_id,
            server,
            fingerprint,
            list: open.link.tools(),
        })
    }

    /// Opens what a call needs, and makes sure that the tool is still the one the user was shown (C1).
    /// # Errors
    /// Why the call can't be sent; nothing was.
    pub async fn prepare(
        self: &Arc<Self>,
        who: &Who<'_>,
        server_id: &str,
        shown: &Shown,
    ) -> Result<Prepared, Fault> {
        let entry = self.entry(who.project, server_id).await?;
        if entry.fingerprint != shown.fingerprint {
            return Err(Fault::ChangedWhileWaiting);
        }
        let open = self.open(who, entry).await?;
        let using = Using::new(&open);
        let list = open.link.tools();
        let tool = list.find(&shown.tool).ok_or_else(|| Fault::UnknownTool {
            tool: shown.tool.clone(),
        })?;
        if tool.version != shown.version {
            return Err(Fault::ChangedWhileWaiting);
        }
        Ok(Prepared {
            open,
            _using: using,
            tool: shown.tool.clone(),
            limit: self.limits.call,
        })
    }

    /// Reads a service's list now, for its page (part 9).
    /// # Errors
    /// Why it can't be read, or [`Fault::NeedsOwnCopy`] for a program, which only a chat starts.
    pub async fn refresh(
        self: &Arc<Self>,
        project: &ProjectId,
        server_id: &str,
    ) -> Result<(), Fault> {
        let mut last = String::new();
        loop {
            let (read_for, read) = self.refresh_once(project, server_id).await?;
            let (me, at, id) = (Arc::clone(self), project.clone(), server_id.to_owned());
            let now = tokio::task::spawn_blocking(move || me.book.fingerprint(&at, &id));
            let Some((now, _)) = now.await.ok().flatten() else {
                return self.entry(project, server_id).await.and(read);
            };
            // An entry that was changed meanwhile is read as it is now, also when the old one still answered (S8).
            if now == read_for && (read != Err(Fault::OffOrGone) || read_for == last) {
                return read;
            }
            last = read_for;
        }
    }

    /// One reading, with the fingerprint of the entry it was for.
    async fn refresh_once(
        self: &Arc<Self>,
        project: &ProjectId,
        server_id: &str,
    ) -> Result<(String, Result<(), Fault>), Fault> {
        let entry = match self.entry(project, server_id).await {
            Ok(entry) => entry,
            Err(fault) => {
                self.save_unusable(project, server_id, &fault).await;
                return Err(fault);
            }
        };
        if matches!(entry.setup, ReadySetup::Program { .. }) {
            return Err(Fault::NeedsOwnCopy);
        }
        // After Save both the window and the daemon ask, so whoever comes second waits for the same reading.
        let key = (entry.server_id.clone(), entry.fingerprint.clone());
        let (me, at, of) = (Arc::clone(self), project.clone(), key.clone());
        let reading = {
            let mut readings = lock(&self.readings);
            let begin = || {
                // In a task of its own, so that it goes on when the window that asked is gone.
                let task = tokio::spawn(async move {
                    let read = me.read_for_page(&at, entry).await;
                    lock(&me.readings).remove(&of);
                    read
                });
                let read = async move { task.await.unwrap_or(Err(Fault::Stopped)) };
                read.boxed().shared()
            };
            let going = readings.get(&key).filter(|one| one.peek().is_none());
            let reading = going.cloned().unwrap_or_else(begin);
            readings.insert(key.clone(), reading.clone());
            reading
        };
        Ok((key.1, reading.await))
    }

    async fn read_for_page(
        self: &Arc<Self>,
        project: &ProjectId,
        entry: ReadyServer,
    ) -> Result<(), Fault> {
        let (book, at) = (Arc::clone(&self.book), project.clone());
        let hidden = tokio::task::spawn_blocking(move || book.values_to_hide(&at)).await;
        let Ok(hidden) = hidden else {
            return Err(Fault::Stopped);
        };
        // A slot of its own, so that a change of the entry ends the reading too.
        let page = uuid::Uuid::now_v7().to_string();
        let who = Who {
            project,
            chat: &page,
            task: &page,
            place: None,
            hidden: &hidden,
        };
        let opened = self.open(&who, entry).await;
        self.end_where(Why::Unused, |(of, _), _| *of == page).await;
        opened.map(drop)
    }

    /// Saves why an entry can't be used as it is, such as a value that has to be entered again.
    async fn save_unusable(self: &Arc<Self>, project: &ProjectId, server_id: &str, fault: &Fault) {
        if !matches!(fault, Fault::EnterKeyAgain { .. }) {
            return;
        }
        let (me, at, id) = (Arc::clone(self), project.clone(), server_id.to_owned());
        let found = tokio::task::spawn_blocking(move || {
            let (fingerprint, is_program) = me.book.fingerprint(&at, &id)?;
            let servers = me.book.servers(&at);
            let (_, name) = servers.into_iter().find(|(server, _)| *server == id)?;
            let of = ListOf {
                server_id: id,
                fingerprint,
                project: is_program.then(|| at.clone()),
            };
            Some((of, name))
        });
        if let Ok(Some((of, name))) = found.await {
            self.save(of, &name, project, Err(fault)).await;
        }
    }

    fn is_running(&self, chat: &str, server_id: &str) -> bool {
        let slot = lock(&self.slots)
            .get(&(chat.to_owned(), server_id.to_owned()))
            .cloned();
        slot.is_some_and(|slot| match slot.open.try_lock() {
            Ok(open) => open.as_ref().is_some_and(|open| open.link.is_open()),
            // It is being opened now.
            Err(_) => true,
        })
    }

    /// The chat's connection to a server, opened or opened anew when there is no good one.
    async fn open(self: &Arc<Self>, who: &Who<'_>, entry: ReadyServer) -> Result<Arc<Open>, Fault> {
        let is_program = matches!(entry.setup, ReadySetup::Program { .. });
        if is_program && who.place.is_none() {
            return Err(Fault::NeedsOwnCopy);
        }
        let key = (who.chat.to_owned(), entry.server_id.clone());
        let slot = Arc::clone(lock(&self.slots).entry(key).or_insert_with_key(|key| {
            let before = lock(&self.ending).get(key).cloned();
            Arc::new(Slot {
                open: AsyncMutex::default(),
                entry: Mutex::default(),
                ended: watch::Sender::new(None),
                gone: watch::Sender::new(false),
                before,
            })
        }));
        *lock(&slot.entry) = Some((who.project.clone(), entry.fingerprint.clone()));
        // In a task of its own: a start that nobody waits for any more is still ended in order.
        let (me, who) = (Arc::clone(self), OwnedWho::of(who));
        let opening =
            tokio::spawn(async move { me.open_in(&slot, &who.who(), &entry, is_program).await });
        opening.await.unwrap_or(Err(Fault::Stopped))
    }

    async fn open_in(
        self: &Arc<Self>,
        slot: &Slot,
        who: &Who<'_>,
        entry: &ReadyServer,
        is_program: bool,
    ) -> Result<Arc<Open>, Fault> {
        slot.unless_ended(slot.before_is_gone()).await?;
        let mut held = slot.open.lock().await;
        let why = *slot.ended.borrow();
        if let Some(why) = why {
            return Err(why.fault());
        }
        let task = (!is_program).then(|| who.task.to_owned());
        if let Some(open) = held.take() {
            let good =
                open.link.is_open() && open.fingerprint == entry.fingerprint && open.task == task;
            if good {
                *held = Some(Arc::clone(&open));
                let _using = Using::new(&open);
                let read = if open.link.list_is_old() {
                    slot.unless_ended(self.read_again(entry, who.project, &open))
                        .await?
                } else {
                    Ok(())
                };
                // Reading a list on a new connection repeats no call, so this use goes on there (S6).
                if !open.link.is_forgotten() {
                    return read.map(|()| open);
                }
                *held = None;
            }
            let why = if open.fingerprint == entry.fingerprint {
                Why::Unused
            } else {
                Why::OffOrGone
            };
            open.link.end(why, true).await;
        }
        let (link, saves) = self
            .connect(slot, entry, who.project, who.place, who.hidden)
            .await?;
        let open = Arc::new(Open {
            link,
            fingerprint: entry.fingerprint.clone(),
            task,
            saves,
            running: AtomicUsize::new(0),
            last_use: Mutex::new(Instant::now()),
        });
        if is_program {
            tokio::spawn(end_when_idle(Arc::downgrade(&open), self.limits.idle));
        }
        *held = Some(Arc::clone(&open));
        Ok(open)
    }

    async fn read_again(
        self: &Arc<Self>,
        entry: &ReadyServer,
        project: &ProjectId,
        open: &Open,
    ) -> Result<(), Fault> {
        let limit = self.limits.start;
        let before = open.link.tools();
        let read = tokio::time::timeout(limit, open.link.read_list())
            .await
            .unwrap_or(Err(Fault::StartTimedOut {
                seconds: limit.as_secs(),
                may_download: false,
            }));
        let is_same = read.as_ref().is_ok_and(|list| *list == before);
        if open.saves && !is_same && !open.link.is_forgotten() {
            let read = read.as_ref().map(|list| (**list).clone());
            self.save(list_of(entry, project), &entry.name, project, read)
                .await;
        }
        read.map(drop)
    }

    /// Opens a connection within its time and saves what came of it.
    async fn connect(
        self: &Arc<Self>,
        slot: &Slot,
        entry: &ReadyServer,
        project: &ProjectId,
        place: Option<&ProgramPlace>,
        hidden: &[Secret],
    ) -> Result<(Link, bool), Fault> {
        let hides = Hides::new(entry.hidden.iter().chain(hidden).cloned());
        let hides = hides.and_seen(self.book.seen(&entry.server_id));
        // Places that hold nothing whole count as no sign-in.
        let sign_in = self.sign_ins.in_use(entry)?;
        let sign_in = sign_in.filter(|one| one.kept().is_some());
        let renewing = sign_in.clone();
        let known = self
            .lists
            .read(&list_of(entry, project))
            .is_some_and(|saved| saved.list.is_some());
        let is_program = matches!(entry.setup, ReadySetup::Program { .. });
        let may_download = is_program && !known;
        let limit = if may_download {
            self.limits.first_start
        } else {
            self.limits.start
        };
        let changed = Arc::new(AtomicBool::new(false));
        let place = place.map(|place| noting_a_change(place, Arc::clone(&changed)));
        let given_up = async {
            tokio::select! {
                biased;
                fault = slot.is_ended() => fault,
                () = tokio::time::sleep(limit) => {
                    if renewing.is_some_and(|sign_in| sign_in.is_renewing()) {
                        Fault::SignInNotReached
                    } else {
                        Fault::StartTimedOut {
                            seconds: limit.as_secs(),
                            may_download,
                        }
                    }
                }
            }
        };
        let link = match (&entry.setup, &place) {
            (ReadySetup::Service { address, headers }, _) => {
                let tell = self.hearing(entry);
                match ServiceClient::new(address, headers, sign_in, tell) {
                    Ok(client) => tokio::select! {
                        biased;
                        fault = given_up => Err(fault),
                        link = Link::service(client, address, headers, hides) => link,
                    },
                    Err(fault) => Err(fault),
                }
            }
            (ReadySetup::Program { command, args, env }, Some(place)) => {
                let command = Command {
                    name: command.clone(),
                    args: args.clone(),
                    env: env.clone(),
                };
                // The user's answer at the gate takes nothing of the start's time.
                let admitted = slot.unless_ended(Admitted::new(command, place)).await;
                match admitted.and_then(|admitted| admitted) {
                    Ok(admitted) => Link::program(admitted, hides, given_up).await,
                    Err(fault) => Err(fault),
                }
            }
            (ReadySetup::Program { .. }, None) => Err(Fault::NeedsOwnCopy),
        };
        // The project's list isn't for what one chat changed in its own copy.
        let saves = !changed.load(Ordering::Relaxed);
        if saves {
            let read = link.as_ref().map(|link| (*link.tools()).clone());
            self.save(list_of(entry, project), &entry.name, project, read)
                .await;
        }
        link.map(|link| (link, saves))
    }

    /// Saves what a connection without the sign-in found (V2.6 MCP6 S2).
    pub(crate) async fn save_reading(
        self: &Arc<Self>,
        entry: &ReadyServer,
        project: &ProjectId,
        outcome: Result<ToolList, &Fault>,
    ) {
        self.save(list_of(entry, project), &entry.name, project, outcome)
            .await;
    }

    /// Saves a reading, unless the entry was changed or removed meanwhile (L4).
    async fn save(
        self: &Arc<Self>,
        of: ListOf,
        name: &str,
        project: &ProjectId,
        outcome: Result<ToolList, &Fault>,
    ) {
        let outcome = match outcome {
            Ok(list) => Ok(list),
            Err(fault) => match to_save(fault, name) {
                Some(failure) => Err(failure),
                None => return,
            },
        };
        let (me, project) = (Arc::clone(self), project.clone());
        let server_id = of.server_id.clone();
        let saved = tokio::task::spawn_blocking(move || {
            let current = me.book.fingerprint(&project, &of.server_id);
            let same = current.is_some_and(|(fingerprint, _)| fingerprint == of.fingerprint);
            if same {
                me.lists.write(&of, rfc3339_utc(SystemTime::now()), outcome);
            }
            same
        });
        if !saved.await.unwrap_or(false) {
            return;
        }
        self.tell(&server_id);
    }

    /// Ends the slots that `which` picks; it returns when their programs are gone.
    async fn end_where(&self, why: Why, which: impl Fn(&Key, &Slot) -> bool) {
        let picked: Vec<Arc<Slot>> = {
            let mut slots = lock(&self.slots);
            let keys: Vec<Key> = slots
                .iter()
                .filter(|(key, slot)| which(key, slot))
                .map(|(key, _)| key.clone())
                .collect();
            let mut ending = lock(&self.ending);
            ending.retain(|_, gone| !*gone.borrow());
            keys.into_iter()
                .filter_map(|key| {
                    let slot = slots.remove(&key)?;
                    ending.insert(key, slot.gone.subscribe());
                    Some(slot)
                })
                .collect()
        };
        for slot in &picked {
            slot.ended.send_replace(Some(why));
        }
        // Each in a task of its own, so an ending goes on when the caller doesn't wait for it.
        let ends = picked.into_iter().map(|slot| {
            tokio::spawn(async move {
                let open = slot.open.lock().await.take();
                if let Some(open) = open {
                    open.link.end(why, true).await;
                }
                slot.before_is_gone().await;
                slot.gone.send_replace(true);
            })
        });
        futures_util::future::join_all(ends).await;
    }

    /// Ends all of a chat's programs and calls: Stop, Discard, or the chat is deleted.
    pub async fn end_chat(&self, chat: &str) {
        self.end_where(Why::Stopped, |(of, _), _| of == chat).await;
        // What an earlier caller began to end counts too.
        let ending: Vec<_> = lock(&self.ending)
            .iter()
            .filter(|((of, _), _)| of == chat)
            .map(|(_, gone)| gone.clone())
            .collect();
        for mut gone in ending {
            let _ = gone.wait_for(|gone| *gone).await;
        }
    }

    /// Ends the services' connections of a chat whose task is over; its programs stay until they are idle.
    pub async fn end_task(&self, chat: &str) {
        self.end_where(Why::Unused, |(of, _), slot| {
            of == chat
                && slot
                    .open
                    .try_lock()
                    .is_ok_and(|open| open.as_ref().is_none_or(|open| open.task.is_some()))
        })
        .await;
    }

    /// Ends every connection whose entry is off, gone or another one by now, and forgets the lists of removed servers; called after each change of the list.
    pub async fn recheck(self: &Arc<Self>) {
        let open: Vec<(Key, Option<(ProjectId, String)>)> = lock(&self.slots)
            .iter()
            .map(|(key, slot)| (key.clone(), lock(&slot.entry).clone()))
            .collect();
        let me = Arc::clone(self);
        let gone = tokio::task::spawn_blocking(move || {
            if let Some(ids) = me.book.ids() {
                me.lists.keep_only(&ids);
            }
            if let Some(entries) = me.book.entries() {
                for id in me.sign_ins.recheck(&entries) {
                    me.tell(&id);
                }
            }
            open.into_iter()
                .filter(|(key, entry)| {
                    entry.as_ref().is_none_or(|(project, fingerprint)| {
                        let current = me.book.fingerprint(project, &key.1);
                        current.is_none_or(|(current, _)| current != *fingerprint)
                    })
                })
                .map(|(key, _)| key)
                .collect::<Vec<Key>>()
        })
        .await
        .unwrap_or_default();
        self.end_where(Why::OffOrGone, |key, _| gone.contains(key))
            .await;
    }

    /// Ends everything side by side, when svapna quits.
    pub async fn end_all(&self) {
        self.end_sign_ins().await;
        self.end_where(Why::Stopped, |_, _| true).await;
    }

    /// After a change of the list: [`Self::recheck`], then the first reading of each service that has none yet (part 9).
    pub async fn list_changed(self: &Arc<Self>) {
        self.recheck().await;
        let me = Arc::clone(self);
        let new = tokio::task::spawn_blocking(move || {
            let mut first = lock(&me.first_readings);
            let services = me.book.services().into_iter();
            services
                .filter_map(|(project, id)| {
                    let (fingerprint, _) = me.book.fingerprint(&project, &id)?;
                    // Another change may have come while this one is still being read.
                    let is_new =
                        me.connection(&project, &id).is_none() && first.insert(fingerprint.clone());
                    is_new.then_some((project, id, fingerprint))
                })
                .collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
        let readings = new.iter().map(|(project, id, fingerprint)| async move {
            // What came of it is saved for the page.
            let _ = self.refresh(project, id).await;
            lock(&self.first_readings).remove(fingerprint);
        });
        futures_util::future::join_all(readings).await;
    }
}

/// The same place, whose gate also notes that a start file was changed.
fn noting_a_change(place: &ProgramPlace, changed: Arc<AtomicBool>) -> ProgramPlace {
    let gate = Arc::clone(&place.gate);
    ProgramPlace {
        gate: Arc::new(move |files| {
            let (answer, changed) = (gate(files), Arc::clone(&changed));
            Box::pin(async move {
                let files = answer.await?;
                changed.fetch_or(files == StartFiles::Changed, Ordering::Relaxed);
                Ok(files)
            })
        }),
        ..place.clone()
    }
}

/// Ends a program once nobody used it for `idle` (P8).
async fn end_when_idle(open: Weak<Open>, idle: Duration) {
    loop {
        let left = {
            let Some(open) = open.upgrade() else { return };
            if !open.link.is_open() {
                open.link.end(Why::Unused, true).await;
                return;
            }
            if open.running.load(Ordering::SeqCst) > 0 {
                idle
            } else {
                let unused = lock(&open.last_use).elapsed();
                let left = idle.saturating_sub(unused);
                if left.is_zero() {
                    open.link.end(Why::Unused, true).await;
                    return;
                }
                left
            }
        };
        tokio::time::sleep(left).await;
    }
}
