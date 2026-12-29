//! When a window closes, what makes a day active, and when a day is recorded (T-D2-07 to 13).

use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

use svapna_dream::{
    Days, Evidence, Facts, Heard, Label, LedgerState, Skipped, closes_on, finalize,
};
use svapna_memory::Date;

use crate::lab::*;
use crate::nodes::{PA, PB};
use crate::rec::*;

#[test]
fn t07_the_day_it_closes() {
    let rows: [(&str, &str, &[&str], &str); 11] = [
        (
            "a",
            "2026-12-14",
            &["2026-12-15", "2026-12-16", "2026-12-17"],
            "2026-12-17",
        ),
        (
            "b",
            "2026-12-01",
            &["2026-12-01", "2026-12-02", "2026-12-05", "2026-12-11"],
            "2026-12-11",
        ),
        ("c", "2026-12-01", &[], "2026-12-15"),
        (
            "d",
            "2026-12-01",
            &["2026-12-03", "2026-12-09"],
            "2026-12-15",
        ),
        (
            "e",
            "2026-12-01",
            &["2026-12-03", "2026-12-09", "2026-12-15"],
            "2026-12-15",
        ),
        (
            "f",
            "2026-12-01",
            &["2026-12-03", "2026-12-09", "2026-12-16"],
            "2026-12-15",
        ),
        ("g", "2026-12-20", &[], "2027-01-03"),
        (
            "h",
            "2026-12-14",
            &["2026-12-15", "2026-12-16"],
            "2026-12-28",
        ),
        (
            "i",
            "2026-12-14",
            &["2026-12-10", "2026-12-11", "2026-12-12"],
            "2026-12-28",
        ),
        ("over a leap day", "2028-02-20", &[], "2028-03-05"),
        (
            "over a year's end",
            "2026-12-30",
            &["2026-12-31", "2027-01-01", "2027-01-02"],
            "2027-01-02",
        ),
    ];
    for (row, ended, active, want) in rows {
        let got = closes_on(&day(ended), &days(active));
        assert_eq!(got, day(want), "row {row}");
    }
}

#[test]
fn t07_random_days_against_a_walk() {
    let all: Vec<Date> = (1..=31)
        .map(|n| day(&format!("2026-12-{n:02}")))
        .chain((1..=31).map(|n| day(&format!("2027-01-{n:02}"))))
        .collect();
    let mut draw = Draw::new(0x5eed_0207);
    for n in 0..5_000 {
        let ended = draw.below(31);
        let count = draw.below(8);
        let mut active: BTreeSet<usize> = (0..count).map(|_| draw.below(62)).collect();
        let walk = |active: &BTreeSet<usize>| {
            let mut met = 0;
            for later in ended + 1..=ended + 14 {
                met += usize::from(active.contains(&later));
                if met == 3 {
                    return later;
                }
            }
            ended + 14
        };
        let ask = |active: &BTreeSet<usize>| {
            let days = active.iter().map(|at| all[*at].clone()).collect();
            closes_on(&all[ended], &days)
        };
        let before = walk(&active);
        assert_eq!(ask(&active), all[before], "case {n}: {ended} {active:?}");
        active.insert(draw.below(62));
        assert_eq!(
            ask(&active),
            all[walk(&active)],
            "case {n}: {ended} {active:?}"
        );
        assert!(
            walk(&active) <= before,
            "case {n}: one more day closes it no later"
        );
    }
}

#[test]
fn t08_the_edge_to_the_second() {
    let mut facts = tl();
    facts.read_at = time(BEFORE_WC);
    let mut events = brief(&first_night(&facts));
    events.sort();
    let mut want = vec![
        "day PA 2026-12-14".to_owned(),
        "day PA 2026-12-15".to_owned(),
        "day PA 2026-12-16".to_owned(),
        "seen PA TK1 2026-12-14".to_owned(),
        "seen PA t15 2026-12-15".to_owned(),
        "seen PA t16 2026-12-16".to_owned(),
        "seen PA t17 2026-12-17".to_owned(),
    ];
    assert_eq!(events, want);
    facts.read_at = time(WC);
    let mut events = brief(&first_night(&facts));
    events.sort();
    want.insert(3, "day PA 2026-12-17".to_owned());
    want.insert(4, "label TK1 PassedFirst".to_owned());
    assert_eq!(events, want);
}

/// Whether the one task's window is closed for a run whose facts were read then.
fn is_closed(at: SystemTime, ended: &str, active: &[&str], zone: fn(SystemTime) -> i32) -> bool {
    let facts = Facts {
        read_at: at,
        chats: vec![chat_of(CH1, PA, vec![task(TK1, ended)], &[])],
    };
    let state = LedgerState {
        days: BTreeMap::from([(prj(PA), Days(days(active)))]),
        ..LedgerState::default()
    };
    let clock = Zone::new(NOW);
    clock.travel(zone);
    let events = finalize(
        &state,
        &facts,
        &Evidence::default(),
        &Heard::default(),
        &*clock,
    );
    label_of(&events, TK1).is_some()
}

