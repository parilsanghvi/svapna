//! Who gets a place, and how one ends (T-USE-11, 13, 23, and the store's part of 71).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::thread;

use svapna_store::{NoRoom, Pass, Place, Provider, Store, Today};

use crate::rig::{BOTH, DREAM, Lab, WAKE, call, no_appends, used};
use crate::support::full;

type Ask = fn(&Store, Provider) -> Result<(Place, Pass), NoRoom>;

/// So many threads ask at once; gives the places they got.
fn all_at_once(lab: &Lab, asks: &[Ask], provider: Provider) -> Vec<Option<(Place, Pass)>> {
    let gate = Barrier::new(asks.len());
    thread::scope(|scope| {
        let threads: Vec<_> = asks
            .iter()
            .map(|ask| {
                let gate = &gate;
                let store = lab.store();
                scope.spawn(move || {
                    gate.wait();
                    ask(store, provider).ok()
                })
            })
            .collect();
        let ended = threads.into_iter().map(std::thread::ScopedJoinHandle::join);
        ended.map(|got| got.expect("no panic")).collect()
    })
}

/// T-USE-11.
#[test]
fn t11_many_at_once() {
    let rounds = if full() { 20 } else { 5 };
    for provider in BOTH {
        for before in [0, 3, 5] {
            for _ in 0..rounds {
                let lab = Lab::new("use11");
                lab.limit(provider, Some(5), None);
                if before > 0 {
                    lab.use_up(provider, WAKE, before, 0);
                }
                let got = all_at_once(&lab, &[Store::take_place as Ask; 10], provider);
                let held: Vec<_> = got.into_iter().flatten().collect();
                assert_eq!(held.len() as u64, 5 - before);
                assert_eq!(lab.calls_today(provider), 5);
                for (place, pass) in held {
                    pass.mark_sent();
                    let row = call(provider, WAKE, 1, 1);
                    lab.store().record_placed_call(&row, place).expect("a row");
                }
                assert!(!lab.sends(provider, 1));
                assert_eq!(lab.rows_on(provider, "2027-01-05"), 5);
            }
        }
    }
}

/// T-USE-12: what is under way may go over a token limit, and nothing after it.
#[test]
fn t12_tokens_go_over_by_what_is_under_way() {
    for provider in BOTH {
        let lab = Lab::new("use12");
        lab.limit(provider, None, Some(100_000));
        lab.use_up(provider, WAKE, 1, 99_999);
        let held: Vec<_> = (0..3)
            .map(|_| lab.store().take_place(provider).expect("room").0)
            .collect();
        for place in held {
            let row = call(provider, WAKE, 1, 40_000);
            lab.store().record_placed_call(&row, place).expect("a row");
        }
        assert_eq!(lab.today(provider).used.tokens, 219_999);
        assert!(!lab.sends(provider, 1));
    }
}

fn today(calls: u64, tokens: u64, not_recorded: u64) -> Today {
    Today {
        used: used(calls, tokens),
        not_recorded,
    }
}

/// T-USE-13 a to d, h: what never went out is free again.
#[test]
fn t13_a_place_that_sent_nothing() {
    for provider in BOTH {
        let lab = Lab::new("use13a");
        lab.limit(provider, Some(1), None);
        let (place, pass) = lab.store().take_place(provider).expect("room");
        assert!(lab.store().take_place(provider).is_err());
        drop(pass);
        assert_eq!(lab.today(provider), today(1, 0, 0), "the place is kept");
        drop(place);
        assert_eq!(lab.today(provider), today(0, 0, 0));
        let (place, _pass) = lab.store().take_place(provider).expect("free again");
        place.give_back();
        assert!(lab.sends(provider, 1));

        let lab = Lab::new("use13h");
        lab.limit(provider, Some(1), None);
        let store = Arc::clone(&lab.home.store);
        let panicked = thread::spawn(move || {
            let _held = store.take_place(provider).expect("room");
            panic!("before it was sent");
        });
        assert!(panicked.join().is_err());
        assert!(lab.sends(provider, 1));
    }
}

