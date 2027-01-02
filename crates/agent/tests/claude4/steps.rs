//! One task on several models: what each of them gets, and what lives through a change (T-C4-15 to 18 and 22 to 24).

use svapna_agent::RunOutcome;
use svapna_protocol::StopReason;

use crate::cl::{OPUS, SONNET};
use crate::gemini::{PLACEHOLDER, signatures};
use crate::play::{Answer, Play};
use crate::rig::{HELIUM, With};
use crate::turns::seals;

use Answer::{Away, Busy, Declines, Down, Finishes, Hangs, Missing, Reads, Says, Wrong};

const DONE: RunOutcome = RunOutcome::Finished;

/// T-C4-15 and C4-A1: each change comes between a tool's result and the next request.
#[tokio::test]
async fn t15_there_and_back_twice() {
    let mut play = Play::new("c4t15", HELIUM);
    let models = [HELIUM, SONNET, HELIUM, SONNET, HELIUM];
    for model in &models[..4] {
        play.answers(model, Reads(2));
    }
    play.answers(HELIUM, Finishes);
    let menu = play.rig.menu(&play.chat);
    let results = std::sync::atomic::AtomicUsize::new(0);
    let with = With {
        hook: Some(Box::new(move |event, _| {
            if event["type"] != "toolResult" {
                return;
            }
            let count = results.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            if let Some(next) = models.get(count / 2).filter(|_| count.is_multiple_of(2)) {
                menu.pick(next);
            }
        })),
        stops_in_tool: false,
    };
    let ran = play.run(true, with).await;
    play.rig.done();
    assert_eq!(ran.outcome, DONE);
    assert_eq!(play.asked(), models);
    assert_eq!(ran.of("taskFinished").len(), 1, "closed once");
    let bodies = play.rig.bodies();
    assert_eq!(seals(&bodies[0]), [""; 0]);
    assert_eq!(
        seals(&bodies[1]).len(),
        1,
        "Claude's own, from before Gemini"
    );
    let beside = signatures(&play.last_request());
    let is_placeholder = |s: &Option<String>| s.as_deref() == Some(PLACEHOLDER);
    let places: Vec<bool> = beside.iter().map(is_placeholder).collect();
    let step = |foreign: bool| [foreign, false];
    assert_eq!(places, [false, true, false, true].map(step).concat());
}

/// T-CW-05 (GV CW2): no step of a chat on Gemini switches cache writes off: after another provider, after one and two results, in a second task, in a retry, in a re-ask, and after a restart.
#[tokio::test]
async fn cw05_every_step_of_a_chat_may_write_to_the_cache() {
    let mut play = Play::new("cw05", SONNET);
    let first = [
        (SONNET, Reads(1)),
        (HELIUM, Reads(1)),
        (HELIUM, Reads(2)),
        (HELIUM, Says),
    ];
    assert_eq!(play.say(&first).await, DONE);
    let second = [
        (HELIUM, Busy),
        (HELIUM, Wrong),
        (HELIUM, Reads(1)),
        (HELIUM, Down),
    ];
    let open = play.say(&second).await;
    assert_eq!(open, RunOutcome::Stopped(StopReason::QuotaExhausted));
    play.rig.restart(&play.chat);
    let rest = [(HELIUM, Reads(1)), (HELIUM, Says)];
    assert_eq!(play.goes_on(&rest).await, DONE);
    play.rig.done();
    let sent = play.rig.gm.requests();
    assert_eq!(sent.len(), 3 + 4 + 2);
    for (n, request) in sent.iter().enumerate() {
        assert!(request.get("contents").is_some(), "request {n}");
        assert!(request.get("cacheControl").is_none(), "request {n}");
    }
}

