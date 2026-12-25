//! One svapna home with dream state, a meter, the real provider over TF, the pause check and one clock for all of them.

use std::cell::RefCell;
use std::sync::{Arc, Mutex, Once, PoisonError};
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value, json};
use svapna_dream::{
    Ask, Asked, Caller, DreamError, DreamState, EndReason, Models, Parts, Pause, PauseCheck, Phase,
    Reply, Role, Run, Seams, Spent, Standing, Trace, Trigger,
};
use svapna_provider::{
    GeminiOptions, GeminiParts, GeminiProvider, Jitter, KeyEntry, KeyStore as _, MemoryKeyStore,
    Message, Part, TokioClock,
};
use svapna_store::layout::{meter_dir, usage_dir};
use svapna_store::{Clock, Store};

use crate::lab::{CH1, Home, KOLKATA, MARK, Seam, World, chat, day, object, time};
use crate::tf::{A, Tf};

/// Tue 22 Dec 2026, 22:05 in `Asia/Kolkata`, and the two nights the cases name.
pub const TUE_2205: &str = "2026-12-22T16:35:00.000Z";
pub const N21: &str = "2026-12-21";
pub const N22: &str = "2026-12-22";
pub const N23: &str = "2026-12-23";

pub const DREAM: &str = "gemini-helium";
pub const SKEPTIC: &str = "gemini-4-hydrogen";

/// A minute limit no question of these cases reaches, but for the one that is too large.
pub const TPM: u64 = 9_000_000;

/// The wall clock, which follows tokio's paused time.
pub struct Wall {
    base: SystemTime,
    origin: tokio::time::Instant,
}

impl Wall {
    pub fn new(start: &str) -> Self {
        Self {
            base: time(start),
            origin: tokio::time::Instant::now(),
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.origin.elapsed()
    }

    /// The local day tonight began on, worked out here and not by svapna (S1).
    pub fn night(&self) -> String {
        let since = self.now().duration_since(SystemTime::UNIX_EPOCH);
        let local = since.expect("after 1970") + Duration::from_mins(330);
        let shifted = SystemTime::UNIX_EPOCH + local - Duration::from_hours(22);
        svapna_store::rfc3339_utc(shifted)[..10].to_owned()
    }
}

impl Clock for Wall {
    fn now(&self) -> SystemTime {
        self.base + self.elapsed()
    }

    fn local_offset_seconds(&self, _at: SystemTime) -> i32 {
        KOLKATA
    }
}

/// What happened, in one row: checks, counts, requests, and the lines dream state put on disk.
#[derive(Clone)]
pub struct Order {
    seam: Seam,
    lines: Arc<Mutex<Vec<String>>>,
}

impl Order {
    fn new(seam: Seam) -> Self {
        Self {
            seam,
            lines: Arc::default(),
        }
    }

    pub fn add(&self, line: String) {
        let stored = self.seam.take();
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        lines.extend(
            stored
                .into_iter()
                .filter(|line| line.starts_with("appended ")),
        );
        if !line.is_empty() {
            lines.push(line);
        }
    }

