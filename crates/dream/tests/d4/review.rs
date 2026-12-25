//! The rules N1 to N5 of the second review: a bare yes, hidden values, whose task a citation is about, and what is counted (T-D4-66 to 69), and what isn't a question (T-D4-71).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use svapna_dream::Origin::{self, Reply, Typed};
use svapna_dream::reading::{Cause, Reason, Relation};

use crate::lab::{K3, P8, node_id};
use crate::origins::heard;
use crate::talk::*;

fn wish(cites: &[(&str, &str)]) -> Value {
    obs("preference", "Do it.", cites)
}

// T-D4-66

/// Only yes with polite words, or only yes with no, each a whole message.
const EMPTY: [&str; 16] = [
    "Thanks, that looks good to me.",
    "LGTM!",
    "Perfect, thank you.",
    "please continue",
    "That's great, proceed.",
    "Sounds good, do it now.",
    "alright",
    "yes, please do",
    "no, yes, no",
    "yes, no, stop",
    "Thanks, looks good to me.",
    "nice, go ahead please",
    "cool, works for me",
    "> Always use tabs.\nthanks, looks good",
    "yes",
    "go ahead",
];
/// The same with one word that says something, or polite words next to a no.
const FULL: [&str; 12] = [
    "Stop, that looks wrong to me.",
    "That's wrong.",
    "No thanks.",
    "nope, good for now",
    "Thanks, that looks good to use.",
    "LGTM, squash",
    "please use tabs",
    "No thanks, tabs.",
    "Goodness.",
    "thankful",
    "good 2 me",
    "Sounds good, always do that",
];

fn last_line(text: &str) -> &str {
    text.rsplit('\n').next().expect("a line")
}

#[test]
fn t66_a_bare_yes_after_an_agents_text_is_a_reply() {
    for (all, want) in [(&EMPTY[..], Reply), (&FULL[..], Typed)] {
        for text in all {
            let case = Case::from(Script::new().agent(AS).typed(text));
            let quote = [("m2", last_line(text))];
            let kept = case.one(hinted(wish(&quote))).expect(text);
            assert_eq!(origins(&kept), [want], "{text}");
            assert_eq!(hints(&kept), [want == Typed; 3], "{text}");
            let rule = case.one(obs("convention", "Do it.", &quote));
            assert_eq!(rule.is_ok(), want == Typed, "{text}");
        }
    }
    let long = "good ".repeat(39) + "good";
    assert_eq!(heard(Some(AS), &long), (Reply, None), "no limit of words");
    let long = "good ".repeat(39) + "tabs";
    assert_eq!(heard(Some(AS), &long), (Typed, None));
}

#[test]
fn t66_a_bare_yes_after_nothing_is_dropped() {
    for before in [&[][..], &["Use pnpm in this repo."]] {
        let after = |text: &str| {
            let script = before
                .iter()
                .fold(Script::new(), |script, text| script.typed(text));
            Case::from(script.typed(text).close()).ask(keep("another"), None)
        };
        let id = format!("m{}", before.len() + 1);
        for text in EMPTY {
            let case = after(text);
            let quote = last_line(text);
            assert_eq!(
                case.one(wish(&[(&id, quote)])),
                Err(Reason::BareYes),
                "{text}"
            );
            let bad = case.bad(&bad_task("f1", "model", &id, quote));
            assert_eq!(bad.dropped, [(Reason::BareYes, 1)].into(), "{text}");
            let entry = json!({ "question": "q1", "corrects": true, "citation": cite(&id, quote) });
            assert!(case.answered(&entry).answers.is_empty(), "{text}");
        }
        for text in FULL {
            let kept = after(text).one(wish(&[(&id, text)])).expect(text);
            assert_eq!(origins(&kept), [Typed], "{text}");
        }
        for text in ["no", "No! Stop!"] {
            let got = after(text).one(wish(&[(&id, text)]));
            assert_eq!(got, Err(Reason::BareNo), "{text}");
        }
    }
}

#[test]
fn t66_all_that_was_typed_in_the_message_counts() {
    let origin = |spans: &[(&str, &str)]| {
        let case = Case::from(Script::new().agent(AS).says(spans));
        origins(&case.one(wish(&[("m2a", "thanks")])).expect("kept"))
    };
    assert_eq!(
        origin(&[("typed", "thanks"), ("typed", "use tabs")]),
        [Typed]
    );
    assert_eq!(
        origin(&[("typed", "thanks"), ("typed", "looks good")]),
        [Reply]
    );
    assert_eq!(
        origin(&[("typed", "thanks"), ("pasted", "use tabs")]),
        [Reply]
    );
}

