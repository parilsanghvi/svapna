//! Which day a call counts for, and when a day ends (T-USE-04 to 07).

use std::time::{Duration, SystemTime};

use svapna_store::layout::meter_dir;
use svapna_store::{Clock as _, Provider};

use crate::rig::{BOTH, Lab, WAKE, call};
use crate::support::{at, json_lines};

/// T-USE-04.
#[test]
fn t04_the_border_of_the_day() {
    for provider in BOTH {
        let lab = Lab::new("use04");
        let rows = [
            ("2026-12-31T18:29:59.999Z", "2026-12-31"),
            ("2026-12-31T18:30:00.000Z", "2027-01-01"),
            ("2027-01-01T00:00:00.000Z", "2027-01-01"),
        ];
        let mut wants = std::collections::BTreeMap::new();
        for (ends, day) in rows {
            lab.at(ends);
            assert!(lab.sends(provider, 10));
            *wants.entry(day).or_insert(0) += 1;
            for (day, want) in &wants {
                assert_eq!(lab.rows_on(provider, day), *want, "{ends}, {day}");
            }
        }
        let december = meter_dir(lab.home.root()).join("2026-12.jsonl");
        assert_eq!(json_lines(&december).len(), 2, "the meter's month is UTC's");

        let lab = Lab::new("use04b");
        lab.limit(provider, Some(1), None);
        lab.at("2027-01-05T18:20:00Z");
        assert!(lab.sends(provider, 10));
        lab.at("2027-01-05T18:29:59.999Z");
        assert!(!lab.sends(provider, 10));
        lab.at("2027-01-05T18:30:00.000Z");
        assert!(lab.sends(provider, 10));
    }
}

struct Zone {
    offsets: [i32; 2],
    moves: &'static str,
    day: &'static str,
    begins: &'static str,
    ends: &'static str,
}

const ZONES: [Zone; 4] = [
    Zone {
        offsets: [3600, 7200],
        moves: "2027-03-28T01:00:00Z",
        day: "2027-03-28",
        begins: "2027-03-27T23:00:00Z",
        ends: "2027-03-28T22:00:00Z",
    },
    Zone {
        offsets: [7200, 3600],
        moves: "2027-10-31T01:00:00Z",
        day: "2027-10-31",
        begins: "2027-10-30T22:00:00Z",
        ends: "2027-10-31T23:00:00Z",
    },
    Zone {
        offsets: [-14400, -10800],
        moves: "2027-09-05T04:00:00Z",
        day: "2027-09-05",
        begins: "2027-09-05T04:00:00Z",
        ends: "2027-09-06T03:00:00Z",
    },
    Zone {
        offsets: [-10800, -14400],
        moves: "2027-04-04T03:00:00Z",
        day: "2027-04-03",
        begins: "2027-04-03T03:00:00Z",
        ends: "2027-04-04T04:00:00Z",
    },
];

/// T-USE-05.
#[test]
fn t05_days_of_23_and_25_hours() {
    const MS: Duration = Duration::from_millis(1);
    for provider in BOTH {
        for zone in &ZONES {
            let lab = Lab::new("use05");
            let moves = at(zone.moves);
            let [before, after] = zone.offsets;
            let clock = &lab.home.clock;
            clock.set_offset_fn(move |at| if at < moves { before } else { after });
            let move_to = |at: SystemTime| lab.at(&svapna_store::rfc3339_utc(at));
            lab.limit(provider, Some(2), None);
            let edges = [
                (at(zone.begins) - MS, false),
                (at(zone.begins), true),
                (at(zone.ends) - MS, true),
                (at(zone.ends), false),
            ];
            let mut on_day = 0;
            for (when, is_on_day) in edges {
                move_to(when);
                assert_eq!(clock.local_day(when) == zone.day, is_on_day);
                assert!(lab.sends(provider, 1), "{} {when:?}", zone.day);
                on_day += u64::from(is_on_day);
                assert_eq!(lab.rows_on(provider, zone.day), on_day);
            }

            let lab = Lab::new("use05b");
            let clock = &lab.home.clock;
            clock.set_offset_fn(move |at| if at < moves { before } else { after });
            lab.limit(provider, Some(1), None);
            let mut moment = at(zone.begins);
            let mut sent = Vec::new();
            while moment <= at(zone.ends) + Duration::from_hours(3) {
                clock.set(&svapna_store::rfc3339_utc(moment));
                if lab.sends(provider, 1) {
                    sent.push(moment);
                }
                moment += Duration::from_mins(30);
            }
            assert_eq!(sent, [at(zone.begins), at(zone.ends)], "{}", zone.day);
        }
    }
}

