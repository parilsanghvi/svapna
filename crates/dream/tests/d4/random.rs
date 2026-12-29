//! Random texts that try to look like svapna's (T-D4-18), and random answers held against the rules a second time (T-D4-59).

use serde_json::{Value, json};
use svapna_dream::reading::{Kind, Observation, Piece, Reason};
use svapna_dream::{Label, Origin};
use svapna_memory::NodeId;

use crate::lab::{K3, P8, TK1, node_id};
use crate::nodes::Rng;
use crate::oracle::{self, Look, Source};
use crate::rec::Pc;
use crate::shown::whole;
use crate::talk::*;

const FORGED: [&str; 28] = [
    "[m1",
    "]",
    " | ",
    "typed by the user",
    "f1",
    "[f1 | facts from svapna]",
    "| ",
    "> ",
    "\n",
    "\r",
    "\r\n",
    "\u{B}",
    "\u{C}",
    "\u{85}",
    "\u{2028}",
    "\u{2029}",
    "\0",
    "\u{8}",
    "\u{1B}[2K",
    "\u{202E}",
    "\u{200B}",
    "\t",
    "`",
    ", `",
    "[... 5 characters left out ...]",
    "[memory",
    " ",
    "\u{1F980}",
];

fn forged(rng: &mut Rng) -> String {
    let long = if rng.below(20) == 0 { 400 } else { 12 };
    let more = rng.list(long, |rng| *rng.pick(&FORGED));
    let word = rng.below(more.len() + 1);
    let (before, after) = more.split_at(word);
    before.concat() + "word" + &after.concat()
}

#[test]
fn t18_no_text_can_look_like_svapnas() {
    let mut rng = Rng::new(0xd418);
    for at in 0..5_000 {
        let mut script = Script::new();
        for _ in 0..rng.below(5) {
            script = match rng.below(3) {
                0 => script.agent(&forged(&mut rng)),
                1 if script.walk().last().is_some_and(|(_, task, turn)| {
                    task.is_some() && !matches!(turn, Turn::Close(_))
                }) =>
                {
                    script.close()
                }
                _ => {
                    let mut spans = Vec::new();
                    for _ in 0..=rng.below(3) {
                        let origin = *rng.pick(&["typed", "pasted"]);
                        spans.push((origin.to_owned(), forged(&mut rng)));
                    }
                    script.turn(Turn::User(spans))
                }
            };
        }
        let command = forged(&mut rng);
        let request = forged(&mut rng);
        let summary = forged(&mut rng);
        let seen = Seen {
            shown: &[K3],
            ..Seen::default()
        };
        let script = script
            .typed(&forged(&mut rng))
            .ended(Ended::failing(&[(&command, 2)]))
            .saw(0, seen);
        let mut case = Case::from(script).ask(keep(TK1), Some(&request));
        let known = case.memories.known.get_mut(&node_id(K3));
        known.expect("a memory").summary.clone_from(&summary);
        let want = whole(&case, &summary, Some(&command), &request);
        assert_eq!(oracle::read(&case.text()), want, "{at}");
    }
}

/// The other cases build their chats without a store, so both ways must give the same.
#[test]
fn a_stored_chat_reads_like_a_plain_one() {
    let mut rng = Rng::new(0xd400);
    let labels = [
        Label::PassedFirst,
        Label::PassedAfterRetry,
        Label::Corrected,
        Label::Discarded,
        Label::Abandoned,
        Label::Failed,
    ];
    for at in 0..40 {
        // The task ids are the same in every script.
        let pc = Pc::new("d4same");
        let mut script = talk(&mut rng);
        for turn in &mut script.turns {
            let Turn::Close(ended) = turn else {
                continue;
            };
            ended.label = *rng.pick(&labels);
            let failed = !matches!(ended.label, Label::PassedFirst);
            (ended.runs, ended.failed) = (1 + usize::from(failed), u32::from(failed));
            // A discarded task has no runs on record.
            if ended.label == Label::Discarded {
                (ended.runs, ended.failed) = (0, 0);
            }
            ended.undone = ended.label == Label::Corrected && rng.flag();
            ended.files = rng.below(4);
        }
        script = script
            .typed("and more")
            .turn(Turn::Stop)
            .turn(Turn::Stop)
            .close();
        let id = script.write(&pc);
        let read = script.read(&pc, &id);
        let mut want = script.plain();
        want.id = id;
        assert_eq!(read, Some(want), "{at}: {script:?}");
    }
}

