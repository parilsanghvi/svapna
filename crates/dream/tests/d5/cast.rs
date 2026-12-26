//! ADV, SKE and VAL: what the three roles say, and the rules after the verdict on their own, without a night.

use serde_json::{Value, json};
use svapna_dream::Origin;
use svapna_dream::debate::{Came, Case, Given, Judging, Outcome, Ready, Written, decide};
use svapna_dream::grouping::{Candidate, Proof, Quoted, Standing};
use svapna_dream::reading::{Excerpt, Kind, Piece};
use svapna_memory::RedactionValues;

use crate::rig::*;
use crate::say::*;

pub const C1: &str = "c0000001";
pub const C2: &str = "c0000002";
pub const W: &str = "w0000001";
/// Two typed sources of one day, and one that states a rule.
pub const TWO: &str = "TK1 d0 typed; TK2 d0 typed @15:00";
pub const RULED: &str = "TK1 d0 typed +rule";

/// What svapna says of a task that failed, in its own fixed form.
pub const FACTS: &str = "label: bad; gate runs: 3; gate runs that failed: 2; loop guard stops: 0; discarded: no; kept back: no; undone: no; files changed: 4; memories shown: none; opened: none; declared: none; commands that failed twice or more: 1";

pub const SHIP: Fix = Fix {
    name: "SHIP",
    claim: "When the user says `ship it`, push the branch.",
    words: "When I say ship it, always push the branch.",
    title: "SHIP",
    summary: "When the user says `ship it`, push the branch.",
    ..SHORT
};

/// A memory as a role writes it: the good text of a fixture.
pub fn memory(fix: &Fix) -> Value {
    let (title, summary, body) = match fix.name {
        "PNPM" => (
            fix.title,
            fix.summary,
            "Use pnpm, not npm. npm breaks the lock file.",
        ),
        "PLAN" => (
            "The user asks for a plan",
            "Before a change in several files the user asks for a plan.",
            "Before a change in several files the user asks for a plan. Consider offering one.",
        ),
        "BUILD" => (
            "The build failed twice",
            "A type was missing.",
            "What went wrong: the build failed twice on a missing type.",
        ),
        "GUIDE" => ("The setup", "Where the setup is.", "The setup is there."),
        _ => (fix.name, fix.claim, fix.claim),
    };
    json!({
        "kind": fix.kind, "scope": "project",
        "title": title, "summary": summary, "open_when": fix.when, "body": body,
    })
}

/// The object with these fields in place of its own.
pub fn but(object: &Value, fields: Value) -> Value {
    let mut object = object.clone();
    let Value::Object(fields) = fields else {
        panic!("not an object: {fields}");
    };
    for (name, field) in fields {
        object[name] = field;
    }
    object
}

/// PNPM's good text with another body.
pub fn body(text: &str) -> Value {
    but(&memory(&PNPM), json!({ "body": text }))
}

pub fn adv(memory: &Value) -> Value {
    json!({ "memory": memory, "argument": "The user said so in plain words." })
}

pub fn ske() -> Value {
    json!({ "argument": "It may hold for that day only." })
}

pub fn val(verdict: &str) -> Value {
    let reason = match verdict {
        "not_yet" => "not_shown_lasting",
        "reject" => "one_time_by_nature",
        _ => "none",
    };
    json!({
        "verdict": verdict, "reason_code": reason, "memory": null,
        "standing_rule": false, "reply_supported": false, "everywhere": false,
        "action_habit": false, "contradicts": [], "citations": "newest",
    })
}

/// A verdict with these fields in place of the usual ones.
pub fn says(verdict: &str, fields: Value) -> Value {
    but(&val(verdict), fields)
}

pub fn rewrite(memory: &Value) -> Value {
    says("accept_with_rewrite", json!({ "memory": memory }))
}

pub fn cite(id: &str, quote: &str) -> Value {
    json!([{ "message": id, "quote": quote }])
}

/// The three good answers of a debate, one after the other.
pub fn three(memory: &Value, verdict: &Value) -> [A; 3] {
    [
        A::Role(adv(memory)),
        A::Role(ske()),
        A::Role(verdict.clone()),
    ]
}

/// The same, whoever asks and however often.
pub fn each(memory: &Value, verdict: &Value) -> A {
    A::Each(Box::new([adv(memory), ske(), verdict.clone()]))
}

/// A source with other words.
pub fn saying(fix: &Fix, source: &str, text: &str) -> Proof {
    let mut proof = said(source).proof(fix);
    proof.words = Some(Quoted {
        snippet: whole(text),
        question: None,
    });
    proof
}

pub fn whole(text: &str) -> Excerpt {
    Excerpt(vec![Piece::Text(text.to_owned())])
}

/// The same with the agent's question before it.
pub fn asked(mut proof: Proof, question: &str) -> Proof {
    let words = proof.words.as_mut().expect("words");
    words.question = Some(question.to_owned());
    proof
}

