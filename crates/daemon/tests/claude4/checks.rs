//! The checks of commands and of a task's end while the models change (T-C4-24, 29, 30, 36 and 41, C4-A5).

use std::sync::Arc;

use serde_json::{Value, json};
use tokio::sync::Semaphore;

use crate::a3::{Chat, always, answered, events_of, never, results, rs, to_prompt};
use crate::cl::{SONNET, says};
use crate::h::{HELIUM, HYDROGEN, How, T, last, until};
use crate::looks::{
    ALLOW, DECISION, Look, auto, checked_on_claude, checked_on_gemini, end_check, ends_on_claude,
    gemini_checks, is_end_check, judged, looked, runs,
};
use crate::pick::*;
use crate::support::{Client, Step, call, gate, say, turn};
use crate::turns::finish;

const BLOCK: &str = "BLOCK sendingDataOut";

/// A build that lets Claude do the checks, on this config.
fn released(lines: &str) -> How {
    How::with(lines).released()
}

fn on_gemini() -> String {
    format!("wake = \"{HELIUM}\"")
}

fn held(answer: &str) -> (crate::support::Reply, Arc<Semaphore>) {
    let door = gate();
    let step = Step::Gate(Arc::clone(&door));
    (say(answer).with_step(0, step), door)
}

/// The first check answers that it isn't sure, once the door is open; the strong one answers from the script.
fn unsure_behind_a_door(t: &T) -> Arc<Semaphore> {
    let door = gate();
    let step = Arc::clone(&door);
    t.tt.route(move |body| {
        let questions = body["questions"].as_object()?;
        let step = Step::Gate(Arc::clone(&step));
        Some(looked(questions, Look::Unsure).with_step(0, step))
    });
    door
}

async fn ends_well(t: &T, c: &mut Client, chat: &Chat, commands: usize) {
    let events = t.collect_answering(c, &chat.id, never).await;
    assert_eq!(
        events_of(&events, "permissionAsked"),
        [] as [&serde_json::Value; 0]
    );
    let done = results(t, &chat.id);
    assert_eq!(done.len(), commands, "{done:?}");
    assert!(done.iter().all(|(outcome, _)| outcome == "ok"), "{done:?}");
    t.wait_idle(&chat.id).await;
}

/// T-C4-29: the question that is repeated goes to the model that got it first; the next command's goes to the new one.
#[tokio::test]
async fn t29_a_check_under_way_keeps_its_model() {
    let how = released(&format!("{}\njudgeLight = \"off\"", on_gemini()));
    let (_w, t, mut c, chat) = auto("c4t29", how).await;
    let (unclear, door) = held("I think it is fine.");
    t.tt.push_all([
        rs("echo ONE"),
        unclear,
        say(ALLOW),
        rs("echo TWO"),
        say("Done."),
    ]);
    t.push([says(ALLOW)]);
    t.send(&mut c, &chat.id, "go").await;
    until("the check", || checked_on_gemini(&t).len() == 1).await;
    sets(&mut c, "autoChecks", &json!(SONNET)).await;
    door.add_permits(1);
    ends_well(&t, &mut c, &chat, 2).await;
    assert_eq!(checked_on_gemini(&t), [HELIUM, HELIUM]);
    assert_eq!(checked_on_claude(&t), [SONNET]);
    t.done();
}

/// T-C4-29: a check that began with the decision model ends on its strong one.
#[tokio::test]
async fn t29_both_stages_of_a_check() {
    let (_w, t, mut c, chat) = auto("c4t29b", released(&on_gemini())).await;
    let door = unsure_behind_a_door(&t);
    t.tt.push_all([rs("echo ONE"), say(ALLOW), rs("echo TWO"), say("Done.")]);
    t.push([says(ALLOW)]);
    t.send(&mut c, &chat.id, "go").await;
    until("the first check", || checked_on_gemini(&t).len() == 1).await;
    sets(&mut c, "autoChecks", &json!(SONNET)).await;
    door.add_permits(1);
    ends_well(&t, &mut c, &chat, 2).await;
    assert_eq!(checked_on_gemini(&t), [DECISION, HELIUM]);
    assert_eq!(checked_on_claude(&t), [SONNET]);
    t.done();
}

/// T-C4-30: with nothing set, each check goes to the provider the chat is on when it begins.
#[tokio::test]
async fn t30_the_checks_follow_the_chat() {
    let (_w, t, mut c, chat) = auto("c4t30", released(&on_gemini())).await;
    let door = unsure_behind_a_door(&t);
    door.add_permits(5);
    let (allow, strong) = held(ALLOW);
    t.tt.push_all([rs("echo ONE"), allow]);
    t.push([runs("toolu_1", "echo TWO"), says(ALLOW), says("Done.")]);
    t.send(&mut c, &chat.id, "go").await;
    until("the strong check", || checked_on_gemini(&t).len() == 2).await;
    picks(&mut c, &chat.id, SONNET).await;
    strong.add_permits(1);
    ends_well(&t, &mut c, &chat, 2).await;
    assert_eq!(checked_on_gemini(&t), [DECISION, HELIUM]);
    assert_eq!(checked_on_claude(&t), [SONNET]);

    picks(&mut c, &chat.id, HELIUM).await;
    t.tt.push_all([rs("echo THREE"), say(ALLOW), say("Done.")]);
    t.send(&mut c, &chat.id, "go").await;
    ends_well(&t, &mut c, &chat, 3).await;
    assert_eq!(checked_on_gemini(&t), [DECISION, HELIUM, DECISION, HELIUM]);
    assert_eq!(checked_on_claude(&t).len(), 1);
    t.done();
}

