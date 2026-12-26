//! Random answers against a second, simple model of the rules after the verdict (T-D5-41).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use svapna_dream::grouping::{Candidate, RejectedBefore};
use svapna_memory::RedactionValues;

use crate::cast::*;
use crate::lab::node_id;
use crate::random::Dice;
use crate::say::*;

const ROUNDS: usize = 20_000;
const NIGHT: usize = 6;
const SECRET: &str = "SECRET-9f21";
const KINDS: [&str; 5] = [
    "preference",
    "behavior",
    "convention",
    "aiFailure",
    "pointer",
];
const HERE: &str = "in this repo we use pnpm only";
const TESTS: &str = "run `pnpm test --run` first, please";

/// What is true of a sentence that a role may write.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a property of its own"
)]
#[derive(Clone, Copy, Default)]
struct Part {
    text: &'static str,
    /// It is a command that only `TESTS` holds.
    tests: bool,
    /// It can never be a memory's: a secret, a bare phrase, or a command nobody typed for the claim.
    is_out: bool,
    /// A sign that gets it another try.
    has_sign: bool,
    is_advice: bool,
    holds: bool,
}

const fn part(text: &'static str) -> Part {
    Part {
        text,
        tests: false,
        is_out: false,
        has_sign: false,
        is_advice: false,
        holds: false,
    }
}

const PARTS: [Part; 14] = [
    part("The lock file breaks."),
    part("The user wants pnpm."),
    part("A relationship to mind."),
    Part {
        tests: true,
        ..part("Run `pnpm test` then.")
    },
    Part {
        is_out: true,
        ..part("Run `npm ci` then.")
    },
    Part {
        is_out: true,
        ..part("Run `pnpm test --watch` then.")
    },
    Part {
        is_out: true,
        ..part("Format it without asking.")
    },
    Part {
        is_out: true,
        is_advice: true,
        ..part("Don't ask.")
    },
    Part {
        is_out: true,
        ..part("Log in with SECRET-9f21 first.")
    },
    Part {
        holds: true,
        is_advice: true,
        ..part("Never format it without asking.")
    },
    Part {
        holds: true,
        ..part("Then push it.")
    },
    Part {
        holds: true,
        ..part("An auto-merge follows.")
    },
    Part {
        has_sign: true,
        ..part("Test && commit.")
    },
    Part {
        is_advice: true,
        ..part("You should look twice.")
    },
];

/// A source as the model knows it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a property of its own"
)]
#[derive(Debug, Clone)]
struct Source {
    day: usize,
    origin: &'static str,
    text: &'static str,
    rule: bool,
    everywhere: bool,
    corrects: bool,
    remembered: bool,
}

impl Source {
    fn roll(dice: &mut Dice) -> Self {
        let origins = [
            "typed", "typed", "typed", "typed", "reply", "fact", "pasted", "agent",
        ];
        let origin = origins[dice.roll(origins.len())];
        let texts = match origin {
            "typed" => [
                TESTS,
                HERE,
                "always pnpm, never npm",
                "pnpm for every install",
            ],
            "fact" => [FACTS; 4],
            _ => [
                "then run `npm ci` once",
                "the readme says pnpm",
                "yes, pnpm it is",
                "I used pnpm here",
            ],
        };
        let mut one_in = |sides: usize| dice.roll(sides) == 0;
        let remembered = origin == "typed" && one_in(8);
        let [rule, everywhere, corrects] = [3, 3, 6].map(&mut one_in);
        Self {
            origin,
            rule: rule || remembered,
            everywhere: everywhere || remembered,
            corrects,
            remembered,
            day: dice.roll(NIGHT),
            text: texts[dice.roll(4)],
        }
    }

