//! T-USE-42: what `/dream now` answers.

use svapna_dream::{MemoryIs, NowAnswer, answer_now};
use svapna_provider::ProviderId;

use crate::facts::at;
use crate::pc::*;

/// T-USE-42, the rows that one look answers.
#[tokio::test(start_paused = true)]
async fn t42_one_look() {
    type Row = (&'static str, [Option<u64>; 2], [(u64, u64); 2]);
    const CALLS: [Option<u64>; 2] = [Some(500), None];
    const TOKENS: [Option<u64>; 2] = [None, Some(2_000_000)];
    let room: [Row; 1] = [("449", CALLS, [(449, 1), (0, 0)])];
    let none: [Row; 4] = [
        ("450", CALLS, [(450, 1), (0, 0)]),
        ("451", CALLS, [(451, 1), (0, 0)]),
        ("tokens", TOKENS, [(1, 1_800_000), (0, 0)]),
        ("the share", [Some(12), None], [(2, 1), (2, 1)]),
    ];
    let small: [Row; 2] = [
        ("too small", [Some(4), None], [(0, 0), (0, 0)]),
        ("too small and used up", [Some(4), None], [(4, 1), (0, 0)]),
    ];
    for provider in BOTH {
        let mut pc = Pc::new("use42", provider);
        let all = [
            (&room[..], NowAnswer::Started),
            (&none[..], NowAnswer::DailyLimit(provider)),
            (&small[..], NowAnswer::LimitTooSmall(provider, None)),
        ];
        for (rows, want) in all {
            for (row, limit, [others, dreamt]) in rows {
                pc.limit(provider, *limit);
                if others.0 > 0 {
                    pc.others(others.0, others.1);
                }
                if dreamt.0 > 0 {
                    pc.dreamt(dreamt.0, dreamt.1);
                }
                assert_eq!(pc.answer(), want, "{provider:?} {row}");
                assert_eq!(pc.sent(provider), (0, 0));
                pc.tomorrow().await;
            }
        }
        pc.skeptic_at(other(provider));
        pc.limit(other(provider), [Some(1), None]);
        assert_eq!(pc.answer(), NowAnswer::Started, "only the skeptic's");
    }
}

/// T-USE-42: room for one token only, so that the first count says no.
#[tokio::test(start_paused = true)]
async fn t42_the_first_count_says_no() {
    for provider in BOTH {
        let mut pc = Pc::new("use42t", provider);
        pc.typed = at("31 00:00");
        pc.lim(None, 2_000_000);
        pc.others(1, 1_799_999);
        pc.work = ones(2, BIG);
        assert_eq!(pc.press().await, NowAnswer::Started);
        assert_eq!((pc.sent(provider), pc.held()), ((0, 1), Some(true)));
        assert_eq!(pc.press().await, NowAnswer::DailyLimit(provider));
        assert_eq!(pc.sent(provider), (0, 1));
    }
}

/// With someone at the keyboard, at 21:00, and a limit whose fifth is too small once a request was measured.
async fn at_nine(provider: ProviderId, used: u64) -> Pc {
    let mut pc = Pc::new("use42s", provider);
    pc.typed = at("31 00:00");
    pc.asleep_until("23 21:00").await;
    pc.lim(None, 100_000);
    if used > 0 {
        pc.others(1, used);
    }
    pc.work = ones(2, BIG);
    pc
}

/// T-USE-42: what is remembered, until when.
#[tokio::test(start_paused = true)]
async fn t42_what_is_remembered() {
    type Then = fn(&mut Pc);
    for provider in BOTH {
        let small = NowAnswer::LimitTooSmall(provider, Some((34_000, 20_000)));
        let mut pc = at_nine(provider, 0).await;
        assert_eq!(pc.press().await, NowAnswer::Started);
        assert_eq!((pc.sent(provider), pc.nights), ((0, 1), 1));
        for time in ["23 21:30", "23 22:30"] {
            pc.until(time).await;
            assert_eq!(pc.press().await, small, "{time}");
        }
        assert_eq!(pc.sent(provider), (0, 1));
        pc.asleep_until("24 00:00:01").await;
        assert_eq!(pc.press().await, NowAnswer::Started);
        assert_eq!((pc.sent(provider), pc.nights), ((0, 2), 2));

        let rows: [(&str, Then, NowAnswer, (usize, usize)); 4] = [
            ("a new start", Pc::restart, NowAnswer::Started, (0, 2)),
            (
                "the other provider's limit",
                |pc| pc.limit(other(pc.dream), [Some(7), None]),
                small,
                (0, 1),
            ),
            ("chats", |pc| pc.others(1, 95_000), small, (0, 1)),
            (
                "a larger limit",
                |pc| pc.lim(None, 2_000_000),
                NowAnswer::Started,
                (2, 3),
            ),
        ];
        for (row, then, want, sent) in rows {
            let mut pc = at_nine(provider, 0).await;
            assert_eq!(pc.press().await, NowAnswer::Started);
            pc.until("23 21:30").await;
            then(&mut pc);
            assert_eq!(pc.press().await, want, "{provider:?} {row}");
            assert_eq!(pc.sent(provider), sent, "{provider:?} {row}");
        }
        let mut pc = at_nine(provider, 95_000).await;
        assert_eq!(pc.press().await, NowAnswer::DailyLimit(provider));
        assert_eq!(pc.sent(provider), (0, 0), "no request was measured");
    }
}

/// T-USE-42: which answer comes first.
#[tokio::test(start_paused = true)]
async fn t42_the_order_of_the_answers() {
    for provider in BOTH {
        let mut pc = Pc::new("use42o", provider);
        pc.lim(500, None);
        let has_room = pc.look();
        assert_eq!(answer_now(&has_room, false, true, true), NowAnswer::CapUsed);
        pc.others(451, 1);
        let full = pc.look();
        let limit = NowAnswer::DailyLimit(provider);
        assert_eq!(answer_now(&full, false, false, true), limit);
        assert_eq!(answer_now(&full, false, true, true), limit);
        assert_eq!(answer_now(&full, false, false, false), limit);
        let running = NowAnswer::AlreadyRunning;
        assert_eq!(answer_now(&full, true, false, true), running);
        let mut off = full.clone();
        off.on = Some(false);
        assert_eq!(answer_now(&off, false, false, true), NowAnswer::Off);
        let mut held = full.clone();
        held.memory = MemoryIs::Held;
        let on_hold = NowAnswer::MemoryHeld;
        assert_eq!(answer_now(&held, false, false, true), on_hold);

        pc.asleep_until("22 23:59:59").await;
        assert_eq!(pc.answer(), limit);
        pc.asleep_until("23 00:00").await;
        assert_eq!(pc.answer(), NowAnswer::Started);

        let unreadable = NowAnswer::LimitUnreadable(provider);
        for (text, is_first) in [
            ("daily_limits = 5\n".to_owned(), false),
            (
                format!("[daily_limits]\n{}_calls = 0\n", provider.as_str()),
                false,
            ),
            ("[dreams\n".to_owned(), true),
        ] {
            pc.start_with(&text);
            assert_eq!(pc.answer(), unreadable, "{text}");
            let mut facts = pc.look();
            (facts.on, facts.memory) = (None, MemoryIs::Held);
            let first = answer_now(&facts, false, false, true);
            let not_answered = NowAnswer::NotAnswered;
            let want = if is_first { unreadable } else { not_answered };
            assert_eq!(first, want, "{text}");
        }
        pc.start_with("");
        pc.lim(500, None);
        pc.break_meter(provider);
        assert_eq!(pc.answer(), unreadable);
    }
}