/// T-USE-13 i, with midnight and a new start.
#[test]
fn t13_one_that_was_sent_and_has_no_row() {
    for provider in BOTH {
        let mut lab = Lab::new("use13i");
        lab.limit(provider, Some(1), None);
        let store = Arc::clone(&lab.home.store);
        let panicked = thread::spawn(move || {
            let (_place, pass) = store.take_place(provider).expect("room");
            pass.mark_sent();
            panic!("after it was sent");
        });
        assert!(panicked.join().is_err());
        assert_eq!(lab.today(provider), today(1, 0, 1));
        assert!(!lab.sends(provider, 1));
        assert_eq!(lab.rows_on(provider, "2027-01-05"), 0);

        lab.at("2027-01-05T18:29:50Z");
        lab.limit(provider, Some(2), None);
        let (place, pass) = lab.store().take_place(provider).expect("room");
        pass.mark_sent();
        lab.at("2027-01-05T18:30:10Z");
        drop(place);
        assert_eq!(lab.today(provider), today(1, 0, 1), "only the later one");

        lab.start();
        assert_eq!(lab.today(provider), today(0, 0, 0));
        assert!(lab.sends(provider, 1));
    }
}

/// T-USE-13 j, 23 a to b: rows that can't be written count in memory.
#[test]
fn t13_t23_a_row_that_cannot_be_written() {
    for provider in BOTH {
        for by_tokens in [false, true] {
            let mut lab = Lab::new("use23a");
            lab.at("2027-01-04T12:00:00Z");
            lab.use_up(provider, WAKE, 1, 5);
            lab.at(crate::rig::T0);
            lab.use_up(provider, WAKE, 1, 1_100);
            let (calls, tokens) = (4, 4_400);
            if by_tokens {
                lab.limit(provider, None, Some(tokens));
            } else {
                lab.limit(provider, Some(calls), None);
            }
            let shut = no_appends(&lab, if by_tokens { 30 } else { 0 });
            for n in 1..=3 {
                let (place, pass) = lab.store().take_place(provider).expect("room");
                pass.mark_sent();
                let row = call(provider, WAKE, 1, 1_100);
                assert!(lab.store().record_placed_call(&row, place).is_err());
                assert_eq!(lab.today(provider).not_recorded, n);
            }
            assert!(lab.store().take_place(provider).is_err());
            drop(shut);
            let _ = std::fs::remove_file(lab.totals(provider));
            assert!(lab.store().take_place(provider).is_err());
            assert_eq!(lab.today(provider), today(4, 4_400, 3));

            lab.at("2027-01-05T18:30:00Z");
            assert_eq!(lab.today(provider), today(0, 0, 0));
            let (_, periods) = lab.store().usage_periods(provider).expect("periods");
            assert_eq!(crate::rig::calls_of(&periods.yesterday), 1);

            lab.at(crate::rig::T0);
            lab.start();
            assert_eq!(lab.today(provider).not_recorded, 0);
            assert!(lab.sends(provider, 1_100));
        }
    }
}

/// T-USE-23 c: the totals file misses the last row.
#[test]
fn t23_the_totals_file_is_behind() {
    for provider in BOTH {
        let mut lab = Lab::new("use23c");
        lab.limit(provider, Some(3), None);
        assert!(lab.sends(provider, 10));
        let old = std::fs::read(lab.totals(provider)).expect("the totals");
        assert!(lab.sends(provider, 10));
        std::fs::write(lab.totals(provider), old).expect("the older ones");
        lab.start();
        assert_eq!(lab.today(provider), today(2, 20, 0));
        assert!(lab.sends(provider, 10) && !lab.sends(provider, 10));
    }
}

