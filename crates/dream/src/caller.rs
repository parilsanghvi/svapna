//! One paid question at a time, inside the night's budget (D6 B, C).

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_memory::Date;
use svapna_provider::retry::{MAX_SERVER_DELAY_SECONDS, backoff_window};
use svapna_provider::{
    AttemptErrorKind, AttemptFailure, CallOptions, CallRequest, Clock, CreditCause, Event,
    FinishKind, Jitter, ModelCapabilities, Provider, ProviderError, RetryPolicy, Tier, Usage,
    provider_of,
};
use svapna_store::{ChatId, ModelCall, RunId, Store};

use crate::DreamState;
use crate::budget::{Budget, Phase, Room};
use crate::error::DreamError;
use crate::night::{SPEND, end_key, night_of};
use crate::run::{Run, Trace};
use crate::told::Teller;

/// How long a flex request waits for its first byte (C3).
const FLEX_FIRST_BYTE: Duration = Duration::from_mins(15);

/// The waits after the first and the second refusal; the third ends flex for the run (C4).
const REFUSED_WAITS: [Duration; 2] = [Duration::from_secs(30), Duration::from_secs(120)];

/// How many other errors in a row stop the run (C7).
const MAX_ERRORS: u32 = 3;

/// How many declined questions in a row end the night's model steps (Claude C8 X1).
const MAX_DECLINES: u32 = 3;

/// Who asks (C9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// Every question but the skeptic's.
    Dream,
    /// The skeptic's.
    Skeptic,
}

impl Role {
    /// Its name in a meter row.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dream => "dream",
            Self::Skeptic => "dreamSkeptic",
        }
    }
}

/// Why nothing may be sent now (P1, D10a CO5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pause {
    /// The user is at the PC.
    Input,
    /// A task runs or waits its turn.
    Task,
    /// The PC runs on battery.
    Battery,
    /// Memory isn't `ok`.
    Memory,
    /// Dreams were switched off.
    Off,
    /// The user's yes doesn't name this model's provider.
    Provider,
    /// A deleted chat's cleaning waits.
    Purge,
}

/// Asked before anything is sent.
pub trait PauseCheck: Send + Sync {
    /// Whether a request to `model` may be sent now.
    /// # Errors
    /// Why not.
    fn check(&self, model: &str) -> Result<(), Pause>;

    /// What the user has set by now; none when that can't change while it is asked (D10a CO3).
    fn wanted(&self) -> Option<Wanted> {
        None
    }
}

/// What the user can change while a run works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// The models.
    pub models: Models,
    /// The most tokens a night may use.
    pub cap: u64,
    /// Whether the run asks nothing more (D10a SM1).
    pub stopped: bool,
}

/// Why the model steps are over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Over {
    /// The night's budget (B7).
    Budget,
    /// The provider's quota is used up (B9).
    Quota,
    /// The account's spend limit was reached or its credit is used up (Claude C8 X2).
    Credit(CreditCause),
    /// The provider declined several questions in a row (Claude C8 X1).
    Declined,
    /// The key is missing or was refused (B9).
    Auth,
    /// The provider doesn't know the model (B9).
    Model,
    /// The user stopped it for tonight (D10a SM1).
    Stopped,
}

/// Why a question wasn't answered and no other should be asked now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// The run pauses.
    Paused(Pause),
    /// Reading has used its share of the night (B6).
    Share,
    /// No model step follows, but the others still run.
    Over(Over),
    /// The run stops and is tried again later (S7).
    Retry,
}

/// What came of a question.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// What the step kept of the answer, now or earlier; it is stored.
    Good(Map<String, Value>),
    /// An answer came and is paid for, but the step can't use it.
    Bad,
    /// The provider declined it; it is paid for, and not asked again tonight in any form (Claude C8 X1).
    Declined,
    /// This question can't be asked as it is (C7).
    Failed,
    /// Nothing more for now.
    Stop(Stop),
}

/// A model's whole answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// Its text.
    pub text: String,
    /// The provider's own word for how it ended.
    pub finish: String,
    /// What that word means.
    pub kind: FinishKind,
}

impl Reply {
    /// Whether the answer is whole, so that it may be read (Claude C1 N10).
    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.kind == FinishKind::Answered
    }
}

