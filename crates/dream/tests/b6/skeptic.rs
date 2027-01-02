//! T-USE-40: the skeptic's provider has a limit of its own.

use svapna_dream::note::NotDoneWhy;
use svapna_provider::ProviderId;

use crate::pc::*;

const SIZE: Size = (8_000, 5_000);

/// Two questions of the dream and one of the skeptic, three times.
fn work() -> Vec<Job> {
    let three = |n| {
        [
            Job::One(format!("a{n}"), SIZE),
            Job::Skeptic(format!("s{n}"), SIZE),
            Job::One(format!("v{n}"), SIZE),
        ]
    };
    (0..3).flat_map(three).collect()
}

const fn name(provider: ProviderId) -> &'static str {
    match provider {
        ProviderId::Gemini => "gemini",
        ProviderId::Claude => "claude",
    }
}

fn skeptics(pc: &Pc, provider: ProviderId) -> u64 {
    let totals = pc.store().usage_totals(provider.into()).expect("totals");
    totals.for_day("2026-12-22", "dreamSkeptic").calls
}

/// Rows a to c: the skeptic's questions move to the dream model.
#[tokio::test(start_paused = true)]
async fn t40_the_skeptic_moves() {
    type Set = fn(&mut Pc, ProviderId);
    let rows: [(&str, Set, usize); 5] = [
        ("a", |pc, at| pc.limit(at, [Some(4), None]), 0),
        ("b", |pc, at| pc.limit(at, [Some(10), None]), 2),
        (
            "nine tenths",
            |pc, at| {
                pc.limit(at, [Some(50), None]);
                others(pc.store(), at, 45, 1);
            },
            0,
        ),
        (
            "damaged",
            |pc, at| pc.start_with(&format!("[daily_limits]\n{}_calls = 0\n", name(at))),
            0,
        ),
        (
            "no meter",
            |pc, at| {
                pc.limit(at, [Some(500), None]);
                pc.break_meter(at);
            },
            0,
        ),
    ];
    for dream in BOTH {
        for (row, set, there) in rows {
            let mut pc = Pc::new("use40", dream);
            pc.skeptic_at(other(dream));
            set(&mut pc, other(dream));
            pc.lim(500, None);
            pc.work = work();
            pc.work_on().await;
            let what = format!("{dream:?} {row}");
            assert_eq!(pc.sent(other(dream)).0, there, "{what}");
            assert_eq!(pc.requests(), 9 - there, "{what}");
            assert_eq!(skeptics(&pc, dream), 3 - there as u64, "{what}");
            assert_eq!((pc.nights, pc.replaced), (1, true), "{what}");
            assert_eq!(pc.not_done, [], "{what}");
            pc.assert_asked_once();
        }
    }
}

/// Rows d and e: without room at the dream's own provider nothing is asked anywhere.
#[tokio::test(start_paused = true)]
async fn t40_the_dreams_own_provider() {
    for dream in BOTH {
        let mut pc = Pc::new("use40d", dream);
        pc.skeptic_at(other(dream));
        pc.lim(10, None);
        pc.others(9, 1);
        pc.work = work();
        pc.until("22 23:55").await;
        assert_eq!(pc.sent(dream), (0, 0));
        assert_eq!(pc.sent(other(dream)), (0, 0));
        assert_eq!(pc.held(), Some(false));

        pc.start_with(&format!(
            "[daily_limits]\n{}_tokens = \"no\"\n",
            name(dream)
        ));
        pc.work_on().await;
        assert_eq!(pc.sent(dream), (0, 0));
        assert_eq!(pc.sent(other(dream)), (0, 0));
        assert_eq!((pc.held(), pc.nights), (None, 1));
        let why = NotDoneWhy::LimitUnreadable { provider: dream };
        assert_eq!(pc.not_done, [why]);
    }
}