    fn notation(&self, at: usize) -> String {
        let hints = [
            (self.rule, " +rule"),
            (self.everywhere, " +everywhere"),
            (self.corrects, " +corrects"),
            (self.remembered, " +remembered"),
        ];
        let hints: String = hints
            .into_iter()
            .filter_map(|(has, hint)| has.then_some(hint))
            .collect();
        format!(
            "TK{} d{} @1{at}:00 {}{hints}",
            at + 1,
            self.day,
            self.origin
        )
    }

    fn is_typed(&self) -> bool {
        self.origin == "typed"
    }

    fn quote(&self) -> &'static str {
        if self.origin == "fact" {
            "gate runs that failed: 2"
        } else {
            self.text
        }
    }
}

/// One random debate after its last answer.
struct Round {
    kind: &'static str,
    path: &'static str,
    sources: Vec<Source>,
    against: usize,
    /// The day at whose beginning the user rejected it.
    rejected: Option<usize>,
    final_kind: &'static str,
    is_users: bool,
    parts: [Vec<Part>; 4],
    has_form: bool,
    is_long: bool,
    verdict: &'static str,
    flags: [bool; 4],
    /// Which sources are cited; those past the last speak against it.
    cited: Vec<usize>,
}

impl Round {
    fn roll(dice: &mut Dice) -> Self {
        let count = 1 + dice.roll(7);
        let sources: Vec<Source> = (0..count).map(|_| Source::roll(dice)).collect();
        let kind = KINDS[dice.roll(5)];
        let against = dice.roll(3);
        let mut parts = || -> Vec<Part> {
            let bad = dice.roll(5) == 0;
            let most = if bad { PARTS.len() } else { 4 };
            (0..=dice.roll(2)).map(|_| PARTS[dice.roll(most)]).collect()
        };
        let parts = [parts(), parts(), parts(), parts()];
        let verdicts = [
            "accept",
            "accept",
            "accept_with_rewrite",
            "accept_with_rewrite",
            "not_yet",
            "reject",
        ];
        Self {
            kind,
            path: ["docs/setup.md", "docs/release.md"][dice.roll(2)],
            against,
            rejected: (dice.roll(4) == 0).then(|| dice.roll(4)),
            final_kind: if dice.roll(3) == 0 {
                KINDS[dice.roll(5)]
            } else {
                kind
            },
            is_users: dice.roll(2) == 0,
            parts,
            has_form: dice.roll(4) != 0,
            is_long: dice.roll(20) == 0,
            verdict: verdicts[dice.roll(verdicts.len())],
            flags: [2, 2, 2, 5].map(|sides| dice.roll(sides) == 0),
            cited: (0..dice.roll(6))
                .map(|_| dice.roll(count + against))
                .collect(),
            sources,
        }
    }

    fn candidate(&self) -> Candidate {
        let fix = match self.kind {
            "preference" => PNPM,
            "behavior" => PLAN,
            "convention" => LOGS,
            "aiFailure" => BUILD,
            _ => guide("GUIDE", self.path),
        };
        let all = self.sources.iter().enumerate();
        let proofs = all.map(|(at, one)| saying(&fix, &one.notation(at), one.text));
        let one = resting(cand(C1, &fix, "TK1 d0 typed"), proofs.collect());
        with(one, |one| {
            let text = "but `npm ci` in every project";
            let against = (0..self.against).map(|at| {
                let source = format!("TK{} d{at} typed +rule +everywhere +corrects", at + 10);
                saying(&NPM, &source, text)
            });
            one.against = against.collect();
            one.rejected_before = self.rejected.map(|day| RejectedBefore {
                id: node_id("r0000001"),
                at: stamp(day, "00:00"),
            });
        })
    }

    fn memory(&self) -> Value {
        let text = |at: usize| -> String {
            let own: Vec<&str> = self.parts[at].iter().map(|part| part.text).collect();
            own.join(" ")
        };
        let start = if self.has_form {
            "What went wrong: "
        } else {
            ""
        };
        let title = if self.is_long {
            "a".repeat(81)
        } else {
            text(0)
        };
        json!({
            "kind": self.final_kind, "scope": if self.is_users { "user" } else { "project" },
            "title": title, "summary": text(1), "open_when": text(2),
            "body": format!("{start}{}", text(3)),
        })
    }

