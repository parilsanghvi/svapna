//! A sign-in in use (V2.6 MCP6 part 5): the newest token for each request, one renewal at a time, and what a refusal means. Then the news of its end (O2).

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::FutureExt as _;
use futures_util::future::{BoxFuture, Shared};
use svapna_protocol::Secret;

use super::find::form;
use super::http::{Around, Http};
use super::keep::{Kept, Places, answer_of, error_of, millis};
use crate::book::{KeepFault, ToolServerBook};
use crate::fault::Fault;

/// How long the service has to take the news of a sign-out (O2).
const GOODBYE: Duration = Duration::from_secs(10);

type Going = Shared<BoxFuture<'static, Result<(), Fault>>>;

#[derive(Debug, Default)]
struct Now {
    kept: Option<Kept>,
    /// Whether the key store hasn't taken it yet (K7).
    is_unwritten: bool,
}

/// The sign-in that one entry names, shared by every connection that uses it.
pub struct SignIn {
    server_id: String,
    places: Places,
    /// The server's whole address.
    address: Secret,
    book: Arc<ToolServerBook>,
    around: Around,
    limit: Duration,
    now: Mutex<Now>,
    /// Held from the choice of what to write to the end of the write, so an older one never comes last.
    writing: Mutex<()>,
    going: Mutex<Option<Going>>,
    /// Whether the entry no longer names it.
    is_over: AtomicBool,
}

