//! What the B7 cases add to the O3 harness: plans, acceptances, a model that stops after one scripted turn, and a look at everything a plan must leave alone.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use svapna_agent::plan::{ACCEPTED_NOTE, NOT_RUN, SHOWN};
use tokio::sync::Semaphore;

use crate::h::*;

pub type Ev = Vec<(u64, Value)>;
/// A result's tool, outcome and text.
pub type Res = (String, String, String);

pub const TWO: [&str; 2] = ["allowOnce", "deny"];
/// A word that stands in a plan and nowhere else.
pub const ZEBRA: &str = "ZEBRA-7f3e";

pub fn plan(text: &str) -> Value {
    call("propose_plan", &json!({ "plan": text }))
}

pub fn proposes(text: &str) -> Reply {
    calls(&[plan(text)])
}

pub fn res(name: &str, outcome: &str, text: &str) -> Res {
    (name.to_owned(), outcome.to_owned(), text.to_owned())
}

pub fn not_run(name: &str) -> Res {
    res(name, "notRun", NOT_RUN)
}

pub fn shown() -> Res {
    res("propose_plan", "ok", SHOWN)
}

/// Routes every request that follows a result or a reminder to a short answer, so a script holds only the turns that matter.
pub fn ends(body: &Value) -> Option<Reply> {
    for content in body["contents"].as_array()?.iter().rev() {
        for part in content["parts"].as_array()?.iter().rev() {
            let text = part["text"].as_str().filter(|_| content["role"] == "user");
            let Some(text) = text else {
                return Some(say("ok"));
            };
            if text == ACCEPTED_NOTE || !text.starts_with("[svapna harness note") {
                return None;
            }
        }
    }
    None
}

fn no_question(ask: &Value) -> Option<&'static str> {
    panic!("a question: {ask}")
}

/// A whole run that must ask nothing.
pub async fn quiet(g: &G, c: &mut Client, chat: &Chat) -> Ev {
    run_with(&g.d, c, &chat.id, no_question).await
}

/// The rest of a run that must ask nothing more.
pub async fn rest_quiet(g: &G, c: &mut Client, chat: &Chat) -> Ev {
    g.d.collect_answering(c, &chat.id, no_question).await
}

pub fn asked(ev: &[(u64, Value)]) -> Vec<Value> {
    of_type(ev, "permissionAsked")
        .into_iter()
        .cloned()
        .collect()
}

pub fn requests(g: &G) -> usize {
    g.d.tt.model_requests().len()
}

pub async fn request(g: &G, count: usize) {
    eventually("the model is asked", || requests(g) >= count).await;
}

/// A gate before `reply`'s first byte.
pub fn behind(reply: Reply, hold: &Arc<Semaphore>) -> Reply {
    reply.with_step(0, Step::Gate(Arc::clone(hold)))
}

/// Starts a run whose first answer waits for the gate this gives back.
pub async fn held(g: &G, c: &mut Client, chat: &Chat, reply: Reply) -> Arc<Semaphore> {
    let (sent, hold) = (requests(g), gate());
    g.begin(c, chat, vec![behind(reply, &hold)]).await;
    request(g, sent + 1).await;
    hold
}

/// The next permission card or init offer of a run.
pub async fn card(c: &mut Client, chat: &Chat, kind: &str) -> Value {
    until(c, &chat.id, kind).await.pop().expect("a card")
}

pub fn results_after(g: &G, chat: &Chat, known: usize) -> Vec<Res> {
    results_of(&g.d, &chat.id).split_off(known)
}

pub fn result_count(g: &G, chat: &Chat) -> usize {
    results_of(&g.d, &chat.id).len()
}

pub fn last_result(g: &G, chat: &Chat) -> Res {
    results_of(&g.d, &chat.id).pop().expect("a result")
}

pub fn plans(g: &G, chat: &Chat) -> Vec<Value> {
    recs(&g.d, &chat.id, "planProposed")
}

pub fn accepted(g: &G, chat: &Chat) -> Vec<Value> {
    recs(&g.d, &chat.id, "planAccepted")
}