#[test]
fn t66_polite_words_say_nothing_without_a_no() {
    for (text, want) in [
        ("Thanks, that looks good to me.", false),
        ("Thanks, looks good to me.", false),
        ("yes, please do", false),
        ("yes, no, stop", false),
        ("That's wrong.", false),
        ("Stop, that looks wrong to me.", true),
        ("no thanks, stop please", true),
        ("Thanks, that breaks the build.", true),
        ("no thanks, use tabs", true),
    ] {
        let case = Case::from(Script::new().agent(AS).typed(text).close());
        let checked = case.bad(&bad_task("f1", "model", "m2", text));
        assert_eq!(checked.suspects[0].heard.says_something, want, "{text}");
    }
}

// T-D4-67

/// M2's list doesn't know the values, so only what was hidden from the model decides.
fn unknown(script: Script) -> Case {
    let mut case = Case::from(script).with_secrets();
    case.held.clear();
    case
}

#[test]
fn t67_a_span_with_a_hidden_value() {
    let key = format!("The key is {HK} for now.");
    let case = unknown(
        Script::new()
            .says(&[("typed", "Use tabs in this repo."), ("pasted", &key)])
            .typed(&format!("Never print it. {key}"))
            .close(),
    );
    let tabs = ("m1a", "Use tabs in this repo.");
    let rows = [
        ("another span", vec![tabs], true),
        ("a paste", vec![tabs, ("m1b", "The key is")], false),
        ("beside it", vec![("m2", "Never print it.")], false),
        ("one of two", vec![tabs, ("m2", "Never print it.")], false),
    ];
    for (row, cites, is_kept) in rows {
        let got = case.one(wish(&cites)).map(|_| ());
        let want = if is_kept { Ok(()) } else { Err(Reason::Secret) };
        assert_eq!(got, want, "{row}");
    }
    let bad = case.bad(&bad_task("f1", "model", "m2", "Never print it."));
    assert_eq!(bad.suspects.len(), 1, "a cause keeps no quote");
}

#[test]
fn t67_the_agents_text_behind_the_question() {
    let clean = "I put it in the file. Should I go on with the rest?";
    let near = format!("I used {HK} there.\n\nShould I go on with the rest?");
    let far = format!("I used {HK} there. {}\n\nGo on?", fill('a', 3_000));
    let over = "please ".to_owned() + &"always use tabs here ".repeat(7);
    assert_eq!(over.split_whitespace().count(), 29);
    let short = "please always use tabs in all of the files here";
    let got = |script: Script, id: &str, quote: &str| {
        let case = unknown(script);
        case.one(wish(&[(id, quote)]))
            .map(|kept| kept.citations[0].question.is_some())
    };
    let rows: [(&str, &str, Result<bool, Reason>); 6] = [
        (clean, "yes do it", Ok(true)),
        (clean, short, Ok(true)),
        (&near, "yes do it", Err(Reason::Secret)),
        (&near, short, Err(Reason::Secret)),
        (&far, short, Err(Reason::Secret)),
        (&near, over.trim(), Ok(false)),
    ];
    for (agent, quote, want) in rows {
        let script = Script::new().agent(agent).typed(quote);
        assert_eq!(got(script, "m2", quote), want, "{agent:.30}, {quote}");
    }
    let older = Script::new()
        .typed("Go.")
        .agent(&near)
        .typed("a")
        .agent(clean);
    assert_eq!(
        got(older.typed(short), "m5", short),
        Ok(true),
        "not the last"
    );
    let two = unknown(Script::new().agent(&near).typed(short));
    let own = obs(
        "preference",
        "Do it.",
        &[("m2", short), ("m1", "Should I go on with")],
    );
    assert_eq!(two.one(own), Err(Reason::Secret), "the agent's text itself");
}

// T-D4-68

/// Three closed tasks and an open one: the agent speaks in TK1 and TK2, but not in TK3.
fn four_tasks() -> Case {
    let shown = |shown: &'static [&'static str]| Seen {
        shown,
        ..Seen::default()
    };
    let script = Script::new()
        .typed("Please fix the lock file.")
        .agent("I changed the lock file.")
        .close()
        .typed("That broke the lock file again.")
        .typed("And it is slow since then.")
        .agent("I put the old one back.")
        .typed("It still breaks the lock file.")
        .close()
        .typed("Now write the docs, all of them.")
        .close()
        .typed("The docs miss the installer.")
        .agent("I added the installer.")
        .saw(0, shown(&[K3]))
        .saw(1, shown(&[P8]));
    Case::from(script)
}