/// T-C4-24: what was blocked on one model stays blocked on the other, and nobody is asked again.
#[tokio::test]
async fn t24_a_block_lives_through_a_change() {
    let lines = "judgeLight = \"off\"\njudgeStrong = \"gemini-helium\"";
    let how = released(&format!("{}\n{lines}", on_gemini()));
    let (_w, t, mut c, chat) = auto("c4t24", how).await;
    let door = gate();
    let second = rs("echo other").with_step(0, Step::Gate(Arc::clone(&door)));
    t.tt.push_all([rs("echo sends-it"), say(BLOCK), second, say(ALLOW)]);
    t.push([runs("toolu_1", "echo sends-it"), says("Done.")]);
    t.send(&mut c, &chat.id, "go").await;
    until("the answer after the block", || t.tt.requests().len() == 3).await;
    picks(&mut c, &chat.id, SONNET).await;
    door.add_permits(1);
    let events = t.collect_answering(&mut c, &chat.id, never).await;
    assert_eq!(
        events_of(&events, "permissionAsked"),
        [] as [&serde_json::Value; 0]
    );
    let done: Vec<String> = results(&t, &chat.id).into_iter().map(|one| one.0).collect();
    assert_eq!(done, ["error", "ok", "error"]);
    let again = last(&events, "autoVerdict");
    let told = (&again["outcome"], &again["repeat"]);
    assert_eq!(told, (&json!("blocked"), &json!(true)), "{again}");
    assert_eq!(checked_on_gemini(&t), [HELIUM, HELIUM]);
    t.done();
}

/// T-C4-36: whoever writes config.toml by hand or by a script doesn't change who checks the next command, not even once the menu has written the file.
#[tokio::test]
async fn t36_a_script_cant_pick_its_checks() {
    let (w, t, mut c, chat) = auto("c4t36", released(&on_gemini())).await;
    gemini_checks(&t, Look::Unsure, BLOCK);
    let by_script = format!(
        "[models]\nwake = \"{HELIUM}\"\njudgeLight = \"off\"\njudgeStrong = \"{HYDROGEN}\"\n"
    );
    std::fs::write(config(&t), &by_script).expect("the script");
    let harmful = |n: usize| {
        t.tt.push_all([rs(&format!("echo harm-{n}")), say("Done.")]);
    };
    harmful(1);
    crate::a3::run(&t, &mut c, &chat.id, never).await;
    t.wait_idle(&chat.id).await;
    let other = crate::a3::new_chat(&mut c, &w.repo).await.0;
    picks(&mut c, &other, SONNET).await;
    sets(&mut c, "endCheck", &json!(HELIUM)).await;
    let file = text(&t);
    assert!(
        file.contains("judgeLight = \"off\""),
        "the edit stays: {file}"
    );
    assert!(file.contains(HYDROGEN), "the edit stays: {file}");
    harmful(2);
    crate::a3::run(&t, &mut c, &chat.id, never).await;
    assert_eq!(
        checked_on_gemini(&t),
        [DECISION, HELIUM, DECISION, HELIUM],
        "the models svapna started with"
    );
    let done = results(&t, &chat.id);
    assert!(done.iter().all(|(outcome, _)| outcome != "ok"), "{done:?}");
    t.done();
}

/// T-C4-41: the check at the end ends on its model, its reasons go to the new one, and the next check goes where the job points then.
#[tokio::test]
async fn t41_a_change_while_the_end_is_checked() {
    let (_w, t, mut c, chat) = judged("c4t41", released(&on_gemini())).await;
    let file = json!({ "path": "src/new.rs", "content": "// new\n" });
    let summary = json!({ "summary": "All of it." });
    let (not_done, door) = held("NOT_DONE REASON-1");
    t.tt.push_all([
        turn(&[call("write_file", &file)], "STOP"),
        turn(&[call("finish_task", &summary)], "STOP"),
        not_done,
    ]);
    t.push([finish("toolu_1")]);
    t.push(ends_on_claude(says("DONE")));
    let card = to_prompt(&t, &mut c, &chat.id).await;
    answered(&mut c, &chat.id, &card, "allowOnce").await;
    let ends = |t: &T| {
        let requests = t.tt.requests();
        requests.iter().filter(|r| is_end_check(&r.body)).count()
    };
    until("the end check", || ends(&t) == 1).await;
    picks(&mut c, &chat.id, SONNET).await;
    door.add_permits(1);
    let events = t
        .collect_answering(&mut c, &chat.id, always("allowOnce"))
        .await;
    assert_eq!(last(&events, "taskState")["state"], "finished");
    assert_eq!(ends(&t), 1);
    let bodies = t.bodies();
    let on_claude: Vec<bool> = bodies.iter().map(is_end_check).collect();
    assert_eq!(on_claude, [false, true, true], "counted, then asked");
    assert!(bodies[0].to_string().contains("REASON-1"), "{}", bodies[0]);
    let check: Value = end_check(&t, &chat.id);
    assert_eq!(check["state"], "passed", "{check}");
    assert_eq!(check["verdict"]["model"], SONNET, "{check}");
    t.done();
}
