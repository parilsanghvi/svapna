//! A change of model while a run goes on (T-C4-04 to 07 and 12).

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::RunOutcome;
use svapna_protocol::StopReason;

use crate::cl::{self, OPUS, SONNET, Step, error, error_event, line, text, thinking};
use crate::play::{Answer, Cue, Play, at, is_claude};
use crate::rig::{HELIUM, With};

/// Far less than any wait of these cases.
const SOON: Duration = Duration::from_secs(30);

/// Picks `model` at the `nth` event of a kind.
fn picks(play: &Play, kind: &'static str, nth: usize, model: &'static str) -> With {
    let menu = play.rig.menu(&play.chat);
    at(kind, nth, move |_| menu.pick(model))
}

/// T-C4-04 and 12: the answer under way ends on its own model, which is paid for it, and the next request goes to the new one.
#[tokio::test]
async fn t04_the_running_answer_ends_where_it_began() {
    for (from, to) in [(SONNET, HELIUM), (HELIUM, SONNET), (OPUS, SONNET)] {
        for kind in ["messageStarted", "partEnd", "toolCall", "messageEnded"] {
            if kind == "partEnd" && !is_claude(from) {
                continue;
            }
            let row = format!("{from} to {to} at {kind}");
            let mut play = Play::new("c4t04", from);
            play.answers(from, Answer::Reads(2));
            play.answers(to, Answer::Says);
            let ran = play.run(true, picks(&play, kind, 1, to)).await;
            play.rig.done();
            assert_eq!(ran.outcome, RunOutcome::Finished, "{row}");
            assert_eq!(play.asked(), [from, to], "{row}");
            assert!(!play.ends().contains(&"modelChanged".to_owned()), "{row}");
            assert_eq!(play.rig.stored(&play.chat, "modelChanged").len(), 1);
            assert_eq!(ran.of("toolResult").len(), 2, "{row}");
            let rows = play.rig.rows(&play.chat);
            let paid: Vec<(&Value, &Value)> = rows
                .iter()
                .map(|row| (&row["model"], &row["outputTokens"]))
                .collect();
            let want = [(json!(from), json!(5)), (json!(to), json!(5))];
            assert_eq!(paid, want.each_ref().map(|(m, n)| (m, n)), "{row}");
        }
    }
}

/// T-C4-05: the wait ends at once, the request under way is dropped, and the new model has all its attempts.
#[tokio::test]
async fn t05_a_change_ends_the_wait() {
    use Answer::{Away, Busy, Reads, Says};
    let rows: [(&str, &str, &str, &[Answer], &[u64]); 5] = [
        ("529", SONNET, HELIUM, &[Away], &[1, 1]),
        ("429", HELIUM, SONNET, &[Away], &[1, 1]),
        ("between Claude's models", OPUS, SONNET, &[Away], &[1, 1]),
        (
            "the fourth wait",
            SONNET,
            HELIUM,
            &[Busy, Busy, Busy, Away],
            &[4, 1],
        ),
        (
            "after a step",
            HELIUM,
            SONNET,
            &[Reads(1), Away],
            &[1, 1, 1],
        ),
    ];
    for (row, from, to, given, attempts) in rows {
        let mut play = Play::new("c4t05", from);
        let mut plan: Vec<(&str, Answer)> = given.iter().map(|given| (from, *given)).collect();
        plan.extend([(to, Busy), (to, Busy), (to, Busy), (to, Busy), (to, Says)]);
        let start = Instant::now();
        let with = play.plan(&plan);
        let ran = play.run(true, with).await;
        assert!(start.elapsed() < SOON, "{row}: it waited");
        play.rig.done();
        assert_eq!(ran.outcome, RunOutcome::Finished, "{row}");
        let mut attempts = attempts.to_vec();
        let last = attempts.last_mut().expect("an attempt");
        *last = 5;
        assert_eq!(play.rig.attempts(&play.chat), attempts, "{row}");
        assert_eq!(play.rig.rows(&play.chat).len(), attempts.len(), "{row}");
        let ends = play.ends();
        assert_eq!(ends[ends.len() - 2], "modelChanged", "{row}: {ends:?}");
        let shown = ran.of("messageEnded");
        assert!(
            shown
                .iter()
                .any(|end| end["finishReason"] == "modelChanged"),
            "{row}: the window hears that the chat moved on"
        );
        assert!(ran.of("error").is_empty(), "{row}");
    }
}

