//! T-D6-33: the lines of spending, their order on disk, and what follows when one can't be written.

use serde_json::json;
use svapna_dream::{Asked, Caller, Fault, Over, Stop};

use crate::lab::full;
use crate::rig::*;

const FULL: Asked = Asked::Stop(Stop::Over(Over::Budget));

/// How the log names the file the lines of spending are in.
const LINES: &str = "append runs/R/debates.jsonl";

const SHORT: [&str; 5] = ["r1", "g1", "a1", "s1", "v1"];

/// Every line of spending as `key cost-or-reservation`.
fn sums(rig: &Rig, run: &svapna_dream::Run) -> Vec<String> {
    let lines = rig.lines(run).into_iter();
    lines
        .map(|(key, line)| {
            let sum = if line["cost"].is_null() {
                &line["reserved"]
            } else {
                &line["cost"]
            };
            format!("{key} {sum}")
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn t33_the_order_of_a_request() {
    let rig = Rig::new("t33");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.order.take();
    rig.go(&mut caller, &["r1", "s1"]).await;
    let around = |model: &str, answer: &str| {
        [
            format!("check {model}"),
            "count".to_owned(),
            format!("check {model}"),
            "appended runs/R/debates.jsonl".to_owned(),
            format!("check {model}"),
            "request flex".to_owned(),
            format!("appended runs/R/{answer}.jsonl"),
            "appended runs/R/debates.jsonl".to_owned(),
        ]
    };
    let want = [around(DREAM, "observations"), around(SKEPTIC, "debates")].concat();
    assert_eq!(rig.order.take(), want);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t33_what_the_lines_hold() {
    let mut rig = Rig::new("t33lines");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &SHORT[..2]).await;
    drop(run);
    rig.restart();
    let run = rig.begin();
    assert!(run.resumed());
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &SHORT[2..]).await;
    let want = [
        "spend:1 34000",
        "spend:1:done 27000",
        "spend:2 12000",
        "spend:2:done 5000",
        "spend:3 11000",
        "spend:3:done 7000",
        "spend:4 12500",
        "spend:4:done 8000",
        "spend:5 14000",
        "spend:5:done 11000",
    ];
    assert_eq!(sums(&rig, &run), want);
    for (key, line) in rig.lines(&run) {
        assert_eq!(
            line["chats"],
            json!([]),
            "{key}: a deleted chat must leave it"
        );
        if !key.ends_with(":done") {
            let reading = ["spend:1", "spend:2"].contains(&key.as_str());
            let phase = if reading { "read" } else { "debate" };
            assert_eq!(
                (&line["night"], &line["phase"]),
                (&json!(N22), &json!(phase)),
                "{key}"
            );
        }
    }
    rig.assert_spent("SHORT", N22, 58_000);
    rig.finish();
}

/// Two calls, then a third that meets this fault at its line, or else at its `done`.
async fn third(rig: &Rig, caller: &mut Caller<'_>, at_done: bool, fault: fn() -> Fault) -> Asked {
    rig.go(caller, &["r1", "g1"]).await;
    let seam = rig.world.seam.clone();
    if at_done {
        rig.tf.answer([call("r3").1]);
        rig.tf.at_request(move || seam.fault(LINES, fault));
    } else {
        seam.fault(LINES, fault);
    }
    let asked = ask(caller, &call("r3").0).await;
    rig.world.seam.calm();
    asked
}

fn refused() -> Fault {
    Fault::Refuse(full())
}

fn not_flushed() -> Fault {
    Fault::Report(full())
}

fn half() -> Fault {
    Fault::Keep(20)
}

/// Fails unless nothing more is sent tonight by this run or another, as long as the daemon runs, and the next night is as any other.
async fn over_tonight(rig: &mut Rig, run: svapna_dream::Run) {
    let sent = rig.tf.all().len();
    assert_eq!(
        ask(&mut rig.caller(&run), &call("a1").0).await,
        FULL,
        "a new one"
    );
    run.drop_run(svapna_dream::EndReason::Cancelled)
        .expect("drop");
    drop(run);
    let run = rig.begin();
    assert_eq!(
        ask(&mut rig.caller(&run), &call("a1").0).await,
        FULL,
        "another run"
    );
    assert_eq!(rig.tf.all().len(), sent, "nothing was sent, counts too");
    tokio::time::advance(std::time::Duration::from_hours(24)).await;
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["a1"]).await;
    rig.assert_spent("the next night", N23, 7_000);
}

#[tokio::test(start_paused = true)]
async fn t33_a_b_without_its_line_nothing_is_sent() {
    for (name, fault, spent) in [
        ("a", refused as fn() -> Fault, 32_000),
        ("b", not_flushed, 67_000),
        ("half a line", half, 32_000),
    ] {
        let mut rig = Rig::new("t33a");
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        let asked = third(&rig, &mut caller, false, fault).await;
        assert_eq!(asked, FULL, "{name}");
        assert_eq!(rig.tf.requests().len(), 2, "{name}: request 3 wasn't sent");
        assert_eq!(rig.tf.cost(N22).1, 32_000, "{name}: TRUE");
        assert_eq!(rig.spent(N22), spent, "{name}: SPENT");
        assert_eq!(
            ask(&mut caller, &call("a1").0).await,
            FULL,
            "{name}: the same caller"
        );
        over_tonight(&mut rig, run).await;
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t33_c_without_its_done_it_counts_in_full() {
    for (name, fault) in [("c", refused as fn() -> Fault), ("half a line", half)] {
        let mut rig = Rig::new("t33c");
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        let asked = third(&rig, &mut caller, true, fault).await;
        assert!(good(&asked), "{name}: the answer is stored: {asked:?}");
        assert_eq!(rig.spent(N22), 67_000, "{name}: 32,000 and all of 35,000");
        assert_eq!(
            ask(&mut caller, &call("a1").0).await,
            FULL,
            "{name}: the same caller"
        );
        over_tonight(&mut rig, run).await;
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t33_d_a_daemon_that_ends_with_half_a_line() {
    let mut rig = Rig::new("t33d");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let _ = third(&rig, &mut caller, false, half).await;
    drop(run);
    rig.restart();
    assert_eq!(rig.spent(N22), 32_000, "its request never left");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.go(&mut caller, &["r3"]).await;
    rig.assert_spent("call 3 is made now", N22, 56_000);
    assert_eq!(rig.tf.requests().len(), 3);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t33_e_a_daemon_that_ends_with_half_a_done() {
    let mut rig = Rig::new("t33e");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let _ = third(&rig, &mut caller, true, half).await;
    drop(run);
    rig.restart();
    assert_eq!(rig.spent(N22), 67_000);
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let asked = ask(&mut caller, &call("r3").0).await;
    assert!(good(&asked), "its answer was stored: {asked:?}");
    assert_eq!(rig.tf.requests().len(), 3, "and isn't paid for again");
    rig.go(&mut caller, &["a1"]).await;
    assert_eq!(rig.spent(N22), 74_000);
    let keys: Vec<String> = rig.lines(&run).into_iter().map(|(key, _)| key).collect();
    assert_eq!(
        keys[4..],
        ["spend:3", "spend:4", "spend:4:done"],
        "{keys:?}"
    );
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t33_an_answer_that_cant_be_stored_counts_in_full() {
    let mut rig = Rig::new("t33store");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let seam = rig.world.seam.clone();
    rig.tf.answer([call("r1").1]);
    rig.tf
        .at_request(move || seam.refuse("append runs/R/observations.jsonl"));
    let messages = [];
    let q = call("r1").0;
    let one = svapna_dream::Ask {
        role: q.role,
        phase: q.phase,
        trace: q.trace(),
        key: &q.key,
        chats: &[],
        system: &q.text,
        messages: &messages,
        thinking: None,
        output_limit: q.limit,
        schema: None,
    };
    let asked = caller.ask(&one, &|_| Some(serde_json::Map::new())).await;
    assert!(
        matches!(asked, Err(svapna_dream::DreamError::Io { .. })),
        "{asked:?}"
    );
    rig.world.seam.calm();
    drop(run);
    rig.restart();
    assert_eq!(
        rig.spent(N22),
        34_000,
        "TRUE is 27,000, and nothing says so"
    );
    rig.finish();
}
