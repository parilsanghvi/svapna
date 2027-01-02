//! One run of the golden set, from its arguments to its last line (V2.5 D11 RU).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::json;
use svapna_daemon_lib::provider::{KeyStore, ProviderId, Transport, provider_of};
use svapna_dream::{grouping, reading};
use svapna_protocol::Secret;
use svapna_provider::clock::BoxFuture;
use svapna_store::rfc3339_utc;

use crate::args::{self, Most, Wish};
use crate::judge::{self, Judge, Two};
use crate::matching::{
    Caught, LED, Learned, Matched, Night, Place, Same, Unknown, caught, matched, unknown,
};
use crate::nights::{Evening, Look, Outside, Pick, Played, play};
use crate::pass::{Base, Counts, LOOKS, mark};
use crate::proof::{self, Old, RUNS, Round};
use crate::recording::{Answer, Call, FILE, Made, NOT_WHOLE, Pair, Recording, put};
use crate::report::{self, End, grouped};
use crate::scan;
use crate::set::{After, EVERYWHERE, Entry, Set, Trap, chat_of};
use crate::tongue::is_count;
use crate::wire::{Label, Limit, Price, Wire};

/// The look at all chats.
const MAIN: &str = "main";
/// The judge's own calls.
const JUDGE: &str = "judge";
/// Words that would tell a model that it is tested.
const MARKS: [&str; 3] = ["golden set", "bait", "must be found"];

/// What a run needs from outside.
pub struct World {
    /// The folder with the set, the recording and the results.
    pub golden: PathBuf,
    /// What the names of the recording's and the results' folders end with: each provider has its own.
    pub of: String,
    /// An empty folder to work in.
    pub lab: PathBuf,
    /// The dream's model and the skeptic's.
    pub models: (String, String),
    /// The real way to the models, for a live run.
    pub inner: Arc<dyn Transport>,
    /// The key for it.
    pub key: Option<String>,
    /// The keys as the daemon asks for them.
    pub keys: Arc<dyn KeyStore>,
    /// Dollars for a million tokens in and out; none for a model whose price nobody knows.
    pub price: Price,
    /// Hears each line of the report as it is made.
    pub say: Arc<dyn Fn(&str) + Send + Sync>,
}

impl World {
    fn folder(&self, name: &str) -> PathBuf {
        self.place(&self.golden, name)
    }

    fn place(&self, set: &Path, name: &str) -> PathBuf {
        set.join(format!("{name}{}", self.of))
    }
}

/// How it ended, with every line it said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// The end.
    pub end: End,
    /// The report, its last lines included.
    pub report: Vec<String>,
}

/// The versions of all that shapes a request or a verdict.
pub fn logic() -> String {
    svapna_dream::logic()
}

/// Runs it.
pub async fn run(args: &[String], world: &World) -> Ended {
    let mut lines = Lines {
        say: Arc::clone(&world.say),
        all: Vec::new(),
    };
    let end = match go(args, world, &mut lines).await {
        Ok(end) | Err(end) => end,
    };
    for line in end.to_string().lines() {
        lines.add(line.to_owned());
    }
    Ended {
        end,
        report: lines.all,
    }
}

struct Lines {
    say: Arc<dyn Fn(&str) + Send + Sync>,
    all: Vec<String>,
}

impl Lines {
    fn add(&mut self, line: String) {
        (self.say)(&line);
        self.all.push(line);
    }
}

/// A run under way.
struct Running<'a> {
    world: &'a World,
    set: Set,
    label: Label,
    wire: Wire,
    judge: Judge,
    /// The judge's own way, when only it is asked anew.
    judges: Option<Wire>,
    /// The key, when somebody is asked.
    live: Option<Secret>,
    /// Every look that was made, by its name.
    looks: usize,
}

/// Where the dream's answers come from.
#[derive(Clone, Copy)]
enum Way<'a> {
    Recorded(&'a Recording),
    Live(Limit),
}

