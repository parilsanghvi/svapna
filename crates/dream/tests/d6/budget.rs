//! T-D6-29 and T-D6-35: one call's reservation, its cost and the shares, first on `Budget` alone.

use svapna_dream::{Asked, Budget, Over, Pause, Phase, Room, Stop};

use crate::lab::{CH1, only, watermark};
use crate::rig::*;
use crate::tf::*;

const FULL: Asked = Asked::Stop(Stop::Over(Over::Budget));

/// A budget of 150,000 with this much used by debates.
fn used(debate: u64) -> Budget {
    Budget::new(150_000, 0, debate)
}

#[test]
fn t29_reservations_at_the_cap() {
    let mut budget = used(139_000);
    assert_eq!(budget.left(Phase::Debate), 11_000);
    assert_eq!(budget.reserve(Phase::Debate, 11_000), Room::Yes, "b");
    assert_eq!((budget.spent(), budget.left(Phase::Debate)), (150_000, 0));
    budget.settle(Phase::Debate, 11_000, 5_000);
    assert_eq!((budget.spent(), budget.ended()), (144_000, false), "b");
    let mut budget = used(139_001);
    assert_eq!(budget.reserve(Phase::Debate, 11_000), Room::Cap, "c");
    assert_eq!(budget, used(139_001), "c: nothing was set aside");
}

#[test]
fn t29_what_a_call_costs() {
    for (row, cost, ended) in [
        ("d", 0, false),
        ("g", 11_000, false),
        ("j", 3_000, false),
        ("l", 5_100, false),
        ("m", 11_001, true),
    ] {
        let mut budget = used(20_000);
        assert_eq!(budget.reserve(Phase::Debate, 11_000), Room::Yes, "{row}");
        budget.settle(Phase::Debate, 11_000, cost);
        assert_eq!(budget.spent(), 20_000 + cost, "{row}");
        assert_eq!(budget.ended(), ended, "{row}");
        let next = if ended { Room::Ended } else { Room::Yes };
        assert_eq!(budget.room(Phase::Debate, 1), next, "{row}");
        assert_eq!(budget.room(Phase::Read, 1), next, "{row}");
        let left = if ended { 0 } else { 130_000 - cost };
        assert_eq!(budget.left(Phase::Debate), left, "{row}");
    }
}

#[test]
fn t29_shares() {
    let of = |read, debate| Budget::new(100_000, read, debate);
    for (row, budget, phase, tokens, room) in [
        ("p", of(40_000, 0), Phase::Read, 26_666, Room::Yes),
        ("q", of(40_000, 0), Phase::Read, 26_667, Room::Share),
        ("s", of(0, 70_000), Phase::Read, 34_000, Room::Cap),
        ("s", of(0, 70_000), Phase::Read, 30_000, Room::Yes),
        ("t", of(0, 70_000), Phase::Debate, 30_000, Room::Yes),
        ("t", of(0, 70_000), Phase::Debate, 30_001, Room::Cap),
        (
            "debates after reading",
            of(66_666, 0),
            Phase::Debate,
            33_334,
            Room::Yes,
        ),
    ] {
        let mut tried = budget;
        assert_eq!(budget.room(phase, tokens), room, "{row}: room");
        assert_eq!(tried.reserve(phase, tokens), room, "{row}: reserve");
        let fits = room == Room::Yes;
        assert_eq!(budget.left(phase) >= tokens, fits, "{row}: left");
        assert_eq!(tried != budget, fits, "{row}: set aside");
    }
    for (cap, share) in [
        (0, 0),
        (1, 0),
        (2, 1),
        (3, 2),
        (4, 2),
        (999, 666),
        (150_000, 100_000),
    ] {
        assert_eq!(Budget::new(cap, 0, 0).left(Phase::Read), share, "{cap}");
        assert_eq!(Budget::new(cap, 0, 0).left(Phase::Debate), cap, "{cap}");
    }
}

#[test]
fn t29_numbers_nobody_expects() {
    let mut budget = Budget::new(5_000_000, 0, 20_000);
    assert_eq!(budget.reserve(Phase::Debate, 11_000), Room::Yes);
    budget.settle(Phase::Debate, 11_000, 9_000_000_000_000);
    assert_eq!((budget.spent(), budget.ended()), (9_000_000_020_000, true));
    let mut budget = Budget::new(u64::MAX, u64::MAX, 5);
    assert_eq!((budget.spent(), budget.left(Phase::Debate)), (u64::MAX, 0));
    assert_eq!(budget.reserve(Phase::Debate, 1), Room::Cap);
    budget.settle(Phase::Debate, 0, u64::MAX);
    assert_eq!((budget.spent(), budget.left(Phase::Read)), (u64::MAX, 0));
}