/// One question.
#[derive(Debug, Clone, Copy)]
pub struct Ask<'a> {
    /// Who asks.
    pub role: Role,
    /// The part of the budget it is paid from.
    pub phase: Phase,
    /// Where its answer is stored.
    pub trace: Trace,
    /// The answer's key (D1 R4).
    pub key: &'a str,
    /// The chats it rests on.
    pub chats: &'a [ChatId],
    /// The system instruction.
    pub system: &'a str,
    /// The question.
    pub messages: &'a [svapna_provider::Message],
    /// The thinking level; `None` for the model's own.
    pub thinking: Option<&'a str>,
    /// The most tokens the answer may take, thinking included (B3).
    pub output_limit: u32,
    /// The JSON schema the answer must follow (D4 CA1).
    pub schema: Option<&'static str>,
}

impl Ask<'_> {
    /// What is set aside beside the counted input: the whole answer, and the schema where the count leaves it out though it is paid for (B3, D4 CA1, Claude C8 Q2).
    fn beside_input(&self, output_limit: u32, is_schema_counted: bool) -> u64 {
        let schema = self.schema.filter(|_| !is_schema_counted);
        let schema = schema.map_or(0, |schema| schema.len().div_ceil(2));
        let schema = u64::try_from(schema).unwrap_or(u64::MAX);
        schema.saturating_add(output_limit.into())
    }
}

/// Which models a run asks (C1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Models {
    /// The dream model.
    pub dream: String,
    /// The skeptic's.
    pub skeptic: String,
}

/// What the daemon remembers about calls until it ends.
#[derive(Debug, Default)]
pub struct Standing(Mutex<Marks>);

#[derive(Debug, Default)]
struct Marks {
    no_flex: HashSet<String>,
    full: Option<RunId>,
    no_skeptic: Option<RunId>,
    unwritten: Option<Date>,
    tonight: Option<(Date, u64)>,
    declined: Option<(Date, u32)>,
}

impl Standing {
    /// Flex may be offered again, as after a new key (C5).
    pub fn forget_tiers(&self) {
        self.marks().no_flex.clear();
    }

    /// Whether the run's skeptic was asked on the dream model (C8).
    #[must_use]
    pub fn skeptic_replaced(&self, run: &RunId) -> bool {
        self.marks().no_skeptic.as_ref() == Some(run)
    }

    /// Whether this night's spending couldn't be written down, so nothing more may be spent (B5).
    #[must_use]
    pub fn unwritten(&self, night: &Date) -> bool {
        self.marks().unwritten.as_ref() == Some(night)
    }

    /// The tokens used in this night, what a call in flight has set aside included, once one was asked in it (N5).
    #[must_use]
    pub fn spent(&self, night: &Date) -> Option<u64> {
        let marks = self.marks();
        let known = marks.tonight.as_ref().filter(|(of, _)| of == night);
        known.map(|(_, spent)| *spent)
    }

    /// Counts a declined question of this night, or that one was answered, and gives how many were declined in a row.
    fn declines(&self, night: &Date, is_declined: bool) -> u32 {
        let mut marks = self.marks();
        let before = marks.declined.take().filter(|(of, _)| of == night);
        let row = if is_declined {
            before.map_or(1, |(_, row)| row.saturating_add(1))
        } else {
            0
        };
        marks.declined = Some((night.clone(), row));
        row
    }

    fn is_declined(&self, night: &Date) -> bool {
        let marks = self.marks();
        let row = marks.declined.as_ref().filter(|(of, _)| of == night);
        row.is_some_and(|(_, row)| *row >= MAX_DECLINES)
    }

    fn marks(&self) -> MutexGuard<'_, Marks> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What a caller works with.
#[derive(Clone)]
pub struct Parts {
    /// Dream state.
    pub state: Arc<DreamState>,
    /// The meter and the calendar.
    pub store: Arc<Store>,
    /// The model provider.
    pub provider: Arc<dyn Provider>,
    /// The clock of waits.
    pub clock: Arc<dyn Clock>,
    /// The source of random waits.
    pub jitter: Arc<dyn Jitter>,
    /// The pause check.
    pub pause: Arc<dyn PauseCheck>,
    /// What outlives a run.
    pub standing: Arc<Standing>,
}

/// Asks one run's questions; a new one for each stretch of work, so that rows of errors begin anew (C7).
pub struct Caller<'a> {
    parts: Parts,
    run: &'a Run,
    models: Models,
    cap: u64,
    night: Option<(Date, Budget)>,
    next: Option<u64>,
    refused: usize,
    errors: u32,
    bad: Option<String>,
    is_blocked: bool,
    over: Option<Over>,
}

