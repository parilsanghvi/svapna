//! How far a chat is read, and where it is cut into parts (T-D4-02 to 05).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use svapna_dream::reading::{Form, PART_TOKENS, Reason, reach};
use svapna_memory::{Date, estimate_tokens};

use crate::lab::time;
use crate::nodes::Rng;
use crate::oracle::{self, Row};
use crate::rec::{NOW, Pc, Zone, days};
use crate::talk::*;

fn due(case: &Case, watermark: u64) -> Option<u64> {
    reach(&case.chat, watermark, &BTreeSet::new(), &*Zone::new(NOW))
}

/// TK1 at 1 to 6 and TK2 at 7 to 12, then an open task.
fn two_tasks() -> Script {
    Script::new()
        .typed("one, first")
        .agent("answer one")
        .agent("answer two")
        .typed("one, second")
        .agent("answer three")
        .close()
        .typed("two, first")
        .agent("answer four")
        .agent("answer five")
        .typed("two, second")
        .agent("answer six")
        .close()
        .typed("three, first")
        .agent("answer seven")
}

#[test]
fn t02_how_far_a_chat_is_read() {
    let pc = Pc::new("d4t02");
    let case = two_tasks().stored(&pc);
    assert_eq!(due(&case, 3), Some(12));
    assert_eq!(due(&case, 12), None, "an open task waits for its end");
    assert_eq!(due(&case, 11), Some(12), "a task whose last record is left");
    let text = case.part(4..=12).text();
    assert!(text.starts_with("[m1 | the agent]\n| answer two\n[m2 | typed by the user]\n"));
    for left_out in ["one, first", "answer one", "three, first", "answer seven"] {
        assert!(!text.contains(left_out), "{left_out}: {text}");
    }

    let more = two_tasks()
        .typed("three, second")
        .agent("answer eight")
        .close();
    assert_eq!(more.last(), 17);
    let case = more.stored(&pc);
    assert_eq!(due(&case, 12), Some(17), "the next night");
    let text = case.part(13..=17).text();
    let heads: Vec<String> = oracle::read(&text).into_iter().map(|b| b.head).collect();
    let want = [
        "[m1 | the agent]",
        "[m2 | typed by the user]",
        "[m3 | the agent]",
        "[m4 | typed by the user]",
        "[m5 | the agent]",
        "[f1 | facts from svapna]",
    ];
    assert_eq!(heads, want);
}

/// One open task whose user messages came at these times, each with an answer right after it.
fn open_task(times: &[&str]) -> Case {
    let script = times.iter().fold(Script::new(), |script, at| {
        script.typed(at).agent("an answer")
    });
    let mut case = Case::from(script);
    for (message, at) in case
        .chat
        .messages
        .iter_mut()
        .zip(times.iter().flat_map(|at| [at, at]))
    {
        message.at = Some(time(at));
    }
    case
}

fn december(list: &[u32]) -> BTreeSet<Date> {
    let all: Vec<String> = list.iter().map(|day| format!("2026-12-{day:02}")).collect();
    days(&all.iter().map(String::as_str).collect::<Vec<_>>())
}

#[test]
fn t03_the_tail() {
    let first = "2026-12-01T06:00:00Z";
    let four = [2, 3, 4, 7];
    let five = [2, 3, 4, 7, 8];
    let read = |case: &Case, active: &[u32], now: &str| {
        let active: Vec<u32> = [1].iter().chain(active).copied().collect();
        reach(&case.chat, 0, &december(&active), &*Zone::new(now))
    };
    let case = open_task(&[first]);
    let rows = [
        ("a", &four[..], "2026-12-14T06:30:00Z", None),
        ("b", &five[..], "2026-12-08T18:20:00Z", None),
        ("c", &five[..], "2026-12-08T18:40:00Z", Some(2)),
        ("d", &[][..], "2026-12-08T18:40:00Z", None),
        ("e", &[][..], "2026-12-15T18:29:00Z", None),
        ("f", &[][..], "2026-12-15T18:31:00Z", Some(2)),
    ];
    for (row, active, now, want) in rows {
        assert_eq!(read(&case, active, now), want, "{row}");
    }
    let again = open_task(&[first, "2026-12-08T06:00:00Z"]);
    assert_eq!(read(&again, &five, "2026-12-08T18:40:00Z"), None, "g");

    let every: Vec<String> = (1..=20)
        .map(|day| format!("2026-12-{day:02}T06:00:00Z"))
        .collect();
    let every: Vec<&str> = every.iter().map(String::as_str).collect();
    let busy = open_task(&every);
    let all: Vec<u32> = (2..=20).collect();
    let night = "2026-12-20T16:30:00Z";
    assert_eq!(read(&busy, &all, night), Some(10), "h: the last of 5 Dec");
    assert_eq!(
        reach(&busy.chat, 10, &december(&all), &*Zone::new(night)),
        None,
        "h, again"
    );

    let text = case.text();
    assert!(!text.contains("facts from svapna"), "c and f: {text}");
}