/// Asks debate call `a` once after 20,000 and checks what it cost and whether anything may follow.
async fn row(name: &str, answer: A, after: u64, ends: bool) -> Asked {
    let mut rig = Rig::new("t29");
    rig.over = ends;
    rig.used(N22, 0, 20_000);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.checks.say({
        let mut asked = 0;
        move |_| {
            asked += 1;
            if asked > 2 { Err(Pause::Task) } else { Ok(()) }
        }
    });
    let asked = rig.with(&mut caller, "a", [answer]).await;
    assert_eq!(rig.tf.requests().len(), 1, "{name}: sent once");
    assert_eq!(rig.tf.requests()[0].reserved, 11_000, "{name}: reserved");
    assert_eq!(rig.spent(N22), after, "{name}: SPENT");
    assert_eq!(20_000 + rig.tf.cost(N22).1, after, "{name}: TRUE");
    rig.checks.clear();
    rig.reopen();
    assert_eq!(rig.spent(N22), after, "{name}: SPENT from disk");
    let fits = caller.fits(Phase::Debate, &DEBATE).expect("fits");
    assert_eq!(fits, !ends, "{name}: another debate");
    if ends {
        let next = ask(&mut caller, &call("v").0).await;
        assert_eq!(
            (next, rig.tf.all().len()),
            (FULL, 2),
            "{name}: nothing follows"
        );
        assert_eq!(caller.over(), Some(Over::Budget), "{name}");
    }
    rig.finish();
    asked
}

const PAUSED: Asked = Asked::Stop(Stop::Paused(Pause::Task));