impl fmt::Debug for SignIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignIn")
            .field("server_id", &self.server_id)
            .finish_non_exhaustive()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl SignIn {
    pub fn new(
        server_id: &str,
        places: Places,
        address: Secret,
        book: Arc<ToolServerBook>,
        (around, limit): (Around, Duration),
    ) -> Arc<Self> {
        Arc::new(Self {
            server_id: server_id.to_owned(),
            places,
            address,
            book,
            around,
            limit,
            now: Mutex::default(),
            writing: Mutex::default(),
            going: Mutex::default(),
            is_over: AtomicBool::new(false),
        })
    }

    pub const fn places(&self) -> &Places {
        &self.places
    }

    /// Whether it belongs to these places and this whole address.
    pub fn is_for(&self, places: &Places, address: &Secret) -> bool {
        self.places == *places && self.address == *address
    }

    /// Whether the sign-in can still be used.
    pub fn is_good(&self) -> bool {
        self.kept().is_some_and(|kept| kept.is_good(self.time()))
    }

    fn time(&self) -> u64 {
        millis((self.around.clock)())
    }

    /// The sign-in as it is in memory.
    pub fn kept(&self) -> Option<Kept> {
        lock(&self.now).kept.clone()
    }

    pub fn is_renewing(&self) -> bool {
        lock(&self.going).is_some()
    }

    /// Brings memory and key store together at the start of a use; it blocks (K4, K7).
    pub fn load(&self) -> Result<(), Fault> {
        let writing = lock(&self.writing);
        let unwritten = {
            let now = lock(&self.now);
            now.kept.clone().filter(|_| now.is_unwritten)
        };
        if let Some(kept) = unwritten {
            self.write(&kept);
            return Ok(());
        }
        drop(writing);
        let read = self.book.read_sign_in(&self.server_id, &self.places);
        let read = read.map_err(|_| Fault::KeyUnavailable)?;
        let read = read.filter(|kept| kept.is_for(self.address.expose()));
        if let Some(kept) = &read {
            self.book.saw_secrets(&self.server_id, kept.secrets());
        }
        let mut now = lock(&self.now);
        // A renewal may have ended since the key store was read.
        let is_older = match (&read, &now.kept) {
            (Some(read), Some(kept)) => read.number < kept.number,
            (None, Some(_)) => now.is_unwritten,
            _ => false,
        };
        if !is_older {
            *now = Now {
                kept: read,
                is_unwritten: false,
            };
        }
        Ok(())
    }

    /// Writes a newer sign-in; what the key store doesn't take stays in memory.
    fn write(&self, kept: &Kept) {
        let written = self.book.keep_sign_in(&self.server_id, &self.places, kept);
        let is_unwritten = match written {
            Ok(()) => false,
            Err(KeepFault::Gone) => {
                self.is_over.store(true, Ordering::SeqCst);
                false
            }
            Err(KeepFault::NotStored) => true,
        };
        let mut now = lock(&self.now);
        if now.kept.as_ref().is_none_or(|k| k.number <= kept.number) {
            *now = Now {
                kept: Some(kept.clone()),
                is_unwritten,
            };
        }
    }

    /// Writes what came after the sign-in in memory.
    fn write_next(&self, kept: Kept) {
        let _writing = lock(&self.writing);
        self.write(&self.next(kept));
    }

    /// The next sign-in after `old`: its number goes up only from one that is written, so the two places keep taking turns.
    fn next(&self, mut kept: Kept) -> Kept {
        let now = lock(&self.now);
        if !now.is_unwritten {
            kept.number += 1;
        }
        kept
    }

    /// The token for a request that goes out now, renewed first when it is time (U2).
    pub async fn token(self: &Arc<Self>) -> Result<Secret, Fault> {
        let kept = self.usable()?;
        let time = self.time();
        let Some(tokens) = &kept.tokens else {
            return Err(Fault::SignInAgain);
        };
        let is_due = tokens.renew_at.is_some_and(|at| at < time)
            || tokens.ends.is_some_and(|ends| ends <= time);
        if !is_due || (!kept.can_renew() && tokens.ends.is_none_or(|ends| time < ends)) {
            return Ok(tokens.access.clone());
        }
        if !kept.can_renew() {
            return Err(Fault::SignInAgain);
        }
        let renewed = self.renewal().await;
        let now = self.usable()?;
        let tokens = now.tokens.as_ref().ok_or(Fault::SignInAgain)?;
        match renewed {
            // A new token is used once even if it is over already.
            Ok(()) => Ok(tokens.access.clone()),
            Err(Fault::SignInNotReached) if tokens.ends.is_none_or(|ends| self.time() < ends) => {
                Ok(tokens.access.clone())
            }
            Err(fault) => Err(fault),
        }
    }

    fn usable(&self) -> Result<Kept, Fault> {
        if self.is_over.load(Ordering::SeqCst) {
            return Err(Fault::OffOrGone);
        }
        self.kept().ok_or(Fault::NeedsSignIn)
    }

    /// After a 401 for `used`: another token to try once more, or why there is none (U6).
    pub async fn after_401(self: &Arc<Self>, used: &Secret) -> Result<Secret, Fault> {
        let newer = |kept: &Kept| {
            let tokens = kept.tokens.as_ref()?;
            (tokens.access != *used).then(|| tokens.access.clone())
        };
        let kept = self.usable()?;
        if let Some(token) = newer(&kept) {
            return Ok(token);
        }
        if !kept.can_renew() {
            if kept.tokens.is_some() {
                let me = Arc::clone(self);
                let ended = kept.ended(false);
                let _ = tokio::task::spawn_blocking(move || me.write_next(ended)).await;
            }
            return Err(Fault::SignInAgain);
        }
        self.renewal().await?;
        newer(&self.usable()?).ok_or(Fault::SignInAgain)
    }

    /// The renewal that is going on, or a new one; it goes on when nobody waits for it any more (U3).
    fn renewal(self: &Arc<Self>) -> Going {
        let mut going = lock(&self.going);
        if let Some(going) = &*going {
            return going.clone();
        }
        let me = Arc::clone(self);
        let task = tokio::spawn(async move {
            let renewed = me.renew().await;
            *lock(&me.going) = None;
            renewed
        });
        let renewal = async move { task.await.unwrap_or(Err(Fault::SignInNotReached)) };
        let renewal = renewal.boxed().shared();
        *going = Some(renewal.clone());
        renewal
    }

    async fn renew(self: &Arc<Self>) -> Result<(), Fault> {
        let kept = self.usable()?;
        let tokens = kept.tokens.as_ref().ok_or(Fault::SignInAgain)?;
        let (Some(client), Some(renewal)) = (&kept.client, &tokens.renewal) else {
            return Err(Fault::SignInAgain);
        };
        let fields = [
            ("grant_type", "refresh_token"),
            ("refresh_token", renewal.expose()),
            ("resource", kept.resource.as_str()),
        ];
        let request = form(&kept.token_url, client, &fields).ok_or(Fault::SignInNotReached)?;
        let http = Http::new(self.address.expose(), self.limit, &self.around);
        let http = http.ok_or(Fault::SignInNotReached)?;
        let answer = http.send(request).await;
        let answer = answer.map_err(|_| Fault::SignInNotReached)?;
        let status = answer.status().as_u16();
        let refusal = match status {
            400 | 401 => error_of(answer.body()).map(|(error, _)| error),
            _ => None,
        };
        let forgets_client = match refusal.as_deref() {
            Some("invalid_grant") => Some(false),
            Some("invalid_client" | "unauthorized_client") => Some(true),
            _ => None,
        };
        let (new, outcome) = if let Some(forgets) = forgets_client {
            (kept.ended(forgets), Err(Fault::SignInAgain))
        } else {
            let renewed = (status == 200)
                .then(|| answer_of(answer.body(), self.time()))
                .flatten()
                .map(|answer| kept.renewed(answer))
                .filter(|kept| kept.text().is_some());
            (renewed.ok_or(Fault::SignInNotReached)?, Ok(()))
        };
        let me = Arc::clone(self);
        // Seen before it is used, so that every text of the server is blanked out.
        self.book.saw_secrets(&self.server_id, new.secrets());
        let _ = tokio::task::spawn_blocking(move || me.write_next(new)).await;
        outcome
    }

    /// Ends the use of a sign-in whose entry no longer names it.
    pub fn end(&self) {
        self.is_over.store(true, Ordering::SeqCst);
    }

    /// Tells the service that the user signed out, once, after a renewal that is going on (O2).
    pub async fn say_goodbye(self: Arc<Self>) {
        let going = lock(&self.going).clone();
        if let Some(going) = going {
            let _ = going.await;
        }
        let Some(kept) = self.kept() else { return };
        let (Some(url), Some(client), Some(tokens)) =
            (&kept.revoke_url, &kept.client, &kept.tokens)
        else {
            return;
        };
        let (token, kind) = match &tokens.renewal {
            Some(renewal) => (renewal, "refresh_token"),
            None => (&tokens.access, "access_token"),
        };
        let fields = [("token", token.expose()), ("token_type_hint", kind)];
        let limit = self.limit.min(GOODBYE);
        if let Some(request) = form(url, client, &fields)
            && let Some(http) = Http::new(self.address.expose(), limit, &self.around)
        {
            let told = http.send(request).await.is_ok();
            tracing::info!(server = %self.server_id, told, "signed out of a tool server");
        }
    }
}
