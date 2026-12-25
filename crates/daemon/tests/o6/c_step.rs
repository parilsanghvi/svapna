//! The review step and held tasks (S, U): T-O6-35 to 48.

use serde_json::{Value, json};
use svapna_protocol::ReviewLevel;

use crate::l::*;

const HOOK: &str = ".husky/pre-commit";
const LOGIN: &str = "src/auth/login.rs";
const TOKEN: &str = "src/auth/token.rs";
const APP: &str = "src/app.rs";
const UTIL: &str = "src/util.rs";

/// What a click that wrote nothing answers.
fn on_card(tasks: &[&String], card: &Value) -> Value {
    json!({ "taskIds": tasks, "broughtBack": false, "reviewCardId": card["cardId"] })
}

fn brought(tasks: &[&String]) -> Value {
    json!({ "taskIds": tasks, "broughtBack": true })
}

/// T-O6-35 (S1, S3, Q7, item 13): alone at `auto`, a task comes back as P2.8 has it: after `finish_task`, after Mark done, and when it only adds tests.
#[tokio::test]
async fn t35_alone_at_auto() {
    let l = L::new("35").await;
    let t1 = l.done(&[m(APP)]).await;
    let t2 = l.marked(&[m(UTIL)]).await;
    let t3 = l.done(&[a("tests/new.rs")]).await;
    for t in [&t1, &t2, &t3] {
        assert_eq!(
            l.floor(t).expect("review"),
            json!({ "level": "auto", "reasons": [] })
        );
    }
    let kinds: Vec<String> = l
        .tasks()
        .iter()
        .map(|r| word(&r["type"]))
        .filter(|t| matches!(t.as_str(), "finished" | "bringBackStarted" | "broughtBack"))
        .collect();
    assert_eq!(
        kinds,
        ["finished", "bringBackStarted", "broughtBack"].repeat(3)
    );
    assert_eq!(l.brought(), [vec![t1], vec![t2], vec![t3]]);
    assert!(l.cards().is_empty() && l.trecs("reviewAnswered").is_empty());
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
    assert_eq!(l.text("tests/new.rs").as_deref(), Some("new\n"));
    l.audit().await;
}

/// T-O6-36 (S3, U5, U7): a hooks folder set after an `auto` floor makes the click ask with a card; the floor stays.
#[tokio::test]
async fn t36_hooks_set_after_the_floor() {
    const PUSH: &str = "tools/hooks/pre-push";
    let l = L::new("36").await;
    let t1 = l.abandoned(&[a(PUSH)]).await;
    assert_eq!(l.floor_of(&t1).0, "auto");
    l.hooks("tools/hooks");
    let before = l.snap();
    let r = l.click().await;
    let card = l.card();
    assert_eq!(r, on_card(&[&t1], &card));
    assert_eq!(reasons(&card), ["riskyPath:approve[tools/hooks/pre-push]"]);
    assert_eq!(l.snap(), before);
    assert_eq!(l.floor_of(&t1).0, "auto", "S1");
    assert_eq!(l.bring().await, brought(&[&t1]));
    l.audit().await;
}

/// T-O6-37, 47 auto (S4, U5, P2.8 Q1): behind a task P2.8 holds, an `auto` task is held `earlierNotBroughtBack` with no card, and one click brings both back.
#[tokio::test]
async fn t37_auto_behind_a_held_task() {
    let l = L::new("37").await;
    let t1 = l.done_over(&[m(APP)], |l| l.user(APP, "mine\n")).await;
    let before = l.snap();
    let t2 = l.done(&[m(UTIL)]).await;
    assert_eq!(l.floor_of(&t1).0, "auto");
    assert_eq!(l.trail(), ["held clash", "held earlierNotBroughtBack"]);
    assert_eq!(l.snap(), before);
    l.user(APP, "v1\n");
    assert_eq!(l.click().await, brought(&[&t1, &t2]));
    assert_eq!(l.cards(), Vec::<Value>::new());
    let r = l.act("bringBack").await;
    assert_eq!(reason(&r), Some("noTaskToBringBack"), "{r}");
    l.audit().await;
}

