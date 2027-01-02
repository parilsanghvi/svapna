//! T-USE-37 to 39 and 68: how much a dream may use of a day.

use svapna_store::DREAM_ROLES;

use crate::pc::*;

const MORE: u64 = 1_000_000;

struct Row {
    name: &'static str,
    limit: [Option<u64>; 2],
    others: (u64, u64),
    dreamt: (u64, u64),
    cap: u64,
    requests: usize,
}

const ROWS: [Row; 10] = [
    row("a", [None, Some(500_000)], 3),
    Row {
        others: (1, 400_000),
        ..row("b", [None, Some(500_000)], 1)
    },
    Row {
        cap: 60_000,
        ..row("c", [None, Some(10_000_000)], 1)
    },
    row("d", [Some(12), None], 2),
    Row {
        others: (9, 9),
        ..row("e", [Some(12), None], 1)
    },
    row("f", [Some(12), Some(500_000)], 2),
    row("g", [None, Some(170_000)], 1),
    row("h", [None, Some(169_999)], 0),
    Row {
        others: (900, 9_000_000),
        cap: 150_000,
        ..row("i", [None, None], 5)
    },
    Row {
        dreamt: (1, 1),
        ..row("j", [Some(12), None], 1)
    },
];

const fn row(name: &'static str, limit: [Option<u64>; 2], requests: usize) -> Row {
    Row {
        name,
        limit,
        others: (0, 0),
        dreamt: (0, 0),
        cap: MORE,
        requests,
    }
}

/// T-USE-37.
#[tokio::test(start_paused = true)]
async fn t37_each_rule_binds_alone() {
    for provider in BOTH {
        let mut pc = Pc::new("use37", provider);
        for row in &ROWS {
            pc.limit(provider, row.limit);
            pc.two.switch.cap(row.cap);
            if row.others.0 > 0 {
                pc.others(row.others.0, row.others.1);
            }
            if row.dreamt.0 > 0 {
                pc.dreamt(row.dreamt.0, row.dreamt.1);
            }
            pc.work = ones(10, BIG);
            pc.work_on().await;
            assert_eq!(pc.requests(), row.requests, "{provider:?} {}", row.name);
            assert_eq!(pc.sent(other(provider)), (0, 0), "{}", row.name);
            pc.tomorrow().await;
        }
    }
}

/// What a row of T-USE-68 comes to: readings, and questions of whole debates at each provider.
type Came = (usize, usize, usize);

const READING: Size = (12_000, 10_000);
const DEBATE: Size = (8_000, 5_000);

fn work(name: &str, readings: usize) -> Vec<Job> {
    let reading = |n| Job::Reading(format!("r-{name}-{n}"), READING);
    let debate = |n| Job::Debate(format!("d-{name}-{n}"), DEBATE);
    let readings = (0..readings).map(reading);
    readings.chain((0..20).map(debate)).collect()
}

fn came(pc: &Pc, name: &str) -> Came {
    let keys = pc.keys();
    let many = |start: String| keys.iter().filter(|key| key.starts_with(&start)).count();
    let readings = many(format!("r-{name}-"));
    let (here, there) = (pc.sent(pc.dream).0, pc.sent(other(pc.dream)).0);
    assert_eq!(
        here + there,
        readings + many(format!("d-{name}-")),
        "{name}"
    );
    (readings, here - readings, there)
}

/// T-USE-68, the table without its rows of two providers.
#[tokio::test(start_paused = true)]
async fn t68_a_third_is_left_for_debates() {
    type Limits = [Option<u64>; 2];
    let rows: [(&str, Limits, usize, Came); 11] = [
        ("a", [None, None], 20, (9, 9, 0)),
        ("b", [None, Some(10_000_000)], 20, (9, 9, 0)),
        ("c", [None, Some(300_000)], 20, (3, 3, 0)),
        ("dreamt", [None, Some(300_000)], 20, (2, 3, 0)),
        ("e", [Some(45), None], 20, (6, 3, 0)),
        ("f", [Some(35), None], 20, (4, 3, 0)),
        ("f2", [Some(34), None], 20, (4, 0, 0)),
        ("g", [Some(20), None], 20, (2, 0, 0)),
        ("h", [Some(45), Some(300_000)], 20, (3, 3, 0)),
        ("odd", [None, Some(300_010)], 0, (2, 6, 0)),
        ("j", [Some(25), None], 1, (1, 3, 0)),
    ];
    for provider in BOTH {
        let mut pc = Pc::new("use68", provider);
        pc.two.switch.cap(150_000);
        for (name, limit, readings, want) in rows {
            pc.limit(provider, limit);
            pc.work = work(name, readings);
            if name == "dreamt" {
                pc.dreamt(1, 15_000);
            }
            if name == "odd" {
                let sizes = [(10_000, 10_000), (10_000, 10_000), (20_002, 10_000)];
                for (n, size) in sizes.into_iter().enumerate().rev() {
                    pc.work
                        .insert(0, Job::Reading(format!("r-{name}-{n}"), size));
                }
            }
            pc.work_on().await;
            assert_eq!(came(&pc, name), want, "{provider:?} {name}");
            pc.tomorrow().await;
        }
    }
}