#[tokio::test(start_paused = true)]
async fn t29_d_to_f_what_the_provider_turned_away_is_free() {
    for (name, answer) in [
        ("d", A::Fails(500, None)),
        ("e", A::Offline),
        ("f", A::Full),
        ("f 429", A::Full429),
        ("a per-minute quota", A::Minute("7s")),
    ] {
        assert_eq!(row(name, answer, 20_000, false).await, PAUSED, "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn t29_g_to_i_without_a_usage_it_costs_everything() {
    assert_eq!(row("g", A::Never, 31_000, false).await, PAUSED);
    assert_eq!(row("h", A::Cut(4_000, 0), 31_000, false).await, PAUSED);
    assert_eq!(
        row("h, with output", A::Cut(3_000, 900), 31_000, false).await,
        PAUSED
    );
    assert!(good(&row("i", A::NoUsage, 31_000, false).await));
}

#[tokio::test(start_paused = true)]
async fn t29_j_to_m_what_was_reported() {
    assert_eq!(row("j", A::Blocked(3_000), 23_000, false).await, Asked::Bad);
    assert!(good(&row("k", A::Limit(3_000, 8_000), 31_000, false).await));
    assert!(good(&row("l", A::Ok(3_100, 2_000), 25_100, false).await));
    assert!(good(&row("m", A::Ok(3_000, 8_001), 31_001, true).await));
    assert_eq!(
        row("m, useless", A::Useless(3_000, 8_001), 31_001, true).await,
        Asked::Bad
    );
    assert_eq!(
        row("m, cut", A::Cut(3_000, 8_001), 31_001, true).await,
        PAUSED
    );
}

#[tokio::test(start_paused = true)]
async fn t29_a_cached_and_thinking_count() {
    let rig = Rig::new("t29a");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["r1"]).await;
    rig.assert_spent("a", N22, 27_000);
    let row = &rig.meter()[0];
    assert_eq!(row["cachedInputTokens"], 6_000, "{row}");
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t29_b_c_to_the_last_token() {
    for (before, sent) in [(139_000, true), (139_001, false)] {
        let rig = Rig::new("t29b");
        rig.used(N22, 0, before);
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        if sent {
            rig.tf.answer([A::Ok(3_000, 2_000)]);
        }
        let asked = ask(&mut caller, &call("a").0).await;
        assert_eq!(good(&asked), sent, "{before}: {asked:?}");
        assert_eq!(rig.tf.requests().len(), usize::from(sent), "{before}");
        let after = if sent { 144_000 } else { 139_001 };
        assert_eq!(rig.spent(N22), after, "{before}");
        assert_eq!(rig.ends(&run).len(), usize::from(!sent), "{before}");
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t29_n_the_estimate_when_the_count_fails() {
    for count in [N::Status(500), N::Status(400), N::Status(429), N::Never] {
        let rig = Rig::new("t29n");
        rig.used(N22, 0, 20_000);
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        rig.tf.count([N::True, count]);
        let mut first = call("a").0;
        rig.tf.answer([A::Offline, A::Ok(7_500, 2_000)]);
        rig.tf.at_request({
            let checks = rig.checks.clone();
            move || checks.pause(Pause::Task)
        });
        assert_eq!(ask(&mut caller, &first).await, PAUSED);
        rig.checks.clear();
        let short = rig.tf.requests()[0].body.len();
        first.text.push_str(&"x".repeat(30_000 - short));
        let asked = ask(&mut caller, &first).await;
        assert!(good(&asked), "{count:?}: {asked:?}");
        let sent = &rig.tf.requests()[1];
        assert_eq!(
            (sent.body.len(), sent.reserved),
            (30_000, 18_000),
            "{count:?}"
        );
        let lines = rig.lines(&run);
        let line = lines
            .iter()
            .find(|(key, _)| key == "spend:2")
            .expect("its line");
        assert_eq!(line.1["reserved"], 18_000, "{count:?}");
        assert_eq!(rig.spent(N22), 29_500, "{count:?}");
        assert_eq!(
            rig.tf.counts(),
            2,
            "{count:?}: the provider counted by itself"
        );
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t29_o_a_count_that_ends_the_model_steps() {
    for (status, over) in [(401, Over::Auth), (403, Over::Auth), (404, Over::Model)] {
        let rig = Rig::new("t29o");
        rig.used(N22, 0, 20_000);
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        rig.tf.count([N::Status(status)]);
        for time in ["first", "again"] {
            let asked = ask(&mut caller, &call("a").0).await;
            assert_eq!(asked, Asked::Stop(Stop::Over(over)), "{status} {time}");
        }
        assert_eq!(
            (rig.tf.all().len(), rig.spent(N22)),
            (1, 20_000),
            "{status}"
        );
        assert_eq!(rig.lines(&run), [], "{status}: no line of spending");
        assert_eq!(rig.meter().len(), 0, "{status}");
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t29_p_to_t_the_shares_in_a_run() {
    for (name, read, debate, q, sent) in [
        ("p", 40_000, 0, Q::read("p", 10_666, 16_000), true),
        ("q", 40_000, 0, Q::read("q", 10_667, 16_000), false),
        ("r", 40_000, 0, Q::read("g", 18_667, 8_000), false),
        ("s", 0, 70_000, call("r1").0, false),
        ("t", 0, 70_000, Q::debate("t", 22_000, 8_000), true),
    ] {
        let mut rig = Rig::new("t29p");
        rig.cap = 100_000;
        rig.used(N22, read, debate);
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        if sent {
            rig.tf.answer([A::Ok(1_000, 1_000)]);
        }
        let asked = ask(&mut caller, &q).await;
        if sent {
            assert!(good(&asked), "{name}: {asked:?}");
        } else {
            assert_eq!(asked, Asked::Stop(Stop::Share), "{name}");
            assert_eq!(rig.ends(&run).len(), 0, "{name}: a share isn't the end");
            assert_eq!(caller.over(), None, "{name}");
        }
        assert_eq!(rig.tf.requests().len(), usize::from(sent), "{name}");
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t29_an_absurd_number_is_counted() {
    let mut rig = Rig::new("t29big");
    (rig.cap, rig.over) = (5_000_000, true);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let asked = rig
        .with(&mut caller, "a", [A::Ok(3_000, 9_000_000_000_000)])
        .await;
    assert!(good(&asked), "{asked:?}");
    rig.assert_spent("absurd", N22, 9_000_000_003_000);
    assert_eq!(ask(&mut caller, &call("v").0).await, FULL);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t35_one_night_several_runs() {
    for (tokens, sent) in [(71_000, true), (71_001, false)] {
        let mut rig = Rig::new("t35");
        let run = rig.begin();
        spend(&run, 1, N21, "read", 12_000, Some(12_000));
        spend(&run, 2, N22, "read", 45_000, Some(40_000));
        run.commit(rig.world.at(), |_| Ok(only(vec![watermark(CH1, 1)])))
            .expect("run A is applied");
        drop(run);
        let run = rig.begin();
        spend(&run, 1, N22, "read", 20_000, Some(20_000));
        spend(&run, 2, N22, "debate", 11_000, None);
        run.drop_run(svapna_dream::EndReason::Cancelled)
            .expect("run B is dropped");
        drop(run);
        for restarted in [false, true] {
            if restarted {
                rig.restart();
            }
            let spent = (rig.spent(N22), rig.spent(N21), rig.spent(N23));
            assert_eq!(spent, (71_000, 12_000, 0), "restarted: {restarted}");
        }
        let run = rig.begin();
        assert!(!run.resumed(), "run C is new");
        let mut caller = rig.caller(&run);
        assert!(caller.fits(Phase::Debate, &[79_000]).expect("fits"));
        assert!(!caller.fits(Phase::Debate, &[79_001]).expect("fits"));
        if sent {
            rig.tf.answer([A::Ok(tokens, 100)]);
        }
        let asked = ask(&mut caller, &Q::debate("c", tokens, 8_000)).await;
        assert_eq!(good(&asked), sent, "{asked:?}");
        assert_eq!(rig.tf.requests().len(), usize::from(sent));
        rig.finish();
    }
}
