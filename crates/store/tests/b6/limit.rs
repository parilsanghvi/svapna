//! Where a limit lies (T-USE-08 to 10).

use svapna_store::{LimitUnit, LimitsFile, NoRoom, Provider};

use crate::rig::{BOTH, Lab, WAKE, other};

/// T-USE-08, 09.
#[test]
fn t08_t09_the_border_of_a_limit() {
    const MILLION: u64 = 1_000_000;
    const MOST: u64 = 10_000_000_000;
    for provider in BOTH {
        let calls = [
            (None, 5_000_000, true),
            (Some(1), 0, true),
            (Some(1), 1, false),
            (Some(3), 2, true),
            (Some(3), 3, false),
            (Some(3), 7, false),
            (Some(MILLION), MILLION - 1, true),
            (Some(MILLION), MILLION, false),
        ];
        for (limit, used, is_sent) in calls {
            let lab = Lab::new("use08");
            lab.limit(provider, limit, None);
            lab.use_up(provider, WAKE, used, 0);
            let refused = limit.map(|limit| NoRoom::Reached {
                unit: LimitUnit::Calls,
                limit,
                used,
            });
            let want = if is_sent {
                Ok(())
            } else {
                Err(refused.unwrap())
            };
            assert_eq!(lab.asks(provider, 0), want, "{limit:?}, {used}");
        }
        let tokens = [
            (1, 0, true),
            (1, 1, false),
            (100_000, 99_999, true),
            (100_000, 100_000, false),
            (MOST, MOST - 1, true),
            (MOST, MOST, false),
        ];
        for (limit, used, is_sent) in tokens {
            let lab = Lab::new("use09");
            lab.limit(provider, None, Some(limit));
            lab.use_up(provider, WAKE, 1, used);
            let refused = NoRoom::Reached {
                unit: LimitUnit::Tokens,
                limit,
                used,
            };
            let want = if is_sent { Ok(()) } else { Err(refused) };
            assert_eq!(lab.asks(provider, 0), want, "{limit}, {used}");
        }
    }
}

/// T-USE-10: one field is enough, calls are named first, and each provider has its own.
#[test]
fn t10_two_fields_and_two_providers() {
    for provider in BOTH {
        let rows = [
            (3, 1_000_000, 3, 30, Some(LimitUnit::Calls)),
            (100, 1_000, 2, 1_000, Some(LimitUnit::Tokens)),
            (3, 1_000, 3, 1_000, Some(LimitUnit::Calls)),
            (3, 1_000, 2, 999, None),
        ];
        for (calls, tokens, used_calls, used_tokens, want) in rows {
            let lab = Lab::new("use10");
            lab.limit(provider, Some(calls), Some(tokens));
            lab.use_up(provider, WAKE, used_calls, used_tokens);
            let unit = match lab.asks(provider, 0) {
                Ok(()) => None,
                Err(NoRoom::Reached { unit, .. }) => Some(unit),
                Err(NoRoom::Unreadable(why)) => panic!("{why:?}"),
            };
            assert_eq!(unit, want, "{calls}, {tokens}");
        }
        let lab = Lab::new("use10b");
        lab.limit(other(provider), Some(1), Some(1));
        lab.use_up(other(provider), WAKE, 1, 1);
        assert!(!lab.sends(other(provider), 1));
        assert!((0..20).all(|_| lab.sends(provider, 1_000)));
    }
}

/// T-USE-10: a provider that can have no limit has room in every state.
#[test]
fn t10_one_that_can_have_no_limit() {
    let mut lab = Lab::new("use10c");
    let has_room = |lab: &Lab| lab.sends(Provider::Fake, 1_000_000);
    for provider in BOTH {
        lab.limit(provider, Some(1), None);
        lab.use_up(provider, WAKE, 1, 0);
    }
    assert!(has_room(&lab));
    for (text, file) in [
        ("daily_limits = 5\n", LimitsFile::NotATable),
        ("[daily_limits\n", LimitsFile::Unreadable),
    ] {
        lab.start_with(text);
        assert_eq!(lab.store().daily_limits().file, file);
        assert!(BOTH.iter().all(|provider| !lab.sends(*provider, 1)));
        assert!(has_room(&lab), "{text}");
    }
    lab.start_with("[daily_limits]\ngemini_calls = 9\nclaude_calls = 9\n");
    std::fs::write(lab.totals(Provider::Fake), "{").expect("damage");
    assert!(lab.store().take_place(Provider::Fake).is_ok());
}
