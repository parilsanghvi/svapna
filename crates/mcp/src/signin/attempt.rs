//! One attempt to sign in (V2.6 MCP6 S1 to S11), from the press to the kept sign-in, and signing out.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use svapna_protocol::{NewToolServer, Secret, ToolServerSignIn, ToolServerSignInState as State};
use svapna_store::{ProjectId, rfc3339_utc};
use tokio::sync::{oneshot, watch};

use super::fault::SignInFault;
use super::find::{self, Found, OFFLINE, words};
use super::http::Http;
use super::keep::{Client, Kept, Start, millis, view};
use super::wait::{Port, What};
use super::{Challenge, LastUse, News, Running, SignIn, SignInEntry, Tell, lock};
use crate::book::{ReadySetup, ToolServerError};
use crate::fault::{Fault, server_words};
use crate::hides::Hides;
use crate::link::{Link, Why};
use crate::live::ToolConnections;
use crate::service::ServiceClient;

/// Where to sign in: the link and its host.
pub type SignInLink = (String, String);

/// How an attempt ended before it kept anything.
enum End {
    /// The server works without one, or its connection failed in another way; the reading says so.
    NoneNeeded,
    Failed(SignInFault),
}

impl From<SignInFault> for End {
    fn from(fault: SignInFault) -> Self {
        Self::Failed(fault)
    }
}

/// What a connection without a sign-in came to.
enum Knock {
    Works,
    /// A 401, with its challenge.
    Refused(Option<String>),
    /// It failed in another way, which a sign-in doesn't repair.
    Failed,
}

/// Marks the attempt as over when it is dropped, whatever ended it.
struct Over(watch::Sender<bool>);

impl Drop for Over {
    fn drop(&mut self) {
        self.0.send_replace(true);
    }
}

/// What an attempt knows of the sign-in before it.
struct Before {
    kept: Option<Kept>,
    /// Whether it still works and lacks nothing.
    is_enough: bool,
    lacks: Vec<String>,
    challenge: Option<Challenge>,
    asks_less: bool,
    registers_anew: bool,
}

impl ToolConnections {
    /// Starts a sign-in (S1) and gives its link once there is one; `None` when none was needed or it ended, which the server's view tells.
    /// # Errors
    /// Why this server can't be signed in to now; then nothing was asked.
    pub async fn sign_in(
        self: &Arc<Self>,
        project: &ProjectId,
        server_id: &str,
    ) -> Result<Option<SignInLink>, ToolServerError> {
        let (book, at, id) = (self.book(), project.clone(), server_id.to_owned());
        let entry = tokio::task::spawn_blocking(move || book.sign_in_entry(&at, &id))
            .await
            .unwrap_or(Err(ToolServerError::Unreadable))?;
        let (over, done) = watch::channel(false);
        let stop = Arc::new(watch::Sender::new(false));
        loop {
            self.cancel_sign_in(server_id).await;
            let fingerprint = &entry.server.fingerprint;
            let is_ours = self.sign_ins.at(server_id, fingerprint, |desk| {
                if desk.running.is_some() {
                    return false;
                }
                desk.fault = None;
                desk.running = Some(Running {
                    fingerprint: fingerprint.clone(),
                    stop: Arc::clone(&stop),
                    done: done.clone(),
                    is_writing: false,
                    view: view(State::Finding),
                });
                true
            });
            if is_ours {
                break;
            }
        }
        self.tell(server_id);
        tracing::info!(server = server_id, "a sign-in at a tool server began");
        let (give, link) = oneshot::channel();
        let (me, project) = (Arc::clone(self), project.clone());
        tokio::spawn(async move {
            let over = Over(over);
            me.attempt(&project, entry, &stop, give).await;
            drop(over);
        });
        Ok(link.await.ok())
    }

    /// Stops the attempt that is going on, and returns once nothing of it is left (S7a).
    pub async fn cancel_sign_in(&self, server_id: &str) {
        let done = {
            let desks = lock(&self.sign_ins.desks);
            let desk = desks.get(server_id);
            desk.and_then(|desk| {
                desk.stop();
                desk.running.as_ref().map(|running| running.done.clone())
            })
        };
        if let Some(mut done) = done {
            let _ = done.wait_for(|done| *done).await;
        }
    }