pub fn plan_id(g: &G, chat: &Chat) -> String {
    word(&plans(g, chat).pop().expect("a plan")["planId"])
}

pub fn last_seq(g: &G, chat: &Chat) -> u64 {
    g.d.messages(&chat.id).len() as u64
}

pub async fn waits(c: &mut Client, chat: &Chat) -> bool {
    info(c, &chat.id).await["waitsFor"] == "plan"
}

/// One turn of `parts` in Plan, after which the newest plan waits; gives its id.
pub async fn to_plan_by(g: &G, c: &mut Client, chat: &Chat, parts: &[Value]) -> String {
    let before = plans(g, chat).len();
    g.d.tt.push(calls(parts));
    let ev = quiet(g, c, chat).await;
    assert_eq!(end_state(&ev)["state"], "waiting", "{ev:#?}");
    assert_eq!(plans(g, chat).len(), before + 1);
    g.d.wait_idle(&chat.id).await;
    assert!(waits(c, chat).await, "{}", info(c, &chat.id).await);
    plan_id(g, chat)
}

pub async fn to_plan(g: &G, c: &mut Client, chat: &Chat, text: &str) -> String {
    to_plan_by(g, c, chat, &[plan(text)]).await
}

pub async fn accept_once(c: &mut Client, chat: &str, plan: &str, mode: &str) -> Value {
    let params = json!({ "chatId": chat, "planId": plan, "mode": mode });
    c.call("plan.accept", params).await
}

/// `plan.accept`, sent again while the run that stored the plan still lets go of the chat.
pub async fn accept(c: &mut Client, chat: &Chat, plan: &str, mode: &str) -> Value {
    for _ in 0..500 {
        let r = accept_once(c, &chat.id, plan, mode).await;
        if reason(&r) != Some("chatBusy") {
            return r;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the chat stays busy");
}

#[track_caller]
pub fn refused(r: &Value, why: &str) {
    assert_eq!(code(r), Some(-32602), "{why}: {r}");
    assert_eq!(reason(r), Some(why), "{r}");
}

/// The plan no longer waits: accepting it stores nothing and starts nothing.
pub async fn is_over(g: &G, c: &mut Client, chat: &Chat, plan: &str) {
    let (before, sent) = (g.records(chat), requests(g));
    for mode in ["ask", "acceptEdits"] {
        refused(&accept(c, chat, plan, mode).await, "unknownCard");
    }
    assert_eq!(g.records(chat), before);
    assert_eq!(requests(g), sent);
}

fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = all_files(dir);
    all.retain(|(path, _)| !path.components().any(|part| part.as_os_str() == ".git"));
    all.sort();
    all
}

/// The private copy, the user's folder and its commit, the rules and the project's settings.
#[derive(PartialEq, Eq)]
pub struct Still {
    copy: Vec<(PathBuf, Vec<u8>)>,
    folder: Vec<(PathBuf, Vec<u8>)>,
    commit: String,
    rules: String,
    config: Value,
}

pub fn still(g: &G, chat: &Chat) -> Still {
    Still {
        copy: files(&chat.clone),
        folder: files(&g.w.repo),
        commit: gout(&g.w.repo, &["rev-parse", "HEAD"]),
        rules: rules_text(&g.d, &chat.project),
        config: g.config_hash(chat),
    }
}

/// A chat in the folder that has no git.
pub async fn plain_chat(g: &G, c: &mut Client) -> Chat {
    let (id, project) = new_chat(c, &g.w.plain).await;
    assert!(clone_of(&g.d, &id).await.is_none());
    Chat {
        id,
        project,
        clone: g.w.plain.clone(),
    }
}

/// Lets `echo` run and forbids `rm`.
pub fn seed(g: &G, chat: &Chat) {
    let rules = [
        shell_rule(1, "allow", &["echo"]),
        shell_rule(2, "deny", &["rm"]),
        path_rule(3, "write", "allow", "docs/**"),
        path_rule(4, "write", "deny", "/locked/**"),
    ];
    let text = format!("v = 1\n\n{}", rules.concat());
    seed_rules(g.d.home(), &chat.project, &text);
}
