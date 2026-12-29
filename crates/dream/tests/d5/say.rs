//! The fixtures of the cases, and the short notation of a source: `TK1 d0 typed +rule` is a typed message of task 1 on day 0 that states a rule.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_dream::grouping::{
    Candidate, Debated, Learned, Place, Proof, Quoted, Rejection, Standing,
};
use svapna_dream::reading::{
    Citation, Excerpt, Kind, Observation, Piece, Related, Relation, UNGROUPED,
};
use svapna_dream::{Change, ItemStore, Origin};
use svapna_memory::{Date, NodeId, Scope};
use svapna_store::{ChatId, rfc3339_utc};

use crate::lab::{chat, day, node_id, object, pa, time};
use crate::nodes::PA;
use crate::rec::{prj, tk};

/// The message a source is in when its notation names none.
const MESSAGE: u64 = 5;

/// One thing the user, the agent or svapna can say, and the memory it would become.
#[derive(Debug, Clone, Copy)]
pub struct Fix {
    pub name: &'static str,
    pub kind: Kind,
    pub claim: &'static str,
    pub path: Option<&'static str>,
    pub when: &'static str,
    pub words: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
}

const fn fix(name: &'static str, kind: Kind, claim: &'static str, when: &'static str) -> Fix {
    Fix {
        name,
        kind,
        claim,
        path: None,
        when,
        words: claim,
        title: name,
        summary: claim,
    }
}

pub const PNPM: Fix = Fix {
    words: "No, use pnpm here. npm breaks the lock file.",
    title: "Use pnpm, not npm",
    summary: "The user wants pnpm for packages.",
    ..fix(
        "PNPM",
        Kind::Preference,
        "Use pnpm, not npm.",
        "Installing, adding or updating packages.",
    )
};
pub const SHORT: Fix = Fix {
    words: "keep commit messages under 60 characters please",
    ..fix(
        "SHORT",
        Kind::Preference,
        "Keep commit messages under 60 characters.",
        "When committing.",
    )
};
pub const FOLDER: Fix = Fix {
    words: "No, test folders go next to the code, not in the root.",
    ..fix(
        "FOLDER",
        Kind::Preference,
        "Put test folders next to the code.",
        "When adding a test.",
    )
};
pub const TABS: Fix = Fix {
    words: "use tabs here, not spaces",
    title: "Indent with tabs",
    summary: "The user wants tabs.",
    ..fix("TABS", Kind::Preference, "Indent with tabs.", "")
};
pub const LOGS: Fix = Fix {
    words: "log lines are in English in this repo",
    ..fix(
        "LOGS",
        Kind::Convention,
        "Log lines are written in English.",
        "When adding a log line.",
    )
};
pub const PLAN: Fix = Fix {
    words: "show me the plan first",
    ..fix(
        "PLAN",
        Kind::Behavior,
        "Before a change in several files, the user asks for a plan.",
        "Before a change in several files.",
    )
};
pub const BUILD: Fix = Fix {
    words: "2 gate runs failed: tsc",
    ..fix(
        "BUILD",
        Kind::AiFailure,
        "The build failed twice on a missing type.",
        "When adding a type.",
    )
};
/// What speaks against PNPM.
pub const NPM: Fix = Fix {
    words: "npm is fine here",
    ..fix(
        "NPM",
        Kind::Preference,
        "npm is fine here.",
        "Installing packages.",
    )
};
pub const GUIDE: Fix = guide("GUIDE", "docs/setup.md");

/// What is at this path of the project.
pub const fn guide(name: &'static str, path: &'static str) -> Fix {
    Fix {
        path: Some(path),
        words: "the steps are written down there",
        ..fix(name, Kind::Pointer, "", "When setting up the project.")
    }
}

const ALL: [Fix; 9] = [PNPM, SHORT, FOLDER, TABS, LOGS, PLAN, BUILD, NPM, GUIDE];

/// The fixture that a claim, a path or the `title: summary` of a memory is of; the text itself when it is of none.
pub fn name_of(text: &str) -> String {
    let is_it = |fix: &&Fix| {
        let memory = format!("{}: {}", fix.title, fix.summary);
        text == fix.path.unwrap_or(fix.claim) || text == memory
    };
    let known = ALL.iter().find(is_it);
    known.map_or_else(|| text.to_owned(), |fix| fix.name.to_owned())
}

/// The same with other words where it stands: a claim of its own.
pub fn claims(claim: &str, sources: &str) -> Observation {
    let mut one = seen(&SHORT, sources);
    one.id = format!("{claim} {sources}");
    one.claim = Some(claim.to_owned());
    one
}

// Days and times

