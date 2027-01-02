//! Any order of everything, against a count of the test's own (T-USE-24).

use std::collections::HashMap;

use svapna_store::{LimitUnit, Pass, Place, Provider};

use crate::rig::{BOTH, DREAM, Lab, WAKE, call, change, used};
use crate::support::full;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[usize::try_from(self.below(all.len() as u64)).unwrap()]
    }
}

struct Open {
    place: Place,
    pass: Pass,
    provider: Provider,
    is_dream: bool,
    is_sent: bool,
}

/// Calls and tokens of all, and of dreams alone.
type Sums = [u64; 4];

#[derive(Default)]
struct Own {
    days: HashMap<(Provider, u64), Sums>,
    limits: HashMap<Provider, [Option<u64>; 2]>,
}

impl Own {
    fn count(&mut self, provider: Provider, day: u64, is_dream: bool, calls: u64, tokens: u64) {
        let sums = self.days.entry((provider, day)).or_default();
        sums[0] += calls;
        sums[1] += tokens;
        if is_dream {
            sums[2] += calls;
            sums[3] += tokens;
        }
    }

    fn with_open(&self, provider: Provider, day: u64, open: &[Open]) -> Sums {
        let mut sums = self.days.get(&(provider, day)).copied().unwrap_or_default();
        for one in open.iter().filter(|one| one.provider == provider) {
            sums[0] += 1;
            sums[2] += u64::from(one.is_dream);
        }
        sums
    }

    fn has_room(&self, provider: Provider, sums: Sums, more: u64) -> bool {
        let [calls, tokens] = self.limits.get(&provider).copied().unwrap_or_default();
        calls.is_none_or(|limit| sums[0] + more <= limit)
            && tokens.is_none_or(|limit| sums[1] < limit)
    }

    fn has_dream_room(&self, provider: Provider, sums: Sums, tokens: u64) -> bool {
        let limits = self.limits.get(&provider).copied().unwrap_or_default();
        let needs = [(0, 1), (1, tokens)];
        needs.into_iter().all(|(unit, need)| {
            limits[unit].is_none_or(|limit| {
                let (share, day) = (limit / 5, limit * 9 / 10);
                sums[unit + 2] + need <= share && sums[unit] + need <= day
            })
        })
    }
}

fn start_again(lab: &mut Lab, own: &mut Own, day: u64, what: &str) {
    // A new start forgets what had no row, so the test counts from the rows again.
    lab.start();
    for provider in BOTH {
        let today = lab.today(provider);
        assert_eq!(today.not_recorded, 0, "{what}");
        let known = own.days.entry((provider, day)).or_default();
        assert!(today.used.calls <= known[0], "{what}");
        assert_eq!(today.used.tokens, known[1], "{what}");
        let roles = lab.store().usage_totals(provider).expect("totals");
        let date = format!("2027-01-{:02}", day + 5);
        let dreams = roles.for_day(&date, DREAM).calls;
        (known[0], known[2]) = (today.used.calls, dreams);
    }
}

fn play(seed: u64) {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (seed + 1).wrapping_mul(0x00D1_B542_A32D_192E));
    let mut lab = Lab::new("use24");
    let mut own = Own::default();
    let mut open: Vec<Open> = Vec::new();
    let mut day = 0;
    for step in 0..if full() { 150 } else { 60 } {
        let what = format!("seed {seed}, step {step}");
        let provider = rng.one_of(&BOTH);
        let sums = own.with_open(provider, day, &open);
        match rng.below(16) {
            0..=5 => {
                let kind = rng.below(4);
                let tokens = 1 + rng.below(60);
                let (got, want) = match kind {
                    0 => (
                        lab.store().take_place_but_the_last(provider).ok(),
                        own.has_room(provider, sums, 2),
                    ),
                    1 => (
                        lab.store().take_dream_place(provider, tokens).ok(),
                        own.has_dream_room(provider, sums, tokens),
                    ),
                    _ => (
                        lab.store().take_place(provider).ok(),
                        own.has_room(provider, sums, 1),
                    ),
                };
                assert_eq!(
                    got.is_some(),
                    want,
                    "{what}: {kind}, {sums:?}, {tokens} of {:?}",
                    own.limits.get(&provider)
                );
                if let Some((place, pass)) = got {
                    open.push(Open {
                        place,
                        pass,
                        provider,
                        is_dream: kind == 1,
                        is_sent: false,
                    });
                }
            }
            6..=12 if !open.is_empty() => {
                let at = usize::try_from(rng.below(open.len() as u64)).unwrap();
                if !open[at].is_sent && rng.below(4) > 0 {
                    open[at].pass.mark_sent();
                    open[at].is_sent = true;
                    continue;
                }
                let one = open.swap_remove(at);
                let tokens = rng.below(80);
                match (one.is_sent, rng.below(4)) {
                    (true, 0) => {
                        own.count(one.provider, day, one.is_dream, 1, 0);
                        drop(one.place);
                    }
                    (true, _) => {
                        own.count(one.provider, day, one.is_dream, 1, tokens);
                        let role = if one.is_dream { DREAM } else { WAKE };
                        let row = call(one.provider, role, 1, tokens);
                        let row = lab.store().record_placed_call(&row, one.place);
                        row.expect("a row");
                    }
                    (false, 0) => one.place.give_back(),
                    (false, _) => drop(one.place),
                }
            }
            13 => {
                let unit = rng.one_of(&LimitUnit::ALL);
                let value = rng.one_of(&[None, Some(1), Some(4), Some(5), Some(23), Some(400)]);
                lab.save(&[change(provider, unit, value)]).expect("saved");
                let slot = usize::from(unit == LimitUnit::Tokens);
                own.limits.entry(provider).or_default()[slot] = value;
            }
            14 => {
                day += 1;
                let date = day + 5;
                lab.at(&format!("2027-01-{:02}T18:{}:00Z", date - 1, 30 + day % 9));
            }
            15 if open.is_empty() => start_again(&mut lab, &mut own, day, &what),
            _ => {}
        }
        let sums = own.with_open(provider, day, &open);
        assert_eq!(lab.today(provider).used, used(sums[0], sums[1]), "{what}");
        assert_eq!(
            lab.store().look(provider).is_ok(),
            own.has_room(provider, sums, 1),
            "{what}"
        );
        if day == 20 {
            break;
        }
    }
}

#[test]
fn t24_any_order_of_everything() {
    const THREADS: u64 = 4;
    let seeds = if full() { 1_000 } else { 100 };
    std::thread::scope(|scope| {
        for first in 0..THREADS {
            scope.spawn(move || (first..seeds).step_by(4).for_each(play));
        }
    });
}
