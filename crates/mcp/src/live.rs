//! Which connection belongs to which chat and task (V2.6 MCP2 part 8): opened at the first use, checked against the list before every use, ended with the chat, the task, the entry, or after a while without use.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value};
use svapna_protocol::{ToolServerConnection, ToolServerFailure};
use svapna_store::{ProjectId, rfc3339_utc};
use tokio::sync::{Mutex as AsyncMutex, watch};
use tokio::time::Instant;

use crate::book::{ReadyServer, ReadySetup, ToolServerBook};
use crate::fault::{CallFailure, Fault};
use crate::link::{Hides, Link, ToolResult, Why};
use crate::lists::SavedLists;
use crate::program::{Command, ProgramPlace};
use crate::tools::ToolList;

/// The largest message taken from a server (part 6).
pub(crate) const MAX_MESSAGE_BYTES: usize = 8 * 1024 * 1024;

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
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            first_start: Duration::from_mins(3),
            start: Duration::from_secs(30),
            call: Duration::from_mins(5),
            idle: Duration::from_mins(10),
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
}

/// A server's tools, as svapna knows them now.
#[derive(Debug, Clone)]
pub struct Found {
    /// The name the user typed.
    pub server: String,
    /// The entry they belong to; a call gives it back.
    pub fingerprint: String,
    /// The tools.
    pub list: Arc<ToolList>,
}

type Key = (String, String);

/// The place of one server in one chat, whether a connection is open or not.
#[derive(Debug)]
struct Slot {
    open: AsyncMutex<Option<Arc<Open>>>,
    /// The project and the entry of the last use, one that is still opening too.
    entry: Mutex<Option<(ProjectId, String)>>,
    ended: watch::Sender<Option<Why>>,
}

#[derive(Debug)]
struct Open {
    link: Link,
    fingerprint: String,
    /// The task a service was opened for; `None` for a program.
    task: Option<String>,
    running: AtomicUsize,
    last_use: Mutex<Instant>,
}

/// Counts a use of a program, so it doesn't end during one.
struct Using<'a>(&'a Open);

impl<'a> Using<'a> {
    fn new(open: &'a Open) -> Self {
        open.running.fetch_add(1, Ordering::SeqCst);
        Self(open)
    }
}