    pub fn take(&self) -> Vec<String> {
        self.add(String::new());
        std::mem::take(&mut self.lines.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

type Say = Box<dyn FnMut(&str) -> Result<(), Pause> + Send>;

/// The scripted pause check.
pub struct Checks {
    say: Mutex<Say>,
    order: Order,
}

impl Checks {
    pub fn say(&self, say: impl FnMut(&str) -> Result<(), Pause> + Send + 'static) {
        *self.say.lock().unwrap_or_else(PoisonError::into_inner) = Box::new(say);
    }

    pub fn pause(&self, why: Pause) {
        self.say(move |_| Err(why));
    }

    pub fn clear(&self) {
        self.say(|_| Ok(()));
    }

    /// Only this model's provider isn't in the user's yes.
    pub fn not_agreed(&self, model: &'static str) {
        self.say(move |asked| {
            if asked == model {
                Err(Pause::Provider)
            } else {
                Ok(())
            }
        });
    }
}

impl PauseCheck for Checks {
    fn check(&self, model: &str) -> Result<(), Pause> {
        self.order.add(format!("check {model}"));
        (self.say.lock().unwrap_or_else(PoisonError::into_inner))(model)
    }
}

/// SEAM-RNG: this share of each random wait.
struct Share(f64);

impl Jitter for Share {
    fn sample(&self, max_seconds: f64) -> f64 {
        self.0 * max_seconds
    }
}

/// One question.
#[derive(Debug, Clone)]
pub struct Q {
    pub key: String,
    pub role: Role,
    pub phase: Phase,
    pub limit: u32,
    pub text: String,
}

impl Q {
    fn new(key: &str, role: Role, phase: Phase, input: u64, limit: u32) -> Self {
        let part = phase.as_str();
        Self {
            key: key.to_owned(),
            role,
            phase,
            limit,
            text: format!("{MARK} phase={part} tokens={input} key={key} end"),
        }
    }

    pub fn read(key: &str, input: u64, limit: u32) -> Self {
        Self::new(key, Role::Dream, Phase::Read, input, limit)
    }

    pub fn debate(key: &str, input: u64, limit: u32) -> Self {
        Self::new(key, Role::Dream, Phase::Debate, input, limit)
    }

    pub fn skeptic(key: &str, input: u64, limit: u32) -> Self {
        Self::new(key, Role::Skeptic, Phase::Debate, input, limit)
    }

    pub fn trace(&self) -> Trace {
        match self.phase {
            Phase::Read => Trace::Observations,
            Phase::Debate => Trace::Debates,
        }
    }
}

/// The standard calls: r1 to r4, g1, and a, s and v of any debate, such as `s2`; with their good answers.
pub fn call(key: &str) -> (Q, A) {
    match key {
        "r1" => (Q::read(key, 18_000, 16_000), A::Ok(18_000, 9_000)),
        "r2" => (Q::read(key, 20_000, 16_000), A::Ok(20_000, 10_000)),
        "r3" => (Q::read(key, 19_000, 16_000), A::Ok(19_000, 5_000)),
        "r4" => (Q::read(key, 5_000, 16_000), A::Ok(5_000, 2_000)),
        "g1" => (Q::read(key, 4_000, 8_000), A::Ok(4_000, 1_000)),
        _ if key.starts_with('a') => (Q::debate(key, 3_000, 8_000), A::Ok(3_000, 4_000)),
        _ if key.starts_with('s') => (Q::skeptic(key, 4_500, 8_000), A::Ok(4_500, 3_500)),
        _ if key.starts_with('v') => (Q::debate(key, 6_000, 8_000), A::Ok(6_000, 5_000)),
        _ => panic!("no standard call: {key}"),
    }
}

/// A debate's three reservations (D5 DB5).
pub const DEBATE: [u64; 3] = [11_000, 12_500, 14_000];

pub struct Rig {
    pub tf: Tf,
    pub checks: Arc<Checks>,
    pub order: Order,
    pub wall: Arc<Wall>,
    pub store: Arc<Store>,
    pub state: Arc<DreamState>,
    pub standing: Arc<Standing>,
    pub keys: MemoryKeyStore,
    pub models: Models,
    pub cap: u64,
    /// The one exception to CAP: a case where a count was off.
    pub over: bool,
    provider: Arc<GeminiProvider>,
    jitter: Arc<dyn Jitter>,
    seams: Seams,
    pub world: World,
    pub home: Home,
}

pub fn entry() -> KeyEntry {
    KeyEntry::gemini("0123456789ab")
}

impl Rig {
    pub fn new(label: &str) -> Self {
        Self::at(label, TUE_2205, 0.0)
    }

    /// With this start and this share of each random wait.
    pub fn at(label: &str, start: &str, share: f64) -> Self {
        DIAGNOSTICS.call_once(|| {
            tracing::subscriber::set_global_default(Diagnostics).expect("the only subscriber");
        });
        let home = Home::new(label);
        let mut seams = Seams::default();
        let world = home.starting_with(
            |opening| opening,
            |own| {
                seams = own.clone();
                own
            },
        );
        let _ = world.mem.status();
        let wall = Arc::new(Wall::new(start));
        let order = Order::new(world.seam.clone());
        let tf = Tf::new(Arc::clone(&wall), order.clone());
        let keys = MemoryKeyStore::new();
        keys.set(&entry(), &"lab".to_owned().into()).expect("a key");
        let jitter: Arc<dyn Jitter> = Arc::new(Share(share));
        let input_tpm = [DREAM, SKEPTIC].map(|model| (model.to_owned(), TPM));
        let provider = GeminiProvider::new(GeminiParts {
            transport: Arc::new(tf.clone()),
            keys: Arc::new(keys.clone()),
            entry: entry(),
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::clone(&jitter),
            options: GeminiOptions {
                input_tpm: input_tpm.into(),
            },
        });
        let checks = Arc::new(Checks {
            say: Mutex::new(Box::new(|_| Ok(()))),
            order: order.clone(),
        });
        let store = Store::with_clock(home.lab.home.clone(), wall.clone());
        let mut rig = Self {
            tf,
            checks,
            order,
            store: Arc::new(store),
            state: Arc::clone(&world.dreams),
            standing: Arc::default(),
            keys,
            models: Models {
                dream: DREAM.to_owned(),
                skeptic: SKEPTIC.to_owned(),
            },
            cap: 150_000,
            over: false,
            provider: Arc::new(provider),
            jitter,
            seams,
            wall,
            world,
            home,
        };
        rig.restart();
        rig
    }

    /// Another daemon on the same home: what was only in memory is gone.
    pub fn restart(&mut self) {
        self.standing = Arc::default();
        self.reopen();
    }

    /// The meter begins anew, since its totals grow with every day.
    pub fn drop_meter(&mut self) {
        let home = self.home.lab.home.clone();
        let _ = std::fs::remove_dir_all(usage_dir(&home));
        self.store = Arc::new(Store::with_clock(home, self.wall.clone()));
    }

    /// Dream state read from disk again, in the same daemon.
    pub fn reopen(&mut self) {
        let home = self.home.lab.home.clone();
        let (wall, mem) = (self.wall.clone(), Arc::clone(&self.world.mem));
        let state = DreamState::open_with(home, wall, mem, self.seams.clone());
        self.state = Arc::new(state);
    }

    /// What the pause check says now.
    pub fn checks_say(&self) -> Result<(), Pause> {
        self.checks.check(DREAM)
    }

    /// The open run, or a new one.
    pub fn begin(&self) -> Run {
        self.state.begin(Trigger::Schedule).expect("begin")
    }

    pub fn parts(&self) -> Parts {
        Parts {
            state: Arc::clone(&self.state),
            store: Arc::clone(&self.store),
            provider: self.provider.clone(),
            meter: svapna_store::Provider::Gemini,
            clock: Arc::new(TokioClock::new()),
            jitter: Arc::clone(&self.jitter),
            pause: self.checks.clone(),
            standing: Arc::clone(&self.standing),
        }
    }

    pub fn caller<'a>(&self, run: &'a Run) -> Caller<'a> {
        Caller::new(self.parts(), run, self.models.clone(), self.cap)
    }

    /// SPENT.
    pub fn spent(&self, night: &str) -> u64 {
        match self.state.spent(&day(night)).expect("spent") {
            Spent::Tokens(tokens) => tokens,
            Spent::Full => panic!("{night} was started fresh"),
        }
    }

    /// A dropped run that has used this much of a night.
    pub fn used(&self, night: &str, read: u64, debate: u64) {
        let run = self.begin();
        assert!(!run.resumed(), "a run is open");
        for (n, phase, cost) in [(1, "read", read), (2, "debate", debate)] {
            if cost > 0 {
                spend(&run, n, night, phase, cost, Some(cost));
            }
        }
        run.drop_run(EndReason::Cancelled).expect("drop");
    }

    /// Every meter row, oldest first.
    pub fn meter(&self) -> Vec<Value> {
        let dir = meter_dir(self.store.root());
        let Ok(files) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut files: Vec<_> = files.map(|file| file.expect("a file").path()).collect();
        files.sort();
        let texts = files
            .iter()
            .map(|file| std::fs::read_to_string(file).expect("rows"));
        texts
            .flat_map(|text| text.lines().map(str::to_owned).collect::<Vec<_>>())
            .map(|line| serde_json::from_str(&line).expect("a row"))
            .collect()
    }

    /// The run's lines of spending, in order, as `(key, line)`.
    pub fn lines(&self, run: &Run) -> Vec<(String, Value)> {
        let file = self.home.d().join("runs").join(run.id().as_str());
        let text = std::fs::read_to_string(file.join("debates.jsonl")).unwrap_or_default();
        let lines = text.lines().map(|line| {
            let line: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{line}: {e}"));
            (line["key"].as_str().expect("a key").to_owned(), line)
        });
        lines.filter(|(key, _)| key.starts_with("spend:")).collect()
    }

    /// How many `spend:end` lines the run has, by night.
    pub fn ends(&self, run: &Run) -> Vec<String> {
        let keys = self.lines(run).into_iter().map(|(key, _)| key);
        keys.filter_map(|key| key.strip_prefix("spend:end:").map(str::to_owned))
            .collect()
    }

    /// Fails unless both sums of a night are this.
    pub fn assert_spent(&self, what: &str, night: &str, tokens: u64) {
        assert_eq!(self.tf.cost(night).1, tokens, "{what}: TRUE");
        assert_eq!(self.spent(night), tokens, "{what}: SPENT");
    }

    /// CAP, ONE and QUIET, at the end of every case.
    pub fn finish(&self) {
        self.tf.assert_done();
        let mut nights: Vec<String> = self.tf.all().into_iter().map(|seen| seen.night).collect();
        nights.dedup();
        for night in nights {
            let (reading, cost) = self.tf.cost(&night);
            assert!(self.over || cost <= self.cap, "{night}: {cost}");
            assert!(
                self.over || reading <= self.cap * 2 / 3,
                "{night}: {reading}"
            );
            assert!(self.spent(&night) >= cost, "{night}: SPENT is below TRUE");
        }
        for row in self.meter() {
            assert!(!row.to_string().contains(MARK), "{row}");
        }
    }
}

/// One line of spending, and its real cost if it has one.
pub fn spend(run: &Run, n: u64, night: &str, phase: &str, reserved: u64, cost: Option<u64>) {
    let put = |key: String, fields: Value| {
        run.append(Trace::Debates, &key, &[], object(fields))
            .expect("a line");
    };
    let line = json!({ "night": night, "phase": phase, "reserved": reserved });
    put(format!("spend:{n}"), line);
    if let Some(cost) = cost {
        put(format!("spend:{n}:done"), json!({ "cost": cost }));
    }
}

fn keep(reply: &Reply) -> Option<Map<String, Value>> {
    (reply.text != "USELESS" && !reply.text.is_empty())
        .then(|| object(json!({ "text": reply.text, "finish": reply.finish })))
}

pub async fn ask(caller: &mut Caller<'_>, q: &Q) -> Asked {
    let asked = try_ask(caller, q).await;
    asked.unwrap_or_else(|e| panic!("{}: {e}", q.key))
}

pub async fn try_ask(caller: &mut Caller<'_>, q: &Q) -> Result<Asked, DreamError> {
    let messages = [Message {
        role: svapna_provider::Role::User,
        parts: vec![Part::Text {
            text: q.text.clone(),
            provider: None,
        }],
    }];
    let chats = [chat(CH1)];
    let ask = Ask {
        role: q.role,
        phase: q.phase,
        trace: q.trace(),
        key: &q.key,
        chats: &chats,
        system: "DREAM-TEXT system",
        messages: &messages,
        thinking: Some("medium"),
        output_limit: q.limit,
        schema: None,
    };
    caller.ask(&ask, &keep).await
}

pub fn good(asked: &Asked) -> bool {
    matches!(asked, Asked::Good(_))
}

impl Rig {
    /// Asks standard calls that must all be answered.
    pub async fn go(&self, caller: &mut Caller<'_>, keys: &[&str]) {
        for key in keys {
            let (q, answer) = call(key);
            self.tf.answer([answer]);
            let asked = ask(caller, &q).await;
            assert!(good(&asked), "{key}: {asked:?}");
        }
    }

    /// Asks one standard call with these answers.
    pub async fn with(
        &self,
        caller: &mut Caller<'_>,
        key: &str,
        answers: impl IntoIterator<Item = A>,
    ) -> Asked {
        self.tf.answer(answers);
        ask(caller, &call(key).0).await
    }
}

thread_local! {
    static LINES: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// The process's one subscriber: with one for each thread, tests that run beside each other could turn a line off.
struct Diagnostics;

static DIAGNOSTICS: Once = Once::new();

/// Keeps this thread's diagnostics lines from now on.
pub fn listen() {
    LINES.set(Some(Vec::new()));
}

/// Every field of every line since `listen`.
pub fn heard() -> Vec<String> {
    LINES.take().expect("listen comes first")
}

struct Fields(String);

impl tracing::field::Visit for Fields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        use std::fmt::Write as _;
        let _ = write!(self.0, "{}={value:?} ", field.name());
    }
}

impl tracing::Subscriber for Diagnostics {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        LINES.with_borrow_mut(|lines| {
            if let Some(lines) = lines {
                let mut fields = Fields(String::new());
                event.record(&mut fields);
                lines.push(fields.0);
            }
        });
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}