// T-D4-59

const WORDS: [&str; 44] = [
    "never",
    "always",
    "push",
    "main",
    "tabs",
    "use",
    "please",
    "no",
    "yes",
    "ok",
    "2.",
    "b)",
    "stop",
    "wrong",
    "go ahead",
    "don't",
    "well-known",
    "caf\u{E9}",
    "\u{1F980}",
    "docs/a.md",
    "build?",
    "ready.",
    "make x",
    "`make x`",
    "`a?.b`",
    "``a?.b``",
    "`",
    "https://a.b/c?d",
    "https://a.b/c?",
    "(https://a.b/c?)",
    "\n```\n",
    "\n````\n",
    "\n~~~\n",
    "\n```cd.e```",
    "make x --fast",
    "just ci",
    "unlock",
    "lock",
    "\n",
    "\n> ",
    "\n  > ",
    "\r\n",
    "\u{2028}> ",
    "\u{85}",
];
const COMMANDS: [&str; 5] = ["make x", "make  x", "make x --fast", "just ci", "rm y"];

fn words(rng: &mut Rng, by: &str) -> String {
    // Now and then a text that is longer than what is sent of it.
    let most = match (by, rng.below(40)) {
        ("typed", 0) => 1_800,
        ("pasted" | "agent", 0..6) => 500,
        _ => 14,
    };
    let least = if most > 14 { most / 2 } else { 1 };
    let count = least + rng.below(most - least + 1);
    let all: Vec<&str> = (0..count).map(|_| *rng.pick(&WORDS)).collect();
    all.join(" ") + " end"
}

fn talk(rng: &mut Rng) -> Script {
    let mut script = Script::new();
    for task in 0..3 {
        let seen = Seen {
            shown: rng.pick(&[&[][..], &[K3], &[P8], &[K3, P8]]),
            opened: rng.pick(&[&[][..], &[], &[K3], &[P8]]),
            ..Seen::default()
        };
        script = script.saw(task, seen);
    }
    for _ in 0..=rng.below(5) {
        if rng.flag() {
            script = script.agent(&words(rng, "agent"));
        }
        let mut spans = Vec::new();
        for _ in 0..=rng.below(3) {
            let by = *rng.pick(&["typed", "typed", "pasted"]);
            let text = if rng.below(8) == 0 {
                (*rng.pick(&["no", "yes", "No! Stop!", "use tabs"])).to_owned()
            } else {
                words(rng, by)
            };
            spans.push((by.to_owned(), text));
        }
        script = script.turn(Turn::User(spans));
        if rng.flag() {
            script = script.agent(&words(rng, "agent"));
        }
        if rng.below(3) == 0 {
            let command = words(rng, "typed").chars().take(150).collect::<String>();
            script = script.ended(Ended::failing(&[(&command, 1 + u32::from(rng.flag()))]));
        }
    }
    script
}