const FACT: &str = "gate runs: 1;";
const OWN: (&str, &str) = ("m1", "fix the lock file");
const NEXT: (&str, &str) = ("m3", "broke the lock file again");
const SECOND: (&str, &str) = ("m4", "it is slow since then");
const AGENTS: (&str, &str) = ("m5", "I put the old one back.");
const LATER: (&str, &str) = ("m6", "It still breaks the lock file.");
const THIRD: (&str, &str) = ("m7", "write the docs, all of them");
const FOURTH: (&str, &str) = ("m8", "The docs miss the installer.");

/// Whether a cause counts for a task with this citation, with the same answer with and without the user's word.
fn is_blamed(task: &str, cited: (&str, &str)) -> bool {
    let case = four_tasks();
    let blame = |said_wrong: bool| {
        let entry = bad_task(task, "model", cited.0, cited.1);
        case.bad(&with(entry, json!({ "user_said_wrong": said_wrong })))
    };
    let (alone, said) = (blame(false), blame(true));
    let counts = alone.suspects.len() == 1;
    let other: BTreeMap<Reason, u32> = [(Reason::OtherTask, 1)].into();
    let (dropped, trimmed) = if counts {
        (BTreeMap::new(), BTreeMap::new())
    } else {
        (other.clone(), other)
    };
    assert_eq!(alone.dropped, dropped, "{task}, {cited:?}");
    assert_eq!(alone.trimmed, BTreeMap::new(), "{task}, {cited:?}");
    assert_eq!(said.dropped, BTreeMap::new(), "{task}, {cited:?}");
    assert_eq!(said.trimmed, trimmed, "{task}, {cited:?}");
    let [one] = &said.suspects[..] else {
        panic!("what the user said stays: {task}, {cited:?}");
    };
    assert!(one.said_wrong && one.memory.is_none());
    assert_eq!(one.cause, counts.then_some(Cause::Model));
    counts
}

#[test]
fn t68_a_cause_is_about_its_task() {
    for (task, cited, want) in [
        ("f1", ("f1", FACT), true),
        ("f1", OWN, true),
        ("f1", ("m2", "I changed the lock file."), true),
        ("f1", NEXT, true),
        ("f1", SECOND, true),
        ("f1", LATER, false),
        ("f1", ("f2", FACT), false),
        ("f1", ("f3", FACT), false),
        ("f1", THIRD, false),
        ("f1", FOURTH, false),
        ("f2", ("f2", FACT), true),
        ("f2", NEXT, true),
        ("f2", LATER, true),
        ("f2", THIRD, true),
        ("f2", OWN, false),
        ("f2", ("f1", FACT), false),
        ("f2", FOURTH, false),
        ("f3", ("f3", FACT), true),
        ("f3", FOURTH, true),
        ("f3", LATER, false),
        ("f3", ("f2", FACT), false),
    ] {
        assert_eq!(is_blamed(task, cited), want, "{task}, {cited:?}");
    }
}

#[test]
fn t68_the_next_tasks_facts_are_not_about_this_one() {
    assert!(!is_blamed("f2", ("f3", FACT)), "TK3 has no agent text");
}

#[test]
fn t68_the_agents_first_text_is_not_before_itself() {
    assert!(!is_blamed("f1", AGENTS));
}

#[test]
fn t68_missed_is_about_a_task_that_was_shown_it() {
    let case = four_tasks();
    let related = |relation: &str, id: &str, cites: &[(&str, &str)]| {
        let memory = json!({ "memory": { "id": id, "relation": relation } });
        let (kept, trimmed) = case
            .trimmed(with(wish(cites), memory))
            .expect("the observation stays");
        let own = kept.memory.map(|memory| (memory.id, memory.relation));
        let reasons: &[Reason] = if own.is_some() {
            &[]
        } else {
            &[Reason::UnknownMemory]
        };
        assert_eq!(trimmed, reasons, "{id}, {cites:?}");
        own
    };
    let missed = Relation::Missed;
    let rows: [(&str, &[(&str, &str)], bool); 13] = [
        (K3, &[OWN], true),
        (K3, &[NEXT], true),
        (K3, &[SECOND], true),
        (K3, &[LATER], false),
        (K3, &[THIRD], false),
        (K3, &[LATER, OWN], true),
        (K3, &[LATER, ("f1", FACT)], true),
        (K3, &[LATER, ("f2", FACT)], false),
        (P8, &[OWN], false),
        (P8, &[NEXT], true),
        (P8, &[LATER], true),
        (P8, &[THIRD], true),
        (P8, &[FOURTH], false),
    ];
    for (id, cites, stays) in rows {
        let want = stays.then(|| (node_id(id), missed));
        assert_eq!(related("missed", id, cites), want, "{id}, {cites:?}");
        for (name, relation) in [
            ("supports", Relation::Supports),
            ("contradicts", Relation::Contradicts),
        ] {
            let want = Some((node_id(id), relation));
            assert_eq!(related(name, id, cites), want, "{id}, {cites:?}");
        }
    }
}