/// Four calls on 5 Jan and two on 6 Jan, in a zone of +05:30.
fn six_calls(provider: Provider) -> Lab {
    let lab = Lab::new("use06");
    lab.at("2027-01-05T18:00:00Z");
    lab.use_up(provider, WAKE, 4, 40);
    lab.at("2027-01-05T19:00:00Z");
    lab.use_up(provider, WAKE, 2, 20);
    lab.limit(provider, Some(5), None);
    lab
}

/// T-USE-06.
#[test]
fn t06_the_clock_or_the_zone_changes() {
    const EVENING: &str = "2027-01-05T20:00:00Z";
    for provider in BOTH {
        let sends = |lab: &Lab, want: usize| {
            let sent = (0..9).take_while(|_| lab.sends(provider, 1)).count();
            assert_eq!(sent, want);
        };
        let week = |lab: &Lab| {
            let (_, periods) = lab.store().usage_periods(provider).expect("periods");
            crate::rig::calls_of(&periods.week)
        };
        let lab = six_calls(provider);
        lab.at(EVENING);
        lab.home.clock.set_offset_fn(|_| 0);
        assert_eq!(lab.calls_today(provider), 4);
        assert_eq!(
            week(&lab),
            4,
            "a call stays under the day it was filed under"
        );
        sends(&lab, 1);

        let lab = six_calls(provider);
        lab.at(EVENING);
        lab.home.clock.set_offset_fn(|_| 0);
        lab.home.clock.set_offset_fn(|_| crate::rig::HALF_PAST_FIVE);
        assert_eq!(lab.calls_today(provider), 2);
        assert_eq!(week(&lab), 6);

        let lab = six_calls(provider);
        lab.at("2027-01-05T17:30:00Z");
        assert_eq!(lab.calls_today(provider), 4);
        lab.at("2027-01-07T08:00:00Z");
        assert_eq!(lab.calls_today(provider), 0);
        sends(&lab, 5);

        let mut lab = six_calls(provider);
        lab.at(EVENING);
        lab.home.clock.set_offset_fn(|_| 0);
        std::fs::remove_file(lab.totals(provider)).expect("remove the totals");
        lab.start();
        assert_eq!(lab.calls_today(provider), 6);
        assert_eq!(week(&lab), 6);
        sends(&lab, 0);
    }
}

/// T-USE-07.
#[test]
fn t07_a_call_under_way_at_midnight() {
    for provider in BOTH {
        let lab = Lab::new("use07");
        lab.limit(provider, Some(3), None);
        lab.use_up(provider, WAKE, 2, 20);
        lab.at("2027-01-05T18:29:50Z");
        let (held, pass) = lab.store().take_place(provider).expect("the third");
        pass.mark_sent();
        lab.at("2027-01-05T18:30:05Z");
        assert_eq!(lab.calls_today(provider), 1);
        assert!(lab.sends(provider, 10) && lab.sends(provider, 10));
        assert!(!lab.sends(provider, 10));
        lab.at("2027-01-05T18:30:10Z");
        let row = lab
            .store()
            .record_placed_call(&call(provider, WAKE, 1, 10), held);
        row.expect("its row");
        assert_eq!(lab.rows_on(provider, "2027-01-05"), 2);
        assert_eq!(lab.rows_on(provider, "2027-01-06"), 3);

        let lab = Lab::new("use07b");
        lab.limit(provider, Some(3), None);
        let held: Vec<_> = (0..3)
            .map(|_| lab.store().take_place(provider).expect("room"))
            .collect();
        for (_, pass) in &held {
            pass.mark_sent();
        }
        lab.at("2027-01-05T18:30:00Z");
        assert!(!lab.sends(provider, 1));
        for (place, _) in held {
            let row = call(provider, WAKE, 1, 1);
            lab.store().record_placed_call(&row, place).expect("a row");
        }
        assert!(!lab.sends(provider, 1));
        lab.at("2027-01-06T18:30:00Z");
        assert!(lab.sends(provider, 1));
    }
}