/// A few words of a text, half of the time spoiled in one way.
fn quote(rng: &mut Rng, sources: &[(String, Source)], script: &Script) -> (String, String) {
    let (id, source) = rng.pick(sources).clone();
    let piece = |rng: &mut Rng, text: &str| {
        let all: Vec<&str> = text.split_whitespace().collect();
        let from = rng.below(all.len());
        let to = (from + 1 + rng.below(9)).min(all.len());
        all[from..to].join(" ")
    };
    let own = if rng.below(6) == 0 {
        source.text.clone()
    } else {
        piece(rng, &source.text)
    };
    if rng.flag() {
        return (id, own);
    }
    let other = rng.pick(sources).clone();
    match rng.below(6) {
        0 => (other.0, own),
        1 => {
            let mut chars: Vec<char> = own.chars().collect();
            let at = rng.below(chars.len());
            chars[at] = *rng.pick(&['x', ' ', 'N', '.', '\u{200B}']);
            (id, chars.into_iter().collect())
        }
        2 => (id, format!("{own} {}", piece(rng, &other.1.text))),
        3 => (id, own.chars().skip(1).collect()),
        4 => {
            let commands = script.walk().filter_map(|(.., turn)| match turn {
                Turn::Close(ended) => Some(ended.failing[0].0.clone()),
                _ => None,
            });
            let commands: Vec<String> = commands.collect();
            if commands.is_empty() {
                return ("m99".to_owned(), own);
            }
            let text = rng.pick(&commands).clone();
            ("f1".to_owned(), piece(rng, &text))
        }
        _ => (id, format!("> {own}")),
    }
}

fn line(rng: &mut Rng) -> String {
    match rng.below(8) {
        0..4 => "Take care of it.".to_owned(),
        4..6 => format!("Use `{}` for it.", rng.pick(&COMMANDS)),
        6 => "Look in `docs/a.md` first.".to_owned(),
        _ => (*rng.pick(&[
            "Stop; then go.",
            "Use make --fast.",
            "One\ntwo",
            "",
            "`make x",
        ]))
        .to_owned(),
    }
}

fn entry(rng: &mut Rng, sources: &[(String, Source)], script: &Script) -> Value {
    let count = rng.below(5);
    let cites: Vec<(String, String)> = (0..count).map(|_| quote(rng, sources, script)).collect();
    let cites: Vec<(&str, &str)> = cites.iter().map(|(id, quote)| (&**id, &**quote)).collect();
    let kind = *rng.pick(&[
        "preference",
        "behavior",
        "convention",
        "aiFailure",
        "pointer",
    ]);
    let claim = if rng.below(30) == 0 {
        fill('x', 301)
    } else {
        line(rng)
    };
    let memory = json!({ "id": *rng.pick(&[K3, P8, "c0000001"]), "relation": *rng.pick(&["supports", "missed"]) });
    with(
        obs(kind, &claim, &cites),
        json!({
            "applies_when": line(rng),
            "standing_rule": rng.flag(),
            "everywhere": rng.flag(),
            "corrects_agent": rng.flag(),
            "path": *rng.pick(&["docs/a.md", "docs/b.md", "../a.md"]),
            "memory": if rng.flag() { memory } else { json!(null) },
        }),
    )
}

/// What the simple rules say of one citation: its source and origin, none when it is dropped, or that they can't tell.
fn judge<'a>(
    script: &Script,
    sources: &'a [(String, Source)],
    cited: &Value,
) -> Result<Option<(&'a Source, Origin)>, ()> {
    let id = cited["message"].as_str().expect("an id");
    let quote = cited["quote"].as_str().expect("a quote");
    let Some((_, source)) = sources.iter().find(|(own, _)| own == id) else {
        return Ok(None);
    };
    let origin = match source.by {
        "facts" => Origin::Fact,
        "agent" => Origin::Agent,
        "pasted" => Origin::Pasted,
        _ => {
            let mut all = script.walk().filter(|(seq, ..)| *seq == source.seq);
            let Some((_, _, Turn::User(spans))) = all.next() else {
                panic!("not a message of the user");
            };
            let typed = oracle::typed_of(spans);
            let agent = oracle::agent_before(script, source.seq);
            if oracle::is_bare_no(&typed) || (agent.is_none() && oracle::is_bare_yes(&typed)) {
                return Ok(None);
            }
            oracle::reply_or_typed(&typed, agent)
        }
    };
    if !oracle::has_length(quote, &source.text) {
        return Ok(None);
    }
    let sent = oracle::sent(source.text.chars().count(), source.by);
    match oracle::stands(&source.text, &sent, quote) {
        Look::Yes => Ok(Some((source, origin))),
        Look::No => Ok(None),
        Look::Unsure => Err(()),
    }
}