const EAST: Duration = Duration::from_mins(330);
const DAY: Duration = Duration::from_hours(24);

/// Day `n`; 0 is 22 Dec 2026.
pub fn date(n: usize) -> Date {
    let days = u32::try_from(n).expect("small");
    day(&rfc3339_utc(time("2026-12-22T00:00:00Z") + DAY * days)[..10])
}

/// The number of a day.
fn number(date: &Date) -> usize {
    let from = |date: &str| time(&format!("{date}T00:00:00Z"));
    let since = from(date.as_str()).duration_since(from("2026-12-22"));
    let days = since.expect("day 0 or later").as_secs() / DAY.as_secs();
    usize::try_from(days).expect("small")
}

/// A local time on day `n`, as the chats' records write it.
pub fn at(n: usize, clock: &str) -> String {
    let local = format!("{}T{clock}:00Z", date(n).as_str());
    rfc3339_utc(time(&local) - EAST)
}

/// The same as memory's files write it.
pub fn stamp(n: usize, clock: &str) -> String {
    at(n, clock).replace(".000Z", "Z")
}

// Sources

pub fn cht(n: usize) -> ChatId {
    chat(&format!("0b7e1c52-4a3d-4f0e-9b61-{n:012}"))
}

/// A source: its task `TK1` in a chat of the same number, or a chat `c1` alone, its message `m5`, its day `d0`, its local time `@14:30` or `?` when nobody knows it, its origin and its hints.
#[derive(Debug, Clone)]
pub struct Said {
    pub chat: usize,
    pub task: Option<usize>,
    pub message: u64,
    pub day: usize,
    pub sent: Option<String>,
    pub origin: Origin,
    pub hints: Vec<String>,
}

pub fn said(text: &str) -> Said {
    let mut one = Said {
        chat: 0,
        task: None,
        message: MESSAGE,
        day: 0,
        sent: None,
        origin: Origin::Typed,
        hints: Vec::new(),
    };
    let mut clock = Some("14:30");
    let mut chat = None;
    for word in text.split_whitespace() {
        let after = |start: &str| word.strip_prefix(start)?.parse::<usize>().ok();
        if let Some(n) = after("TK") {
            one.task = Some(n);
        } else if let Some(n) = after("c") {
            chat = Some(n);
        } else if let Some(n) = after("m") {
            one.message = u64::try_from(n).expect("small");
        } else if let Some(n) = after("d") {
            one.day = n;
        } else if let Some(at) = word.strip_prefix('@') {
            clock = Some(at);
        } else if word == "?" {
            clock = None;
        } else if word.starts_with('+') {
            one.hints.push(word.to_owned());
        } else {
            let origin = serde_json::from_value(json!(word));
            one.origin = origin.unwrap_or_else(|_| panic!("no word of a source: {word}"));
        }
    }
    one.chat = chat.or(one.task).expect("a task or a chat");
    one.sent = clock.map(|clock| at(one.day, clock));
    one
}

pub fn list(sources: &str) -> Vec<Said> {
    let all = sources.split(';').map(str::trim);
    all.filter(|one| !one.is_empty()).map(said).collect()
}

impl Said {
    fn has(&self, hint: &str) -> bool {
        self.hints.iter().any(|own| own == hint)
    }

    fn words(&self, fix: &Fix) -> Excerpt {
        let text = format!("{} ({}, {})", fix.words, self.chat, self.message);
        Excerpt(vec![Piece::Text(text)])
    }

    fn citation(&self, fix: &Fix) -> Citation {
        Citation {
            chat: cht(self.chat),
            task: self.task.map(tk),
            message: self.message,
            span: 0,
            sent: self.sent.clone(),
            origin: self.origin,
            snippet: self.words(fix),
            question: None,
        }
    }

    pub fn proof(&self, fix: &Fix) -> Proof {
        Proof {
            place: Place::Chat {
                chat: cht(self.chat),
                task: self.task.map(tk),
                message: self.message,
                span: 0,
            },
            sent: self.sent.clone(),
            first: self.sent.clone().filter(|_| self.origin == Origin::Typed),
            day: date(self.day),
            origin: self.origin,
            words: Some(Quoted {
                snippet: self.words(fix),
                question: None,
            }),
            rule: self.has("+rule"),
            everywhere: self.has("+everywhere"),
            corrects: self.has("+corrects"),
            remembered: self.has("+remembered"),
        }
    }
}