/// T-C4-17 and C4-A3: reasoning of both Claude models goes with every request of the task.
#[tokio::test]
async fn t17_two_models_of_claude() {
    let mut play = Play::new("c4t17", OPUS);
    let plan = [
        (OPUS, Reads(1)),
        (SONNET, Reads(2)),
        (OPUS, Reads(1)),
        (SONNET, Says),
    ];
    assert_eq!(play.say(&plan).await, DONE);
    play.rig.done();
    let bodies = play.rig.bodies();
    let sent: Vec<usize> = bodies.iter().map(|body| seals(body).len()).collect();
    assert_eq!(sent, [0, 1, 2, 3]);
    let models: Vec<&str> = bodies.iter().filter_map(|b| b["model"].as_str()).collect();
    assert_eq!(models, [OPUS, SONNET, OPUS, SONNET]);
}

type Plan = &'static [(&'static str, Answer)];

/// A history, and what stands beside each call of Gemini's request after it.
struct Row {
    label: &'static str,
    /// Each run, and whether a new message starts it.
    runs: &'static [(bool, Plan)],
    /// `P` is the placeholder, `S` a signature of Gemini's, `-` none.
    beside: &'static str,
}

const ROWS: [Row; 11] = [
    Row {
        label: "one call",
        runs: &[(true, &[(SONNET, Reads(1)), (HELIUM, Says)])],
        beside: "P",
    },
    Row {
        label: "three calls",
        runs: &[(true, &[(SONNET, Reads(3)), (HELIUM, Says)])],
        beside: "P--",
    },
    Row {
        label: "two Claude steps and one of Gemini's",
        runs: &[(
            true,
            &[
                (SONNET, Reads(1)),
                (SONNET, Reads(2)),
                (HELIUM, Reads(2)),
                (HELIUM, Says),
            ],
        )],
        beside: "PP-S-",
    },
    Row {
        label: "a new message in the task",
        runs: &[
            (true, &[(SONNET, Reads(1)), (SONNET, Down)]),
            (true, &[(HELIUM, Says)]),
        ],
        beside: "P",
    },
    Row {
        label: "a message between two Claude steps",
        runs: &[
            (true, &[(SONNET, Reads(2)), (SONNET, Down)]),
            (true, &[(SONNET, Reads(1)), (HELIUM, Says)]),
        ],
        beside: "P-P",
    },
    Row {
        label: "svapna's note",
        runs: &[
            (true, &[(SONNET, Reads(1)), (SONNET, Down)]),
            (false, &[(HELIUM, Says)]),
        ],
        beside: "P",
    },
    Row {
        label: "a call that failed the check",
        runs: &[(true, &[(SONNET, Wrong), (SONNET, Reads(1)), (HELIUM, Says)])],
        beside: "PP",
    },
    Row {
        label: "an earlier task",
        runs: &[
            (true, &[(SONNET, Reads(1)), (SONNET, Says)]),
            (true, &[(HELIUM, Says)]),
        ],
        beside: "-",
    },
    Row {
        label: "an earlier task and this one",
        runs: &[
            (true, &[(SONNET, Reads(1)), (SONNET, Says)]),
            (true, &[(SONNET, Reads(2)), (HELIUM, Says)]),
        ],
        beside: "-P-",
    },
    Row {
        label: "Gemini's own steps",
        runs: &[
            (true, &[(HELIUM, Reads(1)), (HELIUM, Down)]),
            (true, &[(HELIUM, Reads(1)), (HELIUM, Says)]),
        ],
        beside: "SS",
    },
    Row {
        label: "Opus",
        runs: &[(true, &[(OPUS, Reads(1)), (HELIUM, Says)])],
        beside: "P",
    },
];

/// T-C4-18: the placeholder stands on the first call of each step Claude made in this task, and nowhere else.
#[tokio::test]
async fn t18_the_placeholder_where_it_belongs() {
    for Row {
        label,
        runs,
        beside,
    } in &ROWS
    {
        let mut play = Play::new("c4t18", runs[0].1[0].0);
        for (is_new, plan) in *runs {
            if play.rig.model(&play.chat) != plan[0].0 {
                play.switch(plan[0].0);
            }
            if *is_new {
                play.say(plan).await;
            } else {
                play.goes_on(plan).await;
            }
        }
        play.rig.done();
        let letter = |signature: &Option<String>| match signature.as_deref() {
            None => '-',
            Some(PLACEHOLDER) => 'P',
            Some(own) => {
                assert!(own.starts_with("GMSIG-"), "{label}: {own}");
                'S'
            }
        };
        let got: String = signatures(&play.last_request())
            .iter()
            .map(letter)
            .collect();
        assert_eq!(got, *beside, "{label}");
        play.switch(SONNET);
        assert_eq!(play.say(&[(SONNET, Says)]).await, DONE, "{label}");
    }
}