/// T-USE-68's rows with the skeptic at the other provider.
#[tokio::test(start_paused = true)]
async fn t68_a_debate_is_looked_for_at_the_dreams_provider() {
    for provider in BOTH {
        let mut pc = Pc::new("use68g", provider);
        pc.two.switch.cap(150_000);
        for (name, calls, is_other_full, want) in [
            ("g2", 34, false, (4, 0, 0)),
            ("g3", 35, false, (4, 2, 1)),
            ("g4", 45, true, (6, 3, 0)),
        ] {
            pc.skeptic_at(other(provider));
            pc.lim(calls, None);
            if is_other_full {
                pc.limit(other(provider), [Some(calls), None]);
                others(pc.store(), other(provider), calls, 1);
            }
            pc.work = work(name, 20);
            pc.work_on().await;
            assert_eq!(came(&pc, name), want, "{provider:?} {name}");
            pc.tomorrow().await;
        }
    }
}

/// T-USE-68: after the wait, and after another limit, reading's part is worked out anew.
#[tokio::test(start_paused = true)]
async fn t68_again_after_the_wait_and_after_a_new_limit() {
    for provider in BOTH {
        let mut pc = Pc::new("use68n", provider);
        pc.two.switch.cap(150_000);
        pc.lim(None, 300_000);
        pc.others(1, 255_000);
        pc.work = work("w", 20);
        pc.work_on().await;
        assert_eq!(came(&pc, "w"), (1, 0, 0));
        assert_eq!(pc.held(), Some(true));
        pc.until("23 00:00").await;
        assert_eq!(came(&pc, "w"), (4, 3, 0), "{provider:?}");
        pc.assert_asked_once();

        let pc = Pc::new("use68l", provider);
        pc.two.switch.cap(1_000_000);
        pc.lim(None, 300_000);
        let run = pc.two.rig.begin();
        let mut caller = pc.two.caller(&run);
        assert_eq!(go(&mut caller, &work("l", 20)[..3]).await, Ended::Done);
        assert_eq!(came(&pc, "l"), (3, 0, 0));
        pc.lim(None, 600_000);
        assert_eq!(go(&mut caller, &work("l", 20)).await, Ended::Done);
        assert_eq!(came(&pc, "l"), (8, 6, 0), "{provider:?}");
    }
}

/// T-USE-38.
#[tokio::test(start_paused = true)]
async fn t38_a_run_that_used_the_share_ends() {
    for provider in BOTH {
        for (limit, requests) in [([Some(12), None], 2), ([None, Some(500_000)], 3)] {
            let mut pc = Pc::new("use38", provider);
            pc.limit(provider, limit);
            pc.work = ones(10, BIG);
            pc.until("22 22:30").await;
            assert_eq!((pc.requests(), pc.nights), (requests, 1));
            let counts = pc.counts();
            for _ in 0..3 {
                assert_eq!(
                    pc.press().await,
                    svapna_dream::NowAnswer::DailyLimit(provider)
                );
            }
            assert_eq!((pc.requests(), pc.counts()), (requests, counts));
            pc.until("23 21:55").await;
            assert_eq!(
                (pc.requests(), pc.counts(), pc.nights),
                (requests, counts, 1)
            );
            pc.until("23 22:00").await;
            assert_eq!((pc.requests(), pc.nights), (2 * requests, 2));
            pc.assert_asked_once();
        }
    }
}