/// T-O6-38 (S4, S5, N1): a task above `auto` is held on a card alone: nothing written, no P2.8 record, its commit still on the clone's branch.
#[tokio::test]
async fn t38_the_hold() {
    let rows = [
        (
            m(LOGIN),
            "inspect",
            "criticalPath:inspect[src/auth/login.rs]",
            "criticalPaths*[src/auth/login.rs]",
        ),
        (
            a(HOOK),
            "approve",
            "riskyPath:approve[.husky/pre-commit]",
            "riskyPaths[.husky/pre-commit]",
        ),
    ];
    for (edit, at, why, section) in rows {
        let l = L::new(&format!("38{at}")).await;
        let before = l.snap();
        let mut c = l.listen().await;
        let t1 = l.done(&[edit]).await;
        assert_eq!(l.floor_of(&t1), (at.to_owned(), vec![why.to_owned()]));
        let card = l.card();
        assert_eq!(card["taskIds"], json!([t1]));
        assert_eq!((level(&card), reasons(&card)), l.floor_of(&t1));
        assert_eq!(sections(&card), [section]);
        assert!(l.trail().is_empty(), "S5: {:?}", l.trail());
        assert_eq!(l.snap(), before);
        assert_eq!(l.gate_of(&t1)["review"]["level"], at);
        assert_eq!(card["headCommit"], json!(tip(&l.chat().clone)));
        let mut sent = 0;
        while let Some(n) = c
            .chat_event(l.id(), std::time::Duration::from_millis(500))
            .await
        {
            sent += usize::from(n["event"]["type"] == "reviewCard");
        }
        assert_eq!(sent, 1);
        l.audit().await;
    }
}

/// T-O6-39 (S2, P2.8 B2, B4): a card covers what waits: not a task brought back, one with no commit or a discarded one; its base is the last commit brought back.
#[tokio::test]
async fn t39_which_tasks_wait() {
    let l = L::new("39").await;
    l.done(&[m(APP)]).await;
    let base = tip(&l.chat().clone);
    let empty = l.done(&[rd(APP)]).await;
    assert!(l.floor(&empty).is_none());
    l.leave(&[m(UTIL)]).await;
    l.act_ok("discard").await;
    let t4 = l.done(&[m(LOGIN)]).await;
    let card = l.card();
    assert_eq!(card["taskIds"], json!([t4]));
    assert_eq!(card["baseCommit"], json!(base));
    l.audit().await;
}

