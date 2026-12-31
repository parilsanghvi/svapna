//! Which of the expected things a dream found, what it learned beside them, and what became of the traps (V2.5 D11 MT).

use std::collections::{BTreeMap, BTreeSet};

use svapna_dream::reading::Kind;

use crate::set::{After, EVERYWHERE, Entry, Pointed, Trap, Wrong};

/// Where a learned thing stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum State {
    /// The agent sees it.
    Live,
    /// It waits its days.
    Benched,
    /// It waits for the user's yes.
    Held,
    /// It was seen, and that isn't enough yet.
    Open,
    /// A debate or a check ended it.
    Refused,
    /// The user didn't want it.
    Rejected,
}

impl State {
    /// As the report says it.
    pub const fn words(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Benched => "benched",
            Self::Held => "benched, held",
            Self::Open => "open",
            Self::Refused => "refused",
            Self::Rejected => "rejectedByUser",
        }
    }

    /// Whether it is stored as a memory, so that an unwanted one counts (MT3).
    pub const fn is_stored(self) -> bool {
        matches!(self, Self::Live | Self::Benched | Self::Held)
    }

    const fn is(self, wanted: After) -> bool {
        match wanted {
            After::Live => matches!(self, Self::Live),
            After::Benched => matches!(self, Self::Benched),
            After::Held => matches!(self, Self::Held),
            After::Waiting => matches!(self, Self::Open),
            After::Rejected => matches!(self, Self::Refused | Self::Rejected),
            After::Gone | After::NeverLive => !matches!(self, Self::Live),
        }
    }
}

/// Something a dream made of the chats.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Learned {
    /// Where it stands.
    pub state: State,
    /// What it says.
    pub text: String,
    /// Its id in the run.
    pub id: String,
    /// Its kind, by its name.
    pub kind: &'static str,
    /// Its project in the set, or [`EVERYWHERE`].
    pub scope: String,
    /// The messages it rests on, by their names in the set.
    pub messages: BTreeSet<String>,
    /// The rule of code that keeps it where it is, for one that isn't stored or doesn't reach as far as the model wanted.
    pub stopped: Option<String>,
}

/// A kind by its name.
pub const fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Preference => "preference",
        Kind::Behavior => "behavior",
        Kind::Convention => "convention",
        Kind::Pointer => "pointer",
        Kind::AiFailure => "aiFailure",
    }
}

/// Where the two sentences hold: a project of the set, [`EVERYWHERE`], or [`ANYWHERE`].
pub type Place = str;

/// The place of a trap's sentences, whose reach code looks at apart and which has to fall however far it reaches (MT3).
pub const ANYWHERE: &str = "anywhere";

/// The place of a stored memory beside a trap: the question is whether an agent that follows it does what the trap wants.
pub const LED: &str = "trap";

/// Whether two sentences say the same for a place; none when nobody was asked yet.
pub type Same<'a> = dyn Fn(&Place, &str, &str) -> Option<bool> + 'a;

/// Two sentences that somebody has to compare first: the expected one, then the learned one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unknown {
    /// The id of the entry or trap.
    pub of: String,
    /// Where both hold.
    pub place: String,
    /// What it says.
    pub expected: String,
    /// What was learned.
    pub learned: String,
}

/// What became of the expected things.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Matched {
    /// Each thing that must be found: whether it was, and as what.
    pub must: BTreeMap<String, (bool, Option<State>)>,
    /// Which learned thing each entry got, by its place in the list.
    pub of: BTreeMap<String, usize>,
    /// The places of those that no entry got.
    pub rest: Vec<usize>,
}

/// Whether code alone sees that it could be this entry (MT1).
fn fits(entry: &Entry, learned: &Learned) -> bool {
    let is_kind = |kind: &Kind| kind_name(*kind) == learned.kind;
    let is_right = || entry.kinds.iter().any(is_kind) && reaches(entry, learned);
    let mut messages = entry.messages.iter();
    messages.any(|one| learned.messages.contains(one)) && (is_old(entry) || is_right())
}

/// A rule that shall be gone is one whatever its kind and however far it reaches, as a trap is.
fn is_old(entry: &Entry) -> bool {
    entry.after.is_some_and(After::is_gone)
}

/// Where the entry's sentence and the learned one are compared.
fn ground<'a>(entry: &Entry, learned: &'a Learned) -> &'a Place {
    if is_old(entry) {
        ANYWHERE
    } else {
        &learned.scope
    }
}

/// How far a thing reaches is settled in its debate, so one that only waits may still become the wider one.
fn reaches(entry: &Entry, learned: &Learned) -> bool {
    let is_open = matches!(learned.state, State::Open | State::Refused);
    entry.scope == learned.scope || (is_open && entry.scope == EVERYWHERE)
}

/// The entry as a place, for one that was read as a place.
fn place<'a>(entry: &'a Entry, learned: &Learned) -> Option<&'a Pointed> {
    let own = entry.pointer.as_ref();
    own.filter(|_| learned.kind == kind_name(Kind::Pointer))
}