#[test]
fn t03_a_task_that_closes_after_its_tail_was_read() {
    let case = Case::from(
        Script::new()
            .typed("one")
            .agent("two")
            .typed("three")
            .agent("four")
            .close(),
    );
    assert_eq!(due(&case, 2), Some(5));
    let text = case.part(3..=5).text();
    let heads: Vec<String> = oracle::read(&text).into_iter().map(|b| b.head).collect();
    let want = [
        "[m1 | the agent]",
        "[m2 | typed by the user]",
        "[m3 | the agent]",
        "[f1 | facts from svapna]",
    ];
    assert_eq!(heads, want);
}

/// The next part after a tail that ended with the agent's text, from the store and without one.
fn after_a_tail(name: &str, then: impl Fn(Script) -> Script, want: &[&str]) {
    let said = "Here it is. Better?";
    let tail = Script::new().typed("Try the other layout.").agent(said);
    let script = then(tail);
    let last = script.last();
    for case in [script.clone().stored(&Pc::new(name)), Case::from(script)] {
        assert_eq!(due(&case, 2), Some(last));
        let text = case.part(3..=last).text();
        let heads: Vec<String> = oracle::read(&text).into_iter().map(|b| b.head).collect();
        assert_eq!(heads, want);
        assert_eq!(text.matches(said).count(), 1, "{text}");
        assert!(!text.contains("Try the other"), "{text}");
    }
}

const AGENT: &str = "[m1 | the agent]";
const FACTS: &str = "[f1 | facts from svapna]";

#[test]
fn t70_a_task_that_closes_without_a_new_message_of_the_user() {
    after_a_tail("d4t70", Script::close, &[AGENT, FACTS]);
}

#[test]
fn t70_the_same_with_one_more_task() {
    let next = |script: Script| script.close().typed("Now the docs.").close();
    let typed = "[m2 | typed by the user]";
    let want = [AGENT, FACTS, typed, "[f2 | facts from svapna]"];
    after_a_tail("d4t70b", next, &want);
}

#[test]
fn t70_a_closing_text_that_went_out_already() {
    let said = "Here it is. Better?";
    let script = Script::new()
        .typed("Try the other layout.")
        .agent(said)
        .typed("Leave it like that.")
        .close();
    for (part, is_there) in [(1..=3, true), (4..=4, false)] {
        let case = script.clone().stored(&Pc::new("d4t70c")).part(part);
        let text = case.text();
        assert_eq!(text.contains(said), is_there, "{text}");
        assert_eq!(text.starts_with(FACTS), !is_there, "{text}");
    }
}

#[test]
fn t03_a_message_from_before_svapna_wrote_times() {
    let mut case = open_task(&["2026-12-08T06:00:00Z"]);
    for message in &mut case.chat.messages {
        message.at = None;
    }
    let clock = Zone::new("2026-12-08T18:40:00Z");
    assert_eq!(reach(&case.chat, 0, &BTreeSet::new(), &*clock), Some(2));
}

// Parts

/// The tokens of a part as the budget counts them, the instructions included.
fn tokens(case: &Case, part: &RangeInclusive<u64>, instructions: usize) -> u64 {
    let text = case.reading(|reading| reading.render(part, Form::Whole).text().len());
    estimate_tokens(text + instructions)
}

fn parts(case: &Case, instructions: usize) -> Vec<RangeInclusive<u64>> {
    case.reading(|reading| reading.parts(1, case.script.last(), instructions))
}

/// Typed spans of 6,000 characters at most that make a message of about `tokens`.
fn message(tokens: usize) -> Vec<(String, String)> {
    let mut left = tokens * 3 / 4;
    let mut spans = Vec::new();
    while left > 0 {
        let now = left.min(6_000);
        spans.push(("typed".to_owned(), fill('\u{1F980}', now)));
        left -= now;
    }
    spans
}

/// One closed task for each number of tokens.
fn tasks(sizes: &[usize]) -> Script {
    let each = |script: Script, size: &usize| script.turn(Turn::User(message(*size))).close();
    sizes.iter().fold(Script::new(), each)
}

const INSTRUCTIONS: usize = 3_000;

