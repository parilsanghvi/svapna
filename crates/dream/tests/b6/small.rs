//! T-USE-43: limits too small for a dream.

use svapna_dream::NowAnswer;
use svapna_dream::note::NotDoneWhy;

use crate::pc::*;

type Sizes = Option<(u64, u64)>;

/// T-USE-43, the first three rows, each on three nights.
#[tokio::test(start_paused = true)]
async fn t43_too_small_for_any_dream() {
    let rows: [([Option<u64>; 2], usize, Sizes); 3] = [
        ([Some(4), None], 0, None),
        ([None, Some(100_000)], 1, Some((34_000, 20_000))),
        ([None, Some(169_999)], 1, Some((34_000, 33_999))),
    ];
    for provider in BOTH {
        for (limit, counts, size) in rows {
            let mut pc = Pc::new("use43", provider);
            pc.limit(provider, limit);
            pc.work = ones(3, BIG);
            for night in 1..=3 {
                let what = format!("{provider:?}, {limit:?}, night {night}");
                let day = 21 + night;
                pc.until(&format!("{day} 22:05")).await;
                assert_eq!(pc.sent(provider), (0, night * counts), "{what}");
                assert_eq!((pc.nights, pc.held()), (night, None), "{what}");
                pc.until(&format!("{day} 23:00")).await;
                let want = NowAnswer::LimitTooSmall(provider, size);
                assert_eq!(pc.press().await, want, "{what}");
                assert_eq!(pc.sent(provider), (0, night * counts), "{what}");
            }
            let why = NotDoneWhy::LimitTooSmall { provider, size };
            assert_eq!(pc.not_done, [why; 3]);
            if limit[0].is_some() {
                let places: Vec<_> = (0..4)
                    .map(|_| pc.store().take_place(provider.into()).expect("room"))
                    .collect();
                assert!(pc.store().take_place(provider.into()).is_err());
                drop(places);
            }
            pc.lim(500, None);
            pc.until("25 22:05").await;
            assert_eq!(pc.requests(), 3, "{provider:?}: as usual again");
        }
    }
}

/// T-USE-43, the fourth row: what would fit on an empty day waits for one.
#[tokio::test(start_paused = true)]
async fn t43_it_would_fit_on_an_empty_day() {
    for provider in BOTH {
        let mut pc = Pc::new("use43w", provider);
        pc.lim(None, 170_000);
        pc.dreamt(1, 1);
        pc.work = ones(3, BIG);
        pc.until("22 23:00").await;
        assert_eq!((pc.sent(provider), pc.held()), ((0, 1), Some(true)));
        assert_eq!(pc.press().await, NowAnswer::DailyLimit(provider));
        assert_eq!(pc.sent(provider), (0, 1));
        pc.until("23 00:30").await;
        let sent = pc.sent(provider);
        assert_eq!((sent.0, pc.nights), (1, 1));
        assert_eq!(pc.press().await, NowAnswer::DailyLimit(provider));
        assert_eq!(pc.sent(provider), sent);
        assert_eq!(pc.not_done, [NotDoneWhy::DailyShare { provider }]);
    }
}

/// A night that sent one request and then wanted one that fits on no day.
async fn sent_one(provider: svapna_provider::ProviderId) -> Pc {
    let mut pc = Pc::new("use43s", provider);
    pc.lim(None, 170_000);
    pc.work = vec![
        Job::One("small".to_owned(), (10_000, 8_000)),
        Job::One("large".to_owned(), (40_000, 30_000)),
    ];
    pc.until("22 22:30").await;
    assert_eq!((pc.requests(), pc.nights, pc.held()), (1, 1, None));
    assert_eq!(pc.not_done, [NotDoneWhy::DailyShare { provider }]);
    let sent = pc.sent(provider);
    for _ in 0..10 {
        assert_eq!(pc.press().await, NowAnswer::DailyLimit(provider));
    }
    assert_eq!(pc.sent(provider), sent);
    pc.forget();
    pc
}

/// T-USE-43: a run that has sent something, and the presses after it.
#[tokio::test(start_paused = true)]
async fn t43_a_run_that_has_sent_something() {
    for provider in BOTH {
        let mut pc = sent_one(provider).await;
        pc.lim(None, 1_000_000);
        assert_eq!(pc.press().await, NowAnswer::Started);
        assert_eq!(pc.requests(), 1, "{provider:?}");

        for (what, share) in [("lower", 36_000), ("midnight", 34_000), ("start", 34_000)] {
            let mut pc = sent_one(provider).await;
            match what {
                "lower" => pc.lim(None, 180_000),
                "midnight" => pc.until("23 00:00").await,
                _ => pc.restart(),
            }
            assert_eq!(pc.press().await, NowAnswer::Started, "{provider:?} {what}");
            assert_eq!(pc.sent(provider), (0, 1), "{provider:?} {what}");
            let want = NowAnswer::LimitTooSmall(provider, Some((40_000, share)));
            assert_eq!(pc.press().await, want, "{what}");
            assert_eq!(pc.sent(provider), (0, 1), "{provider:?} {what}");
        }
    }
}