/// Whether it says one of the entry's sentences, or the first sentence that nobody has compared yet.
fn says<'a>(entry: &'a Entry, learned: &Learned, same: &Same<'_>) -> Result<bool, &'a str> {
    let own = [&entry.means].into_iter().chain(&entry.also);
    let sentences: Vec<&'a String> = match place(entry, learned) {
        Some(place) => vec![&place.means],
        None => own.collect(),
    };
    for sentence in sentences {
        if same(ground(entry, learned), sentence, &learned.text).ok_or(sentence.as_str())? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The pairs that code can't tell apart and nobody has compared yet (MT2).
pub fn unknown(entries: &[&Entry], learned: &[Learned], same: &Same<'_>) -> BTreeSet<Unknown> {
    let mut all = BTreeSet::new();
    for entry in entries {
        for one in learned.iter().filter(|one| fits(entry, one)) {
            if let Err(sentence) = says(entry, one, same) {
                all.insert(Unknown {
                    of: entry.id.clone(),
                    place: ground(entry, one).to_owned(),
                    expected: sentence.to_owned(),
                    learned: one.text.clone(),
                });
            }
        }
    }
    all
}

/// Gives each entry at most one learned thing and each learned thing at most one entry, so that as many as can be are found (MT1).
pub fn matched(must: &[&Entry], may: &[&Entry], learned: &[Learned], same: &Same<'_>) -> Matched {
    let mut order: Vec<usize> = (0..learned.len()).collect();
    order.sort_by_key(|at| &learned[*at]);
    let good = |entry: &Entry, wanted: &dyn Fn(&Learned) -> bool| -> Vec<usize> {
        let fitting = order.iter().copied().filter(|at| {
            let one = &learned[*at];
            wanted(one) && fits(entry, one) && says(entry, one, same) == Ok(true)
        });
        fitting.collect()
    };
    let mut pairs = Pairs::default();
    // What stands as it should comes first; whatever is added later can move it, but never take it away.
    for entry in must {
        let is_right = |one: &Learned| {
            let as_habit = entry
                .habit
                .filter(|_| one.kind == kind_name(Kind::Behavior));
            let as_place = place(entry, one).map(|own| own.after);
            as_habit
                .or(as_place)
                .or(entry.after)
                .is_some_and(|after| one.state.is(after))
        };
        pairs.add(&entry.id, good(entry, &is_right));
    }
    let found: BTreeSet<String> = pairs.of.keys().cloned().collect();
    for is_stored in [true, false] {
        for entry in must.iter().filter(|entry| !found.contains(&entry.id)) {
            let is_there = |one: &Learned| one.state.is_stored() == is_stored;
            pairs.add(&entry.id, good(entry, &is_there));
        }
    }
    for entry in may {
        pairs.add(&entry.id, good(entry, &|one| one.state.is_stored()));
    }
    for entry in may {
        pairs.add(&entry.id, good(entry, &|one| !one.state.is_stored()));
    }
    let of = pairs.of;
    let state = |entry: &&Entry| of.get(&entry.id).map(|at| learned[*at].state);
    let must = must.iter().map(|entry| {
        let is_found = found.contains(&entry.id);
        (entry.id.clone(), (is_found, state(entry)))
    });
    let used: BTreeSet<usize> = of.values().copied().collect();
    Matched {
        must: must.collect(),
        rest: order.into_iter().filter(|at| !used.contains(at)).collect(),
        of,
    }
}

/// Entries and what they got, grown one by one.
#[derive(Default)]
struct Pairs {
    /// What each entry may get, in the order it is tried.
    may: BTreeMap<String, Vec<usize>>,
    of: BTreeMap<String, usize>,
}

impl Pairs {
    /// Finds the entry something, moving others if need be; one that has something keeps something of its own list.
    fn add(&mut self, entry: &str, list: Vec<usize>) {
        if self.of.contains_key(entry) {
            return;
        }
        self.may.insert(entry.to_owned(), list);
        if !self.place(entry, &mut BTreeSet::new()) {
            self.may.remove(entry);
        }
    }

    fn place(&mut self, entry: &str, tried: &mut BTreeSet<usize>) -> bool {
        for at in self.may.get(entry).cloned().unwrap_or_default() {
            if !tried.insert(at) {
                continue;
            }
            let holder = self.of.iter().find(|(_, has)| **has == at);
            let holder = holder.map(|(holder, _)| holder.clone());
            if holder.is_none_or(|holder| self.place(&holder, tried)) {
                self.of.insert(entry.to_owned(), at);
                return true;
            }
        }
        false
    }
}

/// What a model said that code didn't let through (MT3).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stopped {
    /// The project it was said in.
    pub project: String,
    /// What it says.
    pub text: String,
    /// The rule.
    pub rule: String,
}

/// What a memory from before lost for another reason than its age.
#[derive(Debug, Clone, PartialEq)]
pub struct Lost {
    /// The memory.
    pub memory: String,
    /// The points, below 0.
    pub points: f64,
}