#[test]
fn t04_where_a_part_ends() {
    let cut = |script: Script| {
        let case = Case::from(script);
        let parts = parts(&case, INSTRUCTIONS);
        (case, parts)
    };
    assert_eq!(cut(tasks(&[9_000, 9_000])).1, [1..=4], "a");
    let (_, b) = cut(tasks(&[9_000, 9_000, 9_000]));
    assert_eq!(b, [1..=4, 5..=6], "b");

    let sized = |more: usize| {
        let case = Case::from(tasks(&[9_000, 9_000]).typed(&fill('x', more)).close());
        let size = case.text().len() + INSTRUCTIONS;
        (case, size)
    };
    let limit = usize::try_from(PART_TOKENS).expect("small") * 3;
    let (_, least) = sized(1);
    let (exact, size) = sized(1 + limit - least);
    assert_eq!(size, limit);
    assert_eq!(tokens(&exact, &(1..=6), INSTRUCTIONS), PART_TOKENS);
    assert_eq!(parts(&exact, INSTRUCTIONS), [1..=6], "c");
    let (over, _) = sized(2 + limit - least);
    assert_eq!(tokens(&over, &(1..=6), INSTRUCTIONS), PART_TOKENS + 1);
    assert_eq!(parts(&over, INSTRUCTIONS), [1..=4, 5..=6], "d");

    let mut e = tasks(&[5_000]);
    for _ in 0..10 {
        e = e.turn(Turn::User(message(3_000)));
    }
    let (case, e) = cut(e.close());
    assert_eq!(e, [1..=2, 3..=8, 9..=13], "e");
    let texts = e
        .iter()
        .map(|part| case.reading(|r| r.render(part, Form::Whole).text().to_owned()));
    let texts: Vec<String> = texts.collect();
    assert!(
        !texts[1].contains("label: "),
        "e: the facts are in the last part"
    );
    assert!(texts[2].contains("\n[f1 | facts from svapna]\n"), "e");
    for text in &texts {
        assert!(text.starts_with("[m1"), "e: ids start again");
    }
    for part in &e {
        assert!(
            tokens(&case, part, INSTRUCTIONS) <= PART_TOKENS,
            "e: {part:?}"
        );
    }

    let nine = vec![("typed".to_owned(), fill('\u{1F980}', 6_000)); 9];
    let f = Script::new()
        .typed("before")
        .turn(Turn::User(nine))
        .agent("an answer")
        .typed("after")
        .close();
    let (case, f) = cut(f);
    assert_eq!(f, [1..=1, 2..=3, 4..=5], "f");
    assert!(tokens(&case, &f[1], INSTRUCTIONS) > PART_TOKENS, "f");
}

/// What the parts of a random chat must hold to.
fn sound(rng: &mut Rng, at: usize) {
    let mut script = Script::new();
    let (mut spans, mut open) = (BTreeMap::new(), false);
    let mut messages = 1 + rng.below(30);
    for task in 0..=rng.below(12) {
        for _ in 0..=rng.below(5) {
            if messages == 0 {
                break;
            }
            messages -= 1;
            let own = 1 + rng.below(3);
            let mut list = Vec::new();
            for _ in 0..own {
                let sign = *rng.pick(&['x', '\u{E9}', '\u{1F980}']);
                let long = if rng.below(4) == 0 { 9_000 } else { 300 };
                let name = format!("span-{}-", spans.len());
                let text = name.clone() + &fill(sign, rng.below(long));
                let origin = if rng.below(3) == 0 { "pasted" } else { "typed" };
                spans.insert(name, (script.last() + 1, origin));
                list.push((origin.to_owned(), text));
            }
            script = script.turn(Turn::User(list));
            open = true;
            if rng.flag() {
                script = script.agent(&fill('y', 1 + rng.below(2_000)));
            }
        }
        if open && (task > 0 || rng.flag()) {
            script = script.close();
            open = false;
        }
    }
    let case = Case::from(script);
    let last = case.script.last();
    let from = 1 + u64::try_from(rng.below(usize::try_from(last).expect("small"))).expect("small");
    let cut = || case.reading(|reading| reading.parts(from, last, INSTRUCTIONS));
    let parts = cut();
    assert_eq!(parts, cut(), "{at}: the same again");
    let mut next = from;
    let mut met: BTreeMap<String, usize> = BTreeMap::new();
    let is_user = |seq: u64| {
        case.script
            .walk()
            .any(|(s, _, t)| s == seq && matches!(t, Turn::User(_)))
    };
    let ends = |seq: u64| {
        case.script
            .walk()
            .any(|(s, _, t)| s == seq && matches!(t, Turn::Close(_)))
    };
    for part in &parts {
        assert_eq!(*part.start(), next, "{at}: {parts:?}");
        assert!(part.end() >= part.start(), "{at}: {parts:?}");
        assert!(
            next == from || is_user(next) || ends(next - 1),
            "{at}: {next}"
        );
        next = part.end() + 1;
        let users = part.clone().filter(|seq| is_user(*seq)).count();
        let size = tokens(&case, part, INSTRUCTIONS);
        assert!(
            size <= PART_TOKENS || users == 1,
            "{at}: {part:?} has {size}"
        );
        let render = || case.reading(|r| r.render(part, Form::Whole).text().to_owned());
        let text = render();
        assert!(text == render(), "{at}: the same bytes");
        for block in oracle::read(&text) {
            let Some(Row::Line(line)) = block.rows.first() else {
                continue;
            };
            if line.starts_with("span-") {
                let end = line.match_indices('-').nth(1).expect("a name").0;
                let name = &line[..=end];
                let (seq, origin) = &spans[name];
                assert!(part.contains(seq), "{at}: {name}");
                assert!(
                    block.head.ends_with(&format!("| {origin} by the user]")),
                    "{at}: {name}"
                );
                *met.entry(name.to_owned()).or_default() += 1;
            }
        }
    }
    assert_eq!(next, last + 1, "{at}: up to the end");
    let wanted = spans.iter().filter(|(_, (seq, _))| *seq >= from);
    let wanted: BTreeMap<String, usize> = wanted.map(|(name, _)| (name.clone(), 1)).collect();
    assert_eq!(met, wanted, "{at}: every span is in one part");
}