/// T-USE-13: while a call ends, nobody sees none or two, and the listener hears each step.
#[test]
fn t13_a_call_counts_once_at_every_moment() {
    let rounds = if full() { 200 } else { 20 };
    for provider in BOTH {
        let lab = Lab::new("use13e");
        lab.limit(provider, Some(1_000), None);
        let heard = Arc::new(AtomicU64::new(0));
        let count = Arc::clone(&heard);
        lab.store().set_usage_listener(Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        }));
        let (place, pass) = lab.store().take_place(provider).expect("room");
        assert_eq!(heard.load(Ordering::SeqCst), 1);
        pass.mark_sent();
        drop(pass);
        let shared = Mutex::new(Some(place));
        for round in 1..=rounds {
            let place = shared.lock().expect("the place").take().expect("one");
            let is_over = AtomicBool::new(false);
            thread::scope(|scope| {
                let look = || {
                    while !is_over.load(Ordering::SeqCst) {
                        let today = lab.today(provider);
                        assert_eq!((today.used.calls, today.not_recorded), (round, 0));
                    }
                };
                scope.spawn(look);
                let row = call(provider, WAKE, 1, 1);
                lab.store().record_placed_call(&row, place).expect("a row");
                is_over.store(true, Ordering::SeqCst);
            });
            let (next, pass) = lab.store().take_place(provider).expect("room");
            pass.mark_sent();
            *shared.lock().expect("the place") = Some(next);
        }
        assert_eq!(heard.load(Ordering::SeqCst), 1 + 2 * rounds);
        drop(shared);
        assert_eq!(heard.load(Ordering::SeqCst), 2 + 2 * rounds);
    }
}

/// T-USE-71 a to d, h: a summary ahead of need leaves the last call alone.
#[test]
fn t71_never_the_last_place() {
    for provider in BOTH {
        let lab = Lab::new("use71");
        lab.limit(provider, Some(50), None);
        lab.use_up(provider, WAKE, 48, 0);
        let (place, _) = lab.store().take_place_but_the_last(provider).expect("two");
        assert!(lab.store().take_place_but_the_last(provider).is_err());
        place.give_back();
        lab.use_up(provider, WAKE, 1, 0);
        assert!(lab.store().take_place_but_the_last(provider).is_err());
        assert!(lab.sends(provider, 1));
        assert!(!lab.sends(provider, 1));

        let lab = Lab::new("use71h");
        lab.limit(provider, None, Some(100_000));
        lab.use_up(provider, WAKE, 1, 99_999);
        assert!(lab.store().take_place_but_the_last(provider).is_ok());

        for _ in 0..if full() { 200 } else { 20 } {
            let lab = Lab::new("use71c");
            lab.limit(provider, Some(50), None);
            lab.use_up(provider, WAKE, 48, 0);
            let summary: Ask = Store::take_place_but_the_last;
            let got = all_at_once(&lab, &[summary, summary], provider);
            assert_eq!(got.iter().flatten().count(), 1);
            assert!(lab.sends(provider, 1));
            assert!(!lab.sends(provider, 1));
        }
    }
}

/// T-USE-44: a dream holds nothing back, and calls under way count for its nine tenths.
#[test]
fn t44_nothing_is_held_back_for_a_dream() {
    for provider in BOTH {
        let lab = Lab::new("use44");
        lab.limit(provider, Some(10), None);
        lab.use_up(provider, WAKE, 8, 0);
        let (dream, pass) = lab.store().take_dream_place(provider, 1).expect("the 9th");
        pass.mark_sent();
        assert!(lab.sends(provider, 1));
        assert!(!lab.sends(provider, 1));
        let row = call(provider, DREAM, 1, 1);
        lab.store().record_placed_call(&row, dream).expect("a row");
        assert!(lab.store().take_dream_place(provider, 1).is_err());

        let lab = Lab::new("use44b");
        lab.limit(provider, Some(10), None);
        lab.use_up(provider, WAKE, 7, 0);
        let held = [(); 2].map(|()| lab.store().take_place(provider).expect("room"));
        assert!(lab.store().take_dream_place(provider, 1).is_err());
        drop(held);
        assert!(lab.store().take_dream_place(provider, 1).is_ok());
    }
}