    /// Ends every attempt, when svapna quits.
    pub(crate) async fn end_sign_ins(&self) {
        let ids: Vec<String> = lock(&self.sign_ins.desks).keys().cloned().collect();
        for id in ids {
            self.cancel_sign_in(&id).await;
        }
    }

    async fn attempt(
        self: &Arc<Self>,
        project: &ProjectId,
        entry: SignInEntry,
        stop: &watch::Sender<bool>,
        give: oneshot::Sender<SignInLink>,
    ) {
        let server = entry.server.clone();
        let mut stopped = stop.subscribe();
        let got = tokio::select! {
            biased;
            _ = stopped.wait_for(|stop| *stop) => None,
            got = self.get(project, &entry, give) => Some(got),
        };
        let kept = match got {
            Some(Ok(kept)) if self.may_write(&server.server_id) => Ok(kept),
            Some(Err(end)) => Err(end),
            _ => Err(End::NoneNeeded),
        };
        let kept = match kept {
            Ok(kept) => {
                let (book, of) = (self.book(), server.clone());
                let wrote = tokio::task::spawn_blocking(move || book.finish_sign_in(&of, &kept));
                wrote
                    .await
                    .unwrap_or(Err(SignInFault::NotStored))
                    .map_err(End::Failed)
            }
            Err(end) => Err(end),
        };
        self.conclude(&server.server_id, kept).await;
    }

    /// Whether the attempt goes on to its last step, which nothing stops.
    fn may_write(&self, server_id: &str) -> bool {
        let mut desks = lock(&self.sign_ins.desks);
        let running = desks
            .get_mut(server_id)
            .and_then(|desk| desk.running.as_mut());
        running.is_some_and(|running| {
            running.is_writing = !*running.stop.borrow();
            running.is_writing
        })
    }

    async fn conclude(self: &Arc<Self>, server_id: &str, outcome: Result<(), End>) {
        let is_done = outcome.is_ok();
        let kind = match &outcome {
            Ok(()) => "done",
            Err(End::NoneNeeded) => "ended",
            Err(End::Failed(_)) => "failed",
        };
        tracing::info!(
            server = server_id,
            outcome = kind,
            "a sign-in at a tool server ended"
        );
        {
            let mut desks = lock(&self.sign_ins.desks);
            if let Some(desk) = desks.get_mut(server_id) {
                desk.running = None;
                match outcome {
                    Ok(()) => desk.registers_anew = false,
                    Err(End::Failed(fault)) => desk.fault = Some(fault),
                    Err(End::NoneNeeded) => {}
                }
            }
        }
        self.tell(server_id);
        if is_done {
            // It ends the old sign-in with its connections and reads the tools (S10, S11).
            self.list_changed().await;
        }
    }

    fn show(&self, server_id: &str, shown: ToolServerSignIn) {
        if let Some(desk) = lock(&self.sign_ins.desks).get_mut(server_id)
            && let Some(running) = &mut desk.running
        {
            running.view = shown;
        }
        self.tell(server_id);
    }