/// T-C4-05: the wait of a request that asks again for a bad call.
#[tokio::test]
async fn t05_the_wait_of_a_re_ask() {
    let mut play = Play::new("c4t05r", SONNET);
    play.breaks();
    play.answers(SONNET, Answer::Away);
    play.answers(HELIUM, Answer::Says);
    let cues = [(Cue::Waits, Some(HELIUM))].into();
    let with = play.on_cue(cues, false);
    let start = Instant::now();
    let ran = play.run(true, with).await;
    assert!(start.elapsed() < SOON, "it waited");
    play.rig.done();
    assert_eq!(ran.outcome, RunOutcome::Finished);
    assert_eq!(ran.of("layer1Reask").len(), 1);
    assert_eq!(play.asked(), [SONNET, SONNET, HELIUM]);
    let request = play.last_request().to_string();
    assert!(request.contains("malformed tool call"), "{request}");
}

/// What Claude's request came to after the user had picked Gemini.
struct Fate {
    label: &'static str,
    reply: cl::Reply,
    /// Whether the run goes on with Gemini by itself.
    goes_on: bool,
}

fn fates() -> Vec<Fate> {
    let bad = |message: &str| error(400, "invalid_request_error", message);
    let opened = cl::events(&[], "end_turn");
    let half = cl::events(&[thinking("", "CLSIG-h"), text("Half a")], "end_turn");
    let late = error_event("overloaded_error", "no more");
    let late = Step::Bytes(line(&late).into_bytes());
    let fate = |label, reply| Fate {
        label,
        reply,
        goes_on: true,
    };
    let stops = |label, reply| Fate {
        goes_on: false,
        ..fate(label, reply)
    };
    vec![
        fate("a", cl::overloaded().headers(&[("retry-after", "40")])),
        fate("a, told not to try again", crate::turns::down()),
        fate("b, no connection", cl::Reply::NoConnection),
        fate(
            "c",
            bad("messages.1.content.0: Invalid `signature` in `thinking` block."),
        ),
        fate(
            "d",
            bad("thinking.adaptive.display: Input should be 'summarized', 'omitted'"),
        ),
        fate(
            "an unknown model",
            error(404, "not_found_error", "model: claude-sonnet-5-6"),
        ),
        fate(
            "no credit",
            error(402, "billing_error", "Your credit is used up."),
        ),
        fate("g", cl::stream(&opened[..1]).then([late])),
        stops("f", cl::stream(&half[..half.len() - 3]).then([Step::Fail])),
        stops("h", cl::stream(&opened[..1]).then([Step::Fail])),
    ]
}

/// T-C4-06: a request that was on its way at the change and then fails is neither waited for nor repeated.
#[tokio::test]
async fn t06_no_second_try_on_the_old_model() {
    for Fate {
        label,
        reply,
        goes_on,
    } in fates()
    {
        let mut play = Play::new("c4t06", SONNET);
        play.answers(SONNET, Answer::Reads(1));
        play.rig.push([reply]);
        let start = Instant::now();
        if goes_on {
            play.answers(HELIUM, Answer::Says);
        }
        let ran = play
            .run(true, picks(&play, "messageStarted", 2, HELIUM))
            .await;
        assert!(start.elapsed() < SOON, "{label}: it waited");
        assert_eq!(
            play.rig.bodies().len(),
            2,
            "{label}: Claude was asked again"
        );
        if goes_on {
            assert_eq!(ran.outcome, RunOutcome::Finished, "{label}");
            assert_eq!(play.ends()[1], "modelChanged", "{label}");
            assert_eq!(play.asked(), [SONNET, SONNET, HELIUM], "{label}");
        } else {
            let want = RunOutcome::Stopped(StopReason::Transient);
            assert_eq!(ran.outcome, want, "{label}");
            assert!(play.rig.gm.raw().is_empty(), "{label}");
            let next = play.goes_on(&[(HELIUM, Answer::Says)]).await;
            assert_eq!(next, RunOutcome::Finished, "{label}");
        }
        play.rig.done();
    }
}