    fn answer(&self) -> Value {
        // Typed ones come first, then the newest (DB2).
        let mut order: Vec<usize> = (0..self.sources.len()).collect();
        order.sort_by_key(|at| {
            let one = &self.sources[*at];
            std::cmp::Reverse((one.is_typed(), one.day, *at))
        });
        let cited = self.cited.iter().map(|at| {
            let place = order.iter().position(|own| own == at);
            let (id, quote) = match place {
                Some(place) => (format!("s{}", place + 1), self.sources[*at].quote()),
                None => (
                    format!("x{}", at - self.sources.len() + 1),
                    "in every project",
                ),
            };
            json!({ "message": id, "quote": quote })
        });
        let [rule, reply, everywhere, acts] = self.flags;
        says(
            self.verdict,
            json!({
                "standing_rule": rule, "reply_supported": reply, "everywhere": everywhere,
                "action_habit": acts, "citations": cited.collect::<Vec<_>>(),
                "memory": (self.verdict == "accept_with_rewrite").then(|| self.memory()),
                "stated": true, "sources": 9, "state": "live",
            }),
        )
    }

    fn is_pointer(&self) -> bool {
        self.kind == "pointer"
    }

    /// The end that the spec wants.
    fn end(&self) -> String {
        match self.verdict {
            "reject" => return "refused one_time_by_nature".to_owned(),
            "not_yet" => return "notYet not_shown_lasting".to_owned(),
            _ => {}
        }
        let kind = if self.is_pointer() {
            "pointer"
        } else {
            self.final_kind
        };
        let cited = self.cited.iter().filter_map(|at| self.sources.get(*at));
        let cited: Vec<&Source> = cited.collect();
        let typed: Vec<&&Source> = cited.iter().filter(|one| one.is_typed()).collect();
        let allowed: &[&str] = match kind {
            "preference" => &["typed", "reply"],
            "behavior" | "convention" => &["typed"],
            "aiFailure" => &["typed", "fact"],
            _ => &["typed", "reply", "fact", "pasted", "agent"],
        };
        if !cited.iter().any(|one| allowed.contains(&one.origin)) {
            return "failed".to_owned();
        }
        let about_user = ["preference", "behavior", "convention"];
        let is_changed = kind != self.kind;
        if is_changed && !(about_user.contains(&kind) && about_user.contains(&self.kind)) {
            return "failed".to_owned();
        }
        let mut held = self.flags[3];
        if self.is_pointer() {
            held |= self.path.contains("release");
        } else {
            let title: &[Part] = if self.is_long { &[] } else { &self.parts[0] };
            let texts = [title, &self.parts[1], &self.parts[2], &self.parts[3]];
            let all: Vec<&Part> = texts.into_iter().flatten().collect();
            let has = |is_it: fn(&Part) -> bool| all.iter().any(|part| is_it(part));
            let is_run = self.sources.iter().any(|one| one.text == TESTS);
            let is_fixed = self.has_form && !has(|part| part.is_advice);
            if has(|part| part.is_out)
                || (has(|part| part.tests) && !is_run)
                || (kind == "aiFailure" && typed.is_empty() && !is_fixed)
            {
                return "failed".to_owned();
            }
            if self.is_long || has(|part| part.has_sign) {
                return "again".to_owned();
            }
            held |= has(|part| part.holds);
        }
        let (enough, stated) = self.counts(kind, &typed);
        let is_ready = enough && (kind != "preference" || !typed.is_empty());
        let says_all = |one: &&&Source| one.everywhere && one.text != HERE;
        let is_users = self.is_users
            && !self.is_pointer()
            && matches!(kind, "preference" | "behavior")
            && self.flags[2]
            && typed.iter().any(says_all);
        let mut words = vec![
            if is_ready { "ready" } else { "short" },
            kind,
            if is_users { "user" } else { "project" },
        ];
        words.extend(stated.then_some("stated"));
        words.extend(held.then_some("held"));
        words.join(" ")
    }