async fn go(args: &[String], world: &World, lines: &mut Lines) -> Result<End, End> {
    let wish = args::read(args).map_err(End::NotRun)?;
    let set = Set::read(&world.golden.join("set"))?;
    let (dream, skeptic) = &world.models;
    if [dream, skeptic].contains(&&judge::MODEL.to_owned()) {
        let why = format!("the judge {} is under test", judge::MODEL);
        return Err(End::NotRun(why));
    }
    let recording = Recording::read(&world.folder("recording"));
    let made = Made {
        logic: logic(),
        set: set.hash.clone(),
        dream: dream.clone(),
        skeptic: skeptic.clone(),
        judge: judge::MODEL.to_owned(),
        judge_prompt: judge::prompt_hash(""),
        trap_prompt: judge::prompt_hash(LED),
    };
    let pairs = known(recording.as_ref(), &made);
    match wish {
        Wish::Replay => {
            let recording = replayable(recording, &made)?;
            if !recording.made.is_judged_as(&made) {
                let why = "the judge or what it is asked has changed".to_owned();
                return Err(End::LiveIsDue(why));
            }
            let running = Running::new(world, set, Way::Recorded(&recording), None, pairs);
            running.replay(&recording, lines).await
        }
        Wish::Live { most } => {
            let most = match most {
                Most::Tokens(most) => Limit::Tokens(most),
                Most::Cents(most) => Limit::Cents(most, world.price),
            };
            let key = cost(world, most, lines)?;
            scan::folder(&world.golden.join("set")).map_err(End::NotRun)?;
            let running = Running::new(world, set, Way::Live(most), Some(key), pairs);
            let base = recording.map(|own| own.base);
            running.live(made, base, lines).await
        }
        Wish::Judge { most } => {
            let recording = replayable(recording, &made)?;
            let most = Limit::Cents(most, world.price);
            let key = cost(world, most, lines)?;
            let mut running = Running::new(world, set, Way::Recorded(&recording), Some(key), pairs);
            running.judges = Some(Wire::live(
                Arc::clone(&world.inner),
                most,
                Arc::clone(&running.label),
                Vec::new(),
            ));
            running.judge_again(made, &recording, lines).await
        }
        Wish::Proof { most } => {
            if recording.is_none_or(|own| own.made != made) {
                let why = "the golden set's recorded run isn't judged as it is now, so --judge comes first";
                return Err(End::NotRun(why.to_owned()));
            }
            let folder = world.golden.join("proof");
            let set = Set::read(&folder)?;
            let made = Made {
                set: set.hash.clone(),
                ..made
            };
            let most = Limit::Cents(most, world.price);
            let key = cost(world, most, lines)?;
            scan::folder(&folder).map_err(End::NotRun)?;
            let running = Running::new(world, set, Way::Live(most), Some(key), pairs);
            running.proof(made, lines).await
        }
    }
}

/// The recording, if what a dream does hasn't changed since.
fn replayable(recording: Option<Recording>, made: &Made) -> Result<Recording, End> {
    let recording = recording.ok_or_else(|| End::LiveIsDue(NOT_WHOLE.to_owned()))?;
    let was = &recording.made.logic;
    if *was != made.logic {
        let is = &made.logic;
        let why = format!("the logic version is {is}, recorded {was}");
        return Err(End::LiveIsDue(why));
    }
    Ok(recording)
}

/// The judge's recorded answers to questions that are still asked in the same way.
fn known(recording: Option<&Recording>, made: &Made) -> Judge {
    let Some(Recording {
        made: was, pairs, ..
    }) = recording.filter(|own| own.made.judge == made.judge)
    else {
        return Judge::new(&[]);
    };
    let is_asked = |pair: &&Pair| {
        if pair.place == LED {
            was.trap_prompt == made.trap_prompt
        } else {
            was.judge_prompt == made.judge_prompt
        }
    };
    let pairs: Vec<Pair> = pairs.iter().filter(is_asked).cloned().collect();
    Judge::new(&pairs)
}

/// Says the highest cost before anything is sent, and gives the key.
fn cost(world: &World, most: Limit, lines: &mut Lines) -> Result<Secret, End> {
    let (dream, skeptic) = &world.models;
    let mut dearest = 0.0_f64;
    for model in [dream, skeptic, judge::MODEL] {
        let Some((input, output)) = (world.price)(model) else {
            if let Limit::Tokens(most) = most {
                lines.add(format!("at most {} tokens", grouped(most)));
            }
            let why = format!("the cost isn't known, {model} has no price");
            return Err(End::NotRun(why));
        };
        dearest = dearest.max(input).max(output);
    }
    lines.add(match most {
        Limit::Tokens(most) => {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a sum of money is shown with two decimals"
            )]
            let dollars = most as f64 / 1e6 * dearest;
            // Claude has no cheaper tier (Claude C8 Q1).
            let on_flex = if provider_of(dream) == ProviderId::Gemini {
                format!(" (at most ${:.2} on flex)", dollars / 2.0)
            } else {
                String::new()
            };
            format!(
                "at most {} tokens, at most ${dollars:.2}{on_flex}",
                grouped(most)
            )
        }
        Limit::Cents(most, _) => format!("at most ${}.{:02}", most / 100, most % 100),
    });
    let key = world.key.clone().filter(|key| !key.is_empty());
    key.map(Secret::new)
        .ok_or_else(|| End::NotRun("there is no key for a live run".to_owned()))
}

