//! A PC that dreams by svapna's own rules and its real caller, with work of known sizes and a clock that only the test moves.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use svapna_dream::note::NotDoneWhy;
use svapna_dream::{
    Asked, Caller, Daily, DreamFacts, Due, EndReason, NowAnswer, Over, Pause, PauseCheck as _,
    Phase, Role, Run, Stop, WaitingFor, answer_now, due, night_of,
};
use svapna_provider::clock::BoxFuture;
use svapna_provider::{HttpRequest, HttpResponse, ProviderId, Transport, TransportError};
use svapna_store::layout::{config_path, usage_totals_path};
use svapna_store::{Clock as _, LimitChange, LimitUnit, ModelCall, Store};

use crate::both::{HELIUM, KEY, Two, ask, fine};
use crate::cl::{self, COUNT, Cl, OPUS, Reply, SONNET};
use crate::facts::{HOME, at, facts, local_seconds};
use crate::rig::{Q, SKEPTIC};
use crate::tf::A;

pub const BOTH: [ProviderId; 2] = [ProviderId::Gemini, ProviderId::Claude];

/// The tokens out of every good answer.
const OUT: u64 = 1_000;

pub fn other(provider: ProviderId) -> ProviderId {
    match provider {
        ProviderId::Gemini => ProviderId::Claude,
        ProviderId::Claude => ProviderId::Gemini,
    }
}

const fn models(provider: ProviderId) -> [&'static str; 2] {
    match provider {
        ProviderId::Gemini => [HELIUM, SKEPTIC],
        ProviderId::Claude => [SONNET, OPUS],
    }
}

/// A request that sets aside the first number of tokens and costs the second.
pub type Size = (u64, u64);

pub const BIG: Size = (34_000, 27_000);

pub fn ask_of(key: &str, role: Role, phase: Phase, (reserves, costs): Size) -> Q {
    let input = costs - OUT;
    let limit = u32::try_from(reserves - input).expect("small");
    match (role, phase) {
        (_, Phase::Read) => Q::read(key, input, limit),
        (Role::Dream, Phase::Debate) => Q::debate(key, input, limit),
        (Role::Skeptic, Phase::Debate) => Q::skeptic(key, input, limit),
    }
}

/// One piece of a dream's work.
#[derive(Debug, Clone)]
pub enum Job {
    /// A single question of the debates, so that the whole share is open to it.
    One(String, Size),
    /// A single question for the skeptic.
    Skeptic(String, Size),
    Reading(String, Size),
    /// Three questions that are only begun together.
    Debate(String, Size),
}

impl Job {
    fn questions(&self) -> Vec<Q> {
        let (Self::One(key, size)
        | Self::Skeptic(key, size)
        | Self::Reading(key, size)
        | Self::Debate(key, size)) = self;
        match self {
            Self::One(..) => vec![ask_of(key, Role::Dream, Phase::Debate, *size)],
            Self::Skeptic(..) => vec![ask_of(key, Role::Skeptic, Phase::Debate, *size)],
            Self::Reading(..) => vec![ask_of(key, Role::Dream, Phase::Read, *size)],
            Self::Debate(..) => [Role::Dream, Role::Skeptic, Role::Dream]
                .iter()
                .zip(["a", "s", "v"])
                .map(|(role, part)| ask_of(&format!("{key}{part}"), *role, Phase::Debate, *size))
                .collect(),
        }
    }
}

/// So many questions of one size.
pub fn ones(many: usize, size: Size) -> Vec<Job> {
    (0..many).map(|n| Job::One(format!("q{n}"), size)).collect()
}

type Act = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Say {
    replies: VecDeque<Reply>,
    at_count: Option<Act>,
    at_request: Option<Act>,
}

/// The way to Claude's stand-in: it tells it what to answer just before it is asked.
#[derive(Clone)]
struct ToClaude(Cl, Arc<Mutex<Say>>);

impl Transport for ToClaude {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let body = String::from_utf8_lossy(&request.body).into_owned();
        let number = body.split_once("tokens=").expect("a question").1;
        let end = number.find(' ').expect("more words");
        let input: u64 = number[..end].parse().expect("a number");
        let mut say = self.1.lock().unwrap_or_else(PoisonError::into_inner);
        let (reply, act) = if request.path == COUNT {
            (cl::counted(input), say.at_count.take())
        } else {
            let reply = say.replies.pop_front();
            (
                reply.unwrap_or_else(|| fine(input, OUT)),
                say.at_request.take(),
            )
        };
        drop(say);
        self.0.push(reply);
        if let Some(act) = act {
            act();
        }
        self.0.send(request)
    }
}