// T-D4-69

/// The counts by the names they are stored with.
fn short(case: &Case) -> Value {
    json!(case.check(&answer([])).short)
}

#[test]
fn t69_why_a_short_message_was_a_reply() {
    let none = json!({});
    let earlier = json!({ "askedEarlier": 1 });
    let rows = [
        ("Shall I go on?", &none),
        ("I changed it.", &none),
        ("I changed `a?.b` in there.", &none),
        ("I changed `a?.b` in there.\n\nAll done.", &none),
        (AU, &none),
        ("All done.\n\nI changed `a?.b` in there, all fine?", &none),
        (AE, &earlier),
        ("Shall I go on?\n\nI changed `a?.b` in there.", &earlier),
        ("Shall I go on?\n\n```\nlet a = b?;\n```", &earlier),
    ];
    for (agent, want) in rows {
        let script = Script::new().typed("Go.").agent(agent);
        let case = Case::from(script.typed("use pnpm here"));
        assert_eq!(short(&case), *want, "{agent}");
    }
}

#[test]
fn t69_only_the_rule_of_eight_words_is_counted() {
    for (typed, want) in [
        ("use pnpm here", true),
        ("use pnpm here and never npm in scripts", true),
        ("use pnpm here and never npm in scripts now", false),
        ("yes, use pnpm", false),
        ("2. and tabs", false),
        ("Thanks, that looks good to me.", false),
        ("No thanks.", true),
        ("> use pnpm here", false),
    ] {
        let case = Case::from(Script::new().typed("Go.").agent(AE).typed(typed));
        let want = if want {
            json!({ "askedEarlier": 1 })
        } else {
            json!({})
        };
        assert_eq!(short(&case), want, "{typed}");
    }
    let pasted = Case::from(Script::new().typed("Go.").agent(AE).pasted("use pnpm here"));
    assert_eq!(short(&pasted), json!({}), "nothing was typed");
}

#[test]
fn t69_the_agents_text_in_an_earlier_task_and_in_other_parts() {
    let ask = "Shall I go on?";
    let script = Script::new()
        .typed("Please fix the lock file.")
        .agent(ask)
        .typed("use pnpm here")
        .close()
        .typed("use tabs here")
        .typed("and never spaces")
        .agent(AE)
        .typed("use this list");
    let counted = |part| short(&Case::from(script.clone()).part(part));
    let earlier = json!({ "earlierTask": 2 });
    assert_eq!(
        counted(1..=8),
        json!({ "askedEarlier": 1, "earlierTask": 2 })
    );
    assert_eq!(counted(1..=4), json!({}));
    assert_eq!(counted(5..=6), earlier, "asked in the part before");
    assert_eq!(counted(7..=8), json!({ "askedEarlier": 1 }));
}

#[test]
fn t69_other_quotation_marks() {
    let curly = "Don\u{2019}t push to \u{201C}main\u{201D} or \u{2018}dev\u{2019} today.";
    let straight = "Don't push to \"main\" or 'dev' today.";
    for (text, other) in [(curly, straight), (straight, curly)] {
        let paste = format!("{} {text}", fill('a', 700));
        let spans = [("typed", text), ("pasted", &paste)];
        let case = Case::from(Script::new().says(&spans));
        let one = |id: &str, quote: &str| case.one(wish(&[(id, quote)])).map(|_| ());
        assert_eq!(one("m1a", text), Ok(()));
        assert_eq!(one("m1a", other), Err(Reason::OtherMarks), "{other}");
        let wrong = other.replace("push", "pull");
        assert_eq!(one("m1a", &wrong), Err(Reason::NotFound), "{wrong}");
        assert_eq!(one("m1b", other), Err(Reason::NotFound), "not sent");
        let both = wish(&[("m1a", "push to"), ("m1a", other), ("m1a", text)]);
        let (kept, trimmed) = case.trimmed(both).expect("one is left of three");
        let origins: Vec<Origin> = origins(&kept);
        assert_eq!(origins, [Typed]);
        assert_eq!(trimmed, [Reason::QuoteLength, Reason::OtherMarks]);
    }
    let dash = Case::from(Script::new().typed("Use tabs \u{2013} never spaces."));
    let got = dash.one(wish(&[("m1", "Use tabs - never spaces.")]));
    assert_eq!(got, Err(Reason::NotFound), "only quotation marks");
}