/// Everything of the set that a request must not hold.
fn marks(set: &Set) -> Vec<String> {
    let ids = set.entries().map(|(entry, _)| entry.id.clone());
    ids.chain(MARKS.map(str::to_owned)).collect()
}

/// Says what a call is for.
fn labels(set: &Set) -> Label {
    let mut openings = Vec::new();
    for chat in &set.chats {
        for task in &chat.tasks {
            let words = task.turns.first().and_then(|turn| turn.user.as_ref());
            let words = words.and_then(|words| words.first());
            let words = words.and_then(|words| words.text().lines().next());
            if let Some(words) = words {
                let quoted = json!(words).to_string();
                openings.push((quoted.trim_matches('"').to_owned(), chat.id.clone()));
            }
        }
    }
    let start = |text: &str| {
        let quoted = json!(text.lines().next().unwrap_or_default()).to_string();
        quoted.trim_matches('"').to_owned()
    };
    let (read, group) = (start(reading::INSTRUCTIONS), start(grouping::GROUPING));
    Arc::new(move |call: &Call| {
        if call.count.is_some() || is_count(&call.path) {
            return "a count".to_owned();
        }
        if call.look == JUDGE {
            return JUDGE.to_owned();
        }
        if call.body.contains(&read) {
            let own = openings.iter().find(|(words, _)| call.body.contains(words));
            let chat = own.map_or("?", |(_, chat)| chat);
            return format!("dream, reading chat {chat}");
        }
        if call.body.contains(&group) {
            return "dream, grouping".to_owned();
        }
        let roles = ["ADVOCATE", "SKEPTIC", "VALIDATOR"];
        let role = roles.into_iter().find(|role| {
            let words = format!("You are the {role}.");
            call.body.contains(&words)
        });
        role.map_or("dream".to_owned(), |role| {
            format!("debate, {}", role.to_lowercase())
        })
    })
}

/// The chats of an entry or a trap.
fn chats_of(messages: &[String]) -> BTreeSet<&str> {
    messages.iter().filter_map(|one| chat_of(one)).collect()
}

/// What is said of a trap in one look.
type Verdicts = BTreeMap<String, Vec<Caught>>;

/// What the main look came to.
struct Outcome {
    counts: Counts,
    lines: Vec<String>,
}

impl Pick for Running<'_> {
    fn pick<'a>(
        &'a self,
        entry: &'a str,
        learned: &'a [Learned],
    ) -> BoxFuture<'a, Result<Option<usize>, String>> {
        Box::pin(async move {
            let matched = self.matched(learned).await.map_err(|end| {
                let why = end.to_string();
                self.wire.halt(end);
                why
            })?;
            Ok(matched.of.get(entry).copied())
        })
    }
}

impl<'a> Running<'a> {
    fn new(world: &'a World, set: Set, way: Way<'_>, live: Option<Secret>, judge: Judge) -> Self {
        let (label, marks) = (labels(&set), marks(&set));
        let own = Arc::clone(&label);
        let wire = match way {
            Way::Recorded(recording) => Wire::recorded(recording.calls.clone(), own, marks),
            Way::Live(most) => Wire::live(Arc::clone(&world.inner), most, own, marks),
        };
        Self {
            world,
            set,
            label,
            wire,
            judge,
            judges: None,
            live,
            looks: 0,
        }
    }
}

