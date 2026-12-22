//! The thread that owns the reader's git processes and answers one object at a time, so a caller who gives up never leaves an answer half read (M1 E1, E3, G7).

use std::collections::VecDeque;
use std::io::{self, BufRead};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use svapna_store::Clock;
use svapna_store::git::modes::{GitError, GuardedGit};
use svapna_store::git::session::{Session, SessionKind};

use crate::error::MemoryError;
use crate::ids::Hash;
use crate::lock::Hold;
use crate::state::{StateCell, UnavailableReason};

/// The third death this soon after the first makes the reader fail (E3).
const DEATHS: usize = 3;
const DEATH_WINDOW: Duration = Duration::from_secs(60);
/// More than any answer's first line.
const MAX_LINE: u64 = 256;

/// git's object types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ObjectKind {
    Commit,
    Tree,
    Blob,
    Tag,
}

impl ObjectKind {
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Commit => "commit",
            Self::Tree => "tree",
            Self::Blob => "blob",
            Self::Tag => "tag",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        [Self::Commit, Self::Tree, Self::Blob, Self::Tag]
            .into_iter()
            .find(|kind| kind.as_str() == word)
    }
}

/// An object as git gave it, not yet checked against its id.
pub(super) struct Object {
    pub(super) kind: ObjectKind,
    pub(super) size: u64,
    /// Empty when only the size was asked for.
    pub(super) bytes: Vec<u8>,
}

/// What a request gets back; the numbers say which process answered.
pub(super) enum Reply {
    Object(Object),
    Missing(u64),
    Died(u64),
    /// A process has to be started, which needs a hold on the repo lock.
    NeedsHold,
    /// `config` has to be written first, which needs the repo lock exclusively.
    NeedsExclusive,
    Failed(MemoryError),
}

pub(super) struct Request {
    pub(super) id: Hash,
    /// The most content to accept; `None` asks for the type and size only.
    pub(super) content: Option<u64>,
    /// Answer only from a process started after this one.
    pub(super) newer_than: Option<u64>,
    pub(super) hold: Option<Hold>,
    /// Whether a death on this object counts toward the three that make the reader fail (E3).
    pub(super) counts: bool,
    pub(super) deadline: Instant,
    pub(super) reply: SyncSender<Reply>,
}

enum Command {
    Ask(Request),
    /// Ends the processes, then says so to whoever waits.
    Stop(Option<SyncSender<()>>),
    #[cfg(feature = "test-support")]
    ProcessIds(SyncSender<Vec<u32>>),
}

/// The thread's handle; dropping it ends the processes.
pub(super) struct Worker {
    commands: Option<Sender<Command>>,
    starts: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub(super) fn start(
        git: Arc<GuardedGit>,
        clock: Arc<dyn Clock>,
        state: Arc<StateCell>,
    ) -> Self {
        let (commands, inbox) = channel();
        let starts = Arc::new(AtomicU64::new(0));
        let reader = Reader {
            git,
            clock,
            state,
            sizes: Slot::new(SessionKind::Sizes),
            contents: Slot::new(SessionKind::Contents),
            starts: Arc::clone(&starts),
            deaths: VecDeque::new(),
        };
        Self {
            commands: Some(commands),
            starts,
            thread: Some(thread::spawn(move || reader.run(&inbox))),
        }
    }

    fn send(&self, command: Command) {
        if let Some(commands) = &self.commands {
            let _ = commands.send(command);
        }
    }

    pub(super) fn ask(&self, request: Request) {
        self.send(Command::Ask(request));
    }

    /// Ends the processes without waiting for it.
    pub(super) fn stop(&self) {
        self.send(Command::Stop(None));
    }

    /// Returns once the processes are gone.
    pub(super) fn stop_and_wait(&self) {
        let (done, gone) = sync_channel(1);
        self.send(Command::Stop(Some(done)));
        let _ = gone.recv();
    }

    pub(super) fn starts(&self) -> u64 {
        self.starts.load(Ordering::SeqCst)
    }