// T-D4-71

/// What three typed words are after this text of the agent, and the question kept with them.
fn answers(agent: &str) -> (Origin, String) {
    let (origin, question) = heard(Some(agent), "use pnpm here");
    (origin, question.expect("a short message keeps it"))
}

#[test]
fn t71_a_question_mark_in_code_or_a_link_asks_nothing() {
    for agent in [
        "I changed `a?.b` in there.",
        "I changed `a?.b` and `c?.d` in there.",
        AU,
        "The list is [here](https://example.com/a?b=1).",
        "```\nlet a = b?;\n```",
        "```rust\nlet a = b?;\n```",
        "  ~~~\nlet a = b?;\n  ~~~",
        "I changed `a\u{FF1F}b` in there.",
    ] {
        assert_eq!(answers(agent), (Typed, agent.to_owned()), "{agent}");
        assert_eq!(heard(Some(agent), "yes, use pnpm").0, Reply, "{agent}");
    }
    for (agent, last) in [
        ("I changed `a?.b` in there.\n\nAll done.", "All done."),
        ("```\nlet a = b?;\n\nlet c = d?;\n```", "let c = d?;\n```"),
    ] {
        assert_eq!(answers(agent), (Typed, last.to_owned()), "{agent}");
    }
}

#[test]
fn t71_a_real_question_beside_code_or_a_link() {
    for agent in [
        "I changed `a?.b` in there. All fine?",
        "All fine? I changed `a?.b` in there.",
        "See https://example.com/a?b=1 for it, all fine?",
        "```\nlet a = b?;\n```\nAll fine?",
        "All fine\u{FF1F} I changed `a?.b` in there.",
        "The ` sign is gone. Shall I go on?",
        "I changed `a.b` and the ` sign. Go on?",
        "Shall I use `a.b`?",
    ] {
        assert_eq!(answers(agent), (Reply, agent.to_owned()), "{agent}");
    }
}

#[test]
fn t71_the_question_kept_is_the_real_one() {
    let ask = "Shall I go on?";
    for later in [
        "I changed `a?.b` in there.",
        AU,
        "```\nlet a = b?;\n```",
        "```\nlet a = b?;\n\nlet c = d?;\n```\n\nAll done.",
    ] {
        for end in ["\n", "\r\n"] {
            let agent = format!("I read it.\n\n{ask}\n\n{later}").replace('\n', end);
            assert_eq!(answers(&agent), (Reply, ask.to_owned()), "{agent}");
        }
    }
    let agent = format!("```\nlet a = b?;\n```\n\n{ask}\n\nOr `a?.b`.");
    assert_eq!(answers(&agent), (Reply, ask.to_owned()));
}

#[test]
fn t71_code_in_two_backticks() {
    let agent = "I changed ``a?.b`` in there.";
    assert_eq!(answers(agent).0, Typed);
}

#[test]
fn t71_where_a_fence_ends() {
    for (open, inner) in [("````", "```"), ("~~~", "```"), ("```", "~~~")] {
        let agent = format!("{open}\n{inner}\nlet a = b?;\n{inner}\n{open}");
        assert_eq!(answers(&agent).0, Typed, "{agent}");
    }
    let more = "```\n``` is not the end\nlet a = b?;\n```";
    assert_eq!(answers(more).0, Typed);
    for (open, close) in [("```", "````"), ("~~~ `a`", "~~~")] {
        let agent = format!("{open}\nlet a = b?;\n{close}\n\nShall I go on?");
        let want = (Reply, "Shall I go on?".to_owned());
        assert_eq!(answers(&agent), want, "{agent}");
    }
}

#[test]
fn t71_a_line_that_starts_with_code_in_three_backticks() {
    let agent = "```a.b``` is changed.\n\nShall I go on?";
    assert_eq!(answers(agent), (Reply, "Shall I go on?".to_owned()));
}

#[test]
fn t71_a_question_that_ends_with_a_link() {
    for agent in [
        "Shall I use https://example.com/list?",
        "(Shall I use https://example.com/list?)",
        "Shall I use **https://example.com/list?** It is new.",
        "Shall I use [the list](https://example.com/a?b=1)?",
        "Shall I use https://example.com/list\u{FF1F}",
    ] {
        assert_eq!(answers(agent), (Reply, agent.to_owned()), "{agent}");
    }
    let marks = "I used (https://example.com/a?b=1).";
    assert_eq!(answers(marks).0, Typed);
}