#[test]
fn t09_midnight_and_the_clock_change() {
    let december: &[&str] = &["2026-12-15", "2026-12-16", "2026-12-17", "2026-12-18"];
    let rows: [(&str, fn(SystemTime) -> i32, &str, &[&str], &str); 5] = [
        (
            "a",
            kolkata,
            "2026-12-14T18:29:00Z",
            december,
            "2026-12-17T18:30:00Z",
        ),
        (
            "b",
            kolkata,
            "2026-12-14T18:31:00Z",
            december,
            "2026-12-18T18:30:00Z",
        ),
        (
            "c",
            berlin,
            "2026-10-22T12:00:00Z",
            &["2026-10-23", "2026-10-24", "2026-10-25"],
            "2026-10-25T23:00:00Z",
        ),
        (
            "d",
            berlin,
            "2027-03-25T12:00:00Z",
            &["2027-03-26", "2027-03-27", "2027-03-28"],
            "2027-03-28T22:00:00Z",
        ),
        (
            "west of UTC",
            los_angeles,
            "2026-12-14T09:00:00Z",
            december,
            "2026-12-18T08:00:00Z",
        ),
    ];
    for (row, zone, ended, active, closes) in rows {
        let closes = time(closes);
        let before = closes - std::time::Duration::from_secs(1);
        assert!(
            !is_closed(before, ended, active, zone),
            "row {row}: too early"
        );
        assert!(is_closed(closes, ended, active, zone), "row {row}: not yet");
    }
}

#[test]
fn t09_a_message_around_the_clock_change() {
    let rows: [(&str, &str, [&str; 3], &str, &str, bool); 2] = [
        (
            "c",
            "2026-10-22T12:00:00Z",
            ["2026-10-23", "2026-10-24", "2026-10-25"],
            "2026-10-25T22:30:00Z",
            "2026-10-26T12:00:00Z",
            true,
        ),
        (
            "d",
            "2027-03-25T12:00:00Z",
            ["2027-03-26", "2027-03-27", "2027-03-28"],
            "2027-03-28T22:30:00Z",
            "2027-03-29T12:00:00Z",
            false,
        ),
    ];
    for (row, ended, active, sent, now, inside) in rows {
        let facts = Facts {
            read_at: time(now),
            chats: vec![chat_of(CH1, PA, vec![task(TK1, ended)], &[(30, sent)])],
        };
        let state = LedgerState {
            days: BTreeMap::from([(prj(PA), Days(days(&active)))]),
            ..LedgerState::default()
        };
        let clock = Zone::new(NOW);
        clock.travel(berlin);
        let heard = heard_words(&facts, &[(CH1, 30)]);
        let events = finalize(&state, &facts, &Evidence::default(), &heard, &*clock);
        let want = if inside {
            Label::Corrected
        } else {
            Label::PassedFirst
        };
        assert_eq!(label_of(&events, TK1), Some(want), "row {row}");
    }
}

#[test]
fn t10_the_day_is_kept_when_the_pc_moves() {
    let pc = Pc::new("t10");
    let (ch1, ch2) = (pc.chat(PA), pc.chat(PA));
    let (start, end) = ("2026-12-20T19:00:00Z", "2026-12-20T20:00:00Z");
    pc.task(&ch1, TK1, start, end, "agent", "P");
    pc.task(&ch2, TK2, start, end, "agent", "P");
    let whole = pc.damage(&ch2, "tasks.jsonl");
    let first = pc.night("2026-12-20T22:00:00Z");
    assert_eq!(brief(&first), ["seen PA TK1 2026-12-21"]);
    std::fs::write(pc.file(&ch2, "tasks.jsonl"), whole).expect("the file as it was");
    pc.clock.travel(los_angeles);
    let mut second = brief(&pc.night("2026-12-22T10:00:00Z"));
    second.sort();
    let want = [
        "day PA 2026-12-20",
        "day PA 2026-12-21",
        "seen PA TK2 2026-12-20",
    ];
    assert_eq!(second, want);
    let state = pc.nights.state();
    for id in [TK1, TK2] {
        assert_eq!(state.tasks[id].started, start, "{id}");
    }
    let labelled = pc.night("2027-01-20T10:00:00Z");
    assert_eq!(only_kind(&labelled, "seen"), [] as [&str; 0]);
    assert_eq!(only_kind(&labelled, "day"), [] as [&str; 0]);
    let state = pc.nights.state();
    assert_eq!(state.labels[TK1].ended, day("2026-12-21"));
    assert_eq!(state.labels[TK2].ended, day("2026-12-20"));
}