    #[cfg(feature = "test-support")]
    pub(super) fn process_ids(&self) -> Vec<u32> {
        let (reply, ids) = sync_channel(1);
        self.send(Command::ProcessIds(reply));
        ids.recv().unwrap_or_default()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        drop(self.commands.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// One of the two processes, numbered by its start.
struct Slot {
    kind: SessionKind,
    session: Option<Session>,
    number: u64,
}

impl Slot {
    fn new(kind: SessionKind) -> Self {
        Self {
            kind,
            session: None,
            number: 0,
        }
    }
}

struct Reader {
    git: Arc<GuardedGit>,
    clock: Arc<dyn Clock>,
    state: Arc<StateCell>,
    sizes: Slot,
    contents: Slot,
    starts: Arc<AtomicU64>,
    deaths: VecDeque<SystemTime>,
}

impl Reader {
    fn run(mut self, inbox: &Receiver<Command>) {
        while let Ok(command) = inbox.recv() {
            match command {
                Command::Ask(request) => {
                    // Nobody waits for this answer any more.
                    if Instant::now() >= request.deadline {
                        continue;
                    }
                    let reply = self.answer(&request);
                    let _ = request.reply.send(reply);
                }
                Command::Stop(done) => {
                    self.stop();
                    if let Some(done) = done {
                        let _ = done.send(());
                    }
                }
                #[cfg(feature = "test-support")]
                Command::ProcessIds(reply) => {
                    let ids = [&self.sizes, &self.contents]
                        .into_iter()
                        .filter_map(|slot| slot.session.as_ref()?.process_id())
                        .collect();
                    let _ = reply.send(ids);
                }
            }
        }
    }

    fn stop(&mut self) {
        self.sizes.session = None;
        self.contents.session = None;
    }

    fn answer(&mut self, request: &Request) -> Reply {
        let slot = if request.content.is_some() {
            &mut self.contents
        } else {
            &mut self.sizes
        };
        let stale = request.newer_than.is_some_and(|n| slot.number <= n);
        if slot.session.is_none() || stale {
            let Some(hold) = &request.hold else {
                return Reply::NeedsHold;
            };
            if let Err(e) = self.state.trusted() {
                return Reply::Failed(e);
            }
            slot.session = None;
            match self.git.session(hold.access(), slot.kind) {
                Ok(session) => {
                    slot.session = Some(session);
                    slot.number += 1;
                    self.starts.fetch_add(1, Ordering::SeqCst);
                }
                Err(GitError::NeedsExclusive) => return Reply::NeedsExclusive,
                Err(e) => return self.failed(e),
            }
        }
        let number = slot.number;
        let id = request.id.to_string();
        // One that died with no read in flight was killed by no object, so that counts whatever is read now (MR28).
        let was_dead = slot.session.as_mut().is_some_and(Session::has_exited);
        let answered = match &mut slot.session {
            Some(session) => session.request(&id, |answer| read(answer, &id, request.content)),
            None => return Reply::NeedsHold,
        };
        match answered {
            Ok(Some(object)) => Reply::Object(object),
            Ok(None) => Reply::Missing(number),
            Err(e @ GitError::Guard { .. }) => self.failed(e),
            Err(_) => {
                slot.session = None;
                self.died(number, request.counts || was_dead)
            }
        }
    }

    fn failed(&mut self, error: GitError) -> Reply {
        let error = self.state.git_failed(error);
        if matches!(error, MemoryError::Unavailable { .. }) {
            self.stop();
        }
        Reply::Failed(error)
    }

    fn died(&mut self, number: u64, counts: bool) -> Reply {
        tracing::warn!("the memory reader died");
        if !counts {
            return Reply::Died(number);
        }
        let now = self.clock.now();
        self.deaths.push_back(now);
        if self.deaths.len() < DEATHS {
            return Reply::Died(number);
        }
        let first = self.deaths.pop_front().unwrap_or(now);
        if now.duration_since(first).unwrap_or_default() >= DEATH_WINDOW {
            return Reply::Died(number);
        }
        self.deaths.clear();
        self.stop();
        Reply::Failed(self.state.fail(UnavailableReason::ReaderFailed))
    }
}

/// Reads one whole answer; `None` for an object git doesn't have.
fn read(answer: &mut dyn BufRead, id: &str, content: Option<u64>) -> io::Result<Option<Object>> {
    let mut line = Vec::new();
    io::Read::take(&mut *answer, MAX_LINE).read_until(b'\n', &mut line)?;
    let words = std::str::from_utf8(&line)
        .ok()
        .and_then(|line| line.strip_suffix('\n')?.strip_prefix(id)?.strip_prefix(' '))
        .ok_or_else(|| io::Error::other("git gave no answer for this object"))?;
    if words == "missing" {
        return Ok(None);
    }
    let (kind, size) = words
        .split_once(' ')
        .and_then(|(kind, size)| Some((ObjectKind::parse(kind)?, size.parse::<u64>().ok()?)))
        .ok_or_else(|| io::Error::other("git's answer can't be read"))?;
    let mut bytes = Vec::new();
    if let Some(cap) = content {
        let len = usize::try_from(size)
            .ok()
            .filter(|_| size <= cap)
            .ok_or_else(|| io::Error::other("the object grew past its cap"))?;
        bytes = vec![0; len];
        answer.read_exact(&mut bytes)?;
        let mut end = [0];
        answer.read_exact(&mut end)?;
        if end != *b"\n" {
            return Err(io::Error::other("git's answer has no end"));
        }
    }
    Ok(Some(Object { kind, size, bytes }))
}