/// T-C4-06 e: the re-ask of a call that broke off goes to the new model.
#[tokio::test]
async fn t06_a_cut_call_is_asked_again_of_the_new_model() {
    let mut play = Play::new("c4t06e", SONNET);
    play.breaks();
    play.answers(HELIUM, Answer::Says);
    let ran = play
        .run(true, picks(&play, "messageStarted", 1, HELIUM))
        .await;
    play.rig.done();
    assert_eq!(ran.outcome, RunOutcome::Finished);
    assert_eq!(ran.of("layer1Reask").len(), 1);
    assert_eq!(play.asked(), [SONNET, HELIUM]);
}

/// As built: a decline stops the run as without a change, and the user goes on with Gemini.
#[tokio::test]
async fn t06_a_decline_still_stops() {
    let mut play = Play::new("c4t06d", SONNET);
    play.answers(SONNET, Answer::Reads(1));
    play.answers(SONNET, Answer::Declines);
    let ran = play
        .run(true, picks(&play, "messageStarted", 2, HELIUM))
        .await;
    assert_eq!(ran.outcome, RunOutcome::Stopped(StopReason::Declined));
    assert_eq!(
        play.rig.gm.raw(),
        [] as [(std::string::String, std::vec::Vec<u8>); 0]
    );
    let next = play.goes_on(&[(HELIUM, Answer::Says)]).await;
    play.rig.done();
    assert_eq!(next, RunOutcome::Finished);
}

/// T-C4-07: several changes in one wait make one request, to the last model.
#[tokio::test]
async fn t07_there_and_back_in_one_wait() {
    let mut play = Play::new("c4t07", SONNET);
    let soon = cl::overloaded().headers(&[("retry-after", "1")]);
    play.rig.push([soon]);
    play.answers(SONNET, Answer::Says);
    let menu = play.rig.menu(&play.chat);
    let both = at("retrying", 1, move |_| {
        menu.pick(HELIUM);
        menu.pick(SONNET);
    });
    let ran = play.run(true, both).await;
    play.rig.done();
    assert_eq!(ran.outcome, RunOutcome::Finished);
    assert_eq!(play.rig.bodies().len(), 2);
    assert!(
        play.rig.gm.raw().is_empty(),
        "Gemini was picked for a moment"
    );

    let models = [
        HELIUM, SONNET, HELIUM, OPUS, SONNET, HELIUM, OPUS, HELIUM, SONNET, OPUS,
    ];
    let mut play = Play::new("c4t07b", SONNET);
    play.answers(SONNET, Answer::Away);
    play.answers(OPUS, Answer::Says);
    let menu = play.rig.menu(&play.chat);
    let all = at("retrying", 1, move |_| {
        for model in models {
            menu.pick(model);
        }
    });
    let start = Instant::now();
    let ran = play.run(true, all).await;
    assert!(start.elapsed() < SOON, "it waited");
    play.rig.done();
    assert_eq!(ran.outcome, RunOutcome::Finished);
    assert_eq!(play.asked(), [SONNET, OPUS]);
    assert_eq!(
        play.rig.gm.raw(),
        [] as [(std::string::String, std::vec::Vec<u8>); 0]
    );
    let stored = play.rig.stored(&play.chat, "modelChanged");
    let stored: Vec<&Value> = stored.iter().map(|record| &record["model"]).collect();
    assert_eq!(stored, models);
}
