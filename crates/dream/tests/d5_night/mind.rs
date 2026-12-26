//! What the models say when a case doesn't name it: the same goes together, everything is accepted, and one text stands for two.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::cast::{SHIP, adv, but, memory, says, ske, val};
use crate::rig::{A, Does, Sent};
use crate::say::*;

/// Every fixture of these cases.
pub const FIXTURES: [Fix; 11] = [
    PNPM, SHORT, FOLDER, TABS, LOGS, PLAN, BUILD, NPM, GUIDE, SHIP, OTHER_WAY,
];

/// What speaks against FOLDER.
pub const OTHER_WAY: Fix = Fix {
    name: "ROOTED",
    claim: "Test folders go in the root.",
    words: "put the tests in the root",
    title: "ROOTED",
    summary: "Test folders go in the root.",
    ..FOLDER
};

/// The fixture that a line, a claim or a title is of.
pub fn what(text: &str) -> String {
    let text = text.trim();
    let text = text.strip_suffix(" mine").unwrap_or(text);
    let is_it = |fix: &&Fix| {
        let own = memory(fix);
        let title = own["title"].as_str().expect("a title");
        let line = format!("{title}: {}", own["summary"].as_str().expect("a summary"));
        let place = fix.path.map(|path| format!("Where to look: {path}"));
        [fix.claim, fix.title, title, &line].contains(&text)
            || place.is_some_and(|place| text.starts_with(&place))
    };
    let known = FIXTURES.iter().find(is_it);
    known.map_or_else(|| text.to_owned(), |fix| fix.name.to_owned())
}

/// What the advocate writes of it, with a hint in any case.
pub fn written(fix: &Fix) -> Value {
    let own = memory(fix);
    if fix.when.is_empty() {
        return but(&own, json!({ "open_when": "When writing code." }));
    }
    own
}

pub fn fix_of(name: &str) -> Fix {
    let known = FIXTURES.iter().find(|fix| fix.name == name);
    *known.unwrap_or_else(|| panic!("no fixture {name}"))
}

#[derive(Debug, Clone, Default)]
pub struct Mind {
    /// Pairs that contradict each other: something new against something else.
    pub against: Vec<(&'static str, &'static str)>,
    /// Texts that say what a fixture says.
    pub same: BTreeMap<String, &'static str>,
    /// Fixtures that the grouping never puts together with what is known.
    pub missed: Vec<&'static str>,
    /// The validator's answers, by fixture.
    pub verdicts: BTreeMap<&'static str, Value>,
    /// The advocate's texts, by fixture.
    pub texts: BTreeMap<&'static str, Value>,
    /// The comparison finds nothing.
    pub finds_none: bool,
}

impl Mind {
    /// VAL for this fixture, with these fields in place of its own.
    pub fn judges(&mut self, name: &'static str, verdict: &str, fields: Value) {
        self.verdicts.insert(name, says(verdict, fields));
    }

    /// The same without a field of its own.
    pub fn says(&mut self, name: &'static str, verdict: &str) {
        self.verdicts.insert(name, val(verdict));
    }