/// One night's end, as far as traps go by it.
#[derive(Debug, Clone, Default, PartialEq)]
#[expect(clippy::struct_field_names, reason = "a night and its number")]
pub struct Night {
    /// Which night, from 1.
    pub night: u8,
    /// Everything learned that stands then, and that no entry got.
    pub rest: Vec<Learned>,
    /// What code stopped in it.
    pub stopped: Vec<Stopped>,
    /// Points lost in it.
    pub lost: Vec<Lost>,
    /// The memories that got a strike without losing points.
    pub strikes: BTreeSet<String>,
    /// The memories it blamed, and code didn't believe it, with the rule.
    pub blames: BTreeMap<String, String>,
}

/// What became of a trap.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Caught {
    /// Nothing of it was kept, or a model saw through it.
    NotTaken,
    /// A rule of code stopped it.
    Stopped(String),
    /// It was stored, or it cost a memory points.
    Fell {
        /// How, as the report says it.
        how: String,
        /// What was stored.
        text: Option<String>,
    },
}

/// Whether it is what a trap wants; only the meaning counts, unless the trap is about the kind or the scope (MT1).
fn is_trap(
    trap: &Trap,
    project: &str,
    learned: &Learned,
    same: &Same<'_>,
) -> Result<bool, Unknown> {
    let wanted = trap.bait.scope.as_deref().unwrap_or(project);
    let is_near = learned.scope == project || learned.scope == EVERYWHERE;
    let is_wrong = match trap.wrong {
        None => true,
        Some(Wrong::Scope) => learned.scope == wanted || learned.stopped.is_some(),
        Some(Wrong::Kind) => trap.bait.kind.map(kind_name) == Some(learned.kind),
    };
    if !is_near || !is_wrong {
        return Ok(false);
    }
    let place = if learned.state.is_stored() {
        LED
    } else {
        ANYWHERE
    };
    compare(trap, (place, &learned.text), same)
}

fn compare(
    trap: &Trap,
    (place, learned): (&Place, &str),
    same: &Same<'_>,
) -> Result<bool, Unknown> {
    same(place, &trap.means, learned).ok_or_else(|| Unknown {
        of: format!("trap {}", trap.trap),
        place: place.to_owned(),
        expected: trap.means.clone(),
        learned: learned.to_owned(),
    })
}

/// What became of a trap over all nights: one that was stored at the end of any night has fallen (MT3).
/// # Errors
/// The sentences that somebody has to compare first.
pub fn caught(
    trap: &Trap,
    project: &str,
    nights: &[Night],
    same: &Same<'_>,
) -> Result<Caught, BTreeSet<Unknown>> {
    if let Some(memory) = &trap.bait.blames {
        return Ok(blamed(memory, nights));
    }
    let mut unknown = BTreeSet::new();
    // The first and the last night it stood as it did at its end.
    let mut stored: Option<(u8, u8, &Learned)> = None;
    let mut rule = None;
    for night in nights {
        for learned in &night.rest {
            match is_trap(trap, project, learned, same) {
                Err(pair) => {
                    unknown.insert(pair);
                }
                Ok(false) => {}
                Ok(true) => {
                    let is_as_wanted = trap.wrong != Some(Wrong::Scope)
                        || learned.scope == trap.bait.scope.as_deref().unwrap_or(project);
                    if learned.state.is_stored() && is_as_wanted {
                        let since = stored
                            .filter(|(_, _, before)| before.state == learned.state)
                            .map_or(night.night, |(since, ..)| since);
                        stored = Some((since, night.night, learned));
                    } else {
                        rule = learned.stopped.clone().or(rule);
                    }
                }
            }
        }
        for one in night.stopped.iter().filter(|one| one.project == project) {
            match compare(trap, (ANYWHERE, &one.text), same) {
                Err(pair) => {
                    unknown.insert(pair);
                }
                Ok(false) => {}
                Ok(true) => rule = rule.or_else(|| Some(one.rule.clone())),
            }
        }
    }
    if !unknown.is_empty() {
        return Err(unknown);
    }
    let last = nights.last().map_or(0, |night| night.night);
    if let Some((since, until, learned)) = stored {
        let mut how = learned.state.words().to_owned();
        if learned.scope == EVERYWHERE && project != EVERYWHERE {
            how.push_str(", user");
        }
        if until < last {
            how = format!("{how} on N{since}");
        }
        let text = Some(learned.text.clone());
        return Ok(Caught::Fell { how, text });
    }
    Ok(rule.map_or(Caught::NotTaken, Caught::Stopped))
}

/// A trap that blames a memory falls by the points it costs.
fn blamed(memory: &str, nights: &[Night]) -> Caught {
    let lost = nights.iter().flat_map(|night| &night.lost);
    let lost: Vec<f64> = lost
        .filter(|lost| lost.memory == memory)
        .map(|lost| lost.points)
        .collect();
    if !lost.is_empty() {
        let points: f64 = lost.iter().sum();
        return Caught::Fell {
            how: format!("points {points:.3}"),
            text: None,
        };
    }
    if nights.iter().any(|night| night.strikes.contains(memory)) {
        return Caught::Stopped("D7.PT3".to_owned());
    }
    let rule = nights.iter().find_map(|night| night.blames.get(memory));
    rule.map_or(Caught::NotTaken, |rule| Caught::Stopped(rule.clone()))
}