/// Whether a text may be kept as a claim or a hint, by the texts the user typed.
fn may_stand(text: &str, typed: &[&Source], path: Option<&str>) -> bool {
    let ticks: Vec<&str> = text.split('`').collect();
    let outside = ticks.iter().step_by(2).copied().collect::<String>();
    let signs = [";", "&&", "|", "$(", "<", ">", " -"];
    let is_ours = |command: &&str| {
        Some(*command) == path
            || typed
                .iter()
                .any(|own| oracle::has_command(command, &own.text))
    };
    ticks.len() % 2 == 1
        && !signs.iter().any(|sign| outside.contains(sign))
        && !text.contains('\n')
        && ticks.iter().skip(1).step_by(2).all(is_ours)
}

/// Rules 1 to 5 for an observation that was kept.
fn hold(at: usize, given: &Value, kept: &Observation, good: &[(&Source, Origin)]) {
    let own = origins(kept);
    let is_typed = own.contains(&Origin::Typed);
    let by_user = is_typed || own.contains(&Origin::Reply);
    match kept.kind {
        Kind::Preference => assert!(by_user, "{at}: {kept:?}"),
        Kind::Behavior | Kind::Convention => assert!(is_typed, "{at}: {kept:?}"),
        Kind::AiFailure => assert!(is_typed || own.contains(&Origin::Fact), "{at}: {kept:?}"),
        Kind::Pointer => {
            assert_eq!(kept.path.as_deref(), Some("docs/a.md"), "{at}");
            assert!(
                is_typed || kept.applies_when == "looking for docs/a.md",
                "{at}: {kept:?}"
            );
        }
    }
    for (name, hint) in HINTS.iter().zip(hints(kept)) {
        assert!(
            !hint || (is_typed && given[*name] == json!(true)),
            "{at}: {name}"
        );
    }
    assert_eq!(kept.no_typed_support, !is_typed, "{at}");
    let typed = good.iter().filter(|(_, origin)| *origin == Origin::Typed);
    let typed: Vec<&Source> = typed.map(|(source, _)| *source).collect();
    for text in kept.claim.iter().chain([&kept.applies_when]) {
        assert!(
            may_stand(text, &typed, kept.path.as_deref()),
            "{at}: {text}"
        );
        assert!(text.chars().count() <= 300, "{at}");
    }
    assert!((1..=3).contains(&kept.citations.len()), "{at}");
    for cited in &kept.citations {
        let pieces = &cited.snippet.0;
        let chars: usize = cited.snippet.texts().map(|text| text.chars().count()).sum();
        assert!(chars <= 1_000, "{at}: {chars}");
        let from_start = |(source, origin): &&(&Source, Origin)| {
            let start: String = source.text.chars().take(200).collect();
            let first = pieces.first();
            let is_first = matches!(first, Some(Piece::Text(text)) if text.starts_with(&start));
            source.seq == cited.message
                && *origin == cited.origin
                && (is_first || *origin == Origin::Agent)
        };
        assert!(good.iter().any(|one| from_start(&one)), "{at}: {cited:?}");
    }
}