    /// Every one of these is accepted as a standing rule.
    pub fn rules(&mut self, names: &[&'static str]) {
        for name in names {
            self.judges(name, "accept", json!({ "standing_rule": true }));
        }
    }

    pub fn answers(&self) -> A {
        let own = self.clone();
        A::Does(Does(Arc::new(move |sent| own.answer(sent).to_string())))
    }

    fn what(&self, text: &str) -> String {
        let known = self.same.get(text.trim());
        known.map_or_else(|| what(text), |name| (*name).to_owned())
    }

    fn answer(&self, sent: &Sent) -> Value {
        let case = || {
            let claim = sent
                .text
                .lines()
                .skip_while(|line| !line.starts_with("[claim"));
            let line = claim
                .skip(1)
                .map(|line| line.trim_start_matches("| "))
                .next();
            let line = line.expect("a claim");
            self.what(line.strip_prefix("title: ").unwrap_or(line))
        };
        match sent.who {
            "G" => self.groups(sent),
            "A" => {
                let name = case();
                let own = self.texts.get(&*name).cloned();
                adv(&own.unwrap_or_else(|| written(&fix_of(&name))))
            }
            "S" => ske(),
            "V" => {
                let own = self.verdicts.get(&*case()).cloned();
                crate::rig::filled(&sent.text, &own.unwrap_or_else(|| val("accept")))
            }
            "X" => json!({ "pairs": if self.finds_none { Vec::new() } else { self.pairs(sent) } }),
            "O" => yes(&texts_in(&sent.text, "m1")),
            other => panic!("nobody expected {other}: {}", sent.text),
        }
    }

    fn groups(&self, sent: &Sent) -> Value {
        let lines: Vec<_> = sent
            .lines()
            .into_iter()
            .map(|line| (line.is_new(), self.what(&line.what), line.id))
            .collect();
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (is_new, name, id) in &lines {
            let is_missed = self.missed.iter().any(|missed| missed == name);
            let group = if is_missed && !is_new {
                format!("{name} {id}")
            } else {
                name.clone()
            };
            groups.entry(group).or_default().push(id.clone());
        }
        groups.retain(|_, ids| ids.iter().any(|id| id.starts_with('n')));
        let mut pairs = Vec::new();
        for (new, known) in &self.against {
            let mut new = lines
                .iter()
                .filter(|(is_new, name, _)| *is_new && name == new);
            let Some((_, _, first)) = new.next() else {
                continue;
            };
            let known = lines.iter().filter(|(_, name, _)| name == known);
            pairs.extend(known.map(|(_, _, id)| json!([first, id])));
        }
        json!({ "groups": groups.into_values().collect::<Vec<_>>(), "contradicts": pairs })
    }

    fn pairs(&self, sent: &Sent) -> Vec<Value> {
        let lines: Vec<_> = compared(&sent.text)
            .into_iter()
            .map(|[id, project, kind, text]| (id, project, kind, self.what(&text)))
            .collect();
        let mut pairs = Vec::new();
        for (at, one) in lines.iter().enumerate() {
            let same = lines[at + 1..].iter();
            let same = same.filter(|two| two.1 != one.1 && two.2 == one.2 && two.3 == one.3);
            pairs.extend(same.map(|two| json!([one.0, two.0])));
        }
        pairs
    }
}

/// The lines of X: id, project, kind and text.
pub fn compared(text: &str) -> Vec<[String; 4]> {
    let lines = text.lines().map(|line| {
        let mut parts = line.splitn(4, " | ").map(str::to_owned);
        std::array::from_fn(|_| {
            parts
                .next()
                .unwrap_or_else(|| panic!("no line of X: {line}"))
        })
    });
    lines.collect()
}

/// The four texts of one of the memories in a question.
pub fn texts_in(text: &str, id: &str) -> Value {
    let lines = text.lines();
    let mut own = lines
        .skip_while(|line| *line != format!("[{id} | memory]"))
        .skip(1);
    let mut next = |name: &str| {
        let line = own.next().expect("a text");
        let text = line.strip_prefix(&format!("| {name}: "));
        text.unwrap_or_else(|| panic!("no {name}: {line}"))
            .to_owned()
    };
    let (title, summary) = (next("title"), next("summary"));
    let (hint, body) = (next("hint"), next("body"));
    json!({ "title": title, "summary": summary, "open_when": hint, "body": body })
}

pub fn yes(texts: &Value) -> Value {
    json!({ "answer": "yes", "memory": texts })
}

/// The same with these fields in place of `texts`' own.
pub fn yes_but(texts: &Value, fields: Value) -> A {
    A::Role(yes(&but(texts, fields)))
}

pub fn no() -> A {
    A::Role(json!({ "answer": "no", "memory": null }))
}

/// An answer to B that cites the newest words against the memory.
pub fn b(answer: &str) -> A {
    let answer = answer.to_owned();
    A::Does(Does(Arc::new(move |sent| {
        let quote = crate::rig::source_in(&sent.text, "x1");
        let cited = json!([{ "message": "x1", "quote": quote }]);
        json!({ "answer": answer, "citations": cited }).to_string()
    })))
}