    /// Everything up to the sign-in itself; nothing of it is kept yet.
    async fn get(
        self: &Arc<Self>,
        project: &ProjectId,
        entry: &SignInEntry,
        give: oneshot::Sender<SignInLink>,
    ) -> Result<Kept, End> {
        let id = &entry.server.server_id;
        let ReadySetup::Service { address, .. } = &entry.server.setup else {
            return Err(End::NoneNeeded);
        };
        let before = self.before(entry).await;
        let http = Http::new(address.expose(), self.limits.answer, &self.sign_ins.around);
        let http = Arc::new(http.ok_or(SignInFault::NoSignIn)?);
        let finding = self.find(project, entry, &before, &http);
        let Ok(found) = tokio::time::timeout(self.limits.find, finding).await else {
            let host = http.asked_last().unwrap_or_else(|| host_of(address));
            return Err(SignInFault::NotReached { host }.into());
        };
        let (found, ready, port, rights, added) = found?;
        self.show(
            id,
            ToolServerSignIn {
                host: Some(found.host.clone()),
                link: Some(ready.link.clone()),
                ..view(State::Waiting)
            },
        );
        let _ = give.send((ready.link.clone(), found.host.clone()));
        let (wait, each) = (self.limits.sign_in, self.limits.browser);
        let answer = tokio::time::timeout(wait, port.answer(&ready.state, each)).await;
        drop(port);
        let answer = answer.map_err(|_| SignInFault::TimedOut {
            minutes: wait.as_secs() / 60,
        })?;
        self.show(
            id,
            ToolServerSignIn {
                host: Some(found.host.clone()),
                ..view(State::Finishing)
            },
        );
        found.check_issuer(answer.issuer.as_deref())?;
        let mut secrets = vec![ready.verifier.clone(), Secret::new(ready.state.clone())];
        secrets.extend(ready.client.secret.clone());
        let code = match answer.what {
            What::Code(code) => code,
            What::Error { error, text } => {
                let refused = self.refused(id, &found, &error, text, added);
                return Err(blanked(refused, id, &self.book(), secrets).into());
            }
            What::Nothing => {
                let host = found.host.clone();
                return Err(SignInFault::Failed { host, text: None }.into());
            }
        };
        secrets.push(Secret::new(code.clone()));
        let now = || millis((self.sign_ins.around.clock)());
        let issuer = answer.issuer.as_deref();
        let tokens = found.exchange(&code, &ready.state, issuer, now()).await;
        let tokens = tokens.map_err(|fault| {
            let asked_too_much = http
                .last_error()
                .filter(|(error, _)| error == "invalid_scope");
            let fault = match asked_too_much {
                Some((error, text)) => self.refused(id, &found, &error, text, added),
                None => fault,
            };
            blanked(fault, id, &self.book(), secrets)
        })?;
        let host = found.host.clone();
        let start = Start {
            address: address.expose().to_owned(),
            issuer: found.issuer.clone(),
            host: found.host.clone(),
            token_url: found.token_url(),
            revoke_url: found.revoke_url(),
            resource: found.resource.clone(),
            client: ready.client,
            asked: rights,
        };
        let kept = Kept::new(start, tokens, rfc3339_utc((self.sign_ins.around.clock)()));
        if kept.text().is_none() {
            return Err(SignInFault::Failed { host, text: None }.into());
        }
        self.book().saw_secrets(id, kept.secrets());
        Ok(kept)
    }

    /// What the sign-in before this one left.
    async fn before(&self, entry: &SignInEntry) -> Before {
        let server = &entry.server;
        let old = self.sign_ins.of(server);
        let kept = match old {
            None => None,
            Some(old) => {
                let loaded = tokio::task::spawn_blocking(move || {
                    let _ = old.load();
                    old.kept()
                });
                loaded.await.ok().flatten()
            }
        };
        let now = millis((self.sign_ins.around.clock)());
        let is_good = kept.as_ref().is_some_and(|kept| kept.is_good(now));
        self.sign_ins
            .at(&server.server_id, &server.fingerprint, |desk| Before {
                kept,
                is_enough: is_good && desk.last_use != LastUse::Again && desk.lacks.is_empty(),
                lacks: desk.lacks.clone(),
                challenge: desk.challenge.clone(),
                asks_less: desk.asks_less,
                registers_anew: desk.registers_anew,
            })
    }