/// How a stretch of work ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Done,
    Paused(Pause),
    /// Too many errors in a row.
    Retry,
}

pub struct Pc {
    pub two: Two,
    pub dream: ProviderId,
    /// What is left to do; an answered question goes when its run is over.
    pub work: Vec<Job>,
    pub facts: DreamFacts,
    /// Until when somebody types.
    pub typed: SystemTime,
    /// What the nights left undone.
    pub not_done: Vec<NotDoneWhy>,
    /// How often a run ended.
    pub nights: usize,
    /// Whether the last run that ended had its skeptic's questions on the dream model.
    pub replaced: bool,
    say: Arc<Mutex<Say>>,
    run: Option<Run>,
    first: [(usize, usize); 2],
}

impl Pc {
    /// Tue 22 Dec 2026, 22:05 in `Asia/Kolkata`, with the night before done.
    pub fn new(label: &str, dream: ProviderId) -> Self {
        let cl = Cl::new(KEY, []);
        let say: Arc<Mutex<Say>> = Arc::default();
        let way = Arc::new(ToClaude(cl.clone(), Arc::clone(&say)));
        let [model, skeptic] = models(dream);
        let two = Two::over(label, (model, skeptic), &cl, way);
        two.rig
            .tf
            .wild(|seen| A::Ok(seen.reserved - seen.limit, OUT));
        two.switch.cap(1_000_000);
        Self {
            two,
            dream,
            work: Vec::new(),
            facts: facts("22 22:05"),
            typed: at("21 21:55"),
            not_done: Vec::new(),
            nights: 0,
            replaced: false,
            say,
            run: None,
            first: [(0, 0); 2],
        }
    }

    /// The skeptic's questions go to the other provider, or come back.
    pub fn skeptic_at(&self, provider: ProviderId) {
        let [model, _] = models(self.dream);
        self.two.switch.to(model, models(provider)[1]);
    }

    pub fn store(&self) -> &Arc<Store> {
        &self.two.rig.store
    }

    pub fn limit(&self, provider: ProviderId, [calls, tokens]: [Option<u64>; 2]) {
        limit(self.store(), provider, [calls, tokens]);
    }

    /// The limits of the dream's provider.
    pub fn lim(&self, calls: impl Into<Option<u64>>, tokens: impl Into<Option<u64>>) {
        self.limit(self.dream, [calls.into(), tokens.into()]);
    }

    /// Calls of chats at the dream's provider.
    pub fn others(&self, calls: u64, tokens: u64) {
        others(self.store(), self.dream, calls, tokens);
    }

    pub fn dreamt(&self, calls: u64, tokens: u64) {
        row(self.store(), self.dream, "dream", calls, tokens);
    }

    pub fn now(&self) -> SystemTime {
        self.two.rig.wall.now()
    }

    /// The requests and counts of this provider since [`Pc::forget`].
    pub fn sent(&self, provider: ProviderId) -> (usize, usize) {
        let (requests, counts) = self.all(provider);
        let first = self.first[usize::from(provider == ProviderId::Claude)];
        (requests - first.0, counts - first.1)
    }

    fn all(&self, provider: ProviderId) -> (usize, usize) {
        match provider {
            ProviderId::Gemini => (self.two.rig.tf.requests().len(), self.two.rig.tf.counts()),
            ProviderId::Claude => (self.two.asked().len(), self.two.counts()),
        }
    }

    pub fn forget(&mut self) {
        self.first = BOTH.map(|provider| self.all(provider));
    }

    /// The requests at the dream's provider.
    pub fn requests(&self) -> usize {
        self.sent(self.dream).0
    }

    pub fn counts(&self) -> usize {
        self.sent(self.dream).1
    }

    /// The keys of every question sent, in no order between the providers.
    pub fn keys(&self) -> Vec<String> {
        let gemini = self.two.rig.tf.requests().into_iter().map(|seen| seen.key);
        let seen = self.two.cl.seen().into_iter();
        let claude = seen.filter(|seen| seen.path != COUNT).map(|seen| {
            let body = seen.text();
            let key = body.split_once("key=").expect("a key").1;
            key[..key.find(' ').expect("more words")].to_owned()
        });
        gemini.chain(claude).collect()
    }