#[test]
fn t10_the_window_ends_in_the_zone_of_the_run() {
    let nights = Nights::new("t10b");
    let clock = Zone::new("2026-12-17T08:00:00Z");
    let run = |at: &str| {
        let mut facts = tl();
        facts.read_at = time(at);
        clock.set(at);
        nights.night(&facts, &all_read(&facts), &Evidence::default(), &clock)
    };
    let first = run("2026-12-17T08:00:00Z");
    assert_eq!(only_kind(&first, "seen").len(), 4);
    clock.travel(los_angeles);
    assert_eq!(brief(&run(NOW)), [] as [&str; 0], "it's still 17 Dec there");
    assert_eq!(brief(&run("2026-12-18T07:59:59Z")), [] as [&str; 0]);
    let want = ["day PA 2026-12-17", "label TK1 PassedFirst"];
    assert_eq!(brief(&run("2026-12-18T08:00:00Z")), want);
}

#[test]
fn t11_what_makes_a_day_active() {
    let at = "2026-12-15T06:00:00Z";
    let rows: [(&str, &[&str], bool); 14] = [
        ("a, by the agent", &["agent"], true),
        ("a, by Mark done", &["user"], true),
        ("a, by Close task", &["abandoned"], true),
        ("b", &["discarded"], true),
        ("c", &["agent0"], true),
        ("d", &["open"], false),
        ("e", &[], false),
        ("f", &["chatDeleted"], false),
        ("h", &["agent", "onboarding"], false),
        ("i", &["legacy"], false),
        ("j", &["harness"], false),
        ("k", &["somebody"], false),
        ("l", &["harness", "agent"], true),
        (
            "four on one day",
            &["agent", "user", "discarded", "agent0"],
            true,
        ),
    ];
    let pc = Pc::new("t11");
    for (n, (_, hows, _)) in rows.iter().enumerate() {
        let chat = pc.chat(&row_project(n));
        pc.say(&chat, at);
        for (m, how) in hows.iter().enumerate() {
            let id = tk(100 * (n + 1) + m);
            match *how {
                "open" => pc.open(&chat, &id, at, 1),
                "onboarding" => pc.onboard(&chat),
                how => pc.task(&chat, &id, at, at, how, ""),
            }
        }
    }
    let events = pc.night("2026-12-16T22:00:00Z");
    let mut want: Vec<String> = Vec::new();
    for (n, (_, _, active)) in rows.iter().enumerate() {
        want.extend(active.then(|| format!("day {} 2026-12-15", row_project(n))));
    }
    assert_eq!(only_kind(&events, "day"), want);
}

#[test]
fn t12_days_are_recorded_once_they_are_over_and_stay() {
    let (pc, ch1, ch3) = Pc::tl("t12", "agent", "P");
    let ch2 = pc.chat(PA);
    pc.task(&ch2, TK2, STARTED, ENDED, "agent", "P");
    let unread = pc.say(&ch2, "2026-12-16T10:00:00Z");
    let after_wc = pc.say(&ch2, "2026-12-18T06:00:00Z");
    let heard = |mark| {
        let mut heard = read_past([&ch1, &ch3]);
        heard.watermarks.insert(ch2.clone(), mark);
        heard.skipped = vec![Skipped {
            chat: ch2.clone(),
            from: after_wc,
            to: after_wc,
        }];
        heard
    };
    let run = |at: &str, mark| {
        let facts = pc.facts(at);
        pc.night_with(&facts, &heard(mark), &Evidence::default())
    };
    let first = run("2026-12-17T16:45:00Z", unread - 1);
    let three = [
        "day PA 2026-12-14",
        "day PA 2026-12-15",
        "day PA 2026-12-16",
    ];
    assert_eq!(only_kind(&first, "day"), three);
    let second = run(NOW, unread - 1);
    assert_eq!(
        brief(&second),
        ["day PA 2026-12-17"],
        "CH2 holds every label"
    );
    pc.delete(&ch3, "2026-12-18T07:00:00Z");
    pc.clock.set("2027-01-19T00:00:00Z");
    assert_eq!(pc.reopened().purge_expired_deleted_chats(), 1);
    let third = run("2027-01-19T17:00:00Z", 1_000);
    assert_eq!(only_kind(&third, "day"), [] as [&str; 0]);
    assert_eq!(
        only_kind(&third, "gone"),
        ["gone t15", "gone t16", "gone t17"]
    );
    // The skipped message of 18 Dec would take the reward if the window had closed any later than 17 Dec.
    assert_eq!(label_of(&third, TK2), Some(Label::PassedFirst));
    for at in ["2027-01-20T17:00:00Z", "2027-01-21T17:00:00Z"] {
        assert_eq!(brief(&run(at, 1_000)), [] as [&str; 0], "{at}");
    }
    assert_eq!(pc.nights.state().days[&prj(PA)].0.len(), 4);
}

