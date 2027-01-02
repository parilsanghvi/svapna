//! Browser sign-in at a service (V2.6 MCP6): what is known of each server's sign-in, and one attempt at a time to get one.

mod attempt;
mod fault;
mod find;
mod http;
mod keep;
mod renew;
mod wait;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use svapna_protocol::{
    ToolServerFaultKind as Kind, ToolServerSignIn, ToolServerSignInState as State,
};
use tokio::sync::watch;

pub use self::http::{Around, Clock, Lookup};
pub(crate) use fault::SignInFault;
pub(crate) use find::missing_rights;
pub(crate) use keep::{Kept, Places};
pub(crate) use renew::SignIn;

use crate::book::{ReadyServer, ReadySetup, ToolServerBook};
use crate::fault::Fault;

/// The most characters of rights that a 403 may leave behind (S5).
const MAX_MORE_CHARS: usize = 2_000;

/// What came with a 401; some services send nothing.
#[derive(Debug, Clone)]
struct Challenge(Option<String>);

/// What a use of a service says about its sign-in.
#[derive(Debug, Clone)]
pub(crate) enum News {
    /// It answered a request without a sign-in with a 401, and this challenge.
    Needed {
        challenge: Option<String>,
        by_call: bool,
    },
    /// The sign-in has run out.
    Again,
    /// The sign-in lacks these rights.
    Lacks(Vec<String>),
    /// A request was answered.
    Fine { by_call: bool },
}

/// Takes the news of one connection.
pub(crate) type Tell = Arc<dyn Fn(News) + Send + Sync>;

/// How the last use ended, as far as the sign-in goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum LastUse {
    /// None since svapna started, so the last reading that was saved counts.
    #[default]
    Unknown,
    Fine,
    /// Without a sign-in; whether a call wanted it, since some services want one only there.
    Needed {
        by_call: bool,
    },
    Again,
}

/// The attempt that is going on.
#[derive(Debug)]
struct Running {
    /// The entry it was begun for.
    fingerprint: String,
    /// Turns true to stop it.
    stop: Arc<watch::Sender<bool>>,
    /// Turns true when nothing of it is left.
    done: watch::Receiver<bool>,
    /// Whether it writes already and can't be stopped any more (S7a).
    is_writing: bool,
    view: ToolServerSignIn,
}

/// What is known of one server's sign-in besides what is kept.
#[derive(Debug, Default)]
struct Desk {
    /// The entry it belongs to.
    fingerprint: String,
    running: Option<Running>,
    fault: Option<SignInFault>,
    /// The rights refused calls asked for (S5).
    lacks: Vec<String>,
    /// The challenge of the last use without a sign-in (S2).
    challenge: Option<Challenge>,
    last_use: LastUse,
    /// Whether the service refused the rights svapna added (S4); until the daemon ends.
    asks_less: bool,
    /// Whether the kept registration isn't to be used again (S3); until the daemon ends.
    registers_anew: bool,
}

impl Desk {
    /// Forgets what belonged to another entry.
    fn turn_to(&mut self, fingerprint: &str) {
        if self.fingerprint != fingerprint {
            fingerprint.clone_into(&mut self.fingerprint);
            self.fault = None;
            self.lacks.clear();
            self.challenge = None;
            self.last_use = LastUse::Unknown;
        }
    }

    /// Takes the news of a use; whether a window has to hear of it.
    fn hear(&mut self, news: News) -> bool {
        let last_use = match news {
            News::Needed { challenge, by_call } => {
                self.challenge = Some(Challenge(challenge));
                LastUse::Needed { by_call }
            }
            News::Again => LastUse::Again,
            News::Lacks(rights) => {
                let before = self.lacks.len();
                let mut sum: usize = self.lacks.iter().map(String::len).sum();
                for right in rights {
                    if sum + right.len() <= MAX_MORE_CHARS && !self.lacks.contains(&right) {
                        sum += right.len();
                        self.lacks.push(right);
                    }
                }
                return self.lacks.len() > before;
            }
            News::Fine { by_call: false }
                if self.last_use == (LastUse::Needed { by_call: true }) =>
            {
                return false;
            }
            News::Fine { .. } => LastUse::Fine,
        };
        // A first use that works changes nothing a window shows.
        let is_new = self.last_use != last_use
            && (self.last_use, last_use) != (LastUse::Unknown, LastUse::Fine);
        self.last_use = last_use;
        is_new
    }
}