    /// No question that was answered was asked again.
    pub fn assert_asked_once(&self) {
        let mut keys = self.keys();
        keys.sort_unstable();
        let many = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), many, "a question was paid twice");
    }

    /// What the next questions at this provider get instead of a good answer.
    pub fn script(
        &self,
        gemini: impl IntoIterator<Item = A>,
        claude: impl IntoIterator<Item = Reply>,
    ) {
        match self.dream {
            ProviderId::Gemini => self.two.rig.tf.answer(gemini),
            ProviderId::Claude => self.say().replies.extend(claude),
        }
    }

    fn say(&self) -> std::sync::MutexGuard<'_, Say> {
        self.say.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Does this once the next count is under way.
    pub fn at_count(&self, act: impl FnOnce() + Send + 'static) {
        match self.dream {
            ProviderId::Gemini => self.two.rig.tf.at_count(act),
            ProviderId::Claude => self.say().at_count = Some(Box::new(act)),
        }
    }

    /// Does this once the next question is under way.
    pub fn at_request(&self, act: impl FnOnce() + Send + 'static) {
        match self.dream {
            ProviderId::Gemini => self.two.rig.tf.at_request(act),
            ProviderId::Claude => self.say().at_request = Some(Box::new(act)),
        }
    }

    /// The facts of this moment.
    pub fn look(&self) -> DreamFacts {
        let now = self.now();
        let tick = |at: SystemTime| {
            at.duration_since(crate::facts::at("01 00:00"))
                .expect("later")
        };
        let mut facts = self.facts.clone();
        (facts.now, facts.tick) = (now, tick(now));
        facts.input = tick(self.typed.min(now));
        facts.daily = self.daily();
        facts
    }

    pub fn daily(&self) -> Option<Daily> {
        self.two.rig.standing.daily(self.store(), self.dream)
    }

    pub fn due(&self) -> Due {
        due(&HOME, &self.look())
    }

    /// Whether `dream.status` says that it waits for the limit, and whether a run is paused for it.
    pub fn held(&self) -> Option<bool> {
        let waits = matches!(
            self.due(),
            Due::Wait {
                why: WaitingFor::DailyLimit,
                ..
            }
        );
        waits.then_some(self.run.is_some())
    }

    /// The daemon ends and starts again, and reads `config.toml` anew.
    pub fn restart(&mut self) {
        self.run = None;
        let rig = &mut self.two.rig;
        let home = rig.home.lab.home.clone();
        let store = Store::with_clock(home, rig.wall.clone());
        let config = store.load_config().config;
        store.set_daily_limits(config.daily_limits().clone());
        rig.store = Arc::new(store);
        rig.restart();
    }

    /// Starts the daemon with this `config.toml`.
    pub fn start_with(&mut self, text: &str) {
        std::fs::write(config_path(self.store().root()), text).expect("config.toml");
        self.restart();
    }

    /// Puts a folder where this provider's totals belong, and starts the daemon.
    pub fn break_meter(&mut self, provider: ProviderId) -> PathBuf {
        let path = usage_totals_path(self.store().root(), provider.into());
        let _ = std::fs::remove_file(&path);
        std::fs::create_dir_all(&path).expect("a folder in its place");
        self.restart();
        path
    }

    /// `/dream now`, with what it starts.
    pub async fn press(&mut self) -> NowAnswer {
        let answer = self.answer();
        if answer == NowAnswer::Started {
            self.facts.wish = true;
            self.two.rig.standing.wished();
            self.work_on().await;
        }
        answer
    }

    /// What `/dream now` answers, before anything starts.
    pub fn answer(&self) -> NowAnswer {
        let night = night_of(&HOME, self.now()).expect("a night");
        let cap = self.two.switch.wanted().expect("the settings").cap;
        let budget = self.two.rig.state.budget(&night, cap).expect("a budget");
        let is_used = budget.ended() || budget.spent() >= cap;
        answer_now(&self.look(), false, is_used, true)
    }

    /// Lets time pass until then, and dreams whenever the rules say so.
    pub async fn until(&mut self, end: &str) {
        self.pass(at(end)).await;
    }

    pub async fn until_midnight(&mut self) {
        let end = self.next(0);
        self.pass(end).await;
    }

    /// The next time that the local clock shows this many minutes.
    fn next(&self, minutes: u64) -> SystemTime {
        let now = self.now();
        let today = local_seconds(now) % 86_400;
        let wait = (minutes * 60 + 86_400 - today - 1) % 86_400 + 1;
        now + Duration::from_secs(wait)
    }

    async fn pass(&mut self, end: SystemTime) {
        loop {
            self.work_on().await;
            let now = self.now();
            if now >= end {
                return;
            }
            let wait = end.duration_since(now).expect("before it");
            tokio::time::advance(wait.min(Duration::from_mins(5))).await;
        }
    }

    /// Nothing looks at the time until then, as while the PC sleeps.
    pub async fn asleep_until(&self, end: &str) {
        let wait = at(end).duration_since(self.now()).expect("before it");
        tokio::time::advance(wait).await;
    }

    /// Dreams if the rules say so, and notes that a run waits.
    pub async fn work_on(&mut self) {
        while let Due::Start(_) = self.due() {
            if self.work().await != Ended::Done {
                break;
            }
        }
        if self.held().is_some() {
            self.two.rig.standing.waits_for_midnight(self.store());
        }
    }

    async fn work(&mut self) -> Ended {
        let run = match self.run.take() {
            Some(run) => run,
            None => self.two.rig.begin(),
        };
        let (ended, over) = {
            let mut caller = self.two.caller(&run);
            let ended = go(&mut caller, &self.work).await;
            (ended, caller.over())
        };
        if ended != Ended::Done {
            self.run = Some(run);
            return ended;
        }
        if let Some(Over::DailyLimit(daily)) = over {
            self.not_done.push(NotDoneWhy::of_daily(&daily));
        }
        let is_asked = |q: &Q| run.stored(q.trace(), &q.key).expect("a trace").is_some();
        self.work
            .retain(|job| !job.questions().iter().all(is_asked));
        self.end(&run);
        ended
    }

    fn end(&mut self, run: &Run) {
        self.replaced = self.two.rig.standing.skeptic_replaced(run.id());
        run.drop_run(EndReason::Cancelled).expect("drop");
        self.two.rig.standing.run_ended();
        self.facts.ended.push(self.now());
        self.facts.wish = false;
        self.nights += 1;
    }

    /// 22:05 of the next day, with nothing left to do and no limit.
    pub async fn tomorrow(&mut self) {
        match self.run.take() {
            Some(run) => self.end(&run),
            None => self.facts.ended.push(self.now()),
        }
        self.work.clear();
        for provider in BOTH {
            self.limit(provider, [None, None]);
        }
        let wait = self.next(22 * 60 + 5).duration_since(self.now());
        tokio::time::advance(wait.expect("later")).await;
        self.forget();
    }
}

