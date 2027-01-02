//! Random chats (T-PC-35): what a request holds of its pictures, against the rule told a second way.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;
use svapna_protocol::ProviderId;
use svapna_provider::{Message, Part, Role};

use crate::book::{Book, CLAUDE, GEMINI};
use crate::cl::SONNET;

/// 50 seeds, or 1,000 at full strength, when `SVAPNA_TESTS_FULL` is exactly `1` (C24.23).
fn seeds() -> u64 {
    let is_full = std::env::var("SVAPNA_TESTS_FULL").as_deref() == Ok("1");
    if is_full { 1_000 } else { 50 }
}

struct Dice(u64);

impl Dice {
    /// Below `sides`; xorshift.
    fn roll(&mut self, sides: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        u32::try_from(self.0 % u64::from(sides)).expect("small")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Now {
    Closed,
    Paused,
    Runs,
}

struct Chat {
    book: Book,
    now: Now,
    provider: ProviderId,
    is_able: bool,
    /// The task of each picture.
    tasks: BTreeMap<u32, u32>,
    /// The tasks whose first message had pictures.
    with_own: BTreeSet<u32>,
    task: u32,
    numbers: u32,
    deleted: BTreeSet<u32>,
    /// The last request of this task, for as long as the next must begin with it.
    last: Option<Vec<(Role, Part)>>,
}

/// The parts one after another, each with its role.
fn flat(messages: &[Message]) -> Vec<(Role, Part)> {
    let parts = |message: &Message| {
        let role = message.role;
        message
            .parts
            .iter()
            .cloned()
            .map(move |part| (role, part))
            .collect::<Vec<_>>()
    };
    messages.iter().flat_map(parts).collect()
}

impl Chat {
    fn new() -> Self {
        Self {
            book: Book::default(),
            now: Now::Closed,
            provider: CLAUDE,
            is_able: true,
            tasks: BTreeMap::new(),
            with_own: BTreeSet::new(),
            task: 0,
            numbers: 0,
            deleted: BTreeSet::new(),
            last: None,
        }
    }

    /// The pictures of `task`, by the rule (MG4).
    fn held_in(&self, task: u32) -> Vec<u32> {
        let stays = |of: u32| of == task || (of + 1 == task && !self.with_own.contains(&task));
        let all = self.tasks.iter();
        all.filter(|(number, of)| stays(**of) && !self.deleted.contains(number))
            .map(|(number, _)| *number)
            .collect()
    }

    /// As many of `wanted` as the task of 20 has room for (MG6).
    fn room(&self, wanted: u32, is_new: bool) -> u32 {
        if is_new {
            return wanted;
        }
        let held = u32::try_from(self.held_in(self.task).len()).expect("few");
        wanted.min(20 - held)
    }

    fn adds(&mut self, pictures: u32) {
        for _ in 0..pictures {
            self.numbers += 1;
            self.tasks.insert(self.numbers, self.task);
        }
    }

    fn says(&mut self, dice: &mut Dice) {
        let is_new = self.now == Now::Closed;
        let wanted = dice.roll(6);
        let pictures = self.room(wanted, is_new);
        let text = format!("says {}", dice.roll(1_000));
        if is_new {
            self.task += 1;
            self.last = None;
            if pictures > 0 {
                self.with_own.insert(self.task);
            }
            self.book.opens(&text, pictures);
        } else {
            self.book.goes_on(&text, pictures);
        }
        self.adds(pictures);
        self.now = Now::Runs;
    }

    fn asks(&mut self, seed: u64) {
        let messages = self.book.request(self.provider, self.is_able);
        let held = self.held_in(self.task);
        assert!(held.len() <= 20, "seed {seed}");
        if self.is_able {
            let gone = &self.book.gone;
            let there: Vec<u32> = held.into_iter().filter(|n| !gone.contains(n)).collect();
            let sent = self.book.request(GEMINI, true);
            let sent = sent.iter().flat_map(|message| &message.parts);
            let sent = sent.filter(|part| matches!(part, Part::Picture { .. }));
            assert_eq!(sent.count(), there.len(), "seed {seed}");
            let words = self.book.user(GEMINI, true).concat();
            for number in there {
                assert!(
                    words.contains(&format!("<{number}>")),
                    "seed {seed}: {number}"
                );
            }
        }
        let now = flat(&messages);
        if let Some(before) = &self.last {
            assert!(
                now.starts_with(before),
                "seed {seed}: the beginning changed"
            );
        }
        self.last = Some(now);
    }

    fn step(&mut self, dice: &mut Dice, seed: u64) {
        match (dice.roll(12), self.now) {
            (0, _) if self.numbers > 0 => {
                let number = dice.roll(self.numbers) + 1;
                if self.deleted.insert(number) {
                    self.book.deletes(number);
                    self.last = None;
                }
            }
            (1, _) if self.numbers > 0 => {
                self.book.gone.insert(dice.roll(self.numbers) + 1);
                self.last = None;
            }
            (2, _) => {
                self.provider = if self.provider == CLAUDE {
                    GEMINI
                } else {
                    CLAUDE
                };
                self.is_able = dice.roll(4) > 0;
                self.last = None;
            }
            (3, _) => self.book.restarts(),
            (4, Now::Runs) => {
                let pictures = self.room(dice.roll(4), false);
                self.book.message("queued", pictures);
                self.adds(pictures);
                self.asks(seed);
            }
            (5, Now::Runs) => {
                let (state, now) = [
                    ("stopped", Now::Paused),
                    ("waiting", Now::Paused),
                    ("finished", Now::Closed),
                    ("discarded", Now::Closed),
                ][dice.roll(4) as usize];
                self.book.state(state);
                self.now = now;
            }
            (6, Now::Runs) if self.provider == CLAUDE => {
                self.book.answered(SONNET, "", "declined");
                self.book.state("stopped");
                self.now = Now::Paused;
                self.last = None;
            }
            (_, Now::Runs) => {
                self.asks(seed);
                let model = if self.provider == CLAUDE {
                    SONNET
                } else {
                    "gemini-helium"
                };
                let text = format!("answer {}", dice.roll(1_000));
                self.book.answered(model, &text, "stop");
                let note = json!({ "type": "harnessNote", "text": "go on" });
                self.book.put(note);
                self.asks(seed);
            }
            (_, Now::Paused | Now::Closed) => {
                self.says(dice);
                self.asks(seed);
            }
        }
    }
}

/// T-PC-35 (PC-A7, MG4, MG6): in each task a request begins with the one before it but for a delete, a lost file, a decline and a switch, never holds more than 20, and holds those of the task and, unless it opened with its own, of the one before.
#[test]
fn t35_random_chats() {
    for seed in 1..=seeds() {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut chat = Chat::new();
        for _ in 0..60 {
            chat.step(&mut dice, seed);
        }
        assert!(chat.numbers > 0, "seed {seed} has no picture");
    }
}