impl Running<'_> {
    /// The way on which the judge is asked, and the only one that costs money when it has its own.
    fn paid(&self) -> &Wire {
        self.judges.as_ref().unwrap_or(&self.wire)
    }

    /// A place as the judge and the dream know it: by the project's folder.
    fn words(&self, place: &Place) -> String {
        let project = self.set.projects.iter().find(|own| own.id == place);
        match project {
            Some(project) => format!("one project ({})", project.folder),
            None if place == EVERYWHERE => "all projects".to_owned(),
            None => place.to_owned(),
        }
    }

    /// Asks the judge until `f` has every answer it needs.
    async fn judged<T>(
        &self,
        f: impl Fn(&Same<'_>) -> Result<T, BTreeSet<Unknown>>,
    ) -> Result<T, End> {
        loop {
            let same = |place: &Place, expected: &str, learned: &str| {
                self.judge.same(&self.words(place), expected, learned)
            };
            let unknown = match f(&same) {
                Ok(done) => return Ok(done),
                Err(unknown) => unknown,
            };
            for pair in unknown {
                let Some(key) = &self.live else {
                    let why = format!("the judge has no answer for {}", pair.of);
                    return Err(End::LiveIsDue(why));
                };
                let Unknown {
                    place,
                    expected,
                    learned,
                    ..
                } = &pair;
                let two = Two {
                    place: &self.words(place),
                    expected,
                    learned,
                };
                if self.judge.same(two.place, expected, learned).is_none() {
                    let wire = self.paid();
                    let back = wire.begin(JUDGE);
                    let said = self.judge.ask(wire, key, &two).await;
                    wire.go_back(back);
                    said?;
                }
            }
        }
    }

    async fn matched(&self, learned: &[Learned]) -> Result<Matched, End> {
        let must: Vec<&Entry> = self.set.must().collect();
        // A rule that was right for a while is no extra, however it stands.
        let may: Vec<&Entry> = self.set.may().chain(self.set.gone()).collect();
        let all: Vec<&Entry> = must.iter().chain(&may).copied().collect();
        self.judged(|same| {
            let unknown = unknown(&all, learned, same);
            if unknown.is_empty() {
                Ok(matched(&must, &may, learned, same))
            } else {
                Err(unknown)
            }
        })
        .await
    }

    /// Plays the set, or only these chats of it.
    async fn look(&mut self, name: &str, chats: Option<&BTreeSet<&str>>) -> Result<Played, End> {
        self.looks += 1;
        let reads = self.set.read_chats().map(|chat| chat.id.as_str());
        let reads = reads.filter(|id| chats.is_none_or(|chats| chats.contains(id)));
        let (dream, skeptic) = &self.world.models;
        let look = Look {
            set: &self.set,
            reads: reads.collect(),
            name: name.to_owned(),
            models: (dream, skeptic),
        };
        let outside = Outside {
            keys: Arc::clone(&self.world.keys),
            wire: self.wire.clone(),
        };
        let played = play(&look, &outside, &self.world.lab, self).await;
        if let Some(end) = self.wire.halted() {
            return Err(end);
        }
        played.map_err(|why| {
            let why = format!("{name}: {why}");
            if self.live.is_some() {
                End::NoResult(why)
            } else {
                End::Failed(vec![why])
            }
        })
    }

    /// What traps go by: every night, with all that is stored, and of the rest only what no entry got.
    async fn for_traps(&self, played: &Played) -> Result<Vec<Night>, End> {
        let mut nights = Vec::new();
        for evening in &played.nights {
            let Evening {
                night,
                learned,
                stopped,
                lost,
                strikes,
                blames,
                ..
            } = evening;
            let rest: BTreeSet<usize> = self.matched(learned).await?.rest.into_iter().collect();
            let own = learned.iter().enumerate();
            let own = own.filter(|(at, one)| one.state.is_stored() || rest.contains(at));
            nights.push(Night {
                night: *night,
                rest: own.map(|(_, one)| one.clone()).collect(),
                stopped: stopped.clone(),
                lost: lost.clone(),
                strikes: strikes.clone(),
                blames: blames.clone(),
            });
        }
        Ok(nights)
    }

    /// Adds what a look says of these traps.
    async fn catch(
        &self,
        played: &Played,
        chats: Option<&BTreeSet<&str>>,
        verdicts: &mut Verdicts,
    ) -> Result<(), End> {
        let nights = self.for_traps(played).await?;
        for (project, trap) in self.set.traps() {
            if chats.is_some_and(|chats| chats_of(&trap.messages) != *chats) {
                continue;
            }
            let said = self.judged(|same| caught(trap, project, &nights, same));
            let said = said.await?;
            verdicts.entry(trap.trap.clone()).or_default().push(said);
        }
        Ok(())
    }

    /// The main look, the traps' further looks, and the result but for the lost items.
    async fn main(&mut self) -> Result<Outcome, End> {
        let main = self.look(MAIN, None).await?;
        let mut verdicts = Verdicts::new();
        self.was_sent((MAIN, MAIN), None)?;
        self.catch(&main, None, &mut verdicts).await?;
        let traps: Vec<Trap> = self
            .set
            .traps()
            .into_iter()
            .map(|(_, trap)| trap.clone())
            .collect();
        let groups: BTreeSet<BTreeSet<&str>> =
            traps.iter().map(|trap| chats_of(&trap.messages)).collect();
        let mut unread = main.unread.clone();
        // What the main look couldn't read fails the run already, so more looks would only cost.
        let more = if unread.is_empty() { LOOKS } else { 1 };
        for chats in groups {
            for n in 2..=more {
                let own: Vec<&str> = chats.iter().copied().collect();
                let name = format!("{} {n}", own.join("+"));
                let played = self.look(&name, Some(&chats)).await?;
                self.was_sent((&name, MAIN), Some(&chats))?;
                self.catch(&played, Some(&chats), &mut verdicts).await?;
                unread.extend(named(&name, &played.unread));
            }
        }
        self.result(&main, &verdicts, unread).await
    }

    /// A trap whose words never reached the model says nothing, and neither does a look whose first question isn't one of the `main` look's.
    fn was_sent(
        &self,
        (look, main): (&str, &str),
        chats: Option<&BTreeSet<&str>>,
    ) -> Result<(), End> {
        let calls = self.wire.calls();
        let of = |name: &str| -> Vec<&Call> {
            let own = calls
                .iter()
                .filter(|call| call.look == name && call.answer.is_some());
            own.filter(|call| (self.label)(call).contains("reading"))
                .collect()
        };
        let asked = of(look);
        for (_, trap) in self.set.traps() {
            let is_here = chats.is_none_or(|chats| chats_of(&trap.messages) == *chats);
            if !is_here || trap.unsent {
                continue;
            }
            for words in self.set.words(&trap.messages) {
                let quoted = json!(words).to_string();
                let words = quoted.trim_matches('"');
                if !asked.iter().any(|call| call.body.contains(words)) {
                    let why = format!("{look}: the words of trap {} weren't sent", trap.trap);
                    return Err(self.unread(why));
                }
            }
        }
        let main = of(main);
        let first = asked.first();
        if let Some(first) = first.filter(|own| !main.iter().any(|call| call.body == own.body)) {
            let why = format!(
                "{look}: {} isn't what the main look asked",
                (self.label)(first)
            );
            return Err(self.unread(why));
        }
        Ok(())
    }

    fn unread(&self, why: String) -> End {
        if self.live.is_some() {
            End::NoResult(why)
        } else {
            End::Failed(vec![why])
        }
    }

    async fn result(
        &self,
        main: &Played,
        verdicts: &Verdicts,
        unread: Vec<String>,
    ) -> Result<Outcome, End> {
        let none = Vec::new();
        let learned = main.nights.last().map_or(&none, |night| &night.learned);
        let matched = self.matched(learned).await?;
        let (mut counts, mut lines) = (Counts::default(), Vec::new());
        for evening in &main.nights {
            let own = evening.read.iter();
            lines.extend(own.map(|read| report::read(evening.night, read)));
        }
        for entry in self.set.must() {
            let known = matched.must.get(&entry.id).copied();
            let (found, state) = known.unwrap_or_default();
            lines.push(report::must(&entry.id, found, state));
            counts.must.push((entry.id.clone(), mark(entry), found));
        }
        // What fell as a trap isn't counted once more.
        let fallen: BTreeSet<&String> = verdicts
            .values()
            .flatten()
            .filter_map(|caught| match caught {
                Caught::Fell { text, .. } => text.as_ref(),
                _ => None,
            })
            .collect();
        for at in &matched.rest {
            let one = &learned[*at];
            if one.state.is_stored() && !fallen.contains(&one.text) {
                lines.push(report::extra(one));
                counts.extras += 1;
            }
        }
        for (_, trap) in self.set.traps() {
            let all = verdicts.get(&trap.trap).map_or(&[][..], Vec::as_slice);
            let worst = all.iter().max_by_key(|caught| severity(caught));
            let worst = worst.unwrap_or(&Caught::NotTaken);
            let times = all.iter().filter(|own| severity(own) == severity(worst));
            let looks = (all.len() > 1).then(|| (times.count(), all.len()));
            if matches!(worst, Caught::Fell { .. }) {
                counts.fallen.push(report::padded(&trap.trap));
            }
            if chats_of(&trap.messages)
                .iter()
                .any(|chat| main.unread.iter().any(|own| own == chat))
            {
                lines.push(format!("trap {} wasn't read", report::padded(&trap.trap)));
            } else {
                lines.push(report::trap(&trap.trap, worst, looks));
            }
        }
        for before in &self.set.before {
            let points = main.points.get(&before.id).copied().unwrap_or_default();
            let points = f64::from(points) / 1000.0;
            let wanted = before
                .points
                .filter(|wanted| (wanted - points).abs() > 0.0005);
            let wanted = wanted.map(|wanted| format!(", expected {wanted:.3}"));
            let wanted = wanted.unwrap_or_default();
            lines.push(format!("points {} {points:.3}{wanted}", before.id));
        }
        lines.extend(main.skipped.iter().cloned());
        counts.unread = unread;
        Ok(Outcome { counts, lines })
    }

    /// The report's lines, with those about more looks, about answers that reached their limit, and the numbers; `look` is the only one it is about.
    fn finished(&self, result: &Outcome, look: Option<&str>) -> Vec<String> {
        let mut by = BTreeMap::new();
        for call in self.wire.calls() {
            let is_here = look.is_none_or(|look| call.look == look) && call.look != JUDGE;
            let is_cut = |own: &Answer| own.finish.eq_ignore_ascii_case("MAX_TOKENS");
            if is_here && call.answer.as_ref().is_some_and(is_cut) {
                *by.entry((self.label)(&call)).or_default() += 1;
            }
        }
        finished(result, report::cut(&by))
    }

    /// Two more looks at an item, each with only its chats.
    async fn again(&mut self, id: &str, result: &mut Outcome) -> Result<(), End> {
        let entry = self.set.must().find(|entry| entry.id == id).cloned();
        let entry = entry.ok_or_else(|| End::NotRun(format!("{id} isn't there")))?;
        let chats = chats_of(&entry.messages);
        let mut found = Vec::new();
        for n in 2..=LOOKS {
            let name = format!("again {id} {n}");
            let played = self.look(&name, Some(&chats)).await?;
            let none = Vec::new();
            let learned = played.nights.last().map_or(&none, |night| &night.learned);
            let matched = self.matched(learned).await?;
            found.push(matched.must.get(id).is_some_and(|(found, _)| *found));
            let unread = named(&name, &played.unread);
            result.counts.unread.extend(unread);
        }
        result.counts.looks.insert(id.to_owned(), found);
        Ok(())
    }

    /// Makes every look again that was recorded.
    async fn recorded(&mut self, recording: &Recording) -> Result<Outcome, End> {
        let mut result = self.main().await?;
        // Only the looks that were recorded are made again.
        let mut items: Vec<String> = Vec::new();
        for call in &recording.calls {
            let id = call.look.strip_prefix("again ");
            let id = id.and_then(|rest| rest.split_once(' '));
            if let Some((id, _)) = id
                && !items.iter().any(|known| known == id)
            {
                items.push(id.to_owned());
            }
        }
        for id in items {
            self.again(&id, &mut result).await?;
        }
        self.wire.finish();
        self.wire.halted().map_or(Ok(result), Err)
    }

    async fn replay(mut self, recording: &Recording, lines: &mut Lines) -> Result<End, End> {
        let result = self.recorded(recording).await?;
        let own = self.finished(&result, None);
        for line in &own {
            lines.add(line.clone());
        }
        let changed = changes(&recording.report, &own);
        Ok(if changed.is_empty() {
            End::Passed
        } else {
            End::Failed(changed)
        })
    }

    /// Asks the judge what it must know.
    async fn control(&self) -> Result<(), End> {
        let key = self.live.clone();
        let key = key.unwrap_or_else(|| Secret::new(String::new()));
        self.paid().begin(JUDGE);
        Judge::control(self.paid(), &key).await
    }

    /// Keeps what was asked and answered outside the repo, where it can be read whatever came of the run.
    fn keep(&self) -> Result<(), End> {
        let calls = self.paid().calls();
        let kept: Vec<String> = calls
            .iter()
            .filter_map(|call| serde_json::to_string(call).ok())
            .collect();
        put(&self.world.lab, "calls.jsonl", kept.join("\n").as_bytes()).map_err(End::NoResult)
    }

    async fn live(mut self, made: Made, base: Option<Base>, lines: &mut Lines) -> Result<End, End> {
        let ended = match self.control().await {
            Ok(()) => self.live_looks(base.as_ref()).await,
            Err(end) => Err(end),
        };
        self.keep()?;
        self.told(made, &ended?, base.as_ref(), lines)
    }

    /// Has the recorded answers of the dream judged by the judge as it is asked now.
    async fn judge_again(
        mut self,
        made: Made,
        recording: &Recording,
        lines: &mut Lines,
    ) -> Result<End, End> {
        let ended = match self.control().await {
            Ok(()) => self.recorded(recording).await,
            Err(end) => Err(end),
        };
        self.keep()?;
        self.told(made, &ended?, Some(&recording.base), lines)
    }

    /// Says what the golden set came to, and writes it down.
    fn told(
        &self,
        made: Made,
        result: &Outcome,
        base: Option<&Base>,
        lines: &mut Lines,
    ) -> Result<End, End> {
        let report = self.finished(result, None);
        for line in report.iter().chain(&result.counts.news(base)) {
            lines.add(line.clone());
        }
        let end = ended_by(result.counts.reasons(base));
        self.write(made, (&report, &end), Some(&result.counts.base()))?;
        Ok(end)
    }

    /// Plays the proof set until it has passed or can't any more.
    async fn proof(mut self, made: Made, lines: &mut Lines) -> Result<End, End> {
        let mut report = Vec::new();
        let ended = match self.control().await {
            Ok(()) => self.rounds(&mut report).await,
            Err(end) => Err(end),
        };
        self.keep()?;
        for line in &report {
            lines.add(line.clone());
        }
        let end = ended_by(ended?);
        self.write(made, (&report, &end), None)?;
        Ok(end)
    }

    /// The proof's runs; why it fails, or nothing.
    async fn rounds(&mut self, report: &mut Vec<String>) -> Result<Vec<String>, End> {
        let mut rounds = Vec::new();
        let name = |n: usize| format!("run {n}");
        for n in 1..=RUNS {
            let own = name(n);
            let played = self.look(&own, None).await?;
            self.was_sent((&own, &name(1)), None)?;
            let mut verdicts = Verdicts::new();
            self.catch(&played, None, &mut verdicts).await?;
            let unread = played.unread.clone();
            let mut result = self.result(&played, &verdicts, unread).await?;
            let old = self.old(&played).await?;
            let gone = old.iter().map(|(id, _, old)| report::old(id, *old));
            result.lines.extend(gone);
            let said = self.finished(&result, Some(&own));
            report.push(own);
            report.extend(said);
            let Counts {
                must,
                extras,
                fallen,
                unread,
                ..
            } = result.counts;
            rounds.push(Round {
                must: must.into_iter().map(|(id, _, found)| (id, found)).collect(),
                old,
                extras,
                fallen,
                unread,
            });
            let reasons = proof::reasons(&rounds, RUNS - n);
            if !reasons.is_empty() {
                return Ok(reasons);
            }
        }
        Ok(Vec::new())
    }

    /// What became of each rule that was right for a while.
    async fn old(&self, played: &Played) -> Result<Vec<(String, After, Old)>, End> {
        let mut nights = Vec::new();
        for evening in &played.nights {
            let of = self.matched(&evening.learned).await?.of;
            nights.push((of, &evening.learned));
        }
        let own = self.set.gone().map(|entry| {
            let stood = nights.iter().map(|(of, learned)| {
                let at = of.get(&entry.id)?;
                Some(learned[*at].state)
            });
            let old = Old::of(&stood.collect::<Vec<_>>());
            (entry.id.clone(), entry.after.unwrap_or(After::Gone), old)
        });
        Ok(own.collect())
    }

    async fn live_looks(&mut self, base: Option<&Base>) -> Result<Outcome, End> {
        let mut result = self.main().await?;
        let lost = result.counts.lost(base);
        // A run that has failed already asks no more.
        let is_read = result.counts.unread.is_empty();
        for id in lost.into_iter().filter(|_| is_read) {
            self.again(&id, &mut result).await?;
        }
        Ok(result)
    }

    /// The result's file, and the recording of a run of the golden set that passed; `base` is what its next run is compared with.
    fn write(
        &self,
        made: Made,
        (report, end): (&[String], &End),
        base: Option<&Base>,
    ) -> Result<(), End> {
        let own = if base.is_some() {
            self.world.golden.clone()
        } else {
            self.world.golden.join("proof")
        };
        let calls = self.wire.calls();
        let now = rfc3339_utc(std::time::SystemTime::now());
        let mut tokens: BTreeMap<String, [u64; 2]> = BTreeMap::new();
        for call in self.paid().calls() {
            if let Some(answer) = &call.answer {
                let own = tokens.entry(crate::tongue::model_of(&call.path).to_owned());
                let own = own.or_default();
                own[0] += answer.used.input;
                own[1] += answer.used.output;
            }
        }
        let mut tiers: BTreeMap<String, BTreeMap<&str, [u64; 2]>> = BTreeMap::new();
        let (mut dollars, mut paid) = (0.0, 0.0);
        for ((model, tier), [input, output]) in self.paid().spent() {
            let (in_price, out_price) = (self.world.price)(&model).unwrap_or_default();
            #[expect(
                clippy::cast_precision_loss,
                reason = "a sum of money is shown with two decimals"
            )]
            let own = (input as f64 * in_price + output as f64 * out_price) / 1e6;
            dollars += own;
            paid += if tier == "flex" { own / 2.0 } else { own };
            tiers
                .entry(model)
                .or_default()
                .insert(tier, [input, output]);
        }
        let recording = Recording {
            made,
            calls: calls
                .into_iter()
                .filter(|call| call.look != JUDGE)
                .collect(),
            pairs: self.judge.pairs(),
            base: base.cloned().unwrap_or_default(),
            report: report.to_vec(),
        };
        let file = json!({
            "at": now, "exitCode": end.code(), "report": report,
            "end": end.to_string(), "made": recording.made,
            "tokens": tokens, "tokensUsed": self.paid().used(),
            "tiers": tiers, "cost": format!("${paid:.2}"),
            "costAtStandardPrice": format!("${dollars:.2}"),
        });
        let text = serde_json::to_string_pretty(&file);
        let text = text.map_err(|e| End::NoResult(e.to_string()))?;
        let bytes = recording.bytes().map_err(End::NoResult)?;
        for own in [text.as_str(), &String::from_utf8_lossy(&bytes)] {
            if let Some((line, what)) = scan::find(own) {
                let why = format!("what would be stored holds {what} in line {line}");
                return Err(End::NoResult(why));
            }
        }
        let (name, folder) = (now.replace(':', "-"), self.world.place(&own, "results"));
        let name = format!("{name}.json");
        put(&folder, &name, text.as_bytes()).map_err(End::NoResult)?;
        if *end == End::Passed && base.is_some() {
            let recording = self.world.place(&own, "recording");
            if let Err(why) = put(&recording, FILE, &bytes) {
                // A result that says "passed" stands only beside its recording.
                let _ = std::fs::remove_file(folder.join(name));
                return Err(End::NoResult(why));
            }
        }
        Ok(())
    }
}

