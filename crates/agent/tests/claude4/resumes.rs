//! Going on with a stopped task on another model, and the note that tells the model of it (T-C4-09, 10 and 42).

use serde_json::Value;
use svapna_agent::{CancelToken, PROVIDER_ERROR_NOTE, RESUME_NOTE, RunOutcome, STOPPED_NOTE};
use svapna_protocol::{ResumeCause, StopReason};

use crate::cl::{self, OPUS, SONNET, Step, thinking};
use crate::play::{Answer, Play, at, is_claude};
use crate::rig::{HELIUM, With, stop_at};
use crate::turns::shape;

const STOPPED: RunOutcome = RunOutcome::Stopped(StopReason::UserStopped);

/// What the spec wants word for word.
const WORDS: &str = "The previous run stopped. Continue the task from where it stopped.";

/// Whether and why the task may go on now, as `chat.resume` reads it.
fn may_go_on(play: &Play) -> Option<ResumeCause> {
    let history = play.rig.history(&play.chat);
    history.tail().resume_cause(Some(&play.chat.first))
}

/// The last thing the newest request to `model` tells.
fn last_entry(play: &Play, model: &str) -> String {
    if is_claude(model) {
        let mut all = shape(&play.rig.last_body());
        let last = all.pop().expect("an entry");
        return last.strip_prefix("user ").expect("the user's").to_owned();
    }
    let request = play.last_request();
    let contents = request["contents"].as_array().expect("contents");
    let last = contents.last().expect("a content");
    assert_eq!(last["role"], "user");
    let parts = last["parts"].as_array().expect("parts");
    let last = parts.last().expect("a part");
    last["text"].as_str().expect("a text").to_owned()
}

fn notes(play: &Play, text: &str) -> usize {
    let notes = play.rig.stored(&play.chat, "harnessNote");
    notes.iter().filter(|note| note["text"] == text).count()
}

/// The ways a user stops a run; each leaves the task open.
const STOPS: [&str; 4] = ["text", "reasoning", "wait", "tool"];

/// Runs into a Stop at this moment, or none where the model has no such moment.
async fn stopped(play: &mut Play, model: &'static str, moment: &str, is_new: bool) -> bool {
    let with: With = match moment {
        "text" => {
            play.answers(model, Answer::Hangs);
            stop_at("textDelta")
        }
        "reasoning" => {
            if !is_claude(model) {
                return false;
            }
            let n = play.next();
            let blocks = [thinking("", &format!("CLSIG-{n}")), thinking("", "CLSIG-x")];
            let mut events = cl::events(&blocks, "end_turn");
            events.truncate(events.len() - 4);
            play.rig.push([cl::stream(&events).then([Step::Stall])]);
            stop_at("partEnd")
        }
        "wait" => {
            play.answers(model, Answer::Away);
            stop_at("retrying")
        }
        _ => {
            play.answers(model, Answer::Reads(2));
            at("toolResult", 1, CancelToken::cancel)
        }
    };
    assert_eq!(play.run(is_new, with).await.outcome, STOPPED, "{moment}");
    true
}