impl Drop for Using<'_> {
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
    limits: Limits,
    slots: Mutex<HashMap<Key, Arc<Slot>>>,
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
        Arc::new(Self {
            book,
            lists: SavedLists::new(home),
            limits,
            slots: Mutex::default(),
            listener: Mutex::default(),
        })
    }

    /// Sets who is told that a server's saved list is new.
    pub fn set_listener(&self, listener: ListListener) {
        *lock(&self.listener) = Some(listener);
    }

    /// What a server's page shows of its last reading.
    #[must_use]
    pub fn connection(&self, project: &ProjectId, server_id: &str) -> Option<ToolServerConnection> {
        let fingerprint = self.book.fingerprint(project, server_id)?;
        let saved = self.lists.read(server_id, &fingerprint)?;
        Some(saved.connection())
    }

    async fn entry(
        self: &Arc<Self>,
        project: &ProjectId,
        server_id: &str,
    ) -> Result<ReadyServer, Fault> {
        let (me, project, id) = (Arc::clone(self), project.clone(), server_id.to_owned());
        tokio::task::spawn_blocking(move || me.book.open(&project, &id))
            .await
            .map_err(|_| Fault::ListUnreadable)?
            .map_err(Fault::from)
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
                .read(server_id, &entry.fingerprint)
                .and_then(|saved| saved.list)
        {
            return Ok(Found {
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
        let (server, fingerprint) = (entry.name.clone(), entry.fingerprint.clone());
        let open = self.open(who, entry).await?;
        Ok(Found {
            server,
            fingerprint,
            list: open.link.tools(),
        })
    }

    /// Calls a tool once (C1): `shown` is the fingerprint the user was shown.
    /// # Errors
    /// What went wrong, and whether the call may have run.
    pub async fn call(
        self: &Arc<Self>,
        who: &Who<'_>,
        server_id: &str,
        shown: &str,
        tool: &str,
        input: Map<String, Value>,
    ) -> Result<ToolResult, CallFailure> {
        let entry = self
            .entry(who.project, server_id)
            .await
            .map_err(CallFailure::unsent)?;
        if entry.fingerprint != shown {
            return Err(CallFailure::unsent(Fault::ChangedWhileWaiting));
        }
        let open = self.open(who, entry).await.map_err(CallFailure::unsent)?;
        let using = Using::new(&open);
        if open.link.tools().find(tool).is_none() {
            return Err(CallFailure::unsent(Fault::UnknownTool {
                tool: tool.to_owned(),
            }));
        }
        let result = open.link.call(tool, input, self.limits.call).await;
        drop(using);
        if result
            .as_ref()
            .is_err_and(|e| matches!(e.fault, Fault::TooLarge { .. }))
        {
            open.link.end(Why::Unused).await;
        }
        result
    }

    /// Reads a service's list now, for its page (part 9).
    /// # Errors
    /// Why it can't be read, or [`Fault::NeedsOwnCopy`] for a program, which only a chat starts.
    pub async fn refresh(
        self: &Arc<Self>,
        project: &ProjectId,
        server_id: &str,
    ) -> Result<(), Fault> {
        let entry = self.entry(project, server_id).await?;
        if matches!(entry.setup, ReadySetup::Program { .. }) {
            return Err(Fault::NeedsOwnCopy);
        }
        let link = self.connect(&entry, None).await?;
        link.end(Why::Unused).await;
        Ok(())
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
        let slot = Arc::clone(lock(&self.slots).entry(key).or_insert_with(|| {
            Arc::new(Slot {
                open: AsyncMutex::default(),
                entry: Mutex::default(),
                ended: watch::Sender::new(None),
            })
        }));
        *lock(&slot.entry) = Some((who.project.clone(), entry.fingerprint.clone()));
        let mut ended = slot.ended.subscribe();
        tokio::select! {
            biased;
            why = ended.wait_for(Option::is_some) => {
                Err(match why.ok().and_then(|why| *why) {
                    Some(Why::OffOrGone) => Fault::OffOrGone,
                    _ => Fault::Stopped,
                })
            }
            open = self.open_in(&slot, who, &entry, is_program) => open,
        }
    }

    async fn open_in(
        self: &Arc<Self>,
        slot: &Slot,
        who: &Who<'_>,
        entry: &ReadyServer,
        is_program: bool,
    ) -> Result<Arc<Open>, Fault> {
        let mut held = slot.open.lock().await;
        let task = (!is_program).then(|| who.task.to_owned());
        if let Some(open) = held.take() {
            let good =
                open.link.is_open() && open.fingerprint == entry.fingerprint && open.task == task;
            if good {
                *held = Some(Arc::clone(&open));
                let _using = Using::new(&open);
                if open.link.list_is_old() {
                    self.read_again(entry, &open).await?;
                }
                return Ok(open);
            }
            let why = if open.fingerprint == entry.fingerprint {
                Why::Unused
            } else {
                Why::OffOrGone
            };
            open.link.end(why).await;
        }
        let link = self.connect(entry, who.place).await?;
        let open = Arc::new(Open {
            link,
            fingerprint: entry.fingerprint.clone(),
            task,
            running: AtomicUsize::new(0),
            last_use: Mutex::new(Instant::now()),
        });
        if is_program {
            tokio::spawn(end_when_idle(Arc::downgrade(&open), self.limits.idle));
        }
        *held = Some(Arc::clone(&open));
        Ok(open)
    }

    async fn read_again(&self, entry: &ReadyServer, open: &Open) -> Result<(), Fault> {
        let limit = self.limits.start;
        let read = tokio::time::timeout(limit, open.link.read_list())
            .await
            .unwrap_or(Err(Fault::StartTimedOut {
                seconds: limit.as_secs(),
                may_download: false,
            }));
        self.save(entry, read.as_ref().map(|list| (**list).clone()));
        read.map(drop)
    }

    /// Opens a connection within its time and saves what came of it.
    async fn connect(
        &self,
        entry: &ReadyServer,
        place: Option<&ProgramPlace>,
    ) -> Result<Link, Fault> {
        let hides = Hides::new(entry.hidden.iter().cloned());
        let known = self
            .lists
            .read(&entry.server_id, &entry.fingerprint)
            .is_some_and(|saved| saved.list.is_some());
        let is_program = matches!(entry.setup, ReadySetup::Program { .. });
        let may_download = is_program && !known;
        let limit = if may_download {
            self.limits.first_start
        } else {
            self.limits.start
        };
        let connecting = async {
            match (&entry.setup, place) {
                (ReadySetup::Service { address, header }, _) => {
                    Link::service(address, header.as_ref(), hides).await
                }
                (ReadySetup::Program { command, args, env }, Some(place)) => {
                    let command = Command {
                        command: command.clone(),
                        args: args.clone(),
                        env: env.clone(),
                    };
                    Link::program(command, place, hides).await
                }
                (ReadySetup::Program { .. }, None) => Err(Fault::NeedsOwnCopy),
            }
        };
        let link =
            tokio::time::timeout(limit, connecting)
                .await
                .unwrap_or(Err(Fault::StartTimedOut {
                    seconds: limit.as_secs(),
                    may_download,
                }));
        self.save(entry, link.as_ref().map(|link| (*link.tools()).clone()));
        link
    }

    fn save(&self, entry: &ReadyServer, outcome: Result<ToolList, &Fault>) {
        let outcome = match outcome {
            Ok(list) => Ok(list),
            Err(fault) => match to_save(fault, &entry.name) {
                Some(failure) => Err(failure),
                None => return,
            },
        };
        let now = rfc3339_utc(SystemTime::now());
        self.lists
            .write(&entry.server_id, &entry.fingerprint, now, outcome);
        let listener = lock(&self.listener).clone();
        if let Some(listener) = listener {
            listener(&entry.server_id);
        }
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
            keys.iter().filter_map(|key| slots.remove(key)).collect()
        };
        for slot in &picked {
            slot.ended.send_replace(Some(why));
        }
        let ends = picked.iter().map(|slot| async move {
            let open = slot.open.lock().await.take();
            if let Some(open) = open {
                open.link.end(why).await;
            }
        });
        futures_util::future::join_all(ends).await;
    }

    /// Ends all of a chat's programs and calls: Stop, Discard, or the chat is deleted.
    pub async fn end_chat(&self, chat: &str) {
        self.end_where(Why::Stopped, |(of, _), _| of == chat).await;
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
            open.into_iter()
                .filter(|(key, entry)| {
                    entry.as_ref().is_none_or(|(project, fingerprint)| {
                        me.book.fingerprint(project, &key.1).as_ref() != Some(fingerprint)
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

    /// After a change of the list: [`Self::recheck`], then the first reading of each service that has none yet (part 9).
    pub async fn list_changed(self: &Arc<Self>) {
        self.recheck().await;
        let me = Arc::clone(self);
        let new = tokio::task::spawn_blocking(move || {
            let mut services = me.book.services();
            services.retain(|(project, id)| me.connection(project, id).is_none());
            services
        })
        .await
        .unwrap_or_default();
        let readings = new.iter().map(|(project, id)| self.refresh(project, id));
        futures_util::future::join_all(readings).await;
    }
}

/// Ends a program once nobody used it for `idle` (P8).
async fn end_when_idle(open: Weak<Open>, idle: Duration) {
    loop {
        let left = {
            let Some(open) = open.upgrade() else { return };
            if !open.link.is_open() {
                open.link.end(Why::Unused).await;
                return;
            }
            if open.running.load(Ordering::SeqCst) > 0 {
                idle
            } else {
                let unused = lock(&open.last_use).elapsed();
                if unused >= idle {
                    open.link.end(Why::Unused).await;
                    return;
                }
                idle - unused
            }
        };
        tokio::time::sleep(left).await;
    }
}