/// An observation of PA that rests on these sources; the hints are its own.
pub fn seen(fix: &Fix, sources: &str) -> Observation {
    let all = list(sources);
    let has = |hint: &str| all.iter().any(|one| one.has(hint));
    Observation {
        id: format!("{} {sources}", fix.name),
        project: prj(PA),
        kind: fix.kind,
        claim: fix.path.is_none().then(|| fix.claim.to_owned()),
        path: fix.path.map(str::to_owned),
        applies_when: fix.when.to_owned(),
        standing_rule: has("+rule"),
        everywhere: has("+everywhere"),
        corrects_agent: has("+corrects"),
        memory: None,
        no_typed_support: !all.iter().any(|one| one.origin == Origin::Typed),
        citations: all.iter().map(|one| one.citation(fix)).collect(),
    }
}

/// The same, about a memory the task had.
pub fn about(mut one: Observation, id: &str, relation: Relation) -> Observation {
    let id = node_id(id);
    one.memory = Some(Related { id, relation });
    one
}

/// A source as its notation, with its message when that isn't the usual one.
pub fn brief(proof: &Proof) -> String {
    let mut words = Vec::new();
    let number_in = |id: &str| {
        let last = id.rsplit('-').next().unwrap_or(id);
        last.trim_start_matches('0').to_owned()
    };
    match &proof.place {
        Place::Chat {
            chat,
            task,
            message,
            ..
        } => {
            let own = number_in(chat.as_str());
            match task {
                Some(task) => {
                    words.push(format!("TK{}", number_in(task)));
                    if number_in(task) != own {
                        words.push(format!("c{own}"));
                    }
                }
                None => words.push(format!("c{own}")),
            }
            if *message != MESSAGE {
                words.push(format!("m{message}"));
            }
        }
        Place::Line { item } => words.push(format!("line {item}")),
    }
    words.push(format!("d{}", number(&proof.day)));
    let origin = serde_json::to_value(proof.origin).expect("JSON");
    words.push(origin.as_str().expect("a word").to_owned());
    let hints = [
        (proof.rule, "+rule"),
        (proof.everywhere, "+everywhere"),
        (proof.corrects, "+corrects"),
        (proof.remembered, "+remembered"),
    ];
    let hints = hints.into_iter().filter(|(has, _)| *has);
    words.extend(hints.map(|(_, hint)| hint.to_owned()));
    words.join(" ")
}

pub fn briefs(proofs: &[Proof]) -> String {
    let all: Vec<String> = proofs.iter().map(brief).collect();
    all.join("; ")
}

// Candidates

/// An open candidate of PA with these sources, which no debate has seen.
pub fn cand(id: &str, fix: &Fix, sources: &str) -> Candidate {
    let proofs: Vec<Proof> = list(sources).iter().map(|one| one.proof(fix)).collect();
    let days = proofs.iter().map(|proof| proof.day.clone());
    let (first, last) = (days.clone().min(), days.max());
    let (first, last) = (first.expect("a source"), last.expect("a source"));
    let made = at(number(&first), "22:05");
    let value = json!({
        "id": id, "chats": [], "state": "open", "project": PA, "kind": fix.kind,
        "claim": fix.path.is_none().then_some(fix.claim), "path": fix.path,
        "appliesWhen": fix.when, "made": made, "fresh": last.as_str(),
        "unseen": false, "failed": null, "compared": made, "proofs": proofs, "contradicts": [],
        "against": [], "debated": null,
        "text": null, "rejectedBefore": null, "rejected": null, "item": null,
    });
    serde_json::from_value(value).expect("a candidate")
}

pub fn with(mut one: Candidate, change: impl FnOnce(&mut Candidate)) -> Candidate {
    change(&mut one);
    one
}

/// The debate of this day gave a verdict, and nothing new came since.
pub fn judged(one: Candidate, verdict: &str, reason: &str, day: usize) -> Candidate {
    with(one, |one| {
        let evidence = one.evidence();
        one.debated = Some(Debated {
            day: date(day),
            verdict: verdict.to_owned(),
            reason: reason.to_owned(),
            evidence,
        });
        if verdict == "reject" {
            one.state = Standing::Refused;
        }
    })
}

/// The user rejected the candidate itself on this day: what is stored in its place (D10a RJ3).
pub fn turned_down(one: &Candidate, on: usize) -> Change {
    let item = json!({
        "id": one.id.to_string(), "chats": [], "kind": one.kind,
        "claim": one.path.as_ref().or(one.claim.as_ref()),
        "day": date(on).as_str(), "state": "rejectedByUser",
    });
    Change::Put {
        store: ItemStore::Candidates,
        scope: pa(),
        id: one.id.clone(),
        item: object(item),
    }
}

pub fn put(one: &Candidate) -> Change {
    one.clone().put().expect("JSON")
}

