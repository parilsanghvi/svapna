//! What dreams may use of a limit (T-USE-36, 37, and the store's part of 42 and 43).

use svapna_store::{DreamShare, LimitUnit, NoDreamRoom, Provider};

use crate::rig::{BOTH, DREAM, Lab, WAKE, call, used};
use crate::support::full;

const CALLS: LimitUnit = LimitUnit::Calls;
const TOKENS: LimitUnit = LimitUnit::Tokens;

/// T-USE-36: the table, worked out by hand.
#[test]
fn t36_a_fifth_and_nine_tenths() {
    let rows = [
        (1, 0, 0),
        (4, 0, 3),
        (5, 1, 4),
        (9, 1, 8),
        (10, 2, 9),
        (503, 100, 452),
        (999_999, 199_999, 899_999),
        (1_000_000, 200_000, 900_000),
        (10_000_000_000, 2_000_000_000, 9_000_000_000),
    ];
    for provider in BOTH {
        for (limit, fifth, ninth) in rows {
            let lab = Lab::new("use36");
            lab.limit(provider, None, Some(limit));
            let look = |tokens| {
                let share = lab.store().look_for_dream(provider, used(1, tokens));
                share.map(|(_, share)| share.tokens)
            };
            if fifth == 0 {
                let none = NoDreamRoom::TooSmall { tokens: None };
                assert_eq!(look(0).err(), Some(none), "{limit}");
                continue;
            }
            assert_eq!(look(fifth).ok(), Some(Some(fifth)), "{limit}");
            let too_small = NoDreamRoom::TooSmall {
                tokens: Some((fifth + 1, fifth)),
            };
            assert_eq!(look(fifth + 1).err(), Some(too_small));
            lab.use_up(provider, WAKE, 1, ninth - fifth + 1);
            assert!(look(fifth - 1).is_ok(), "{limit}");
            assert_eq!(look(fifth).err(), Some(NoDreamRoom::Day(TOKENS)));
        }
    }
}

/// T-USE-36: each limit up to 10,000 against division in whole numbers.
#[test]
fn t36_no_rounding_gets_in() {
    let most = if full() { 10_000 } else { 400 };
    let provider = Provider::Gemini;
    let mut lab = Lab::new("use36b");
    let mut in_use = 0;
    for limit in 1..=most {
        lab.start_with(&format!("[daily_limits]\ngemini_tokens = {limit}\n"));
        let (fifth, ninth) = (limit / 5, limit * 9 / 10);
        let least = ninth - fifth;
        if least > in_use {
            let most_of_it = (limit * 4 / 5).max(least);
            lab.use_up(provider, WAKE, 1, most_of_it - in_use);
            in_use = most_of_it;
        }
        let look = |tokens| lab.store().look_for_dream(provider, used(1, tokens)).err();
        let fits = ninth - in_use;
        if fifth == 0 {
            assert_eq!(look(0), Some(NoDreamRoom::TooSmall { tokens: None }));
            continue;
        }
        assert_eq!(look(fits), None, "{limit}");
        let want = if fits == fifth {
            NoDreamRoom::TooSmall {
                tokens: Some((fifth + 1, fifth)),
            }
        } else {
            NoDreamRoom::Day(TOKENS)
        };
        assert_eq!(look(fits + 1), Some(want), "{limit}");
    }
}

/// As many requests as go out on one day, and why the next one doesn't.
fn requests(lab: &Lab, provider: Provider) -> (u32, NoDreamRoom) {
    for sent in 0..50 {
        match lab.store().take_dream_place(provider, 34_000) {
            Ok((place, pass)) => {
                pass.mark_sent();
                let row = call(provider, DREAM, 1, 27_000);
                lab.store().record_placed_call(&row, place).expect("a row");
            }
            Err(why) => return (sent, why),
        }
    }
    panic!("no end");
}

/// T-USE-37, but for the rows about the night's cap.
#[test]
fn t37_each_rule_binds_alone() {
    let too_small = NoDreamRoom::TooSmall {
        tokens: Some((34_000, 33_999)),
    };
    let share = NoDreamRoom::Share;
    let rows = [
        ("a", None, Some(500_000), (0, 0), 0, 3, share(TOKENS)),
        (
            "b",
            None,
            Some(500_000),
            (1, 400_000),
            0,
            1,
            NoDreamRoom::Day(TOKENS),
        ),
        ("d", Some(12), None, (0, 0), 0, 2, share(CALLS)),
        ("e", Some(12), None, (9, 0), 0, 1, NoDreamRoom::Day(CALLS)),
        ("f", Some(12), Some(500_000), (0, 0), 0, 2, share(CALLS)),
        ("g", None, Some(170_000), (0, 0), 0, 1, share(TOKENS)),
        ("h", None, Some(169_999), (0, 0), 0, 0, too_small),
        ("j", Some(12), None, (0, 0), 1, 1, share(CALLS)),
    ];
    for provider in BOTH {
        for (row, calls, tokens, others, dreamt, want, why) in rows {
            let lab = Lab::new("use37");
            lab.limit(provider, calls, tokens);
            if others.0 > 0 {
                lab.use_up(provider, WAKE, others.0, others.1);
            }
            if dreamt > 0 {
                lab.use_up(provider, DREAM, dreamt, 0);
            }
            assert_eq!(requests(&lab, provider), (want, why), "row {row}");
        }
    }
}

/// D1, D3: both roles of a dream share the fifth, an unknown role is the user's, and what is left is told.
#[test]
fn t37_whose_share_it_is() {
    for provider in BOTH {
        let lab = Lab::new("use37b");
        lab.limit(provider, Some(50), Some(1_000));
        lab.use_up(provider, DREAM, 1, 20);
        lab.use_up(provider, "dreamSkeptic", 2, 30);
        lab.use_up(provider, "futureRole", 4, 100);
        let looked = lab.store().look_for_dream(provider, used(3, 24));
        let want = DreamShare {
            calls: Some(7),
            tokens: Some(150),
        };
        assert_eq!(looked.ok().map(|(_, share)| share), Some(want));
        let look = |need| lab.store().look_for_dream(provider, need).err();
        assert_eq!(look(used(7, 150)), None);
        assert_eq!(look(used(8, 1)), Some(NoDreamRoom::Share(CALLS)));
        assert_eq!(look(used(1, 151)), Some(NoDreamRoom::Share(TOKENS)));
    }
}

/// D5: both rules refuse at once, so the share is named; a number too large for the PC wraps nowhere.
#[test]
fn t37_which_reason_is_told() {
    let lab = Lab::new("use37c");
    lab.limit(Provider::Gemini, Some(10), Some(10_000_000_000));
    lab.use_up(Provider::Gemini, WAKE, 8, 0);
    lab.use_up(Provider::Gemini, DREAM, 2, 0);
    let look = |need| lab.store().look_for_dream(Provider::Gemini, need).err();
    assert_eq!(look(used(1, 1)), Some(NoDreamRoom::Share(CALLS)));
    let huge = look(used(1, u64::MAX));
    assert!(
        matches!(huge, Some(NoDreamRoom::TooSmall { .. })),
        "{huge:?}"
    );
}