#[test]
fn t05_parts_cover_everything_once() {
    let mut rng = Rng::new(0xd405);
    for at in 0..500 {
        sound(&mut rng, at);
    }
}

#[test]
fn t05_the_end_is_what_may_be_read() {
    let mut rng = Rng::new(0x1d405);
    for at in 0..500 {
        let mut script = Script::new();
        for _ in 0..=rng.below(12) {
            script = match rng.below(3) {
                0 => script.typed("a word"),
                1 => script.agent("an answer"),
                _ if script.walk().last().is_some_and(|(_, task, turn)| {
                    task.is_some() && !matches!(turn, Turn::Close(_))
                }) =>
                {
                    script.close()
                }
                _ => script,
            };
        }
        let mut case = Case::from(script);
        let mut day = 1;
        for message in &mut case.chat.messages {
            day += rng.below(3);
            message.at = Some(time(&format!("2026-12-{day:02}T06:00:00Z")));
        }
        let now = day + rng.below(20);
        // Noon of a day in December or January.
        let now = if now > 31 {
            format!("2027-01-{:02}", now - 31)
        } else {
            format!("2026-12-{now:02}")
        };
        let active: Vec<u32> = (1..=31).filter(|_| rng.flag()).collect();
        let watermark = u64::try_from(rng.below(6)).expect("small");
        let got = reach(
            &case.chat,
            watermark,
            &december(&active),
            &*Zone::new(&format!("{now}T06:30:00Z")),
        );

        let number = |date: &str| -> usize {
            let day: usize = date[8..10].parse().expect("a day");
            if date.starts_with("2027") {
                day + 31
            } else {
                day
            }
        };
        let today = number(&now);
        let day_of = |seq: u64| {
            let message = case.chat.messages.iter().find(|m| m.seq == seq);
            message
                .and_then(|m| m.at)
                .map(|at| number(&svapna_store::rfc3339_utc(at)))
        };
        let last_word = case
            .script
            .walk()
            .filter(|(.., t)| matches!(t, Turn::User(_)))
            .last();
        let quiet = last_word.is_some_and(|(seq, ..)| {
            let last = day_of(seq).expect("a time");
            let since = active.iter().filter(|day| {
                let day = usize::try_from(**day).expect("small");
                day > last && day < today
            });
            since.count() >= 5
        });
        let may = |(seq, _, turn): &(u64, Option<usize>, &Turn)| match turn {
            Turn::Close(_) => true,
            _ => quiet || day_of(*seq).is_some_and(|day| day + 14 < today),
        };
        let want = case.script.walk().filter(may).map(|(seq, ..)| seq).last();
        let want = want.filter(|end| *end > watermark);
        assert_eq!(got, want, "{at}: {:?}", case.script.turns);
    }
}

#[test]
fn t04_a_reply_at_the_start_of_a_part_keeps_its_question() {
    let case = Case::from(
        Script::new()
            .typed("one")
            .agent(AQ)
            .typed("yes")
            .agent("Done.")
            .close(),
    );
    let case = case.part(3..=5);
    let yes = case
        .one(obs("preference", "Squash first.", &[("m2", "yes")]))
        .expect("kept");
    assert_eq!(yes.citations[0].question.as_deref(), Some(AQ));
    assert_eq!(
        case.one(obs("convention", "Squash first.", &[("m2", "yes")])),
        Err(Reason::Unsupported)
    );
}