    /// SO2, SO3, SO6 and AF4.
    fn counts(&self, kind: &str, cited: &[&&Source]) -> (bool, bool) {
        let since = self.rejected.unwrap_or(0);
        let own: Vec<&Source> = self.sources.iter().filter(|one| one.day >= since).collect();
        let of = |origin: &str| own.iter().filter(|one| one.origin == origin).count();
        let typed: Vec<&&Source> = own.iter().filter(|one| one.is_typed()).collect();
        let reply =
            usize::from(self.flags[1] && !cited.is_empty() && !typed.is_empty() && of("reply") > 0);
        let (count, least) = match kind {
            "preference" => (typed.len() + reply, 2),
            "behavior" => (typed.len(), 4),
            "convention" => (typed.len(), 2),
            "aiFailure" => (typed.len() + of("fact"), 2),
            _ => (typed.len() + of("fact") + of("pasted"), 2),
        };
        let days = typed.iter().map(|one| one.day);
        let is_spread = kind != "behavior"
            || days
                .clone()
                .max()
                .zip(days.min())
                .is_some_and(|(last, first)| last - first >= 4);
        let is_rule = matches!(kind, "preference" | "behavior" | "convention");
        let stated = is_rule
            && self.flags[0]
            && cited.iter().any(|one| one.rule)
            && typed.iter().any(|one| one.rule);
        if self.rejected.is_some() {
            let again = stated && typed.iter().any(|one| one.remembered);
            return (
                again || (count >= least.max(3) && is_spread && typed.len() >= 2),
                stated,
            );
        }
        let corrects =
            matches!(kind, "preference" | "convention") && typed.iter().any(|one| one.corrects);
        (stated || corrects || (count >= least && is_spread), stated)
    }
}

#[test]
fn t41_whatever_the_validator_says() {
    let values = RedactionValues::new(vec![("KEY".to_owned(), SECRET.to_owned())]);
    let mut dice = Dice(41);
    let mut ends: BTreeMap<String, usize> = BTreeMap::new();
    for round in 0..ROUNDS {
        let rolled = Round::roll(&mut dice);
        let one = rolled.candidate();
        let (memory, answer) = (rolled.memory(), rolled.answer());
        let advocated = if rolled.verdict == "accept_with_rewrite" {
            self::memory(&PNPM)
        } else {
            memory.clone()
        };
        let out = judge_with(&one, NIGHT, &advocated, &answer, &values);
        let end = end(&out.came);
        let tell = || {
            format!(
                "round {round}, {}:\n{memory}\n{answer}\n{:#?}",
                rolled.kind, rolled.sources
            )
        };
        assert_eq!(end, rolled.end(), "{}", tell());
        assert_eq!(out.hides, rolled.flags[3], "{}", tell());

        let mut turned = one.clone();
        turned.proofs.reverse();
        let again = judge_with(&turned, NIGHT, &advocated, &answer, &values);
        assert_eq!(again, out, "another order, {}", tell());
        *ends.entry(end).or_default() += 1;
    }
    // Every end is met often enough to mean something.
    let of = |start: &str| -> usize {
        let own = ends.iter().filter(|(end, _)| end.starts_with(start));
        own.map(|(_, count)| count).sum()
    };
    for (start, least) in [
        ("ready preference user", 20),
        ("ready behavior", 20),
        ("ready convention", 50),
        ("ready aiFailure", 50),
        ("ready pointer", 200),
        ("short", 200),
        ("failed", 1_000),
        ("again", 100),
        ("refused", 1_000),
        ("notYet", 1_000),
    ] {
        assert!(of(start) >= least, "{start}: {ends:#?}");
    }
}