/// What svapna wrote in place of long results of earlier tasks.
fn stubs(request: &str) -> Vec<&str> {
    let after = request.split("[shortened by svapna:").skip(1);
    after.filter_map(|rest| rest.split(']').next()).collect()
}

/// T-C4-22: changes at the edges of tasks.
#[tokio::test]
async fn t22_changes_between_tasks() {
    let mut play = Play::new("c4t22", SONNET);
    let long = "one line of a long file\n".repeat(400);
    play.rig.root.write("work/missing.txt", long);
    assert_eq!(play.say(&[(SONNET, Missing), (SONNET, Says)]).await, DONE);
    play.switch(HELIUM);
    let open = play.say(&[(HELIUM, Reads(1)), (HELIUM, Down)]).await;
    assert_eq!(open, RunOutcome::Stopped(StopReason::QuotaExhausted));
    play.switch(SONNET);
    let from = play.rig.bodies().len();
    assert_eq!(play.say(&[(SONNET, Reads(1)), (SONNET, Says)]).await, DONE);
    let bodies = play.rig.bodies().split_off(from);
    let sent: Vec<usize> = bodies.iter().map(|body| seals(body).len()).collect();
    assert_eq!(sent, [0, 1], "the first task's reasoning is gone");
    play.switch(HELIUM);
    assert_eq!(play.say(&[(HELIUM, Reads(1)), (HELIUM, Says)]).await, DONE);
    play.rig.done();
    let on_claude = bodies[0].to_string();
    let on_gemini = play.last_request().to_string();
    assert_eq!(stubs(&on_claude).len(), 1, "{on_claude}");
    assert_eq!(stubs(&on_claude), stubs(&on_gemini));
}

/// T-C4-23: the rules change while Gemini answers, and svapna starts anew; Claude refuses its older reasoning once.
#[tokio::test]
async fn t23_a_changed_rule_and_a_change_of_model() {
    let mut play = Play::new("c4t23", SONNET);
    play.say(&[(SONNET, Reads(1)), (HELIUM, Reads(1)), (HELIUM, Down)])
        .await;
    play.rig.rules = "\nNew rules of the project.\n".to_owned();
    play.rig.restart(&play.chat);
    play.goes_on(&[(HELIUM, Reads(1)), (HELIUM, Down)]).await;
    play.switch(SONNET);
    play.refusals = 1;
    let plan = [(SONNET, Reads(1)), (SONNET, Reads(1)), (SONNET, Says)];
    assert_eq!(play.goes_on(&plan).await, DONE);
    play.rig.used();
    let last = seals(&play.rig.last_body());
    assert_eq!(last.len(), 2, "what Claude wrote since: {last:?}");
}

/// T-C4-24: neither the count of equal failures nor that of re-asks begins anew on another model.
#[tokio::test]
async fn t24_counts_live_through_a_change() {
    for (given, reason, reasks) in [
        (Missing, StopReason::RepeatedToolFailure, 0),
        (Wrong, StopReason::Layer1RetriesExhausted, 2),
    ] {
        let mut play = Play::new("c4t24", HELIUM);
        let plan = [(HELIUM, given), (HELIUM, given), (SONNET, given)];
        let ran = play.say(&plan).await;
        play.rig.done();
        assert_eq!(ran, RunOutcome::Stopped(reason));
        let asked = play.rig.stored(&play.chat, "layer1Reask");
        assert_eq!(asked.len(), reasks);
    }
}