/// Does the work as the steps do: reading, until it has no more room, and then the rest.
pub async fn go(caller: &mut Caller<'_>, work: &[Job]) -> Ended {
    let mut is_read = false;
    for job in work {
        let questions = job.questions();
        if matches!(job, Job::Reading(..)) && is_read {
            continue;
        }
        if matches!(job, Job::Debate(..)) {
            let run = caller.run();
            let is_new = |q: &&Q| run.stored(q.trace(), &q.key).expect("a trace").is_none();
            let sizes: Vec<u64> = questions.iter().filter(is_new).map(reserves).collect();
            if !caller.fits(Phase::Debate, &sizes).expect("the budget") {
                return match caller.held() {
                    Some(Stop::Paused(why)) => Ended::Paused(why),
                    _ => Ended::Done,
                };
            }
        }
        for q in &questions {
            match ask(caller, q).await {
                Asked::Good(_) => {}
                Asked::Stop(Stop::Share) => {
                    is_read = true;
                    break;
                }
                Asked::Stop(Stop::Paused(why)) => return Ended::Paused(why),
                Asked::Stop(Stop::Over(_)) => return Ended::Done,
                Asked::Stop(Stop::Retry) => return Ended::Retry,
                asked => panic!("{}: {asked:?}", q.key),
            }
        }
    }
    Ended::Done
}

fn reserves(q: &Q) -> u64 {
    let number = q.text.split_once("tokens=").expect("a size").1;
    let input = number[..number.find(' ').expect("more words")].parse::<u64>();
    input.expect("a number") + u64::from(q.limit)
}

pub fn limit(store: &Store, provider: ProviderId, [calls, tokens]: [Option<u64>; 2]) {
    let change = |unit, value| LimitChange {
        provider: provider.into(),
        unit,
        value,
    };
    let saved = store.save_daily_limits(&[
        change(LimitUnit::Calls, calls),
        change(LimitUnit::Tokens, tokens),
    ]);
    saved.expect("the limits are saved");
}

/// Calls of chats that ended now.
pub fn others(store: &Store, provider: ProviderId, calls: u64, tokens: u64) {
    row(store, provider, "wake", calls, tokens);
}

/// One row that stands for some calls and their tokens.
fn row(store: &Store, provider: ProviderId, role: &str, calls: u64, tokens: u64) {
    let call = ModelCall {
        provider: provider.into(),
        model: "m1".to_owned(),
        calls,
        attempts: calls,
        input_tokens: Some(tokens),
        output_tokens: Some(0),
        cached_input_tokens: None,
        cache_write_tokens: None,
        tokens_complete: true,
        role: role.to_owned(),
        owner: "task-1".to_owned(),
        chat_id: None,
        tier: None,
    };
    store.record_model_call(&call).expect("a row");
}