#[test]
fn t12_a_day_that_is_only_in_the_state() {
    let pc = Pc::new("t12b");
    let ch2 = pc.chat(PA);
    let id = tk(3);
    pc.task(
        &ch2,
        &id,
        "2026-12-15T05:00:00Z",
        "2026-12-15T06:00:00Z",
        "agent",
        "P",
    );
    let first = pc.night("2026-12-15T08:00:00Z");
    assert_eq!(brief(&first), ["seen PA t3 2026-12-15"]);
    pc.delete(&ch2, "2026-12-15T09:00:00Z");
    pc.purge(&ch2);
    assert_eq!(brief(&pc.night(NOW)), ["gone t3"]);
}

#[test]
fn t12_a_day_before_the_last_one_recorded() {
    let pc = Pc::new("t12c");
    let (ch1, ch2) = (pc.chat(PA), pc.chat(PA));
    for n in [14, 16] {
        let at = format!("2026-12-{n}T06:00:00Z");
        pc.task(&ch1, &tk(n), &at, &at, "agent", "P");
    }
    let at = "2026-12-15T06:00:00Z";
    pc.task(&ch2, &tk(15), at, at, "agent", "P");
    let whole = pc.damage(&ch2, "messages.jsonl");
    let first = pc.night(NOW);
    let want = ["day PA 2026-12-14", "day PA 2026-12-16"];
    assert_eq!(only_kind(&first, "day"), want);
    std::fs::write(pc.file(&ch2, "messages.jsonl"), whole).expect("the file as it was");
    let second = pc.night("2026-12-18T17:00:00Z");
    assert_eq!(
        brief(&second),
        ["seen PA t15 2026-12-15", "day PA 2026-12-15"]
    );
}

#[test]
fn t13_several_nights_missed() {
    let mut early: Vec<_> = [10, 11, 12]
        .map(|n| task(&tk(n), &format!("2026-12-{n}T09:00:00Z")))
        .into();
    early.push(task(&tk(99), "2027-06-01T09:00:00Z"));
    let facts = Facts {
        read_at: time("2027-01-05T17:00:00Z"),
        chats: vec![
            chat_of(CH1, PA, vec![task(TK1, ENDED)], &[]),
            chat_of(CH2, PA, early, &[]),
        ],
    };
    let events = first_night(&facts);
    let want = [
        "seen PA TK1 2026-12-14",
        "seen PA t10 2026-12-10",
        "seen PA t11 2026-12-11",
        "seen PA t12 2026-12-12",
        "seen PA t99 2027-06-01",
    ];
    assert_eq!(only_kind(&events, "seen"), want);
    let want = ["10", "11", "12", "14"].map(|day| format!("day PA 2026-12-{day}"));
    assert_eq!(only_kind(&events, "day"), want);
    let want = ["TK1", "t10", "t11", "t12"].map(|id| format!("label {id} PassedFirst"));
    assert_eq!(only_kind(&events, "label"), want);
}

#[test]
fn t13_each_window_closes_on_its_own_day() {
    let ended = |n: u32| format!("2026-12-{n}T09:00:00Z");
    let facts = |at: &str| {
        let tasks = [10, 11, 12, 14].map(|n| task(&tk(n as usize), &ended(n)));
        Facts {
            read_at: time(at),
            chats: vec![chat_of(CH1, PA, tasks.into(), &[])],
        }
    };
    for (id, closes) in [
        (10, "2026-12-14T18:30:00Z"),
        (11, "2026-12-25T18:30:00Z"),
        (12, "2026-12-26T18:30:00Z"),
        (14, "2026-12-28T18:30:00Z"),
    ] {
        let mut before = facts(closes);
        before.read_at -= std::time::Duration::from_secs(1);
        assert_eq!(label_of(&first_night(&before), &tk(id)), None, "{id}");
        let at = first_night(&facts(closes));
        assert_eq!(label_of(&at, &tk(id)), Some(Label::PassedFirst), "{id}");
    }
}

#[test]
fn w1_another_projects_days_dont_count() {
    let mut facts = tl();
    facts.chats[1].project = Some(prj(PB));
    let events = first_night(&facts);
    assert_eq!(label_of(&events, TK1), None);
    let want = [
        "day PA 2026-12-14",
        "day PB 2026-12-15",
        "day PB 2026-12-16",
        "day PB 2026-12-17",
    ];
    assert_eq!(only_kind(&events, "day"), want);
}