    /// S2 to S7: from the first connection to a link that waits; also the rights, and whether svapna added some.
    async fn find(
        self: &Arc<Self>,
        project: &ProjectId,
        entry: &SignInEntry,
        before: &Before,
        http: &Arc<Http>,
    ) -> Result<(Found, find::Ready, Port, Vec<String>, bool), End> {
        let ReadySetup::Service { address, .. } = &entry.server.setup else {
            return Err(End::NoneNeeded);
        };
        let challenge = match self.knock(project, entry).await {
            Knock::Refused(challenge) => challenge,
            // It works without, but a use wanted one, or the one there is isn't enough.
            Knock::Works if before.kept.is_some() && !before.is_enough => {
                before.challenge.clone().and_then(|c| c.0)
            }
            Knock::Works => before.challenge.clone().ok_or(End::NoneNeeded)?.0,
            Knock::Failed => return Err(End::NoneNeeded),
        };
        let challenge = challenge.as_deref();
        let mut found = find::find(address.expose(), entry.hides_path, challenge, http).await?;
        let (rights, added) = rights_to_ask(address, challenge, &found, before);
        let now = millis((self.sign_ins.around.clock)());
        let same = |kept: &Kept| -> Option<Client> {
            let client = kept.client.clone()?;
            let is_good = client.secret_ends.is_none_or(|ends| now < ends);
            (is_good && kept.issuer == found.issuer && !before.registers_anew).then_some(client)
        };
        let known = before.kept.as_ref().and_then(same);
        let mut taken = None;
        if let Some(client) = known {
            taken = Port::this(client.port).await.map(|port| (port, client));
        }
        let (port, known) = if let Some((port, client)) = taken {
            (port, Some(client))
        } else {
            let port = Port::any(&self.sign_ins.around.ports).await;
            (port.ok_or(SignInFault::NoPort)?, None)
        };
        if known.is_some() {
            // Until it has worked; a service that forgot svapna may say so only in the browser.
            let (id, fingerprint) = (&entry.server.server_id, &entry.server.fingerprint);
            self.sign_ins
                .at(id, fingerprint, |desk| desk.registers_anew = true);
        }
        let ready = found.link(known, &port, &rights).await.map_err(|fault| {
            let id = &entry.server.server_id;
            blanked(fault, id, &self.book(), Vec::new())
        })?;
        Ok((found, ready, port, rights, added))
    }

    /// Connects once without a sign-in (S2).
    async fn knock(self: &Arc<Self>, project: &ProjectId, entry: &SignInEntry) -> Knock {
        let server = &entry.server;
        let ReadySetup::Service { address, headers } = &server.setup else {
            return Knock::Failed;
        };
        let heard: Arc<Mutex<Option<String>>> = Arc::default();
        let tell: Tell = {
            let heard = Arc::clone(&heard);
            Arc::new(move |news| {
                if let News::Needed { challenge, .. } = news {
                    *lock(&heard) = challenge;
                }
            })
        };
        let hides = Hides::new(server.hidden.iter().cloned());
        let link = match ServiceClient::new(address, headers, None, tell) {
            Ok(client) => Link::service(client, address, headers, hides).await,
            Err(fault) => Err(fault),
        };
        if matches!(link, Err(Fault::NeedsSignIn)) {
            return Knock::Refused(lock(&heard).take());
        }
        let read = link.as_ref().map(|link| (*link.tools()).clone());
        // A connection that only works without the sign-in says nothing about the one with it.
        if server.sign_in.is_none() || read.is_ok() {
            self.save_reading(server, project, read).await;
        }
        match link {
            Ok(link) => {
                link.end(Why::Unused, false).await;
                Knock::Works
            }
            Err(_) => Knock::Failed,
        }
    }

    /// An error the sign-in server gave by the standard.
    fn refused(
        &self,
        server_id: &str,
        found: &Found,
        error: &str,
        text: Option<String>,
        added: bool,
    ) -> SignInFault {
        let host = found.host.clone();
        if error == "invalid_scope" && added {
            if let Some(desk) = lock(&self.sign_ins.desks).get_mut(server_id) {
                desk.asks_less = true;
            }
            return SignInFault::AsksTooMuch { host };
        }
        let text = Some(words(error, text));
        if error == "access_denied" {
            SignInFault::Denied { host, text }
        } else {
            SignInFault::Failed { host, text }
        }
    }

    /// `toolServers.signOut` (O1); it blocks. The service hears of it afterwards (O2).
    /// # Errors
    /// [`ToolServerError::UnknownServer`], [`ToolServerError::Unreadable`] or a file's error.
    pub fn sign_out(self: &Arc<Self>, server_id: &str) -> Result<(), ToolServerError> {
        self.with_goodbye(server_id, || self.book().sign_out(server_id))
    }

