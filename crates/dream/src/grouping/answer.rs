//! What the model answers when it groups, checked against what it was shown (V2.5 D5 GR6).

use std::collections::BTreeSet;

use serde::Deserialize;

use super::lines::Call;

#[derive(Deserialize)]
struct Answer {
    groups: Vec<Vec<String>>,
    contradicts: Vec<[String; 2]>,
}

/// One that a line stands for, by its place in the bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Shown {
    Known(usize),
    New(usize),
}

/// A checked answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Groups {
    pub(super) groups: Vec<Vec<Shown>>,
    pub(super) pairs: Vec<[Shown; 2]>,
}

/// The answer to `call`; none when any of it can't be right.
pub(super) fn read(text: &str, call: &Call) -> Option<Groups> {
    let answer: Answer = serde_json::from_str(text).ok()?;
    let shown = |id: &String| -> Option<Shown> {
        let known = call.known.iter().enumerate();
        let known = known.map(|(at, place)| (format!("e{}", at + 1), Shown::Known(*place)));
        let new = call.new.iter().enumerate();
        let new = new.map(|(at, place)| (format!("n{}", at + 1), Shown::New(*place)));
        let mut all = known.chain(new);
        all.find(|(known, _)| known == id).map(|(_, shown)| shown)
    };
    let mut seen = BTreeSet::new();
    let mut groups = Vec::new();
    for ids in &answer.groups {
        let group: Vec<Shown> = ids.iter().map(shown).collect::<Option<_>>()?;
        if !group.iter().all(|one| seen.insert(*one)) {
            return None;
        }
        groups.push(group);
    }
    if !call.new.iter().all(|new| seen.contains(&Shown::New(*new))) {
        return None;
    }
    let mut pairs = Vec::new();
    for [one, other] in &answer.contradicts {
        let pair = [shown(one)?, shown(other)?];
        if pair[0] == pair[1] {
            return None;
        }
        pairs.push(pair);
    }
    Some(Groups { groups, pairs })
}