/// T-C4-16 and C4-A2: every moment of a change, in each direction, and the task is finished on the new model.
#[tokio::test]
async fn t16_all_the_moments() {
    for (from, to) in [(SONNET, HELIUM), (HELIUM, SONNET), (SONNET, OPUS)] {
        let rows: [(&str, &[(&'static str, Answer)]); 5] = [
            (
                "in a wait",
                &[
                    (from, Reads(1)),
                    (from, Away),
                    (to, Reads(1)),
                    (to, Finishes),
                ],
            ),
            (
                "before a re-ask",
                &[(from, Wrong), (to, Reads(1)), (to, Finishes)],
            ),
            ("after an outage", &[(from, Reads(1)), (from, Down)]),
            ("after a Stop in a text", &[(from, Reads(1)), (from, Hangs)]),
            ("after the last answer", &[(from, Reads(1)), (from, Says)]),
        ];
        for (moment, plan) in rows {
            let row = format!("{from} to {to} {moment}");
            let mut play = Play::new("c4t16", from);
            let first = play.say(plan).await;
            if plan.iter().any(|(model, _)| *model == to) {
                play.rig.done();
                assert_eq!(first, DONE, "{row}");
                continue;
            }
            play.switch(to);
            let rest = [(to, Reads(1)), (to, Finishes)];
            let last = if first == DONE {
                play.say(&rest).await
            } else {
                play.goes_on(&rest).await
            };
            assert_eq!(last, DONE, "{row}");
            play.rig.done();
        }
    }
}

/// T-C4-16: a kill at each step of an answer, then the change.
#[tokio::test]
async fn t16_after_a_kill() {
    for (from, to) in [(SONNET, HELIUM), (HELIUM, SONNET)] {
        for kind in ["messageStarted", "toolCall", "toolResult"] {
            let mut play = Play::new("c4t16k", from);
            play.answers(from, Reads(2));
            let text = format!("MSG-{}.", play.next());
            play.rig.killed(&play.chat, Some(&text), kind).await;
            play.is_sound();
            play.switch(to);
            let rest = [(to, Reads(1)), (from, Reads(1)), (to, Finishes)];
            let last = play.goes_on(&rest).await;
            assert_eq!(last, DONE, "{from} to {to} at {kind}");
            play.rig.done();
            let notes = play.rig.stored(&play.chat, "harnessNote");
            let told = |note: &&serde_json::Value| note["text"] == svapna_agent::RESUME_NOTE;
            assert_eq!(notes.iter().filter(told).count(), 1, "{kind}");
        }
    }
}

/// T-C4-16: a queued message waits while the model changes, and goes once, to the new one.
#[tokio::test]
async fn t16_with_a_queued_message() {
    for (from, to) in [(SONNET, HELIUM), (HELIUM, SONNET)] {
        let mut play = Play::new("c4t16q", from);
        play.answers(from, Reads(1));
        play.answers(to, Finishes);
        let (menu, kept) = (
            play.rig.menu(&play.chat),
            std::sync::Arc::clone(&play.rig.kept),
        );
        let queued = format!("MSG-{}.", play.next());
        let with = crate::play::at("messageStarted", 1, move |_| {
            kept.queue(&queued);
            menu.pick(to);
        });
        assert_eq!(play.run(true, with).await.outcome, DONE, "{from} to {to}");
        play.rig.done();
        assert_eq!(play.rig.stored(&play.chat, "userMessage").len(), 2);
    }
}

/// T-C3-48 by way of the menu: after a declined message no other Claude model may go on, and Gemini gets it whole.
#[tokio::test]
async fn t09_after_a_decline() {
    let mut play = Play::new("c4t09d", SONNET);
    let declined = play.say(&[(SONNET, Declines)]).await;
    assert_eq!(declined, RunOutcome::Stopped(StopReason::Declined));
    let may = |play: &Play, model| {
        let history = play.rig.history(&play.chat);
        history.declines().may_go_on(model)
    };
    play.switch(OPUS);
    assert!(!may(&play, OPUS));
    play.switch(HELIUM);
    assert!(may(&play, HELIUM));
    assert_eq!(play.goes_on(&[(HELIUM, Says)]).await, DONE);
    play.rig.done();
}
