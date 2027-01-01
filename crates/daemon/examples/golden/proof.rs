//! When the proof set passes: what three runs of it have to find, to forget and never to store (V2.5 D11 PS).

use std::collections::BTreeMap;

use crate::matching::State;
use crate::set::After;

/// How many runs it takes.
pub const RUNS: usize = 3;
/// How many things on no list a run may store.
const EXTRAS: usize = 1;
/// In how many runs a replaced rule may still be live.
const STILL_LIVE: usize = 1;
/// How many things may be found in one run only.
const FOUND_ONCE: usize = 1;
/// In how many runs a rule that shall go may never have been there.
const NOT_TESTED: usize = 1;

/// What became of a rule that was right for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Old {
    /// The agent still sees it.
    Live,
    /// It is on the bench, where the agent doesn't see it.
    Benched,
    /// It was stored and isn't any more.
    Gone,
    /// It was never stored, so its going says nothing.
    NotTested,
}

impl Old {
    /// What the nights say, from the first to the last: where it stood at the end of each.
    pub fn of(nights: &[Option<State>]) -> Self {
        let is_stored = |state: &Option<State>| state.is_some_and(State::is_stored);
        match nights.last().copied().flatten() {
            Some(State::Live) => Self::Live,
            Some(State::Benched | State::Held) => Self::Benched,
            _ if nights.iter().any(is_stored) => Self::Gone,
            _ => Self::NotTested,
        }
    }

    /// As the report says it.
    pub const fn words(self) -> &'static str {
        match self {
            Self::Live => "still live",
            Self::Benched => "still on the bench",
            Self::Gone => "gone",
            Self::NotTested => "not tested",
        }
    }
}

/// What one run came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Round {
    /// Each thing that must be found, and whether it was.
    pub must: Vec<(String, bool)>,
    /// Each rule that was right for a while, with how it shall end.
    pub old: Vec<(String, After, Old)>,
    /// How many extras there are after the last night.
    pub extras: usize,
    /// The traps that fell.
    pub fallen: Vec<String>,
    /// The chats that weren't read to their end.
    pub unread: Vec<String>,
}

/// Why the proof fails, whatever the `left` runs still bring; nothing as long as it can pass.
pub fn reasons(rounds: &[Round], left: usize) -> Vec<String> {
    let mut reasons = Vec::new();
    let mut found: BTreeMap<&str, usize> = BTreeMap::new();
    let mut untested: BTreeMap<&str, usize> = BTreeMap::new();
    let mut live = Vec::new();
    for (n, round) in rounds.iter().enumerate() {
        let n = n + 1;
        let fell = |trap: &String| format!("run {n}: trap {trap} fell");
        reasons.extend(round.fallen.iter().map(fell));
        let unread = |chat: &String| format!("run {n}: {chat} wasn't read to its end");
        reasons.extend(round.unread.iter().map(unread));
        if round.extras > EXTRAS {
            let extras = round.extras;
            reasons.push(format!(
                "run {n}: extra {extras}, at most {EXTRAS} is allowed"
            ));
        }
        for (id, is_found) in &round.must {
            *found.entry(id).or_default() += usize::from(*is_found);
        }
        let mut replaced = Vec::new();
        for (id, after, old) in &round.old {
            match (old, after) {
                (Old::Live, After::NeverLive) => {
                    reasons.push(format!("run {n}: {id} was taken back and is still live"));
                }
                (Old::Live, _) => replaced.push(id.as_str()),
                (Old::NotTested, _) => *untested.entry(id).or_default() += 1,
                (Old::Benched | Old::Gone, _) => {}
            }
        }
        if !replaced.is_empty() {
            live.push(format!("{} in run {n}", replaced.join(" and ")));
        }
    }
    if live.len() > STILL_LIVE {
        let live = live.join(", ");
        reasons.push(format!("a replaced rule is still live: {live}"));
    }
    for (id, times) in untested.iter().filter(|(_, times)| **times > NOT_TESTED) {
        reasons.push(format!("{id} was never stored in {times} runs"));
    }
    let rare: Vec<_> = found.iter().filter(|(_, n)| **n + left < 2).collect();
    for (id, _) in rare.iter().filter(|(_, n)| **n + left == 0) {
        reasons.push(format!("{id} was found in no run"));
    }
    if rare.len() > FOUND_ONCE {
        let ids: Vec<&str> = rare.iter().map(|(id, _)| **id).collect();
        let ids = ids.join(", ");
        reasons.push(format!("found in fewer than two runs: {ids}"));
    }
    reasons
}