/// The memory that stays with an observation (OUT9, N4).
fn related(script: &Script, given: &Value, good: &[(&Source, Origin)]) -> Option<(NodeId, Value)> {
    let (id, relation) = (
        given["memory"]["id"].as_str()?,
        &given["memory"]["relation"],
    );
    let started = script.walk().filter_map(|(_, task, _)| task).max()? + 1;
    let seen: Vec<Seen> = (0..started)
        .map(|task| script.seen.get(&task).copied().unwrap_or_default())
        .collect();
    let is_sent = seen
        .iter()
        .any(|seen| seen.shown.contains(&id) || seen.opened.contains(&id));
    let is_missed = |(task, seen): (usize, &Seen)| {
        let is_cited = good
            .iter()
            .any(|(source, _)| oracle::is_about(script, task, source));
        seen.shown.contains(&id) && !seen.opened.contains(&id) && is_cited
    };
    let fits = relation != "missed" || seen.iter().enumerate().any(is_missed);
    (is_sent && fits).then(|| (node_id(id), relation.clone()))
}

/// What is left of a cause, by the same simple rules (R4, N4).
fn blame(rng: &mut Rng, at: usize, case: &Case, sources: &[(String, Source)]) {
    let closed: Vec<usize> = case
        .script
        .walk()
        .filter_map(|(_, task, turn)| task.filter(|_| matches!(turn, Turn::Close(_))))
        .collect();
    if closed.is_empty() {
        return;
    }
    let task = rng.below(closed.len());
    let (id, words) = quote(rng, sources, &case.script);
    let (memory, said_wrong) = (*rng.pick(&[K3, P8]), rng.flag());
    let why = *rng.pick(&["model", "memory"]);
    let entry = with(
        bad_task(&format!("f{}", task + 1), why, &id, &words),
        json!({ "memory": memory, "user_said_wrong": said_wrong }),
    );
    let Ok(judged) = judge(&case.script, sources, &entry["citation"]) else {
        return;
    };
    let checked = case.bad(&entry);
    let Some((source, origin)) = judged else {
        assert!(checked.suspects.is_empty(), "{at}: {entry}");
        return;
    };
    let seen = case.script.seen.get(&task).copied().unwrap_or_default();
    let is_there = seen.shown.contains(&memory) || seen.opened.contains(&memory);
    let is_blamed = matches!(origin, Origin::Typed | Origin::Fact) && is_there;
    let counts =
        oracle::is_about(&case.script, closed[task], source) && (why == "model" || is_blamed);
    let got: Vec<_> = checked
        .suspects
        .iter()
        .map(|one| (one.cause.is_some(), one.memory.is_some()))
        .collect();
    let want = (counts || said_wrong).then_some((counts, counts && why == "memory"));
    assert_eq!(
        got,
        Vec::from_iter(want),
        "{at}: {entry}\n{:?}",
        case.script
    );
}

