//! T-D6-30 to 32 and 60: whole nights by hand, a restart, a count that was off, and a budget that has ended.

use std::time::Duration;

use svapna_dream::{Asked, Over, Pause, Phase, Spent, Status, Stop};

use crate::lab::day;
use crate::rig::*;
use crate::tf::*;

const FULL: Asked = Asked::Stop(Stop::Over(Over::Budget));
const SHARE: Asked = Asked::Stop(Stop::Share);

const HOUR: Duration = Duration::from_hours(1);

/// D5's part: a debate begins only when all three calls fit, and else the night's model steps end.
async fn debates(rig: &Rig, caller: &mut svapna_dream::Caller<'_>, most: usize) -> usize {
    for n in 1..=most {
        if !caller.fits(Phase::Debate, &DEBATE).expect("fits") {
            caller.end_night().expect("the end");
            return n - 1;
        }
        let keys = ["a", "s", "v"].map(|name| format!("{name}{n}"));
        rig.go(caller, &keys.each_ref().map(String::as_str)).await;
    }
    most
}

#[tokio::test(start_paused = true)]
async fn t30_a_full_night_by_hand() {
    let rig = Rig::new("t30");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let mut after = Vec::new();
    for key in ["r1", "r2", "r3"] {
        rig.go(&mut caller, &[key]).await;
        after.push(rig.spent(N22));
    }
    assert_eq!(
        ask(&mut caller, &call("r4").0).await,
        SHARE,
        "over the share"
    );
    assert_eq!(rig.ends(&run).len(), 0, "reading's share isn't the end");
    rig.go(&mut caller, &["g1"]).await;
    after.push(rig.spent(N22));
    assert_eq!(after, [27_000, 57_000, 81_000, 86_000]);
    assert_eq!(debates(&rig, &mut caller, 3).await, 2);
    rig.assert_spent("the night", N22, 138_000);
    assert_eq!(rig.ends(&run), [N22]);
    caller.end_night().expect("again");
    assert_eq!(rig.ends(&run), [N22], "one line only");
    let reserved: Vec<u64> = rig.tf.requests().iter().map(|seen| seen.reserved).collect();
    let want = [
        34_000, 36_000, 35_000, 12_000, 11_000, 12_500, 14_000, 11_000, 12_500, 14_000,
    ];
    assert_eq!(reserved, want);
    let rows = rig.meter();
    let sum = |name: &str| {
        rows.iter()
            .map(|row| row[name].as_u64().expect("tokens"))
            .sum::<u64>()
    };
    assert_eq!(
        (rows.len(), sum("inputTokens") + sum("outputTokens")),
        (10, 138_000)
    );
    assert!(rows.iter().all(|row| row["owner"] == run.id().as_str()));
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t31_a_restart_gives_no_money_back() {
    let mut rig = Rig::new("t31");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["r1"]).await;
    rig.tf.answer([A::Never]);
    let r2 = call("r2").0;
    let cut = tokio::time::timeout(Duration::from_secs(60), ask(&mut caller, &r2)).await;
    assert!(cut.is_err(), "r2 is in flight");
    drop(run);
    rig.restart();
    rig.assert_spent("the cut call counts in full", N22, 63_000);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    assert!(good(&ask(&mut caller, &call("r1").0).await), "r1 is stored");
    rig.go(&mut caller, &["r2"]).await;
    assert_eq!(rig.spent(N22), 93_000);
    for key in ["r3", "g1"] {
        assert_eq!(ask(&mut caller, &call(key).0).await, SHARE, "{key}");
    }
    assert_eq!(debates(&rig, &mut caller, 2).await, 1);
    rig.assert_spent("the night", N22, 119_000);
    let keys: Vec<String> = rig.tf.requests().into_iter().map(|seen| seen.key).collect();
    assert_eq!(keys, ["r1", "r2", "r2", "a1", "s1", "v1"]);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t32_a_count_that_was_off() {
    for (before, input, output, after) in [
        (138_000, 3_000, 10_500, 151_500),
        (20_000, 3_000, 8_001, 31_001),
    ] {
        let mut rig = Rig::new("t32");
        rig.over = true;
        rig.used(N22, 0, before);
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        let asked = rig.with(&mut caller, "a1", [A::Ok(input, output)]).await;
        assert!(good(&asked), "it is paid for and stored: {asked:?}");
        assert_eq!(rig.spent(N22), after);
        assert_eq!(rig.ends(&run), [N22], "{after}");
        let sent = rig.tf.all().len();
        assert_eq!(
            ask(&mut caller, &call("v1").0).await,
            FULL,
            "{after}: this run"
        );
        drop(run);
        rig.restart();
        let run = rig.begin();
        assert_eq!(
            ask(&mut rig.caller(&run), &call("v1").0).await,
            FULL,
            "{after}: restarted"
        );
        run.drop_run(svapna_dream::EndReason::Cancelled)
            .expect("drop");
        drop(run);
        let run = rig.begin();
        assert_eq!(
            ask(&mut rig.caller(&run), &call("v1").0).await,
            FULL,
            "{after}: another run"
        );
        assert_eq!(rig.tf.all().len(), sent, "{after}: nothing more is sent");
        tokio::time::advance(24 * HOUR).await;
        let mut caller = rig.caller(&run);
        rig.go(&mut caller, &["r1"]).await;
        rig.assert_spent("Wed 22:05", N23, 27_000);
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t32_the_line_alone_ends_the_night_too() {
    let mut rig = Rig::new("t32line");
    let run = rig.begin();
    spend(&run, 1, N22, "debate", 11_000, Some(11_001));
    drop(run);
    rig.restart();
    let run = rig.begin();
    assert_eq!(
        rig.ends(&run).len(),
        0,
        "the daemon ended before it wrote `spend:end`"
    );
    assert_eq!(ask(&mut rig.caller(&run), &call("a1").0).await, FULL);
    assert_eq!(rig.tf.all().len(), 0);
}

/// After a restart: whether N22 has anything left for another run, and whether N23 has.
async fn after_restart(row: &str, rig: &mut Rig, left: bool) {
    rig.restart();
    let sent = rig.tf.all().len();
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    if left {
        rig.go(&mut caller, &["a9"]).await;
    } else {
        assert_eq!(ask(&mut caller, &call("a9").0).await, FULL, "{row}");
        assert_eq!(rig.tf.all().len(), sent, "{row}: not even a count");
    }
    tokio::time::advance(24 * HOUR).await;
    if rig.cap > 0 {
        rig.go(&mut caller, &["a8"]).await;
        rig.assert_spent(row, N23, 7_000);
    } else {
        assert_eq!(ask(&mut caller, &call("a8").0).await, FULL, "{row}: N23");
        assert_eq!(rig.tf.all().len(), sent, "{row}: N23");
    }
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t60_a_c_only_a_budget_that_ended_is_over() {
    for (row, most, left) in [("a", 3, false), ("c", 1, true)] {
        let mut rig = Rig::new("t60");
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        let keys: &[&str] = if left {
            &["r1", "g1"]
        } else {
            &["r1", "r2", "r3", "g1"]
        };
        rig.go(&mut caller, keys).await;
        debates(&rig, &mut caller, most).await;
        assert_eq!(rig.ends(&run).len(), usize::from(!left), "{row}");
        run.drop_run(svapna_dream::EndReason::Cancelled)
            .expect("the run is over");
        drop(run);
        after_restart(row, &mut rig, left).await;
    }
}

#[tokio::test(start_paused = true)]
async fn t60_d_a_wrong_key_isnt_the_nights_end() {
    let mut rig = Rig::new("t60d");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let asked = rig.with(&mut caller, "r1", [BAD_KEY]).await;
    assert_eq!(asked, Asked::Stop(Stop::Over(Over::Auth)));
    assert_eq!(rig.ends(&run).len(), 0);
    drop(run);
    after_restart("d", &mut rig, true).await;
}

#[tokio::test(start_paused = true)]
async fn t60_e_f_nothing_left() {
    let mut rig = Rig::new("t60e");
    rig.used(N22, 0, 139_000);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let asked = rig.with(&mut caller, "a1", [A::Limit(3_000, 8_000)]).await;
    assert!(good(&asked), "{asked:?}");
    assert_eq!(rig.spent(N22), 150_000);
    drop(run);
    after_restart("e", &mut rig, false).await;
    let mut rig = Rig::new("t60f");
    rig.cap = 0;
    after_restart("f", &mut rig, false).await;
}

#[tokio::test(start_paused = true)]
async fn t60_g_a_run_over_two_nights() {
    let mut rig = Rig::new("t60g");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["r1", "r2", "r3", "g1"]).await;
    assert_eq!(debates(&rig, &mut caller, 3).await, 2);
    drop(run);
    tokio::time::advance(24 * HOUR + Duration::from_mins(35)).await;
    rig.restart();
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let before = rig.tf.all().len();
    for key in ["r1", "r2", "r3", "g1", "a1", "s1", "v1", "a2", "s2", "v2"] {
        assert!(
            good(&ask(&mut caller, &call(key).0).await),
            "{key} is stored"
        );
    }
    assert_eq!(
        rig.tf.all().len(),
        before,
        "a stored answer costs no count and no request"
    );
    rig.go(&mut caller, &["r4", "a3", "s3", "v3"]).await;
    rig.assert_spent("Wed 22:40", N23, 33_000);
    rig.assert_spent("Tue", N22, 138_000);
    caller.end_night().expect("the end");
    assert_eq!(rig.ends(&run), [N22, N23]);
    drop(run);
    rig.restart();
    let run = rig.begin();
    assert_eq!(ask(&mut rig.caller(&run), &call("a4").0).await, FULL);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t60_h_a_night_dreams_were_started_fresh_in() {
    let mut rig = Rig::new("t60h");
    rig.used(N22, 30_000, 0);
    tokio::time::advance(Duration::from_mins(55)).await;
    let ledger = rig.home.d().join("ledger.jsonl");
    std::fs::write(ledger, "not a line\nnot a line\n").expect("damage");
    rig.restart();
    let Status::Unavailable { reason } = rig.state.status() else {
        panic!("{:?}", rig.state.status());
    };
    rig.state.start_fresh(&reason).expect("a fresh start");
    assert_eq!(rig.state.spent(&day(N22)).expect("spent"), Spent::Full);
    rig.restart();
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    assert_eq!(ask(&mut caller, &call("a1").0).await, FULL);
    assert!(!caller.fits(Phase::Debate, &[1]).expect("fits"));
    assert_eq!(rig.tf.all().len(), 0, "N22's own run makes no model call");
    tokio::time::advance(23 * HOUR).await;
    rig.go(&mut caller, &["a1"]).await;
    rig.assert_spent("Wed 22:00", N23, 7_000);
}

#[tokio::test(start_paused = true)]
async fn t60_a_new_night_in_the_middle_of_a_run() {
    let rig = Rig::at("midnight", "2026-12-23T16:28:00.000Z", 0.0);
    rig.used(N22, 0, 140_000);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    assert_eq!(ask(&mut caller, &call("a1").0).await, FULL, "Wed 21:58");
    assert_eq!(rig.ends(&run), [N22]);
    tokio::time::advance(Duration::from_mins(2)).await;
    rig.go(&mut caller, &["r1"]).await;
    assert_eq!(
        (rig.spent(N22), rig.spent(N23)),
        (140_000, 27_000),
        "Wed 22:00:00"
    );
    assert_eq!(caller.over(), None);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t60_a_call_counts_for_the_night_it_is_sent_in() {
    let rig = Rig::at("late", "2026-12-23T16:29:30.000Z", 0.0);
    rig.used(N22, 0, 120_000);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let late = A::After(Duration::from_mins(2), Box::new(A::Ok(3_000, 4_000)));
    assert!(good(&rig.with(&mut caller, "a1", [late]).await));
    assert_eq!(
        (rig.spent(N22), rig.spent(N23)),
        (127_000, 0),
        "sent at 21:59:30"
    );
    rig.go(&mut caller, &["v1"]).await;
    assert_eq!((rig.spent(N22), rig.spent(N23)), (127_000, 11_000));
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t60_a_count_that_ends_after_22_00_is_paid_from_the_new_night() {
    let rig = Rig::at("count", "2026-12-23T16:29:30.000Z", 0.0);
    rig.used(N22, 0, 140_000);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.tf.count([N::Late(60)]);
    let asked = rig.with(&mut caller, "a1", [A::Ok(3_000, 4_000)]).await;
    assert!(
        good(&asked),
        "11,000 don't fit in N22, and do in N23: {asked:?}"
    );
    assert_eq!((rig.spent(N22), rig.spent(N23)), (140_000, 7_000));
    assert_eq!(rig.ends(&run).len(), 0);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t34_a_cap_of_0_sends_nothing() {
    let mut rig = Rig::new("cap0");
    rig.cap = 0;
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    for key in ["r1", "a1", "s1"] {
        let asked = ask(&mut caller, &call(key).0).await;
        assert!(matches!(asked, Asked::Stop(_)), "{key}: {asked:?}");
    }
    assert!(!caller.fits(Phase::Debate, &[0, 1]).expect("fits"));
    assert_eq!(rig.tf.all().len(), 0, "not even a count");
    assert_eq!(rig.lines(&run), [], "no line of spending, and no end");
    assert_eq!(rig.meter().len(), 0);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t31_a_stored_answer_needs_nothing() {
    let mut rig = Rig::new("stored");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["r1", "a1"]).await;
    let kept = ask(&mut caller, &call("r1").0).await;
    drop(run);
    rig.restart();
    rig.cap = 0;
    rig.checks.pause(Pause::Off);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.order.take();
    let (sent, lines) = (rig.tf.all().len(), rig.lines(&run));
    assert_eq!(ask(&mut caller, &call("r1").0).await, kept);
    assert!(good(&ask(&mut caller, &call("a1").0).await));
    assert_eq!(
        rig.order.take(),
        [] as [&str; 0],
        "no check, count, request or line"
    );
    assert_eq!((rig.tf.all().len(), rig.lines(&run)), (sent, lines));
    rig.cap = 150_000;
    rig.finish();
}