/// The same with svapna's own words wherever svapna speaks, since no others can be quoted (R9).
pub fn in_form(one: Candidate) -> Candidate {
    with(one, |one| {
        let facts = one.proofs.iter_mut();
        for proof in facts.filter(|proof| proof.origin == Origin::Fact) {
            proof.words.as_mut().expect("words").snippet = whole(FACTS);
        }
    })
}

/// A candidate with these sources in place of its own.
pub fn resting(one: Candidate, proofs: Vec<Proof>) -> Candidate {
    with(one, |one| one.proofs = proofs)
}

pub fn case_of(one: &Candidate) -> Case<'_> {
    Case::of(&Given {
        candidate: one,
        project: "demo-shop",
        facing: &[],
        rejected: None,
    })
}

/// What code makes of these answers on NIGHT(n); every citation must stand in the case.
pub fn judge(one: &Candidate, n: usize, memory: &Value, verdict: &Value) -> Outcome {
    judge_with(one, n, memory, verdict, &RedactionValues::default())
}

pub fn judge_with(
    one: &Candidate,
    n: usize,
    memory: &Value,
    verdict: &Value,
    values: &RedactionValues,
) -> Outcome {
    let case = case_of(one);
    let mut verdict = filled(case.text(), verdict);
    if verdict["citations"][0]["quote"] == FACTS {
        verdict["citations"][0]["quote"] = "gate runs that failed: 2".into();
    }
    for cited in verdict["citations"].as_array().expect("a list") {
        let part = |name: &str| cited[name].as_str().expect("a text");
        let found = case.cite(part("message"), part("quote"));
        assert!(found.is_some(), "not in the case: {cited}");
    }
    let written: Written = serde_json::from_value(memory.clone()).expect("a memory");
    let judged = serde_json::from_value(verdict).expect("a verdict");
    let judging = Judging {
        candidate: one,
        case: &case,
        days: &(0..=n).map(date).collect(),
        values,
    };
    decide(&judging, &written, &judged)
}

/// How a debate ended, in one line: `ready preference project stated held`, `short ...`, `notYet ...`, `refused ...`, `failed` or `again`.
pub fn end(came: &Came) -> String {
    let ready = |start: &str, ready: &Ready| {
        let kind = serde_json::to_value(ready.kind).expect("JSON");
        let kind = kind.as_str().expect("a word").to_owned();
        let reach = ready.reach.as_str().to_owned();
        let mut words = vec![start.to_owned(), kind, reach];
        words.extend(ready.stated.then(|| "stated".to_owned()));
        words.extend(ready.held.then(|| "held".to_owned()));
        words.join(" ")
    };
    match came {
        Came::Ready(own) => ready("ready", own),
        Came::Short(own) => ready("short", own),
        Came::NotYet(why) => format!("notYet {}", why.as_str()),
        Came::Rejected(why) => format!("refused {}", why.as_str()),
        Came::Failed => "failed".to_owned(),
        Came::Again => "again".to_owned(),
    }
}

/// The end with `accept` of this text, which must be the same with a rewrite to it.
pub fn both(row: &str, one: &Candidate, n: usize, memory: &Value, fields: &Value) -> String {
    let accept = judge(one, n, memory, &says("accept", fields.clone()));
    let own = but(&rewrite(memory), fields.clone());
    let rewritten = judge(one, n, &self::memory(&PNPM), &own);
    assert_eq!(rewritten, accept, "{row}: a rewrite");
    if let Came::Ready(ready) | Came::Short(ready) = &accept.came
        && one.kind != Kind::Pointer
    {
        let written: Written = serde_json::from_value(memory.clone()).expect("a memory");
        assert_eq!(ready.texts, written.texts(), "{row}: byte for byte");
    }
    end(&accept.came)
}

/// Where a stored candidate stands: `open`, `open(notYet not_shown_lasting)` or `refused(failedCheck)`, with its failed nights and its other try.
pub fn stands(one: &Candidate) -> String {
    let debated = one.debated.as_ref();
    let last = debated.map(|last| match &*last.reason {
        "none" => last.verdict.clone(),
        why => format!("{} {why}", last.verdict),
    });
    let mut words = match (one.state, last) {
        (Standing::Open, None) => "open".to_owned(),
        (Standing::Open, Some(last)) => format!("open({last})"),
        (Standing::Refused, last) => format!("refused({})", last.expect("a reason")),
        (other, _) => panic!("nothing is {other:?} here"),
    };
    let failed = one.nights.0.len();
    if failed > 0 {
        words = format!("{words} failed {failed}");
    }
    if one.again {
        words.push_str(" again");
    }
    words
}

/// How the only debate of a night ended, or `nothing`.
pub fn ended(out: &Out) -> String {
    let mut all = out.debated.outcomes.values();
    let first = all.next().map(|one| end(&one.came));
    assert!(all.next().is_none(), "two debates");
    first.unwrap_or_else(|| "nothing".to_owned())
}