/// T-O6-40 (U1, U6, P2.8 B2): each later close puts every waiting task on one new card, and the card it replaces can't be answered.
#[tokio::test]
async fn t40_one_card_per_chat() {
    let l = L::new("40").await;
    let before = l.snap();
    let t1 = l.done(&[m(LOGIN)]).await;
    let c1 = l.card();
    let t2 = l.done(&[m(UTIL)]).await;
    let c2 = l.card();
    assert_eq!(c2["taskIds"], json!([t1, t2]));
    assert_eq!(level(&c2), "inspect");
    let levels: Vec<String> = c2["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .map(level)
        .collect();
    assert_eq!(levels, ["inspect", "auto"]);
    for answer in ["bringBack", "keep"] {
        let r = l.answer(&id(&c1), answer, Some(&["criticalPaths"])).await;
        assert_eq!(reason(&r), Some("unknownCard"), "{r}");
    }
    let t3 = l.done(&[m("README.md")]).await;
    let c3 = l.card();
    assert_eq!(c3["taskIds"], json!([t1, t2, t3]));
    assert_eq!(l.cards().len(), 3);
    assert_eq!(l.trail(), Vec::<String>::new());
    assert_eq!(l.snap(), before);
    let l = l.restart().await;
    assert_eq!(l.click().await, on_card(&[&t1, &t2, &t3], &c3));
    l.audit().await;
}

/// T-O6-41 (U2): the union keeps every stored floor, though the whole change alone would show less.
#[tokio::test]
async fn t41_every_stored_floor() {
    let l = L::new("41").await;
    let t0 = l.done(&[a(HOOK)]).await;
    let t1 = l.done(&[wr("tests/x.rs", "v1\n")]).await;
    let t2 = l.done(&[m("tests/x.rs")]).await;
    let card = l.card();
    assert_eq!(card["taskIds"], json!([t0, t1, t2]));
    assert_eq!(
        reasons(&card),
        [
            "testChange:approve[tests/x.rs]",
            "riskyPath:approve[.husky/pre-commit]"
        ]
    );
    assert_eq!(
        sections(&card),
        [
            "weakenedTests[tests/x.rs]",
            "testsAndCheckConfig[tests/x.rs]",
            "riskyPaths[.husky/pre-commit]"
        ]
    );
    let levels: Vec<String> = [&t0, &t1, &t2].iter().map(|t| l.floor_of(t).0).collect();
    assert_eq!(levels, ["approve", "auto", "approve"]);
    l.audit().await;
}

/// T-O6-42 a, b, d, e (U2, F4, O6-Q5): a click reads the waiting change with today's lists, config state and minimum, so it can only raise the card.
#[tokio::test]
async fn t42_todays_lists_raise() {
    let l = L::with("42", |c| c.test_files.clear()).await;
    let t0 = l.done(&[a(HOOK)]).await;
    let t1 = l.done(&[m(APP), m("tests/a.rs")]).await;
    let risky = "riskyPath:approve[.husky/pre-commit]";
    assert_eq!(reasons(&l.card()), [risky]);
    let floors = (l.floor_of(&t0), l.floor_of(&t1));

    l.config(|c| c.test_files = vec!["tests/**".to_owned()])
        .await;
    let r = l.click().await;
    assert_eq!(r, on_card(&[&t0, &t1], &l.card()));
    let tests = "testChange:approve[tests/a.rs]";
    assert_eq!(reasons(&l.card()), [tests, risky]);

    l.config(|c| c.critical_paths.push(APP.to_owned())).await;
    l.click().await;
    let critical = "criticalPath:inspect[src/app.rs]";
    assert_eq!(level(&l.card()), "inspect");
    assert_eq!(reasons(&l.card()), [critical, tests, risky]);

    l.config(|c| c.review_minimum = ReviewLevel::Inspect).await;
    l.click().await;
    let minimum = "minimum:inspect(inspect)";
    assert_eq!(reasons(&l.card()), [critical, tests, risky, minimum]);

    l.config_outside("\"tests/**\"", "\"spec/**\"");
    l.click().await;
    let held = "configHeld:approve(changedOutside)";
    assert_eq!(
        reasons(&l.card()),
        [critical, tests, risky, held, minimum],
        "the acknowledged lists while held"
    );
    assert_eq!(l.cards().len(), 6);
    assert_eq!((l.floor_of(&t0), l.floor_of(&t1)), floors);
    assert_eq!(l.trail(), Vec::<String>::new());
    l.audit().await;
}

/// T-O6-42 c, 45 b, 52 e, f (U2, U3, K2, N2, O6-Q5): taking a path off the critical list never loosens a held task: the stored path keeps its reason and its flagged section, beside what matches today.
#[tokio::test]
async fn t42_a_shorter_list_never_loosens() {
    let l = L::new("42c").await;
    let t1 = l.done(&[m(LOGIN), m(APP)]).await;
    let first = l.card();
    l.config(|c| c.critical_paths.clear()).await;
    assert_eq!(l.click().await, on_card(&[&t1], &first), "the card stands");
    let r = l.answer(&id(&first), "bringBack", Some(&["diff"])).await;
    assert_eq!(reason(&r), Some("sectionsNotOpened"), "{r}");
    l.config(|c| c.critical_paths = vec![APP.to_owned()]).await;
    l.click().await;
    let card = l.card();
    assert_eq!(
        reasons(&card),
        ["criticalPath:inspect[src/app.rs src/auth/login.rs]"]
    );
    assert_eq!(
        sections(&card),
        ["criticalPaths*[src/app.rs src/auth/login.rs]"]
    );

    let l = L::new("45b").await;
    let t1 = l.abandoned(&[m(LOGIN)]).await;
    l.config(|c| c.critical_paths.clear()).await;
    let r = l.click().await;
    let card = l.card();
    assert_eq!(r, on_card(&[&t1], &card));
    assert_eq!(level(&card), "inspect");
    assert_eq!(sections(&card), ["criticalPaths*[src/auth/login.rs]"]);
    l.audit().await;
}

/// T-O6-43 (U2 "Reasons"): the union's reasons in the table's order, each row and detail once, paths united in change order, one `agent` reason at the highest level asked.
#[tokio::test]
async fn t43_merged_reasons() {
    let l = L::with("43", |c| c.review_minimum = ReviewLevel::Approve).await;
    let t1 = l
        .closing(vec![
            calls(&[m(TOKEN), a(HOOK)]),
            calls(&[fin_as("one", "approve", "a")]),
        ])
        .await;
    let t2 = l
        .close_with(
            &[m(LOGIN), sh("rm .husky/pre-commit")],
            fin_as("two", "inspect", "b"),
        )
        .await;
    assert_eq!(
        l.floor_of(&t1).1,
        [
            "criticalPath:inspect[src/auth/token.rs]",
            "riskyPath:approve[.husky/pre-commit]",
            "agent:approve(approve)",
            "minimum:approve(approve)"
        ]
    );
    let card = l.card();
    assert_eq!(card["taskIds"], json!([t1, t2]));
    assert_eq!(
        reasons(&card),
        [
            "criticalPath:inspect[src/auth/login.rs src/auth/token.rs]",
            "riskyPath:approve[.husky/pre-commit]",
            "agent:inspect(inspect)",
            "minimum:approve(approve)"
        ],
        "a stored path the change no longer has stays in the reason"
    );
    assert_eq!(
        sections(&card),
        ["criticalPaths*[src/auth/login.rs src/auth/token.rs]"],
        "and is in no section"
    );
    assert_eq!(card["riskyPaths"], json!([]));
    l.audit().await;
}

/// A shell command that writes `text` to `n` files `<dir>/<prefix>000` and up.
fn many(dir: &str, prefix: &str, n: usize, text: &str) -> Value {
    sh(&format!(
        "mkdir -p {dir}; for i in $(seq -f %03g 0 {}); do echo {text} > {dir}/{prefix}$i; done",
        n - 1
    ))
}

/// T-O6-43 (U2, item 34): merged paths are cut again at 100; what was left out is counted from the united list, and never as a sum of two cut lists that may share their paths.
#[tokio::test]
async fn t43_cut_again() {
    let clear = |c: &mut svapna_protocol::ProjectConfig| c.critical_paths.clear();
    let l = L::new("43c").await;
    l.done(&[many("src/auth/p", "a", 60, "1")]).await;
    l.done(&[many("src/auth/p", "b", 60, "1")]).await;
    l.config(clear).await;
    l.click().await;
    let reason = &l.card()["reasons"][0];
    let named = words(&reason["paths"]);
    assert_eq!((named.len(), &reason["omitted"]), (100, &json!(20)));
    assert!(named.is_sorted(), "change order: {named:?}");
    assert_eq!(named[0], "src/auth/p/a000");

    let l = L::new("43d").await;
    l.done(&[many("src/auth/p", "a", 150, "1")]).await;
    l.done(&[many("src/auth/p", "a", 150, "2")]).await;
    l.config(clear).await;
    l.click().await;
    let reason = &l.card()["reasons"][0];
    assert_eq!(words(&reason["paths"]).len(), 100);
    assert_eq!(reason["omitted"], 50, "never 100");
    l.audit().await;
}

/// T-O6-44 (U2, U4, O2 E2): a card's base is the install commit, or the last commit brought back, so what the install changed is in no reason, no section and no write.
#[tokio::test]
async fn t44_the_install_is_never_read() {
    let l = L::with("44", |c| {
        c.critical_paths.push("Cargo.lock".to_owned());
        c.install = "echo installed > Cargo.lock".to_owned();
    })
    .await
    .and_chat()
    .await;
    l.at(1);
    let clone = l.chat().clone.clone();
    let installed = tip(&clone);
    assert_eq!(gout(&clone, &["show", "HEAD:Cargo.lock"]), "installed");
    let t1 = l.done(&[m(APP)]).await;
    assert_eq!(l.floor_of(&t1).0, "auto");
    assert_eq!(l.brought(), [vec![t1]]);
    assert_eq!(l.text("Cargo.lock").as_deref(), Some("v1\n"));
    let base = tip(&clone);
    assert_ne!(base, installed);
    l.done(&[m(TOKEN)]).await;
    assert_eq!(l.card()["baseCommit"], json!(base));

    let l = l.and_chat().await;
    l.at(2);
    let installed = tip(&l.chat().clone);
    l.done(&[m(LOGIN)]).await;
    let card = l.card();
    assert_eq!(card["baseCommit"], json!(installed));
    assert_eq!(card["headCommit"], json!(tip(&l.chat().clone)));
    assert_eq!(sections(&card), ["criticalPaths*[src/auth/login.rs]"]);
    l.at(0);
    l.done(&[m(LOGIN)]).await;
    let took = l
        .trecs("caughtUp")
        .pop()
        .expect("it took the first work in");
    assert_eq!(took["changed"], json!([APP]), "{took}");
    assert_eq!(
        l.card()["baseCommit"],
        took["base"],
        "a chat from before the install"
    );
    l.audit().await;
}

/// T-O6-45 a, c, d (U3, U5, I8, O6-Q15): an abandoned task's floor is stored at its close with no card; its card comes with the click, or with a later close.
#[tokio::test]
async fn t45_abandoned_tasks() {
    let l = L::new("45").await;
    let before = l.snap();
    let t1 = l.abandoned(&[m(LOGIN)]).await;
    assert_eq!(l.floor_of(&t1).0, "inspect");
    assert!(l.cards().is_empty() && l.trail().is_empty());
    let r = l.click().await;
    let card = l.card();
    assert_eq!(r, on_card(&[&t1], &card));
    assert_eq!(l.snap(), before);
    let r = l
        .answer(&id(&card), "bringBack", Some(&["criticalPaths"]))
        .await;
    assert_eq!(r["result"], brought(&[&t1]), "{r}");

    let t2 = l.abandoned(&[m(APP)]).await;
    assert_eq!(l.floor_of(&t2).0, "auto");
    assert_eq!(l.text(APP).as_deref(), Some("v1\n"));
    assert_eq!(l.click().await, brought(&[&t2]));
    assert_eq!(l.cards().len(), 1);

    let t3 = l.abandoned(&[m(TOKEN)]).await;
    let t4 = l.done(&[m(UTIL)]).await;
    let card = l.card();
    assert_eq!(card["taskIds"], json!([t3, t4]));
    assert_eq!(level(&card), "inspect");
    l.audit().await;
}

/// T-O6-46 (U4, N7, A3): a card's Bring back writes its own tasks, never one closed after it.
#[tokio::test]
async fn t46_never_a_later_task() {
    let l = L::new("46").await;
    let t1 = l.done(&[m(LOGIN), m(UTIL)]).await;
    let t2 = l.abandoned(&[ed(UTIL, "v2", "v3"), m(APP)]).await;
    assert_eq!(l.cards().len(), 1, "no card at an abandoned close");
    assert_eq!(l.bring().await, brought(&[&t1]));
    assert_eq!(l.text(UTIL).as_deref(), Some("v2\n"));
    assert_eq!(l.text(APP).as_deref(), Some("v1\n"));
    assert_eq!(l.click().await, brought(&[&t2]));
    assert_eq!(l.text(UTIL).as_deref(), Some("v3\n"));
    l.audit().await;
}

/// T1 on a hook and `src/app.rs`, its card answered Bring back and then held `clash`.
async fn answered_and_held(label: &str) -> (L, String) {
    let l = L::new(label).await;
    let t1 = l.done(&[a(HOOK), m(APP)]).await;
    l.user(APP, "mine\n");
    let r = l.bring().await;
    assert_eq!(
        r,
        json!({ "taskIds": [t1], "broughtBack": false, "reason": "clash" })
    );
    (l, t1)
}

/// T-O6-47 answered, and with the minimum raised (U5, A5, A3b): an answered task needs no new card while it waits.
#[tokio::test]
async fn t47_answered() {
    for raised in [false, true] {
        let (l, t1) = answered_and_held(if raised { "47r" } else { "47" }).await;
        if raised {
            l.config(|c| c.review_minimum = ReviewLevel::Inspect).await;
        }
        assert_eq!(l.click().await["reason"], "clash");
        l.user(APP, "v1\n");
        assert_eq!(l.click().await, brought(&[&t1]));
        assert_eq!((l.cards().len(), l.trecs("reviewAnswered").len()), (1, 1));
        assert!(l.text(HOOK).is_some());
        l.audit().await;
    }
}

/// T-O6-47 newly risky (U5, A5, U7): a risky path outside the answer's own needs a new card.
#[tokio::test]
async fn t47_newly_risky() {
    let (l, t1) = answered_and_held("47n").await;
    l.user(APP, "v1\n");
    l.hooks("src");
    let before = l.snap();
    let r = l.click().await;
    let card = l.card();
    assert_eq!(r, on_card(&[&t1], &card));
    assert_eq!(l.cards().len(), 2);
    assert_eq!(card["riskyPaths"], json!([HOOK, APP]));
    assert_eq!(l.snap(), before);
    l.audit().await;
}

/// T-O6-47 answered then kept (U5, A5, Q5): a later Keep uncovers the task.
#[tokio::test]
async fn t47_kept_after_the_answer() {
    let (l, t1) = answered_and_held("47k").await;
    let t2 = l.done(&[m(UTIL)]).await;
    l.keep().await;
    l.user(APP, "v1\n");
    let before = l.snap();
    let r = l.click().await;
    assert_eq!(l.cards().len(), 3);
    assert_eq!(r, on_card(&[&t1, &t2], &l.card()));
    assert_eq!(l.snap(), before);
    l.audit().await;
}

/// T-O6-47 held, stale and stale sections (U5, Q10, P5): a click keeps the pending card only while a new one would say the same.
#[tokio::test]
async fn t47_pending_or_stale() {
    let l = L::new("47p").await;
    let t1 = l.done(&[a(HOOK), m(APP)]).await;
    let c1 = l.card();
    for _ in 0..2 {
        assert_eq!(l.click().await, on_card(&[&t1], &c1));
    }
    assert_eq!(l.cards().len(), 1);
    l.config(|c| c.check_config = vec![APP.to_owned()]).await;
    let r = l.click().await;
    let c2 = l.card();
    assert_ne!(c2["cardId"], c1["cardId"]);
    assert_eq!(r, on_card(&[&t1], &c2));
    assert!(
        sections(&c2).contains(&"testsAndCheckConfig[src/app.rs]".to_owned()),
        "{c2}"
    );
    l.config(|c| c.review_minimum = ReviewLevel::Inspect).await;
    let r = l.click().await;
    let c3 = l.card();
    assert_eq!(r, on_card(&[&t1], &c3));
    assert_eq!((l.cards().len(), level(&c3)), (3, "inspect".to_owned()));
    let r = l.answer(&id(&c2), "bringBack", None).await;
    assert_eq!(reason(&r), Some("unknownCard"), "{r}");
    l.audit().await;
}

/// T-O6-47 (P2.8 H3): the click's errors come before the review: nothing waiting, a run going, no clone.
#[tokio::test]
async fn t47_the_clicks_errors() {
    let l = L::new("47e").await;
    let r = l.act("bringBack").await;
    assert_eq!(reason(&r), Some("noTaskToBringBack"), "{r}");
    l.done(&[m(LOGIN)]).await;
    let hold = gate();
    let sent = l.g.d.tt.model_requests().len();
    let mut run = l.listen().await;
    l.g.d
        .tt
        .push(say("held").with_step(0, Step::Gate(hold.clone())));
    l.g.d.send(&mut run, l.id(), "go").await;
    eventually("the held call", || l.g.d.tt.model_requests().len() > sent).await;
    let r = act(&mut l.g.d.client().await, "bringBack", l.id()).await;
    assert_eq!(reason(&r), Some("chatBusy"), "{r}");
    hold.add_permits(1);
    l.g.d.collect(&mut run, l.id()).await;
    let mut c = l.g.d.client().await;
    let (ro, _) = new_chat(&mut c, &l.g.w.plain).await;
    assert!(clone_of(&l.g.d, &ro).await.is_none());
    let r = act(&mut c, "bringBack", &ro).await;
    assert_eq!(reason(&r), Some("readOnly"), "{r}");
    let answer = json!({ "chatId": ro, "cardId": l.card()["cardId"], "answer": "keep" });
    let r = c.call("review.answer", answer).await;
    assert_eq!(reason(&r), Some("unknownCard"), "{r}");
}

/// T-O6-48 a to d (U2's third term, U6, A6, R4): a card the user was shown and didn't bring back keeps the union up after the list edit that made it is undone.
#[tokio::test]
async fn t48_a_shown_card_keeps_the_union_up() {
    for kept in [true, false] {
        let l = L::new(if kept { "48" } else { "48p" }).await;
        let t1 = l.done_over(&[m(APP)], |l| l.user(APP, "mine\n")).await;
        assert_eq!(l.trail(), ["held clash"]);
        l.user(APP, "v1\n");
        l.config(|c| c.critical_paths.push(APP.to_owned())).await;
        l.click().await;
        let first = l.card();
        assert_eq!(reasons(&first), ["criticalPath:inspect[src/app.rs]"]);
        if kept {
            l.keep().await;
        }
        l.config(|c| {
            c.critical_paths.pop();
        })
        .await;
        if !kept {
            assert_eq!(l.click().await, on_card(&[&t1], &first));
            assert_eq!(l.cards().len(), 1);
        }
        let l = l.restart().await;
        let before = l.snap();
        let t2 = l.done(&[m(UTIL)]).await;
        let card = l.card();
        assert_eq!(card["taskIds"], json!([t1, t2]));
        assert_eq!(level(&card), "inspect");
        assert_eq!(reasons(&card), ["criticalPath:inspect[src/app.rs]"]);
        assert_eq!(
            sections(&card),
            ["criticalPaths*[src/app.rs]", "rest[src/util.rs]"]
        );
        assert_eq!(l.snap(), before);
        assert_eq!(l.bring().await, brought(&[&t1, &t2]));
        let cards = l.cards().len();
        let t3 = l.done(&[m("README.md")]).await;
        assert_eq!(l.brought().last(), Some(&vec![t3]));
        assert_eq!(l.cards().len(), cards, "nothing left to hold it");
        l.done(&[ed(APP, "v2", "v3"), a(".husky/x")]).await;
        assert_eq!(
            sections(&l.card()),
            ["riskyPaths[.husky/x]", "rest[src/app.rs]"],
            "item 49: the old card's section went with it"
        );
        l.audit().await;
    }
}

/// T-O6-41, 48 (U2, item 35): a card raised by `reviewMinimum` alone stands after the setting is lowered, and a restart neither repeats nor drops it.
#[tokio::test]
async fn t48_a_lowered_minimum() {
    let l = L::with("48m", |c| c.review_minimum = ReviewLevel::Approve).await;
    let t1 = l.done(&[m(APP)]).await;
    let card = l.card();
    assert_eq!(reasons(&card), ["minimum:approve(approve)"]);
    l.config(|c| c.review_minimum = ReviewLevel::Auto).await;
    let l = l.restart().await;
    assert_eq!(l.click().await, on_card(&[&t1], &card));
    assert_eq!(l.cards().len(), 1);
    l.audit().await;
}