/// T-USE-38: a higher limit lets `/dream now` go on, and nothing else does.
#[tokio::test(start_paused = true)]
async fn t38_a_higher_limit_and_a_press() {
    for provider in BOTH {
        let mut pc = Pc::new("use38r", provider);
        pc.lim(12, None);
        pc.work = ones(10, BIG);
        pc.until("22 22:30").await;
        pc.lim(1_000, None);
        pc.until("22 23:00").await;
        assert_eq!((pc.requests(), pc.nights), (2, 1));
        assert_eq!(pc.press().await, svapna_dream::NowAnswer::Started);
        assert_eq!((pc.requests(), pc.nights), (10, 2));
        pc.assert_asked_once();
    }
}

/// T-USE-38 and 46: what a dream by day leaves for the night.
#[tokio::test(start_paused = true)]
async fn t38_t46_a_dream_by_day() {
    for provider in BOTH {
        for (before, by_ten, by_morning) in [(1, 1, 1), (2, 0, 2)] {
            let mut pc = Pc::new("use46d", provider);
            pc.lim(12, None);
            pc.dreamt(before, 1);
            pc.work = ones(10, BIG);
            pc.work_on().await;
            assert_eq!(pc.requests(), by_ten);
            assert_eq!(pc.held(), (before == 2).then_some(false));
            pc.until("23 08:00").await;
            assert_eq!(pc.requests(), by_morning, "{provider:?}, {before} by day");
            assert_eq!(pc.nights, 1);
        }
    }
}

const SMALL: Size = (12_000, 5_000);

/// T-USE-39.
#[tokio::test(start_paused = true)]
async fn t39_a_night_has_two_days() {
    for provider in BOTH {
        for (cap, done) in [(150_000, 4), (30_000, 1)] {
            let pc = Pc::new("use39a", provider);
            pc.two.switch.cap(cap);
            pc.lim(20, None);
            let store = pc.store().clone();
            let run = pc.two.rig.begin();
            let mut caller = pc.two.caller(&run);
            let all = ones(13, SMALL);
            assert_eq!(go(&mut caller, &all[..3]).await, Ended::Done);
            pc.asleep_until("23 00:00").await;
            assert_eq!(go(&mut caller, &all).await, Ended::Done);
            assert_eq!(pc.requests(), 3 + done, "{provider:?}, a cap of {cap}");
            let roles = store.usage_totals(provider.into()).expect("totals");
            let calls = |day| roles.for_day(day, DREAM_ROLES[0]).calls;
            assert_eq!([calls("2026-12-22"), calls("2026-12-23")], [3, done as u64]);
        }

        let mut pc = Pc::new("use39b", provider);
        pc.lim(20, None);
        pc.work = ones(10, SMALL);
        pc.until("23 03:00").await;
        assert_eq!((pc.requests(), pc.nights), (4, 1), "the share ends it");

        let pc = Pc::new("use39c", provider);
        pc.lim(20, None);
        let run = pc.two.rig.begin();
        let mut caller = pc.two.caller(&run);
        let all = ones(13, SMALL);
        assert_eq!(go(&mut caller, &all[..2]).await, Ended::Done);
        pc.asleep_until("22 23:59:50").await;
        pc.script(late_gemini(), late_claude());
        assert_eq!(go(&mut caller, &all).await, Ended::Done);
        assert_eq!(pc.requests(), 6, "{provider:?}");
        let totals = pc.store().usage_totals(provider.into()).expect("totals");
        let calls = |day| totals.for_day(day, DREAM_ROLES[0]).calls;
        assert_eq!([calls("2026-12-22"), calls("2026-12-23")], [2, 4]);

        let mut pc = Pc::new("use39e", provider);
        pc.lim(20, None);
        pc.others(16, 16);
        pc.work = ones(10, SMALL);
        pc.until("22 23:55").await;
        assert_eq!((pc.requests(), pc.held()), (2, Some(true)));
        pc.until("23 03:00").await;
        assert_eq!((pc.requests(), pc.nights), (6, 1), "{provider:?}");
    }
}

fn late_gemini() -> [crate::tf::A; 1] {
    let good = crate::tf::A::Ok(4_000, 1_000);
    [crate::tf::A::After(
        std::time::Duration::from_secs(30),
        Box::new(good),
    )]
}

fn late_claude() -> [crate::cl::Reply; 1] {
    [crate::cl::Reply::After(
        30,
        Box::new(crate::both::fine(4_000, 1_000)),
    )]
}