/// An observation that an earlier night left without a group, as D4 stores it.
pub fn ungrouped(id: &str, one: &Observation) -> Change {
    let chats: Vec<String> = one.citations.iter().map(|c| c.chat.to_string()).collect();
    let item = json!({ "id": id, "chats": chats, "state": UNGROUPED, "observation": one });
    Change::Put {
        store: ItemStore::Candidates,
        scope: pa(),
        id: node_id(id),
        item: object(item),
    }
}

/// A candidate in one line: its id when a case gave it one, its state, its claim, its sources, and whatever else it has.
pub fn line_of(one: &Candidate) -> String {
    let state = serde_json::to_value(one.state).expect("JSON");
    let claim = one.path.as_ref().or(one.claim.as_ref());
    let mut words = vec![
        known(&one.id),
        state.as_str().expect("a word").to_owned(),
        name_of(claim.expect("a claim or a path")),
        format!("[{}]", briefs(&one.proofs)),
    ];
    if one.unseen {
        words.push("unseen".to_owned());
    }
    if let Some(before) = &one.rejected_before {
        words.push(format!("before {}", known(&before.id)));
    }
    if let Some(item) = &one.item {
        words.push(format!("item {item}"));
    }
    if !one.against.is_empty() {
        words.push(format!("against [{}]", briefs(&one.against)));
    }
    words.join(" ")
}

/// The same of an item without a group: `new ungrouped PNPM [TK1 d0 typed] failed 2`, and of a rejection: `c0000001 rejectedByUser PNPM d1`.
pub fn line_of_kept(id: &NodeId, item: &Value) -> String {
    if item["state"] == "rejectedByUser" {
        let text = |name: &str| item[name].as_str().expect("a text");
        let on = number(&day(text("day")));
        return format!(
            "{} rejectedByUser {} d{on}",
            known(id),
            name_of(text("claim"))
        );
    }
    let mut words = vec![known(id), "ungrouped".to_owned()];
    if let Some(name) = item["item"].as_str() {
        words.push(format!("item {name}"));
    } else {
        let one: Observation = serde_json::from_value(item["observation"].clone()).expect("one");
        let claim = one.path.as_ref().or(one.claim.as_ref());
        words.push(name_of(claim.expect("a claim or a path")));
        let proofs = one.citations.iter().map(|cited| Proof {
            place: Place::Chat {
                chat: cited.chat.clone(),
                task: cited.task.clone(),
                message: cited.message,
                span: cited.span,
            },
            sent: cited.sent.clone(),
            first: None,
            day: cited.sent.as_deref().map_or_else(|| date(0), local_day),
            origin: cited.origin,
            words: None,
            rule: one.standing_rule,
            everywhere: one.everywhere,
            corrects: one.corrects_agent,
            remembered: false,
        });
        words.push(format!("[{}]", briefs(&proofs.collect::<Vec<_>>())));
    }
    if let Some(failed) = item["failed"].as_array() {
        words.push(format!("failed {}", failed.len()));
    }
    words.join(" ")
}

fn local_day(sent: &str) -> Date {
    day(&rfc3339_utc(time(sent) + EAST)[..10])
}

/// The id itself when a case chose it, `new` for one that svapna made.
fn known(id: &NodeId) -> String {
    let id = id.to_string();
    let is_ours =
        id[1..7].bytes().all(|byte| byte == b'0') || ["k3m9q2xa", "p8d2r7wc"].contains(&&*id);
    if is_ours { id } else { "new".to_owned() }
}

// Memories

pub fn live(id: &str, fix: &Fix) -> Learned {
    Learned {
        scope: pa(),
        id: node_id(id),
        benched: false,
        kind: fix.kind,
        title: fix.title.to_owned(),
        summary: fix.summary.to_owned(),
        hint: fix.when.to_owned(),
        paths: fix.path.iter().map(|path| (*path).to_owned()).collect(),
        created: "2026-12-01T08:00:00Z".to_owned(),
    }
}

pub fn benched(id: &str, fix: &Fix) -> Learned {
    Learned {
        benched: true,
        ..live(id, fix)
    }
}

/// The same memory in the user's own scope.
pub fn of_user(one: Learned) -> Learned {
    Learned {
        scope: Scope::User,
        ..one
    }
}

/// What the user rejected at this local time.
pub fn rejection(id: &str, fix: &Fix, day: usize, clock: &str) -> Rejection {
    let (title, summary) = match fix.path {
        Some(path) => (
            format!("Where to look: {path}"),
            format!("{path} in this repository."),
        ),
        None => (fix.title.to_owned(), fix.summary.to_owned()),
    };
    Rejection {
        scope: pa(),
        id: node_id(id),
        kind: fix.kind,
        title,
        summary,
        at: stamp(day, clock),
    }
}
