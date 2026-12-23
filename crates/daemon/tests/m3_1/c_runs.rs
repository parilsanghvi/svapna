//! The section in each run of a task and from task to task (PN3, PN8, RS7, RS8): T-M3-09, 18, 19, 26, 27 and 31.

use std::time::Duration;

use serde_json::json;
use svapna_agent::cancel::CancelToken;
use svapna_agent::memory::{MemorySource, StartMemory, section_again};
use svapna_memory::{LiveRef, StateName, WriteInputs};

use crate::fix::*;
use crate::h::{move_to, remove_folder};
use crate::nodes::PA;
use crate::support::{Client, Req, Step, c3_plus, gate, say};
use crate::w::*;

/// Starts a run, stops it while the model answers, and gives its request.
async fn stopped_run(w: &W, c: &mut Client, chat: &str) -> Req {
    let before = w.tt.model_requests().len();
    w.tt.push(say("never").with_step(0, Step::Gate(gate())));
    let sent = w.d().send(c, chat, "go").await;
    assert!(sent.get("result").is_some(), "{sent}");
    until("the request", || w.tt.model_requests().len() > before).await;
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert_eq!(r["result"], json!({}), "{r}");
    w.d().collect(c, chat).await;
    w.quiet().await;
    w.tt.model_requests()[before].clone()
}