#[tokio::test]
async fn t09_t42_after_the_users_stop() {
    for (from, to) in [(SONNET, HELIUM), (SONNET, OPUS), (HELIUM, SONNET)] {
        for moment in STOPS {
            let row = format!("{from} to {to}, in a {moment}");
            let mut play = Play::new("c4t42", from);
            if !stopped(&mut play, from, moment, true).await {
                continue;
            }
            assert_eq!(may_go_on(&play), None, "{row}");
            play.switch(to);
            assert_eq!(may_go_on(&play), Some(ResumeCause::Stopped), "{row}");
            assert!(stopped(&mut play, to, "text", false).await);
            assert_eq!(last_entry(&play, to), STOPPED_NOTE, "{row}");
            play.switch(from);
            let last = play.goes_on(&[(from, Answer::Says)]).await;
            assert_eq!(last, RunOutcome::Finished, "{row}");
            assert_eq!(last_entry(&play, from), STOPPED_NOTE, "{row}");
            assert_eq!(notes(&play, STOPPED_NOTE), 2, "{row}: one for each");
            play.rig.done();
            let resumed = play.rig.stored(&play.chat, "resumed");
            let causes: Vec<&Value> = resumed.iter().map(|record| &record["cause"]).collect();
            assert_eq!(causes, ["stopped", "stopped"], "{row}");
            let messages = play.rig.stored(&play.chat, "userMessage");
            assert_eq!(messages.len(), 1, "{row}: the note is no message");
        }
    }
    assert!(STOPPED_NOTE.ends_with(WORDS), "{STOPPED_NOTE}");
    assert!(STOPPED_NOTE.starts_with("[svapna harness note, not from the user] "));
}

/// T-C4-10: the model that counts is the one the run stopped on.
#[tokio::test]
async fn t10_away_and_back_is_no_change() {
    let mut play = Play::new("c4t10", SONNET);
    stopped(&mut play, SONNET, "text", true).await;
    play.switch(HELIUM);
    play.switch(SONNET);
    assert_eq!(may_go_on(&play), None);
    play.switch(OPUS);
    assert_eq!(may_go_on(&play), Some(ResumeCause::Stopped));
    stopped(&mut play, OPUS, "text", false).await;
    assert_eq!(may_go_on(&play), None, "stopped again, on Opus");
    play.switch(SONNET);
    assert_eq!(may_go_on(&play), Some(ResumeCause::Stopped));

    play.say(&[(SONNET, Answer::Declines)]).await;
    play.switch(HELIUM);
    play.switch(SONNET);
    let history = play.rig.history(&play.chat);
    assert!(!history.declines().may_go_on(SONNET));
    play.rig.done();
}

/// T-C4-42: an outage and a restart keep their own notes, on another model too.
#[tokio::test]
async fn t42_the_other_causes_keep_their_notes() {
    let mut play = Play::new("c4t42o", SONNET);
    play.say(&[(SONNET, Answer::Reads(1)), (SONNET, Answer::Down)])
        .await;
    assert_eq!(may_go_on(&play), Some(ResumeCause::ProviderError));
    play.switch(HELIUM);
    assert_eq!(may_go_on(&play), Some(ResumeCause::ProviderError));
    play.answers(HELIUM, Answer::Reads(1));
    play.rig.killed(&play.chat, None, "toolCall").await;
    play.is_sound();
    assert_eq!(last_entry(&play, HELIUM), PROVIDER_ERROR_NOTE);
    play.switch(SONNET);
    assert_eq!(may_go_on(&play), Some(ResumeCause::Restart));
    let last = play.goes_on(&[(SONNET, Answer::Says)]).await;
    assert_eq!(last, RunOutcome::Finished);
    assert_eq!(last_entry(&play, SONNET), RESUME_NOTE);
    assert_eq!(notes(&play, STOPPED_NOTE), 0);
    play.rig.done();
}

/// T-C4-42: a restart in a run that went on after a Stop repairs it like any other, and svapna goes on by itself.
#[tokio::test]
async fn t42_a_restart_after_going_on() {
    let mut play = Play::new("c4t42r", HELIUM);
    stopped(&mut play, HELIUM, "tool", true).await;
    play.switch(SONNET);
    play.answers(SONNET, Answer::Reads(1));
    play.rig.killed(&play.chat, None, "toolCall").await;
    play.is_sound();
    let history = play.rig.history(&play.chat);
    assert!(history.tail().is_auto_resumable());
    let last = play.goes_on(&[(SONNET, Answer::Says)]).await;
    assert_eq!(last, RunOutcome::Finished);
    assert_eq!(notes(&play, STOPPED_NOTE), 1);
    assert_eq!(notes(&play, RESUME_NOTE), 1);
    play.rig.done();
}
