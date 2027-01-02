//! A meter that can't be read (T-USE-17, 22).

use std::fs;

use svapna_store::{
    METER_RETRY, NoDreamRoom, NoRoom, Provider, Unreadable, parse_rfc3339, rfc3339_utc,
};

use crate::rig::{BOTH, Lab, T0, WAKE, other, used};
use crate::support::{append_raw, read_str};

const METER: NoRoom = NoRoom::Unreadable(Unreadable::Meter);

fn later(seconds: u64) -> String {
    let start = parse_rfc3339(T0).expect("a time");
    rfc3339_utc(start + std::time::Duration::from_secs(seconds))
}

/// T-USE-22: a broken line in the middle with no totals file, or a totals file of a newer version.
#[test]
fn t22_nothing_is_sent_while_it_cannot_be_read() {
    assert_eq!(METER_RETRY.as_secs(), 5);
    for provider in BOTH {
        for is_shared in [true, false] {
            let mut lab = Lab::new("use22");
            lab.use_up(provider, WAKE, 1, 10);
            lab.use_up(provider, WAKE, 1, 10);
            lab.use_up(other(provider), WAKE, 1, 10);
            for provider in BOTH {
                lab.limit(provider, Some(3), None);
            }
            let (path, good) = if is_shared {
                (lab.meter(), read_str(&lab.meter()))
            } else {
                let path = lab.totals(provider);
                let text = read_str(&path);
                (path, text)
            };
            if is_shared {
                for provider in BOTH {
                    fs::remove_file(lab.totals(provider)).expect("remove");
                }
                let (first, rest) = good.split_once('\n').expect("rows");
                let bad = format!("{}\n{rest}", &first[..first.len() / 2]);
                fs::write(&path, bad).expect("damage");
            } else {
                fs::write(&path, good.replacen("\"v\": 1", "\"v\": 9", 1)).expect("damage");
                assert_ne!(read_str(&path), good);
            }
            lab.start();
            assert_eq!(lab.asks(provider, 1), Err(METER));
            assert_eq!(lab.store().used_today(provider), None);
            assert!(matches!(
                lab.store().take_dream_place(provider, 1),
                Err(NoDreamRoom::Unreadable(Unreadable::Meter))
            ));
            assert!(matches!(
                lab.store().look_for_dream(provider, used(1, 1)),
                Err(NoDreamRoom::Unreadable(Unreadable::Meter))
            ));
            let there = lab.asks(other(provider), 1);
            assert_eq!(there.is_err(), is_shared, "{there:?}");

            fs::write(&path, &good).expect("repair");
            lab.at(&later(4));
            assert_eq!(lab.asks(provider, 1), Err(METER), "not yet tried again");
            lab.at(&later(5));
            assert_eq!(lab.calls_today(provider), 2);
            assert!(lab.sends(provider, 1));
            assert!(!lab.sends(provider, 1));
        }
    }
}

/// T-USE-22: one clock set back doesn't put the next try off for long.
#[test]
fn t22_the_clock_goes_back_meanwhile() {
    let mut lab = Lab::new("use22b");
    lab.limit(Provider::Gemini, Some(3), None);
    fs::create_dir_all(lab.totals(Provider::Gemini)).expect("a folder in its place");
    lab.start();
    assert_eq!(lab.asks(Provider::Gemini, 1), Err(METER));
    fs::remove_dir(lab.totals(Provider::Gemini)).expect("gone");
    lab.at("2027-01-05T01:00:00Z");
    assert!(lab.sends(Provider::Gemini, 1));
}

/// T-USE-22: without a limit an unreadable meter stops nothing.
#[test]
fn t22_without_a_limit() {
    for provider in BOTH {
        let mut lab = Lab::new("use22c");
        fs::create_dir_all(lab.totals(provider)).expect("a folder in its place");
        lab.start();
        let (place, pass) = lab.store().take_place(provider).expect("room");
        pass.mark_sent();
        drop(place);
        assert!(lab.store().look(provider).is_ok());
        assert_eq!(lab.store().used_today(provider), None);
        lab.limit(provider, Some(5), None);
        assert!(!lab.sends(provider, 1));
        lab.limit(provider, None, None);
        assert!(lab.store().take_place(provider).is_ok());
    }
}

/// T-USE-22: a torn last line, no totals file, no meter.
#[test]
fn t22_what_can_be_made_good() {
    for provider in BOTH {
        let mut lab = Lab::new("use22d");
        lab.limit(provider, Some(3), None);
        lab.start();
        assert_eq!(lab.calls_today(provider), 0);
        lab.use_up(provider, WAKE, 2, 10);
        append_raw(&lab.meter(), b"{\"v\":1,\"id\":\"cut");
        lab.start();
        assert_eq!(lab.calls_today(provider), 2);
        fs::remove_file(lab.totals(provider)).expect("remove");
        lab.start();
        assert_eq!(lab.calls_today(provider), 2);
        assert!(lab.sends(provider, 1));
        assert!(!lab.sends(provider, 1));
    }
}

/// T-USE-17: once the totals are known the check reads nothing, with a limit or without one.
#[test]
fn t17_the_check_reads_no_file() {
    for provider in BOTH {
        let mut lab = Lab::new("use17");
        lab.start();
        fs::create_dir_all(lab.totals(provider)).expect("a folder in its place");
        assert!(lab.store().look(provider).is_ok(), "nothing was read");
        fs::remove_dir(lab.totals(provider)).expect("gone");

        lab.limit(provider, Some(5), None);
        lab.use_up(provider, WAKE, 2, 10);
        fs::remove_file(lab.totals(provider)).expect("remove");
        fs::remove_file(lab.meter()).expect("remove");
        lab.type_config("[models\n");
        let held: Vec<_> = (0..9)
            .map_while(|_| lab.store().take_place(provider).ok())
            .collect();
        assert_eq!(held.len(), 3);
    }
}