    /// `toolServers.edit`, which may end a sign-in (O3); it blocks.
    /// # Errors
    /// As for [`crate::ToolServerBook::edit`].
    pub fn edit(
        self: &Arc<Self>,
        server_id: &str,
        base: &str,
        sent: &NewToolServer,
    ) -> Result<(), ToolServerError> {
        self.with_goodbye(server_id, || self.book().edit(server_id, base, sent))
    }

    /// `toolServers.remove`, which ends a sign-in (O3); it blocks.
    /// # Errors
    /// As for [`crate::ToolServerBook::remove`].
    pub fn remove(self: &Arc<Self>, server_id: &str) -> Result<(), ToolServerError> {
        self.with_goodbye(server_id, || self.book().remove(server_id))
    }

    /// Makes a change of the list, and tells the service if that took the sign-in away.
    fn with_goodbye(
        self: &Arc<Self>,
        server_id: &str,
        change: impl FnOnce() -> Result<(), ToolServerError>,
    ) -> Result<(), ToolServerError> {
        let sign_in: Option<Arc<SignIn>> = self
            .book()
            .sign_in_of(server_id)
            .and_then(Result::ok)
            .and_then(|entry| self.sign_ins.of(&entry.server));
        if let Some(sign_in) = &sign_in {
            // Without the key store nobody is told, unless it is in memory.
            let _ = sign_in.load();
        }
        change()?;
        if let Some(sign_in) = sign_in {
            let now = self.book().places_of(server_id);
            if now.as_ref() != Some(sign_in.places()) {
                self.sign_ins.forget(server_id, sign_in.places());
                tokio::spawn(sign_in.say_goodbye());
            }
        }
        Ok(())
    }
}

/// S4 and S5; also whether rights are among them that the service didn't ask for by itself.
fn rights_to_ask(
    address: &Secret,
    challenge: Option<&str>,
    found: &Found,
    before: &Before,
) -> (Vec<String>, bool) {
    let server = url::Url::parse(address.expose()).ok();
    let named = match (challenge, server) {
        (Some(challenge), Some(server)) => find::rights_of_challenge(challenge, &server),
        _ => Vec::new(),
    };
    let mut rights = if named.is_empty() {
        found.rights.clone()
    } else {
        named
    };
    let mut added = false;
    if !before.lacks.is_empty() && !before.asks_less {
        let old = before.kept.iter();
        let old = old.flat_map(|kept| kept.asked.iter().chain(&kept.granted));
        rights.extend(old.chain(&before.lacks).cloned());
        added = true;
    }
    if before.asks_less {
        rights.retain(|right| right != OFFLINE);
    } else if !rights.is_empty() && found.offers_offline && !rights.iter().any(|r| r == OFFLINE) {
        rights.push(OFFLINE.to_owned());
        added = true;
    }
    let mut once = HashSet::new();
    rights.retain(|right| once.insert(right.clone()));
    (rights, added)
}

fn host_of(address: &Secret) -> String {
    let url = url::Url::parse(address.expose()).ok();
    url.and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The fault with the service's words made fit to show (U9).
fn blanked(
    fault: SignInFault,
    server_id: &str,
    book: &crate::book::ToolServerBook,
    secrets: Vec<Secret>,
) -> SignInFault {
    let hides = Hides::new(secrets).and_seen(book.seen(server_id));
    let clean = |text: Option<String>| {
        text.map(|text| server_words(&hides.clean(&text), false))
            .filter(|text| !text.is_empty())
    };
    match fault {
        SignInFault::NoRegistration { text } => SignInFault::NoRegistration { text: clean(text) },
        SignInFault::Denied { host, text } => SignInFault::Denied {
            host,
            text: clean(text),
        },
        SignInFault::Failed { host, text } => SignInFault::Failed {
            host,
            text: clean(text),
        },
        fault => fault,
    }
}