/// The sign-ins of all servers.
pub(crate) struct SignIns {
    book: Arc<ToolServerBook>,
    around: Around,
    /// The time for one answer of a sign-in server.
    answer: Duration,
    desks: Mutex<HashMap<String, Desk>>,
    /// Those in use by their server's id, one for all connections of an entry.
    in_use: Mutex<HashMap<String, Arc<SignIn>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl SignIns {
    pub(crate) fn new(book: Arc<ToolServerBook>, around: Around, answer: Duration) -> Self {
        Self {
            book,
            around,
            answer,
            desks: Mutex::default(),
            in_use: Mutex::default(),
        }
    }

    /// Does something with a server's desk as its entry is now.
    fn at<T>(&self, server_id: &str, fingerprint: &str, then: impl FnOnce(&mut Desk) -> T) -> T {
        let mut desks = lock(&self.desks);
        let desk = desks.entry(server_id.to_owned()).or_default();
        desk.turn_to(fingerprint);
        then(desk)
    }

    /// The sign-in an entry names, one for all its connections; `None` for an entry without.
    pub(crate) fn of(&self, entry: &ReadyServer) -> Option<Arc<SignIn>> {
        let (Some(places), ReadySetup::Service { address, .. }) = (&entry.sign_in, &entry.setup)
        else {
            return None;
        };
        let new = || {
            SignIn::new(
                &entry.server_id,
                places.clone(),
                address.clone(),
                Arc::clone(&self.book),
                (self.around.clone(), self.answer),
            )
        };
        let mut in_use = lock(&self.in_use);
        // Another entry with the same places, or this one at another address, gets nothing of it (K5).
        if let Some(old) = in_use.get(&entry.server_id)
            && !old.is_for(places, address)
        {
            // An entry that was read before a change doesn't push out the one in use now.
            if !self.book.is_now(&entry.server_id, &entry.fingerprint) {
                return Some(new());
            }
            old.end();
            in_use.remove(&entry.server_id);
        }
        let sign_in = in_use.entry(entry.server_id.clone()).or_insert_with(new);
        Some(Arc::clone(sign_in))
    }

    /// The sign-in that [`Self::of`] gave for this entry.
    /// # Errors
    /// The entry was changed since.
    pub(crate) fn in_use(&self, entry: &ReadyServer) -> Result<Option<Arc<SignIn>>, Fault> {
        let (Some(places), ReadySetup::Service { address, .. }) = (&entry.sign_in, &entry.setup)
        else {
            return Ok(None);
        };
        let in_use = lock(&self.in_use).get(&entry.server_id).cloned();
        let fits = in_use.filter(|sign_in| sign_in.is_for(places, address));
        fits.map(Some).ok_or(Fault::OffOrGone)
    }

    /// Ends the use of a sign-in that no entry names any more.
    pub(crate) fn forget(&self, server_id: &str, places: &Places) {
        let mut in_use = lock(&self.in_use);
        if in_use.get(server_id).is_some_and(|s| s.places() == places)
            && let Some(sign_in) = in_use.remove(server_id)
        {
            sign_in.end();
        }
    }

    /// Takes news of a use of this entry; whether a window has to hear of it.
    pub(crate) fn hear(&self, server_id: &str, fingerprint: &str, news: News) -> bool {
        let mut desks = lock(&self.desks);
        let desk = desks.entry(server_id.to_owned()).or_default();
        if desk.fingerprint.is_empty() {
            desk.turn_to(fingerprint);
        }
        // A connection of an older entry says nothing about this one.
        desk.fingerprint == fingerprint && desk.hear(news)
    }

    /// After a change of the list: ends what belongs to an entry that is off, gone or another one; gives the servers a window has to hear of.
    pub(crate) fn recheck(&self, entries: &HashMap<String, Entry>) -> Vec<String> {
        lock(&self.in_use).retain(|server_id, sign_in| {
            let entry = entries.get(server_id);
            let is_named = entry.is_some_and(|e| e.sign_in.as_ref() == Some(sign_in.places()));
            if !is_named {
                sign_in.end();
            }
            is_named
        });
        let mut told = Vec::new();
        let mut desks = lock(&self.desks);
        desks.retain(|server_id, desk| {
            let Some(entry) = entries.get(server_id) else {
                desk.stop();
                return desk.running.is_some();
            };
            // A window's question may have turned the desk to the new entry already.
            let running = desk.running.as_ref();
            let is_of = running.map_or(&desk.fingerprint, |running| &running.fingerprint);
            let is_other = *is_of != entry.fingerprint;
            let was_running = desk.running.is_some();
            if is_other || !entry.is_on {
                let is_stopped = desk.stop();
                desk.turn_to(&entry.fingerprint);
                if is_stopped && is_other {
                    desk.fault = Some(SignInFault::Changed);
                }
                if was_running {
                    told.push(server_id.clone());
                }
            }
            true
        });
        told
    }

    /// A view for an entry whose own values can't be read either.
    pub(crate) const fn unavailable() -> ToolServerSignIn {
        keep::view(State::Unavailable)
    }

    /// How a server's sign-in stands for a window; it may read the key store.
    pub(crate) fn view(
        &self,
        entry: &SignInEntry,
        server: &str,
        last_reading: Option<Kind>,
    ) -> Option<ToolServerSignIn> {
        let ready = &entry.server;
        let (running, fault, lacks, last_use) =
            self.at(&ready.server_id, &ready.fingerprint, |desk| {
                let running = desk.running.as_ref().map(|running| running.view.clone());
                (
                    running,
                    desk.fault.clone(),
                    desk.lacks.clone(),
                    desk.last_use,
                )
            });
        if let Some(view) = running {
            return Some(view);
        }
        let fault = fault.map(|fault| fault.view(server));
        let read = last_reading.filter(|_| last_use == LastUse::Unknown);
        let sign_in = self.of(ready);
        if let Some(sign_in) = sign_in {
            if sign_in.load().is_err() {
                return Some(ToolServerSignIn {
                    fault,
                    ..keep::view(State::Unavailable)
                });
            }
            if let Some(kept) = sign_in.kept() {
                let has_ended = !sign_in.is_good()
                    || last_use == LastUse::Again
                    || read == Some(Kind::SignInAgain);
                let state = if has_ended { State::Again } else { State::Done };
                let lacks: Vec<String> = lacks.iter().map(|r| keep::shown_right(r)).collect();
                return Some(ToolServerSignIn {
                    needs_more: (!lacks.is_empty()).then_some(lacks),
                    fault,
                    ..kept.view(state)
                });
            }
        }
        let is_needed = fault.is_some()
            || matches!(last_use, LastUse::Needed { .. })
            || read == Some(Kind::NeedsSignIn);
        is_needed.then(|| ToolServerSignIn {
            fault,
            ..keep::view(State::Needed)
        })
    }
}

impl Desk {
    /// Stops the attempt, unless it writes already; whether it did.
    fn stop(&self) -> bool {
        let Some(running) = self.running.as_ref().filter(|running| !running.is_writing) else {
            return false;
        };
        running.stop.send_replace(true);
        true
    }
}

/// What a change of the list means for a sign-in.
#[derive(Debug)]
pub(crate) struct Entry {
    pub fingerprint: String,
    pub is_on: bool,
    pub sign_in: Option<Places>,
}

/// A service's entry as a sign-in needs it.
#[derive(Debug, Clone)]
pub(crate) struct SignInEntry {
    pub server: ReadyServer,
    /// Whether the user ticked the path as secret.
    pub hides_path: bool,
}
