//! The memory tools at the task's own commit (PN3, MN3, UH1, UH4): T-M3-09, 10, 11 and 19.

use serde_json::{Value, json};
use svapna_memory::{LiveRef, StateName, WriteInputs};

use crate::build::fields;
use crate::fix::*;
use crate::support::{Step, gate, say, turn};
use crate::t::*;
use crate::w::*;

fn retitled(tree: &crate::build::Files, title: &str) -> crate::build::Files {
    tree.with(|t| {
        t.edit("PA/nodes/0d4vh8tr", |n| {
            title.clone_into(&mut n.title);
            n.body = format!("{title}\n");
        });
    })
}

/// T-M3-09 (PN3, MN3, Q15, M3-A5): whatever is written meanwhile, a task's calls answer from the commit it opened on, over its runs and a restart; the next task has the new one.
#[tokio::test(flavor = "multi_thread")]
async fn t09_the_tools_keep_the_commit() {
    let w = W::holding("tools-pinned", &mem_c(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let one = retitled(&mem_c(), "EDITED one");
    let two = one.with(|t| {
        t.unlink(A2);
        t.bury("PA/nodes/5b1n0wqe");
    });
    let three = two.with(|t| {
        t.add("PA/nodes/n5p6q7r8", fields("EDITED new", "s", "w"));
        t.root("PA", [A1, A3, "n5p6q7r8"]);
    });
    let four = three.with(|t| {
        let first = mem_c().node("PA/nodes/0d4vh8tr");
        t.edit("PA/nodes/0d4vh8tr", |n| {
            n.title = first.title;
            n.body = first.body;
        });
    });
    let turns: [&[Value]; 5] = [
        &[mo(A1), mo(A2)],
        &[mo(A1)],
        &[mo(A2)],
        &[mo("n5p6q7r8"), ma(&["n5p6q7r8"])],
        &[mo(A1), mo(A2)],
    ];
    let got = staged(&w, &mut c, &chat, &turns, |n| {
        match n {
            1 => w.edit(&mem_c(), &one),
            2 => w.edit(&one, &two),
            3 => w.edit(&two, &three),
            4 => w.edit(&three, &four),
            _ => return,
        };
    })
    .await;
    let start = w.sm(&chat);
    let (full, bare) = (&got[0], &got[1]);
    assert!(full.outcome == "ok" && bare.outcome == "ok");
    assert_eq!((&got[2].text, &got[3].text), (&full.text, &bare.text));
    assert_eq!(got[4].answer(), ("error", NONE));
    assert_eq!(got[5].memory["refused"][0]["reason"], "unknown");
    assert_eq!((&got[6].text, &got[7].text), (&full.text, &bare.text));

    let edited = retitled(&four, "EDITED last");
    w.edit(&four, &edited);
    let w = w.restart(&Opts::default()).await;
    let mut c = w.client().await;
    let again = calls_and_fin(&w, &mut c, &chat, &[&[mo(A2), mo(A1)]]).await;
    assert_eq!((&again[0].text, &again[1].text), (&bare.text, &full.text));
    let requests = w.tt.model_requests();
    for req in &requests {
        assert_eq!(sys(req), sys(&requests[0]));
        let body = req.body.to_string();
        assert!(!body.contains("EDITED"), "{body}");
    }
    assert_eq!(w.sm(&chat), start);
    assert_eq!(w.starts(&chat).len(), 1);

    let next = calls(&w, &mut c, &chat, &[&[mo(A1), mo(A2), mo("n5p6q7r8")]]).await;
    assert!(next[0].text.contains("EDITED last"));
    assert_eq!(next[1].answer(), ("error", NONE));
    assert!(next[2].text.contains("EDITED new"));
    assert_eq!(w.sm(&chat)["commit"], json!(w.head().to_string()));
    w.stop().await;
}

/// T-M3-10 (PN3, UH1, N9): a hold, an acknowledge, a revert and a packing change nothing of what an open task reads; new tasks open on the commit of the moment.
#[tokio::test(flavor = "multi_thread")]
async fn t10_through_a_hold_and_its_ends() {
    let w = W::holding("through", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let other = w.chat(&mut c, "pa").await;
    let first = w.head();
    calls(&w, &mut c, &chat, &[&[mo(A1)]]).await;

    let (one, two) = (
        retitled(&mem(), "OUTSIDE one"),
        retitled(&mem(), "OUTSIDE two"),
    );
    let moved = LiveRef::At(outside(w.lab(), first, &mem(), &one));
    w.task(&mut c, &other).await;
    assert_eq!(
        w.sm(&other),
        shown("held", first, &[U1, U2], &[A1, A3], false)
    );
    calls(&w, &mut c, &chat, &[&[mo(A1)]]).await;

    let taken = w
        .repo()
        .acknowledge(moved, Some(first), &WriteInputs::default());
    let taken = taken.expect("the acknowledge");
    calls(&w, &mut c, &chat, &[&[mo(A1)]]).await;
    w.task(&mut c, &other).await;
    assert_eq!(w.sm(&other)["commit"], json!(taken.to_string()));

    let moved = LiveRef::At(outside(w.lab(), taken, &one, &two));
    let status = w.repo().recheck(None);
    assert_eq!(status.state, StateName::Held);
    let turns: [&[Value]; 3] = [&[mo(A1)], &[mo(A1)], &[mo(A1)]];
    staged(&w, &mut c, &chat, &turns, |n| match n {
        1 => w.repo().revert(moved, Some(taken)).expect("the revert"),
        2 => w.repo().gc().expect("the packing"),
        _ => {}
    })
    .await;
    w.task(&mut c, &other).await;
    assert_eq!(w.sm(&other)["commit"], json!(taken.to_string()), "reverted");
    assert_eq!(w.sm(&other)["state"], "ok");

    let got = results(&w, &chat);
    assert_eq!(got.len(), 6);
    assert!(
        got.iter().all(|g| g.answer() == ("ok", OPEN_FULL)),
        "{got:#?}"
    );
    assert_eq!(w.sm(&chat)["commit"], json!(first.to_string()));
    assert_eq!(w.starts(&chat).len(), 1);
    w.stop().await;
}

/// T-M3-11 (PN3, MN3, IF4): of two tasks on two commits, running at once, each call reads its own task's.
#[tokio::test(flavor = "multi_thread")]
async fn t11_two_tasks_two_commits() {
    let w = W::holding("two-pins", &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    let mut b = w.client().await;
    let (one, two) = (w.chat(&mut a, "pa").await, w.chat(&mut b, "pa").await);
    let mut gates = Vec::new();
    let next = |parts: &[Value]| {
        let open = gate();
        let step = Step::Gate(std::sync::Arc::clone(&open));
        w.tt.push(turn(parts, "STOP").with_step(0, step));
        open
    };
    gates.push(next(&[mo(A1)]));
    assert!(w.d().send(&mut a, &one, "go").await.get("result").is_some());
    until("the first task's request", || {
        w.tt.model_requests().len() == 1
    })
    .await;
    w.edit(&mem(), &retitled(&mem(), "SECOND"));
    gates.push(next(&[mo(A1)]));
    assert!(w.d().send(&mut b, &two, "go").await.get("result").is_some());
    until("the second task's request", || {
        w.tt.model_requests().len() == 2
    })
    .await;
    for n in 0..6 {
        if n < 4 {
            gates.push(next(&[mo(A1)]));
        } else {
            w.tt.push(say("ok"));
        }
        gates[n].add_permits(1);
        until("the next request", || w.tt.model_requests().len() == n + 3).await;
    }
    w.quiet().await;
    let (of_one, of_two) = (results(&w, &one), results(&w, &two));
    assert_eq!((of_one.len(), of_two.len()), (3, 3));
    assert!(of_one.iter().all(|g| g.answer() == ("ok", OPEN_FULL)));
    assert!(
        of_two
            .iter()
            .all(|g| g.outcome == "ok" && g.text.contains("SECOND"))
    );
    assert_ne!(w.sm(&one)["commit"], w.sm(&two)["commit"]);
    w.stop().await;
}

/// T-M3-19 (UH4, UH6): in a run whose section came too late, the tools are there and read the task's commit once memory answers.
#[tokio::test(flavor = "multi_thread")]
async fn t19_the_tools_without_the_section() {
    let w = W::holding("late-section", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let first = w.run(&mut c, &chat).await;
    w.steps.hold("PA/0d4vh8tr");
    let turns: [&[Value]; 2] = [&[mo(A1)], &[ma(&[A1, U1])]];
    let got = staged(&w, &mut c, &chat, &turns, |n| {
        if n == 0 {
            w.steps.release();
        }
    })
    .await;
    assert_eq!(got[0].answer(), ("ok", OPEN_FULL));
    assert_eq!(got[1].text, format!("{A1}: recorded\n{U1}: recorded"));
    let late = w.tt.model_requests()[1].clone();
    assert_eq!(slot(&late), None);
    assert_eq!(late.body["tools"], first.body["tools"]);
    assert_eq!(sys(&w.run(&mut c, &chat).await), sys(&first));
    w.stop().await;
}