/// One HTTP request's outcome after it is paid for.
enum Sent {
    /// The step kept this.
    Good(Map<String, Value>),
    /// A whole answer the step can't use.
    Bad,
    /// The provider declined to answer.
    Declined,
    /// No answer; with the failed attempt, when there was one.
    Error(ProviderError, Option<AttemptFailure>),
    /// It wasn't sent.
    Held(Stop),
}

/// What follows an error.
enum Next {
    Again,
    Wait(Duration),
    Done(Asked),
}

impl<'a> Caller<'a> {
    /// A caller for `run` with a nightly cap of `cap` tokens.
    #[must_use]
    pub fn new(parts: Parts, run: &'a Run, models: Models, cap: u64) -> Self {
        Self {
            parts,
            run,
            models,
            cap,
            night: None,
            next: None,
            refused: 0,
            errors: 0,
            bad: None,
            is_blocked: false,
            over: None,
        }
    }

    /// Tells a test what code turns away of an answer (V2.5 D11 MT3).
    pub(crate) fn teller(&self) -> Teller {
        self.parts.state.teller()
    }

    /// Why the model steps are over, if they are.
    #[must_use]
    pub const fn over(&self) -> Option<Over> {
        self.over
    }

    /// Whether reservations of these sizes all fit now, as a debate's three calls must (D5 DB5).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn fits(&mut self, phase: Phase, reservations: &[u64]) -> Result<bool, DreamError> {
        let total = reservations.iter().copied().fold(0, u64::saturating_add);
        self.is_stopped();
        let room = self.tonight()?.room(phase, total);
        Ok(self.over.is_none() && room == Room::Yes)
    }

    /// What a night with nothing used yet has for a phase.
    #[must_use]
    pub const fn share(&self, phase: Phase) -> u64 {
        Budget::new(self.cap, 0, 0).left(phase)
    }

    /// Ends the night's model steps because what is left is too little (B7).
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn end_night(&mut self) -> Result<(), DreamError> {
        self.tonight()?;
        self.budget_ended();
        Ok(())
    }

    /// The run it asks for.
    #[must_use]
    pub const fn run(&self) -> &Run {
        self.run
    }

    /// Asks one question, unless its answer is stored; `keep` says what to store of an answer, or that it can't be used.
    /// # Errors
    /// `Unavailable`, `Io`, `TooLarge` or `Ended`: dream state can't be read, or a good answer can't be stored.
    pub async fn ask(
        &mut self,
        ask: &Ask<'_>,
        keep: &(dyn Fn(&Reply) -> Option<Map<String, Value>> + Sync),
    ) -> Result<Asked, DreamError> {
        if let Some(known) = self.run.stored(ask.trace, ask.key)? {
            return Ok(Asked::Good(known));
        }
        let mut no_flex: Option<String> = None;
        loop {
            if self.is_stopped() {
                return Ok(Asked::Stop(Stop::Over(Over::Stopped)));
            }
            let model = match self.may_send(ask) {
                Ok(model) => model,
                Err(pause) => return Ok(Asked::Stop(Stop::Paused(pause))),
            };
            let can = self.parts.provider.capabilities(&model);
            let output_limit = can
                .max_output_tokens
                .map_or(ask.output_limit, |most| most.min(ask.output_limit));
            let is_schema_counted = self.parts.provider.counts_judged(&model);
            let beside = ask.beside_input(output_limit, is_schema_counted);
            if let Some(stop) = self.no_room(ask.phase, beside.saturating_add(1))? {
                return Ok(Asked::Stop(stop));
            }
            let refused = no_flex.as_ref() == Some(&model);
            let tier = if refused || !can.flex {
                Tier::Standard
            } else {
                self.tier(&model)
            };
            let mut request = request(ask, &model, &can, tier, output_limit);
            let sent = match self.parts.provider.count(request.clone()).await {
                Err(error) => Sent::Error(error, None),
                Ok(input) => {
                    if self.is_stopped() {
                        return Ok(Asked::Stop(Stop::Over(Over::Stopped)));
                    }
                    match self.may_send(ask) {
                        Ok(now) if now == model => {}
                        Ok(_) => continue,
                        Err(pause) => return Ok(Asked::Stop(Stop::Paused(pause))),
                    }
                    let tokens = input.saturating_add(beside);
                    if let Some(stop) = self.no_room(ask.phase, tokens)? {
                        return Ok(Asked::Stop(stop));
                    }
                    request.options.counted_input = Some(input);
                    match self.send(ask, request, tokens, keep).await? {
                        Some(sent) => sent,
                        None => return Ok(Asked::Stop(Stop::Over(Over::Budget))),
                    }
                }
            };
            let (error, failed) = match sent {
                Sent::Error(error, failed) => (error, failed),
                Sent::Held(why) => return Ok(Asked::Stop(why)),
                answered => {
                    if refused {
                        self.parts.standing.marks().no_flex.insert(model);
                    }
                    (self.refused, self.errors, self.bad) = (0, 0, None);
                    self.count_declines(matches!(answered, Sent::Declined));
                    return Ok(match answered {
                        Sent::Good(kept) => Asked::Good(kept),
                        Sent::Declined => Asked::Declined,
                        _ => Asked::Bad,
                    });
                }
            };
            let refused_flex = tier == Tier::Flex
                && failed.as_ref().and_then(|failed| failed.http_status) == Some(400)
                && matches!(error, ProviderError::InvalidRequest { .. });
            if refused_flex {
                no_flex = Some(model);
                continue;
            }
            no_flex = None;
            let delay = failed.and_then(|failed| failed.retry_after_ms);
            match self.after(ask, &model, error, delay) {
                Next::Again => {}
                Next::Wait(wait) => self.parts.clock.sleep(wait).await,
                Next::Done(asked) => return Ok(asked),
            }
        }
    }

    /// Whether the last answer was bad because the provider blocked it, not because of its form (Claude C8 X3).
    pub(crate) const fn was_blocked(&self) -> bool {
        self.is_blocked
    }

    /// The model steps are over for this night after several declined questions in a row (Claude C8 X1).
    fn count_declines(&mut self, is_declined: bool) {
        let Some((night, _)) = &self.night else {
            return;
        };
        let row = self.parts.standing.declines(night, is_declined);
        if row >= MAX_DECLINES {
            self.over = Some(Over::Declined);
        }
    }

    /// Takes in what the user has set by now, and says whether they stopped the run.
    fn is_stopped(&mut self) -> bool {
        let Some(wanted) = self.parts.pause.wanted() else {
            return false;
        };
        self.models = wanted.models;
        if self.cap != wanted.cap {
            self.cap = wanted.cap;
            self.night = None;
        }
        if wanted.stopped {
            self.over = Some(Over::Stopped);
        }
        wanted.stopped
    }

    /// The model that answers this question, if it may be asked now; without a yes to the skeptic's provider the dream's model argues too (C8, D10a CO5, Claude C8 X4).
    fn may_send(&self, ask: &Ask<'_>) -> Result<String, Pause> {
        let standing = &self.parts.standing;
        let pause = &self.parts.pause;
        let run = self.run.id();
        if ask.role == Role::Skeptic
            && self.models.skeptic != self.models.dream
            && !standing.skeptic_replaced(run)
        {
            match pause.check(&self.models.skeptic) {
                Err(Pause::Provider) if self.has_other_skeptic() => {
                    standing.marks().no_skeptic = Some(run.clone());
                }
                checked => return checked.map(|()| self.models.skeptic.clone()),
            }
        }
        pause.check(&self.models.dream)?;
        Ok(self.models.dream.clone())
    }

    fn has_other_skeptic(&self) -> bool {
        provider_of(&self.models.skeptic) != provider_of(&self.models.dream)
    }

    fn tier(&self, model: &str) -> Tier {
        let marks = self.parts.standing.marks();
        if marks.no_flex.contains(model) || marks.full.as_ref() == Some(self.run.id()) {
            Tier::Standard
        } else {
            Tier::Flex
        }
    }

    /// The budget of the night it is now (S1).
    fn tonight(&mut self) -> Result<&mut Budget, DreamError> {
        let clock = self.parts.store.clock();
        let night = night_of(clock, clock.now()).ok_or(DreamError::NotAllowed)?;
        if self.night.as_ref().is_none_or(|(known, _)| *known != night) {
            let mut budget = Budget::of(self.cap, self.parts.state.spending(&night)?);
            if self.parts.standing.unwritten(&night) {
                budget.end();
            }
            if matches!(self.over, Some(Over::Budget | Over::Declined)) {
                self.over = None;
            }
            if self.parts.standing.is_declined(&night) {
                self.over = Some(Over::Declined);
            }
            self.night = Some((night, budget));
        }
        match &mut self.night {
            Some((_, budget)) => Ok(budget),
            None => Err(DreamError::NotAllowed),
        }
    }

    /// Tells what the night has used by now.
    fn tell_spent(&self) {
        let tonight = self.night.as_ref();
        self.parts.standing.marks().tonight =
            tonight.map(|(night, budget)| (night.clone(), budget.spent()));
    }

    /// Why a reservation of this size can't be made now, if it can't.
    fn no_room(&mut self, phase: Phase, tokens: u64) -> Result<Option<Stop>, DreamError> {
        let room = self.tonight()?.room(phase, tokens);
        if let Some(over) = self.over {
            return Ok(Some(Stop::Over(over)));
        }
        Ok(match room {
            Room::Yes => None,
            Room::Share => Some(Stop::Share),
            Room::Cap if phase == Phase::Read => Some(Stop::Share),
            Room::Cap | Room::Ended => {
                self.budget_ended();
                Some(Stop::Over(Over::Budget))
            }
        })
    }

    /// Notes that the night's budget has ended, once and also on disk (B7).
    fn budget_ended(&mut self) {
        self.over = Some(Over::Budget);
        let Some((night, budget)) = &mut self.night else {
            return;
        };
        budget.end();
        let key = end_key(night);
        if self.cap == 0
            || self
                .run
                .stored(Trace::Debates, &key)
                .is_ok_and(|line| line.is_some())
        {
            return;
        }
        if let Err(error) = self.run.append(Trace::Debates, &key, &[], Map::new()) {
            tracing::warn!(%error, "the end of a night's budget couldn't be written");
            self.parts.standing.marks().unwritten = Some(night.clone());
        }
    }

    /// Writes a line of spending; without it nothing more is spent tonight (B5).
    fn note(&mut self, key: &str, fields: Value) -> bool {
        let Value::Object(fields) = fields else {
            return false;
        };
        let Err(error) = self.run.append(Trace::Debates, key, &[], fields) else {
            return true;
        };
        tracing::warn!(%error, "a line of spending couldn't be written, so the model steps end");
        self.over = Some(Over::Budget);
        if let Some((night, budget)) = &mut self.night {
            budget.end();
            self.parts.standing.marks().unwritten = Some(night.clone());
        }
        false
    }

    /// Writes an answer down, unless its chat was deleted meanwhile; its cost counts all the same (D10a CD5).
    fn is_stored(&self, ask: &Ask<'_>, kept: &Map<String, Value>) -> Result<bool, DreamError> {
        let stored = self.run.append(ask.trace, ask.key, ask.chats, kept.clone());
        match stored {
            Ok(()) => Ok(true),
            Err(DreamError::ChatGone) => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn may_still_ask(&mut self, model: &str) -> Result<(), Stop> {
        let wanted = self.parts.pause.wanted();
        if wanted.is_some_and(|wanted| wanted.stopped) {
            self.over = Some(Over::Stopped);
            return Err(Stop::Over(Over::Stopped));
        }
        self.parts.pause.check(model).map_err(Stop::Paused)
    }

    /// Sends one request and settles what it cost; `None` when its line of spending couldn't be written, so it wasn't sent.
    async fn send(
        &mut self,
        ask: &Ask<'_>,
        request: CallRequest,
        reserved: u64,
        keep: &(dyn Fn(&Reply) -> Option<Map<String, Value>> + Sync),
    ) -> Result<Option<Sent>, DreamError> {
        let number = match self.next {
            Some(next) => next,
            None => self.run.next_spend()?,
        };
        let budget = self.tonight()?;
        if budget.reserve(ask.phase, reserved) != Room::Yes {
            return Ok(None);
        }
        let night = self.night.as_ref().map(|(night, _)| night.as_str());
        let line = json!({ "night": night, "phase": ask.phase.as_str(), "reserved": reserved });
        if !self.note(&format!("{SPEND}{number}"), line) {
            return Ok(None);
        }
        self.next = Some(number.saturating_add(1));
        self.tell_spent();
        let done = format!("{SPEND}{number}:done");
        // Writing the line took time, and a no in it holds (D10a CO4).
        if let Err(why) = self.may_still_ask(&request.model) {
            self.note(&done, json!({ "cost": 0 }));
            if let Some((_, budget)) = &mut self.night {
                budget.settle(ask.phase, reserved, 0);
            }
            self.tell_spent();
            return Ok(Some(Sent::Held(why)));
        }

        let (model, asked_tier) = (request.model.clone(), request.options.tier);
        let begun = self.parts.clock.now();
        let mut call = self.parts.provider.call(request);
        let mut text = String::new();
        let mut ending = Err(ProviderError::Transient);
        while let Some(event) = call.events.next().await {
            match event {
                Event::TextDelta { text: more, .. } => text.push_str(&more),
                Event::Finished { reason, kind } => ending = Ok((reason, kind)),
                Event::Error(error) => ending = Err(error),
                _ => {}
            }
        }
        let usage = call.usage.get();
        let took = self.parts.clock.now().saturating_sub(begun);
        let answered = usage.complete;
        let tier = usage
            .service_tier
            .unwrap_or(if answered { Tier::Standard } else { asked_tier });
        let cost = cost(&usage, reserved);
        self.meter(ask.role, &model, tier, &usage);
        tracing::info!(
            role = ask.role.as_str(),
            tier = tier.as_str(),
            input = usage.input_tokens,
            output = usage.output_tokens,
            cost,
            ms = u64::try_from(took.as_millis()).unwrap_or(u64::MAX),
            answered,
            "a dream call ended"
        );

        self.is_blocked = matches!(ending, Err(ProviderError::Blocked { .. }));
        let mut is_gone = false;
        let sent = match ending {
            Ok((finish, kind)) => match keep(&Reply { text, finish, kind }) {
                Some(kept) => {
                    is_gone = !self.is_stored(ask, &kept)?;
                    Sent::Good(kept)
                }
                None => Sent::Bad,
            },
            Err(ProviderError::Declined { .. }) => Sent::Declined,
            Err(
                ProviderError::Blocked { .. }
                | ProviderError::MalformedToolCall
                | ProviderError::MalformedAnswer,
            ) if answered => Sent::Bad,
            Err(error) => Sent::Error(error, usage.failures.last().cloned()),
        };
        self.note(
            &done,
            json!({
                "cost": cost,
                "role": ask.role.as_str(),
                "model": model,
                "tier": tier.as_str(),
                "input": usage.input_tokens,
                "output": usage.output_tokens,
            }),
        );
        if let Some((_, budget)) = &mut self.night {
            budget.settle(ask.phase, reserved, cost);
        }
        self.tell_spent();
        if cost > reserved {
            self.budget_ended();
        }
        (!is_gone).then_some(Some(sent)).ok_or(DreamError::ChatGone)
    }

    /// The meter row of a request that left this PC (C9).
    fn meter(&self, role: Role, model: &str, tier: Tier, usage: &Usage) {
        let last = usage.failures.last().and_then(|failed| failed.error_kind);
        let left = !matches!(
            last,
            Some(AttemptErrorKind::Connect | AttemptErrorKind::Build)
        );
        if usage.attempts == 0 || !left {
            return;
        }
        let row = ModelCall {
            provider: provider_of(model).into(),
            model: model.to_owned(),
            calls: 1,
            attempts: usage.attempts.into(),
            input_tokens: usage.input_tokens,
            output_tokens: usage.output_tokens,
            cached_input_tokens: usage.cached_input_tokens,
            cache_write_tokens: usage.cache_write_tokens,
            tokens_complete: usage.complete,
            role: role.as_str().to_owned(),
            owner: self.run.id().as_str().to_owned(),
            chat_id: None,
            tier: Some(tier.as_str().to_owned()),
        };
        if let Err(error) = self.parts.store.record_model_call(&row) {
            tracing::warn!(%error, "a dream call's meter row couldn't be written");
        }
    }

    /// What follows a request without an answer (B9, C4, C7, C8).
    fn after(
        &mut self,
        ask: &Ask<'_>,
        model: &str,
        error: ProviderError,
        delay: Option<u64>,
    ) -> Next {
        let over = match error {
            ProviderError::QuotaExhausted => Over::Quota,
            ProviderError::CreditExhausted { cause } => Over::Credit(cause),
            ProviderError::AuthFailed { .. } => Over::Auth,
            ProviderError::ModelNotFound => Over::Model,
            ProviderError::InvalidRequest { .. }
            | ProviderError::RequestTooLarge { .. }
            | ProviderError::ChatTooLong
            | ProviderError::ReasoningRejected { .. }
            | ProviderError::SettingRefused => {
                let other = self.bad.as_deref().is_some_and(|bad| bad != ask.key);
                self.bad = Some(ask.key.to_owned());
                return Next::Done(if other {
                    Asked::Stop(Stop::Retry)
                } else {
                    Asked::Failed
                });
            }
            ProviderError::Overloaded => {
                let wait = REFUSED_WAITS.get(self.refused).copied();
                self.refused += 1;
                return wait.map_or_else(
                    || {
                        self.parts.standing.marks().full = Some(self.run.id().clone());
                        Next::Again
                    },
                    Next::Wait,
                );
            }
            other => return self.wait_after(&other, delay),
        };
        if model != self.models.dream {
            self.parts.standing.marks().no_skeptic = Some(self.run.id().clone());
            return Next::Again;
        }
        self.over = Some(over);
        Next::Done(Asked::Stop(Stop::Over(over)))
    }

    fn wait_after(&mut self, error: &ProviderError, delay: Option<u64>) -> Next {
        self.errors += 1;
        let asked = match error {
            ProviderError::RateLimited {
                retry_after_seconds,
            } => retry_after_seconds.map(seconds),
            _ => delay.map(Duration::from_millis),
        };
        let too_long = asked.is_some_and(|wait| wait > seconds(MAX_SERVER_DELAY_SECONDS));
        if self.errors >= MAX_ERRORS || too_long {
            return Next::Done(Asked::Stop(Stop::Retry));
        }
        let own = || seconds(self.parts.jitter.sample(backoff_window(self.errors)));
        Next::Wait(asked.unwrap_or_else(own))
    }
}

/// A wait given in seconds; one too long to hold is the longest there is.
fn seconds(wait: f64) -> Duration {
    Duration::try_from_secs_f64(wait.max(0.0)).unwrap_or(Duration::MAX)
}

/// What a request cost (B4): what was reported for a whole answer, nothing when the provider turned it away or was never reached, else all of its reservation.
fn cost(usage: &Usage, reserved: u64) -> u64 {
    if usage.attempts == 0 {
        return 0;
    }
    let reported = usage
        .input_tokens
        .zip(usage.output_tokens)
        .map(|(input, output)| input.saturating_add(output));
    if usage.complete
        && let Some(reported) = reported
    {
        return reported;
    }
    let free = usage
        .failures
        .last()
        .is_some_and(|failed| match failed.error_kind {
            Some(kind) => matches!(kind, AttemptErrorKind::Connect | AttemptErrorKind::Build),
            None => failed
                .http_status
                .is_some_and(|status| !(200..300).contains(&status)),
        });
    if free {
        0
    } else {
        reserved.max(reported.unwrap_or(0))
    }
}

/// The question's thinking level; `minimal` is the lowest one of a model that doesn't know it (Claude C8 Q3).
fn level<'a>(asked: &'a str, can: &ModelCapabilities) -> &'a str {
    if asked == "minimal"
        && can.thinking_levels.contains(&"low")
        && !can.thinking_levels.contains(&asked)
    {
        "low"
    } else {
        asked
    }
}

fn request(
    ask: &Ask<'_>,
    model: &str,
    can: &ModelCapabilities,
    tier: Tier,
    output_limit: u32,
) -> CallRequest {
    CallRequest {
        model: model.to_owned(),
        system: ask.system.to_owned(),
        messages: ask.messages.to_vec(),
        tools: Vec::new(),
        retry: RetryPolicy::None,
        deadline: None,
        thinking_level: ask.thinking.map(|asked| level(asked, can).to_owned()),
        no_tool_calls: false,
        options: CallOptions {
            tier,
            max_output_tokens: Some(output_limit),
            first_byte: (tier == Tier::Flex).then_some(FLEX_FIRST_BYTE),
            counted_input: None,
            answer_schema: ask.schema,
            ..CallOptions::default()
        },
    }
}