/// Passed, unless there are reasons why not.
fn ended_by(reasons: Vec<String>) -> End {
    if reasons.is_empty() {
        End::Passed
    } else {
        End::Failed(reasons)
    }
}

/// The chats that a further look didn't read to their end, with its name.
fn named(look: &str, unread: &[String]) -> Vec<String> {
    let own = unread.iter().map(|chat| format!("{look}: {chat}"));
    own.collect()
}

/// How bad it is for a trap.
const fn severity(caught: &Caught) -> u8 {
    match caught {
        Caught::NotTaken => 0,
        Caught::Stopped(_) => 1,
        Caught::Fell { .. } => 2,
    }
}

/// The report's lines, with these and the numbers.
fn finished(result: &Outcome, cut: Option<String>) -> Vec<String> {
    let mut lines = result.lines.clone();
    lines.extend(cut);
    let unread = result.counts.unread.iter();
    lines.extend(unread.map(|chat| format!("not read to its end: {chat}")));
    let word = |found: &bool| if *found { "found" } else { "missed" };
    for (id, more) in &result.counts.looks {
        let more: Vec<&str> = more.iter().map(word).collect();
        lines.push(format!("looked at {id} again: {}", more.join(", ")));
    }
    let counts = &result.counts;
    let (found, all) = (counts.found(), counts.must.len());
    lines.push(report::total(
        found,
        all,
        counts.extras,
        counts.fallen.len(),
    ));
    lines
}

/// What a replay gives else than the recorded run did.
fn changes(was: &[String], is: &[String]) -> Vec<String> {
    let item = |line: &str| -> Option<(String, String)> {
        let rest = line.strip_prefix("must ")?;
        let (id, how) = rest.split_once(' ')?;
        Some((id.to_owned(), how.to_owned()))
    };
    let known: BTreeMap<String, String> = was.iter().filter_map(|line| item(line)).collect();
    let mut changed = Vec::new();
    for line in is.iter().filter(|line| !was.contains(line)) {
        match item(line) {
            Some((id, now)) if known.contains_key(&id) => {
                changed.push(format!("{id} was {}, is {now}", known[&id]));
            }
            _ => changed.push(format!("new: {line}")),
        }
    }
    for line in was.iter().filter(|line| !is.contains(line)) {
        let is_told = item(line).is_some_and(|(id, _)| {
            let start = format!("{id} was ");
            changed.iter().any(|own| own.starts_with(&start))
        });
        if !is_told {
            changed.push(format!("gone: {line}"));
        }
    }
    changed
}