/// T-M3-09, 18 (PN3, PN8, RS7): every run of a task has its first section, whatever is written meanwhile, and the next task has the new one.
#[tokio::test(flavor = "multi_thread")]
async fn t09_t18_one_commit_for_the_task() {
    let w = W::holding("pinned", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let first = stopped_run(&w, &mut c, &chat).await;
    let start = w.sm(&chat);
    assert_eq!(slot(&first), Some(mem_in_pa()));

    let turned = mem().with(|t| t.root("PA", [A3, U2, A1]));
    w.edit(&mem(), &turned);
    let edited = turned.with(|t| {
        t.edit("PA/nodes/9c3t6fyz", |n| n.title = "EDITED".to_owned());
        t.root("user", [U1]);
        t.root("PA", [A3, A1]);
        t.bury("user/nodes/p8d2r7wc");
    });
    w.edit(&turned, &edited);
    let second = stopped_run(&w, &mut c, &chat).await;
    c3_plus(&first.body, &second.body, "a continue");
    let gone = edited.with(|t| {
        t.root("PA", [A3]);
        t.unlink(A1);
        t.bury("PA/nodes/0d4vh8tr");
        t.bury("PA/nodes/5b1n0wqe");
    });
    w.edit(&edited, &gone);
    let w = w.restart(&Opts::default()).await;
    let mut c = w.client().await;
    let third = w.run(&mut c, &chat).await;
    c3_plus(&second.body, &third.body, "after a restart");
    let last = w.task(&mut c, &chat).await;
    for (what, req) in [
        ("continued", &second),
        ("restarted", &third),
        ("last", &last),
    ] {
        assert_eq!(sys(req), sys(&first), "{what}");
        assert_eq!(req.body["tools"], first.body["tools"], "{what}");
    }
    assert_eq!(w.sm(&chat), start);
    assert_eq!(w.starts(&chat).len(), 1);

    let next = w.task(&mut c, &chat).await;
    let user = lines(&gone, &["user/nodes/7k2m9qxa"]);
    let project = lines(&gone, &["PA/nodes/9c3t6fyz"]);
    assert_eq!(slot(&next), Some(body(&user, &project, false)));
    let want = shown("ok", w.head(), &[U1], &[A3], false);
    assert_eq!(w.sm(&chat), want, "the next task's own pin");
    w.stop().await;
}

/// T-M3-18 (PN8, RS8): a later run never shows more than the first; a smaller budget cuts that run further, and the record stays.
#[tokio::test(flavor = "multi_thread")]
async fn t18_the_budget_changes_between_runs() {
    let w = W::holding("budgets", &mem(), &with_budget(218)).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let first = w.run(&mut c, &chat).await;
    let user = lines(&mem(), &["user/nodes/7k2m9qxa", "user/nodes/p8d2r7wc"]);
    let project = lines(&mem(), &["PA/nodes/0d4vh8tr"]);
    let cut_once = body(&user, &project, true);
    assert_eq!(slot(&first), Some(cut_once.clone()));
    let start = shown("ok", w.head(), &[U1, U2], &[A1], true);
    assert_eq!(w.sm(&chat), start);

    for (what, budget, want) in [
        ("raised", 2_000, Some(cut_once.clone())),
        ("lowered", 190, Some(body(&user, &[], true))),
        ("lowered to nothing", 1, None),
    ] {
        let got = run_with_budget(&w, &chat, budget).await;
        assert_eq!(got, want, "{what}");
    }
    let w = w.restart(&with_budget(218)).await;
    let mut c = w.client().await;
    assert_eq!(
        slot(&w.run(&mut c, &chat).await),
        Some(cut_once),
        "set back"
    );
    assert_eq!(w.sm(&chat), start);
    assert_eq!(w.starts(&chat).len(), 1);
    w.stop().await;
}

/// The section a copy of this home sends in the chat's next run at another budget.
async fn run_with_budget(w: &W, chat: &str, budget: u64) -> Option<String> {
    w.quiet().await;
    let after = w.crashed(&with_budget(budget)).await;
    let mut c = after.client().await;
    let start = after.sm(chat);
    let got = slot(&after.run(&mut c, chat).await);
    assert_eq!(after.sm(chat), start, "{budget}: the record stays");
    after.stop().await;
    got
}

/// T-M3-19 (PN8, UH4, PN4): a later run whose reads pass the bound goes on without the section, and the one after has it again.
#[tokio::test(flavor = "multi_thread")]
async fn t19_a_later_run_past_the_bound() {
    let w = W::holding("later", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let first = w.run(&mut c, &chat).await;
    let start = w.sm(&chat);
    w.steps.hold("PA/0d4vh8tr");
    let second = w.run(&mut c, &chat).await;
    assert_eq!(sys(&second), prompt(), "past the bound");
    assert_eq!(second.body["tools"], first.body["tools"]);
    w.steps.release();
    let third = w.run(&mut c, &chat).await;
    assert_eq!(sys(&third), sys(&first));
    assert_eq!(w.sm(&chat), start);
    assert_eq!(w.starts(&chat).len(), 1);
    assert_eq!(w.repo().status().state, StateName::Ok);
    w.stop().await;
}

/// T-M3-19 (UH4): a later run whose memory can't be read, or whose commit is gone, goes on without the section.
#[tokio::test(flavor = "multi_thread")]
async fn t19_a_later_run_without_memory() {
    let w = W::holding("later-gone", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let first = w.run(&mut c, &chat).await;
    let start = w.sm(&chat);
    let stopped = w.stop().await;
    let repo = stopped.lab.repo();
    let aside = stopped.lab.dir.join("aside.git");
    move_to(&repo, &aside);
    let w = stopped.on(&Opts::default()).await;
    let mut c = w.client().await;
    assert_eq!(sys(&w.run(&mut c, &chat).await), prompt());
    let stopped = w.stop().await;
    if repo.exists() {
        remove_folder(&repo);
    }
    move_to(&aside, &repo);
    let w = stopped.on(&Opts::default()).await;
    let mut c = w.client().await;
    assert_eq!(sys(&w.run(&mut c, &chat).await), sys(&first));
    assert_eq!(w.sm(&chat), start);
    w.stop().await;
}

/// T-M3-19 (UH4, UH8): with an object broken, and after memory was started fresh, the task goes on without the section, and the next task has the new memory.
#[tokio::test(flavor = "multi_thread")]
async fn t19_after_memory_was_started_fresh() {
    let w = W::holding("later-fresh", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.run(&mut c, &chat).await;
    let start = w.sm(&chat);
    let stopped = w.stop().await;
    let lab = &stopped.lab;
    let at = format!("projects/{PA}/nodes/0d4vh8tr.md");
    let good = lab.id_at(lab.mem.commit, &at);
    lab.put_in_place_of(good, lab.object("blob", b"NODE-TEXT-FAULT"));
    let w = stopped.on(&Opts::default()).await;
    let mut c = w.client().await;
    assert_eq!(w.repo().status().state, StateName::Unavailable);
    assert_eq!(sys(&w.run(&mut c, &chat).await), prompt(), "broken");
    w.repo().start_fresh().expect("a fresh start");
    assert_eq!(w.repo().status().state, StateName::Ok);
    assert_eq!(sys(&w.run(&mut c, &chat).await), prompt(), "started fresh");
    assert_eq!(sys(&w.task(&mut c, &chat).await), prompt());
    assert_eq!(w.sm(&chat), start, "the open is still on record");
    w.task(&mut c, &chat).await;
    assert_eq!(w.sm(&chat), shown("ok", w.head(), &[], &[], false));
    w.stop().await;
}

/// T-M3-19 (PN4, P1.5 S1): a Stop during a later run's wait ends the run at once, before any model call.
#[tokio::test(flavor = "multi_thread")]
async fn t19_a_stop_during_a_later_runs_wait() {
    let w = W::holding("later-stop", &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    let chat = w.chat(&mut a, "pa").await;
    let first = w.run(&mut a, &chat).await;
    w.steps.hold("PA/0d4vh8tr");
    let mut c = w.c().await;
    let sent = c.say(&chat, "again").await;
    w.steps.held("PA/0d4vh8tr").await;
    let answer = c.answer(sent).await;
    assert!(
        answer.get("result").is_some(),
        "a continue is answered at once"
    );
    let began = std::time::Instant::now();
    assert_eq!(c.on("chat.cancel", &chat).await["result"], json!({}));
    w.quiet().await;
    assert!(began.elapsed() < Duration::from_secs(4));
    assert_eq!(w.tt.model_requests().len(), 1, "no model call");
    w.steps.release();
    let mut b = w.client().await;
    assert_eq!(sys(&w.run(&mut b, &chat).await), sys(&first));
    w.stop().await;
}

/// T-M3-26 (RS7, M3-A4): writes that leave the root entries alone, a hold, an acknowledge, a revert and a restart change no byte from task to task; a new title does, at the next task.
#[tokio::test(flavor = "multi_thread")]
async fn t26_the_same_bytes_from_task_to_task() {
    let mut w = W::holding("same", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let first = w.task(&mut c, &chat).await;
    let mut commits = vec![w.sm(&chat)["commit"].clone()];
    let mut tree = mem();
    let steps: [(&str, crate::build::Edit); 5] = [
        ("no change", |_| {}),
        ("a body", |t| {
            t.edit("PA/nodes/9c3t6fyz", |n| n.body = "new\n".to_owned());
        }),
        ("a title below", |t| {
            t.edit("PA/nodes/5b1n0wqe", |n| n.title = "Renamed".to_owned());
        }),
        ("a new node below", |t| {
            t.add("PA/nodes/n5p6q7r8", crate::build::fields("New", "s", "w"));
            t.join("PA/nodes/9c3t6fyz", crate::build::opens(["n5p6q7r8"]));
        }),
        ("one below less", |t| {
            t.unlink(A4);
            t.bury("PA/nodes/k3m9q2xa");
        }),
    ];
    for (what, change) in steps {
        let next = tree.with(change);
        if next != tree {
            w.edit(&tree, &next);
        }
        tree = next;
        let req = w.task(&mut c, &chat).await;
        assert_eq!(sys(&req), sys(&first), "{what}");
        assert_eq!(req.body["tools"], first.body["tools"], "{what}");
        commits.push(w.sm(&chat)["commit"].clone());
    }
    let mut different = commits.clone();
    different.dedup();
    assert_eq!(different.len(), commits.len() - 1, "a new pin a write");

    let pinned = tree.with(|t| t.edit("PA/nodes/5b1n0wqe", |n| n.pinned = true));
    let trusted = w.head();
    let moved = LiveRef::At(outside(w.lab(), trusted, &tree, &pinned));
    assert_eq!(sys(&w.task(&mut c, &chat).await), sys(&first), "held");
    assert_eq!(w.sm(&chat)["state"], "held");
    w = w.restart(&Opts::default()).await;
    c = w.client().await;
    assert_eq!(sys(&w.task(&mut c, &chat).await), sys(&first), "restarted");
    assert_eq!(w.sm(&chat)["state"], "held");
    w.repo().revert(moved, Some(trusted)).expect("the revert");
    assert_eq!(sys(&w.task(&mut c, &chat).await), sys(&first), "reverted");
    assert_eq!(w.sm(&chat)["state"], "ok");
    let trusted = w.head();
    let moved = LiveRef::At(outside(w.lab(), trusted, &tree, &pinned));
    assert_eq!(sys(&w.task(&mut c, &chat).await), sys(&first), "held again");
    let taken = w
        .repo()
        .acknowledge(moved, Some(trusted), &WriteInputs::default());
    let taken = taken.expect("the acknowledge");
    tree = pinned;
    assert_eq!(
        sys(&w.task(&mut c, &chat).await),
        sys(&first),
        "acknowledged"
    );
    assert_eq!(w.sm(&chat)["commit"], json!(taken.to_string()));

    let titled = tree.with(|t| t.edit("PA/nodes/9c3t6fyz", |n| n.title = "Retitled".to_owned()));
    let open = w.run(&mut c, &chat).await;
    w.edit(&tree, &titled);
    let same = w.task(&mut c, &chat).await;
    assert_eq!(sys(&same), sys(&open), "not before the next task");
    let next = w.task(&mut c, &chat).await;
    assert_ne!(sys(&next), sys(&open));
    assert!(sys(&next).contains("- 9c3t6fyz: Retitled | "));
    w.stop().await;
}

/// T-M3-27, 31 (RS8, RS10): the configured budget is the one used, and one too small for any entry sends no section and stops nothing.
#[tokio::test(flavor = "multi_thread")]
async fn t27_t31_the_configured_budget() {
    let all = mem_in_pa();
    assert_eq!(est(&all), 219);
    for budget in [219, 0, 1, 100] {
        let w = W::holding("budget", &mem(), &with_budget(budget)).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, "pa").await;
        w.tt.push(crate::h24::one("list", &json!({})));
        let req = w.task(&mut c, &chat).await;
        let (want, sm) = if budget == 219 {
            let sm = shown("ok", w.head(), &[U1, U2], &[A1, A3], false);
            (Some(all.clone()), sm)
        } else {
            (None, shown("ok", w.head(), &[], &[], true))
        };
        assert_eq!(slot(&req), want, "{budget}");
        assert_eq!(w.sm(&chat), sm, "{budget}");
        w.stop().await;
    }
}

/// T-M3-19 (PN8, UH4): a record that names a memory its commit doesn't have, or no id or commit at all, gives a later run no section, never a part of one.
#[tokio::test(flavor = "multi_thread")]
async fn t19_a_record_that_cant_be_followed() {
    let u = std::sync::Arc::new(U::of("record", &mem()));
    let start = u.open(PA, 2_000).await.start;
    let lender = std::sync::Arc::clone(&u);
    let source: MemorySource = std::sync::Arc::new(move || Some(lender.lent()));
    let good = serde_json::to_value(&start).expect("json");
    let with = |change: fn(&mut serde_json::Value)| {
        let mut record = good.clone();
        change(&mut record);
        record
    };
    for (what, record, want) in [
        ("as recorded", good.clone(), mem_in_pa()),
        (
            "a missing memory",
            with(|r| r["shown"]["project"][1] = json!("n0n0n0n0")),
            String::new(),
        ),
        (
            "not an id",
            with(|r| r["shown"]["user"][0] = json!("../x")),
            String::new(),
        ),
        (
            "not a commit",
            with(|r| r["commit"] = json!("live")),
            String::new(),
        ),
        (
            "another commit",
            with(|r| r["commit"] = json!("ab".repeat(32))),
            String::new(),
        ),
    ] {
        let start: StartMemory = serde_json::from_value(record).expect("a record");
        let project = svapna_store::ProjectId::parse(PA).expect("a project id");
        let cancel = CancelToken::new();
        let again = section_again(Some(&source), &start, project, 2_000, &cancel).await;
        assert_eq!(again, want, "{what}");
    }
}