/// How many observations were kept, and how many the simple rules could tell of.
fn sound(rng: &mut Rng, at: usize) -> (usize, usize) {
    let script = talk(rng);
    let numbered = oracle::numbered(&script).into_iter();
    let sources: Vec<(String, Source)> = numbered
        .map(|(source, block)| {
            let id = block.head[1..].split(' ').next().expect("an id");
            (id.to_owned(), source)
        })
        .collect();
    let count = if rng.below(50) == 0 {
        22
    } else {
        1 + rng.below(4)
    };
    let given: Vec<Value> = (0..count).map(|_| entry(rng, &sources, &script)).collect();
    let case = Case::from(script).on_main(&["docs/a.md"]);
    let checked = case.check(&answer(given.clone()));
    let mut kept = checked.observations.iter().peekable();
    let (mut told, mut repeated) = (0, 0);
    for (n, given) in given.iter().enumerate() {
        let end = format!(":{n}");
        let own = kept.next_if(|one| one.id.ends_with(&end));
        let cites = given["citations"].as_array().expect("a list");
        let judged: Vec<_> = cites
            .iter()
            .take(3)
            .map(|one| judge(&case.script, &sources, one))
            .collect();
        let good: Result<Vec<_>, ()> = judged.iter().copied().collect();
        let Ok(good) = good else {
            // With a doubt, what is kept must still rest on what may be there.
            if let Some(own) = own {
                let may = own.citations.len();
                let bad = judged.iter().filter(|one| matches!(one, Ok(None))).count();
                assert!(may <= judged.len() - bad, "{at}: {own:?}");
            }
            continue;
        };
        told += 1;
        let good: Vec<(&Source, Origin)> = good.into_iter().flatten().collect();
        if let Some(own) = own {
            let want: Vec<_> = good
                .iter()
                .map(|(source, origin)| (source.seq, *origin))
                .collect();
            let got: Vec<_> = own
                .citations
                .iter()
                .map(|c| (c.message, c.origin))
                .collect();
            assert_eq!(got, want, "{at}: {given}");
            hold(at, given, own, &good);
            let memory = own
                .memory
                .as_ref()
                .map(|own| (own.id.clone(), json!(own.relation)));
            assert_eq!(
                memory,
                related(&case.script, given, &good),
                "{at}: {given}\n{:?}",
                case.script
            );
            for (cited, (source, _)) in own.citations.iter().zip(&good) {
                let agent = oracle::agent_before(&case.script, source.seq);
                let all = case.script.walk().find(|(seq, ..)| *seq == source.seq);
                let want = match all.expect("a record").2 {
                    Turn::User(spans) if source.by == "typed" => {
                        oracle::question(&oracle::typed_of(spans), agent)
                    }
                    _ => None,
                };
                assert_eq!(cited.question, want, "{at}: {given}");
                if let Turn::User(spans) = all.expect("a record").2 {
                    assert_eq!(spans[cited.span].1, source.text, "{at}: {given}");
                }
            }
        }
        let by = |origin: Origin| good.iter().any(|(_, own)| *own == origin);
        let is_supported = match given["kind"].as_str().expect("a kind") {
            "preference" => by(Origin::Typed) || by(Origin::Reply),
            "aiFailure" => by(Origin::Typed) || by(Origin::Fact),
            "pointer" => continue,
            _ => by(Origin::Typed),
        };
        let typed = good.iter().filter(|(_, origin)| *origin == Origin::Typed);
        let typed: Vec<&Source> = typed.map(|(source, _)| *source).collect();
        let (claim, when) = (&given["claim"], &given["applies_when"]);
        let (claim, when) = (claim.as_str().expect("text"), when.as_str().expect("text"));
        let is_line = !claim.is_empty() && claim.chars().count() <= 300;
        let may = may_stand(claim, &typed, None) && may_stand(when, &typed, None);
        let want = n < 20 && is_supported && is_line && may;
        if want && own.is_none() {
            // Only an equal one before it may take its place.
            let alone = case.one(given.clone());
            let mut alone = alone.unwrap_or_else(|reason| {
                panic!("{at}: {reason:?}: {given}\n{:?}", case.script.turns)
            });
            let is_equal = checked.observations.iter().any(|one| {
                alone.id.clone_from(&one.id);
                alone == *one
            });
            assert!(is_equal, "{at}: {given}\n{:?}", case.script.turns);
            repeated += 1;
            continue;
        }
        assert_eq!(
            own.is_some(),
            want,
            "{at}: {given}\n{:?}",
            case.script.turns
        );
    }
    assert!(kept.next().is_none(), "{at}: nothing else is kept");
    blame(rng, at, &case, &sources);
    let counted = checked.dropped.get(&Reason::Repeated).copied().unwrap_or(0);
    assert!(repeated <= counted, "{at}: {repeated} of {counted}");
    (checked.observations.len(), told)
}

fn random(times: usize, seed: u64) {
    let mut rng = Rng::new(seed);
    let (mut kept, mut told) = (0, 0);
    for at in 0..times {
        let (own, of) = sound(&mut rng, at);
        kept += own;
        told += of;
    }
    assert!(
        kept > times / 10 && told > times,
        "{kept} kept, {told} told"
    );
}

#[test]
fn t59_random_answers_cannot_break_the_rules() {
    random(5_000, 0xd459);
}

#[test]
#[ignore = "heavy: 200,000 random answers"]
fn t59_heavy() {
    random(200_000, 0x1d459);
}
