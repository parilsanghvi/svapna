//! Memory held, lost and back while tasks run (UH): T-M3-70 to 75, 77 to 79, 98 and 101.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::memory::{MemorySource, StartMemory};
use svapna_memory::{RepoState, StateName, UnavailableReason};

use crate::build::Files;
use crate::fix::*;
use crate::h::{Lab, put};
use crate::nodes::{PA, Rng};
use crate::r::{MODEL, R, lends};
use crate::support::{Client, call, turn};
use crate::t::*;
use crate::w::*;

const OLD_IDS: [&str; 7] = [A1, A2, A3, A4, U1, U2, U3];

fn none_of(ids: &[&str]) -> Value {
    let one = |id: &&str| json!({ "id": id, "reason": "unavailable" });
    json!(ids.iter().map(one).collect::<Vec<_>>())
}

/// T-M3-70 (UH1, M3-A6): while memory is held, for whatever reason, the section, the tools and an opened memory are the bytes they were, and nothing in the chat says so.
#[tokio::test(flavor = "multi_thread")]
async fn t70_held_from_the_agents_side() {
    type Move = fn(&W) -> Option<String>;
    let rows: [(&str, Move); 4] = [
        ("moved", |w| {
            let edited =
                mem().with(|t| t.edit("PA/nodes/0d4vh8tr", |n| n.title = "Outside".into()));
            Some(outside(w.lab(), w.head(), &mem(), &edited).to_string())
        }),
        ("deleted", |w| {
            std::fs::remove_file(w.lab().live_file()).expect("remove");
            None
        }),
        ("symbolic", |w| {
            put(&w.lab().live_file(), "ref: refs/heads/other\n");
            None
        }),
        ("nowhere", |w| {
            let nowhere = "ab".repeat(w.head().to_string().len() / 2);
            put(&w.lab().live_file(), format!("{nowhere}\n"));
            Some(nowhere)
        }),
    ];
    for (what, change) in rows {
        let w = W::holding("held", &mem(), &Opts::default()).await;
        let mut c = w.client().await;
        let mut seen = Vec::new();
        let head = w.head();
        let mut moved = None;
        for held in [false, true] {
            if held {
                moved = change(&w);
            }
            let chat = w.chat(&mut c, "pa").await;
            let before = w.tt.model_requests().len();
            let turns: [&[Value]; 2] = [&[mo(A1), mo("n0n0n0n0")], &[ma(&[A1, A4])]];
            let got = calls_and_fin(&w, &mut c, &chat, &turns).await;
            let sm = w.sm(&chat);
            assert_eq!(sm["state"], if held { "held" } else { "ok" }, "{what}");
            assert_eq!(sm["commit"], json!(head.to_string()), "{what}");
            assert_eq!(fm(&w, &chat)["state"], sm["state"], "{what}");
            let answers: Vec<_> = got[..3]
                .iter()
                .map(|g| {
                    (
                        g.outcome.clone(),
                        g.text.clone(),
                        g.display.clone(),
                        g.memory.clone(),
                    )
                })
                .collect();
            let requests = w.tt.model_requests().split_off(before);
            let sent: Vec<Value> = requests
                .iter()
                .map(|r| json!([sys(r), r.body["tools"]]))
                .collect();
            for (path, bytes) in crate::support::all_files(&w.d().chat_dir(&chat)) {
                let text = String::from_utf8_lossy(&bytes);
                assert!(!text.contains("Outside"), "{what}: {}", path.display());
                if let Some(moved) = &moved {
                    assert!(!text.contains(moved), "{what}: {}", path.display());
                }
            }
            seen.push((answers, sent));
        }
        assert_eq!(seen[0], seen[1], "{what}");
        w.stop().await;
    }
}

/// T-M3-71 (PN2, UH3, MO5, MA4): held with nothing trusted is an empty memory, not one that isn't available.
#[tokio::test(flavor = "multi_thread")]
async fn t71_held_with_nothing_trusted() {
    let w = W::holding("untrusted", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    calls_and_fin(&w, &mut c, &chat, &[&[mo(A1)]]).await;
    let stopped = w.stop().await;
    std::fs::remove_file(stopped.lab.home.join("memory.state.json")).expect("remove");
    let w = stopped.on(&Opts::default()).await;
    let mut c = w.client().await;
    let turns: [&[Value]; 2] = [&[mo(A1)], &[ma(&[U1, A1])]];
    let got = calls_and_fin(&w, &mut c, &chat, &turns).await;
    let sm = w.sm(&chat);
    assert_eq!(
        (&sm["state"], &sm["offered"]),
        (&json!("held"), &json!(true))
    );
    assert!(sm.get("commit").is_none(), "{sm}");
    assert_eq!(slot(&w.tt.model_requests().pop().expect("one")), None);
    assert_eq!(got[0].answer(), ("error", NONE));
    assert_eq!(got[0].memory["refused"], "unknown");
    let want = format!("{U1}: not recorded\n{A1}: not recorded\n{ONLY}");
    assert_eq!(got[1].answer(), ("ok", want.as_str()));
    for refused in got[1].memory["refused"].as_array().expect("refused") {
        assert_eq!(refused["reason"], "unknown");
    }
    w.stop().await;
}

/// T-M3-72, 57, 85, 98 (UH2, UH3, UH7, RC1, MO8): a task that opened without memory gets one answer from both tools, whatever the reason, with nothing read; an id that names no memory is still that.
#[tokio::test(flavor = "multi_thread")]
async fn t72_opened_without_memory() {
    let reasons = [
        "gitMissing",
        "gitTooOld",
        "guardFailed",
        "repoMissing",
        "newerFormat",
        "corruptObject",
        "readerFailed",
        "startCheckFailed",
        "ioFailed",
        "readFailed",
        "",
    ];
    for reason in reasons {
        let mut record = if reason.is_empty() {
            not_ready()
        } else {
            unavailable(reason)
        };
        record["offered"] = json!(true);
        let start: StartMemory = serde_json::from_value(record).expect("a record");
        let u = Arc::new(U::of("without", &mem()));
        let r = R::with(Some(lends(&u)), PA, &start);
        let turns: [&[Value]; 4] = [
            &[mo(A1)],
            &[noted(&[A1, U1, A1], "a\nb")],
            &[mo("root")],
            &[mo("nonsense!")],
        ];
        let got = r.calls(&turns).await;
        assert_eq!(got[0].answer(), ("ok", OUT), "{reason}");
        assert_eq!(got[0].display, "memory_open 0d4vh8tr");
        let want = json!({ "listed": [], "refused": "unavailable", "model": MODEL });
        assert_eq!(got[0].memory, want, "{reason}");
        assert_eq!(got[1].answer(), ("ok", OUT), "{reason}");
        assert_eq!(got[1].display, "memory_applied: not available");
        let want = json!({ "applied": [], "refused": none_of(&[A1, U1]), "model": MODEL });
        assert_eq!(got[1].memory, want, "{reason}");
        for got in &got[2..] {
            assert_eq!(got.answer(), ("error", NONE), "{reason}");
            assert_eq!(got.display, "memory_open: no such memory");
            assert_eq!(got.memory["refused"], "unknown");
        }
        assert_eq!(u.steps.log(), Vec::<String>::new(), "{reason}");
        for req in r.requests() {
            assert_eq!(sys(&req), prompt(), "{reason}");
            assert_eq!(tool_names(&req), names(true), "{reason}");
        }
    }
}

/// T-M3-98 (IF1, IF4, UH3, TQ8): every way a read can fail is the same answer, and only a file the commit doesn't have is "no such memory".
#[tokio::test(flavor = "multi_thread")]
async fn t98_every_failed_read() {
    let good = U::of("fails", &mem());
    let start = good.open(PA, 2_000).await.start;
    let broken = |state: RepoState| Arc::new(U::on(unrecorded("fails", &mem()), state));
    let mut elsewhere = serde_json::to_value(&start).expect("json");
    elsewhere["commit"] = json!("ab".repeat(good.lab.mem.commit.to_string().len() / 2));
    let elsewhere: StartMemory = serde_json::from_value(elsewhere).expect("a record");
    let live = good.lab.mem.commit;
    let long = vec![b'm'; 64 * 1024];
    let over = good
        .lab
        .raw_commit(good.lab.id_at(live, ""), &[live], &long);
    let mut capped = serde_json::to_value(&start).expect("json");
    capped["commit"] = json!(over.to_string());
    let capped: StartMemory = serde_json::from_value(capped).expect("a record");
    let good = Arc::new(good);
    let late: MemorySource = {
        let u = Arc::new(U::of("fails-late", &mem()));
        Arc::new(move || {
            u.steps
                .before("tree", || std::thread::sleep(Duration::from_millis(5_600)));
            Some(u.lent())
        })
    };
    let rows: [(&str, Option<MemorySource>, StartMemory); 7] = [
        ("no reader", None, start.clone()),
        ("closed", Some(Arc::new(|| None)), start.clone()),
        (
            "unavailable",
            Some(lends(&broken(RepoState::Unavailable {
                reason: UnavailableReason::IoFailed,
            }))),
            start.clone(),
        ),
        ("a commit that isn't there", Some(lends(&good)), elsewhere),
        (
            "a commit whose files aren't all listed",
            Some(lends(&good)),
            capped,
        ),
        ("late", Some(late), start.clone()),
        (
            "a commit from another home",
            Some(lends(&Arc::new(U::of("other", &mem_0())))),
            start,
        ),
    ];
    for (what, source, start) in rows {
        let r = R::with(source, PA, &start);
        let got = r.calls(&[&[mo(A1)], &[ma(&[A1])]]).await;
        for got in &got {
            assert_eq!(got.answer(), ("ok", OUT), "{what}");
        }
        assert_eq!(got[1].memory["refused"], none_of(&[A1]), "{what}");
    }
}

/// T-M3-73, 75 (UH4, UH6, PN8, MA2): memory lost while a task runs gives every later call the one answer, whatever was shown or opened; once it is back the same commit is read again.
#[tokio::test(flavor = "multi_thread")]
async fn t73_t75_lost_and_back() {
    let w = W::holding("lost", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let turns: [&[Value]; 7] = [
        &[mo(A2)],
        &[mo(A1)],
        &[mo(A2)],
        &[ma(&[U1, A2])],
        &[mo(A1)],
        &[mo(A2)],
        &[ma(&[U2])],
    ];
    let got = staged(&w, &mut c, &chat, &turns, |n| match n {
        1 => lose(&w),
        4 => assert_eq!(find(&w), StateName::Ok),
        _ => {}
    })
    .await;
    assert_eq!(got[0].text, OPEN_BARE);
    for got in &got[1..4] {
        assert_eq!(got.answer(), ("ok", OUT));
    }
    assert_eq!(got[3].memory["applied"], json!([]));
    assert_eq!(got[3].memory["refused"], none_of(&[U1, A2]));
    assert_eq!(
        (got[4].text.as_str(), got[5].text.as_str()),
        (OPEN_FULL, OPEN_BARE)
    );
    assert_eq!(got[6].text, format!("{U2}: recorded"));
    let requests = w.tt.model_requests();
    assert!(requests.iter().all(|r| slot(r) == Some(mem_in_pa())));

    lose(&w);
    let lost = calls(&w, &mut c, &chat, &[&[mo(A1)], &[ma(&[U1, A2])]]).await;
    assert!(lost.iter().all(|g| g.answer() == ("ok", OUT)));
    let later = w.tt.model_requests().split_off(requests.len());
    for req in &later {
        assert_eq!(slot(req), None);
        assert_eq!(tool_names(req), names(true));
    }
    assert_eq!(find(&w), StateName::Ok);
    let back = w.tt.model_requests().len();
    calls_and_fin(&w, &mut c, &chat, &[]).await;
    assert_eq!(slot(&w.tt.model_requests()[back]), Some(mem_in_pa()));
    let fm = fm(&w, &chat);
    assert_eq!(fm["state"], "ok");
    let ids = |list: &str| -> Vec<String> {
        let items = fm[list].as_array().expect("a list").iter();
        items
            .map(|item| item["id"].as_str().expect("an id").to_owned())
            .collect()
    };
    assert_eq!(ids("opened"), [A2, A1]);
    assert_eq!(ids("declared"), [U2]);
    assert_eq!(ids("refused"), [U1, A2]);
    w.stop().await;
}

/// T-M3-75 (UH6): a task that opened without memory has none to its end, and a hold found by looking again takes nothing from a running one.
#[tokio::test(flavor = "multi_thread")]
async fn t75_recovery() {
    let w = W::holding("recovery", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    calls_and_fin(&w, &mut c, &chat, &[&[mo(A1)]]).await;
    lose(&w);
    let got = staged(&w, &mut c, &chat, &[&[mo(A1)], &[mo(A1)]], |n| {
        if n == 1 {
            assert_eq!(find(&w), StateName::Ok);
        }
    })
    .await;
    assert!(got.iter().all(|g| g.answer() == ("ok", OUT)));
    assert_eq!(w.sm(&chat)["state"], "unavailable");
    let got = calls_and_fin(&w, &mut c, &chat, &[&[mo(A1)]]).await;
    assert_eq!(got[0].answer(), ("ok", OUT));
    let last = w.tt.model_requests().pop().expect("a request");
    assert_eq!(slot(&last), None);
    assert_eq!(fm(&w, &chat)["opened"], json!([]));
    let got = staged(&w, &mut c, &chat, &[&[mo(A1)], &[mo(A1), ma(&[U1])]], |n| {
        if n == 1 {
            let edited = mem().with(|t| t.edit("PA/nodes/0d4vh8tr", |n| n.pinned = true));
            outside(w.lab(), w.head(), &mem(), &edited);
            let state = w.repo().recheck(Some(crate::h::real_git())).state;
            assert_eq!(state, StateName::Held);
        }
    })
    .await;
    assert_eq!(w.sm(&chat)["state"], "ok");
    assert_eq!(
        (got[0].text.as_str(), got[1].text.as_str()),
        (OPEN_FULL, OPEN_FULL)
    );
    assert_eq!(got[2].text, format!("{U1}: recorded"));
    w.stop().await;
}

/// T-M3-74, 78 (MA2, PN4): when the read a call is judged by fails or is late, none of its ids is recorded, and the same call records them once it can be made.
#[tokio::test(flavor = "multi_thread")]
async fn t74_a_call_is_judged_whole() {
    for late in [false, true] {
        let u = Arc::new(U::of("whole", &mem()));
        let mut r = R::on(&u, PA).await;
        let lent = std::sync::Mutex::new(0);
        r.source = Some(Arc::new(move || {
            let mut lent = lent.lock().expect("lent");
            *lent += 1;
            // The section asks first.
            if *lent == 2 && !late {
                return None;
            }
            if *lent == 2 {
                u.steps
                    .before("tree", || std::thread::sleep(Duration::from_millis(5_600)));
            }
            Some(u.lent())
        }));
        let ids = [U1, A3, A4];
        let got = r.calls(&[&[ma(&ids)], &[ma(&ids)]]).await;
        assert_eq!(got[0].answer(), ("ok", OUT), "{late}");
        assert_eq!(got[0].memory["applied"], json!([]));
        assert_eq!(got[0].memory["refused"], none_of(&ids));
        let want = format!("{U1}: recorded\n{A3}: recorded\n{A4}: not recorded\n{ONLY}");
        assert_eq!(got[1].text, want, "{late}");
        assert_eq!(got[1].memory["applied"].as_array().map(Vec::len), Some(2));
    }
}

/// T-M3-77 (UH8, M1 B7): after memory is started fresh, an open task's commit is gone for good, and the next task has the new memory.
#[tokio::test(flavor = "multi_thread")]
async fn t77_started_fresh() {
    let w = W::holding("fresh", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.run(&mut c, &chat).await;
    let start = w.sm(&chat);
    let turns: [&[Value]; 3] = [&[ma(&[U1])], &[mo(A1)], &[mo(A1)]];
    let got = staged(&w, &mut c, &chat, &turns, |n| {
        if n == 0 {
            lose(&w);
            w.repo().start_fresh().expect("a fresh start");
        }
        if n == 2 {
            let _ = w.repo().recheck(Some(crate::h::real_git()));
        }
        assert_eq!(w.repo().status().state, StateName::Ok);
    })
    .await;
    assert!(got.iter().all(|g| g.answer() == ("ok", OUT)), "{got:#?}");
    assert_eq!(got[0].memory["refused"], none_of(&[U1]));
    let before = w.tt.model_requests().len();
    let got = calls_and_fin(&w, &mut c, &chat, &[&[mo(A1)]]).await;
    assert_eq!(got[0].answer(), ("ok", OUT));
    let later = &w.tt.model_requests()[before];
    assert_eq!(slot(later), None);
    assert_eq!(tool_names(later), names(true));
    assert_eq!(w.sm(&chat), start);
    assert_eq!(w.repo().status().state, StateName::Ok);

    let new = mem_0().with(|t| {
        t.root("user", ["n9p8q7r6"]);
        t.add(
            "user/nodes/n9p8q7r6",
            crate::build::fields("Fresh", "s", "w"),
        );
    });
    let head = w.edit(&mem_0(), &new);
    let got = calls_and_fin(&w, &mut c, &chat, &[&[mo("n9p8q7r6"), mo(U1)]]).await;
    assert_eq!(w.sm(&chat)["commit"], json!(head.to_string()));
    assert!(got[0].text.contains("\nTitle: Fresh\n"), "{}", got[0].text);
    assert_eq!(got[1].text, NONE);
    w.stop().await;
}

/// T-M3-78 (PN4, UH3, MN7): a read held inside a call gives the memory when it goes on in time and the one answer at the bound, and the next call is made as if nothing had been.
#[tokio::test(flavor = "multi_thread")]
async fn t78_the_bound_inside_a_call() {
    let w = W::holding("bound", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    for in_time in [true, false] {
        let chat = w.chat(&mut c, "pa").await;
        w.run(&mut c, &chat).await;
        w.steps.hold("PA/k3m9q2xa");
        w.tt.push(turn(&[mo(A1)], "STOP"));
        w.tt.push(turn(&[mo(A2)], "STOP"));
        w.tt.push(crate::support::say("ok"));
        let sent = w.d().send(&mut c, &chat, "go").await;
        assert!(sent.get("result").is_some(), "{sent}");
        w.steps.held("PA/k3m9q2xa").await;
        let began = Instant::now();
        if in_time {
            tokio::time::sleep(Duration::from_millis(1_000)).await;
        } else {
            until("the call to end", || !results(&w, &chat).is_empty()).await;
            assert!(began.elapsed() > Duration::from_millis(3_500));
        }
        w.steps.release();
        w.d().collect(&mut c, &chat).await;
        let got = results(&w, &chat);
        assert_eq!(got[0].text, if in_time { OPEN_FULL } else { OUT });
        assert_eq!(got[1].text, OPEN_BARE);
        w.quiet().await;
    }
    w.stop().await;
}

/// T-M3-78 (P1.5 S2): a Stop ends a held call at once; the call gets the fixed text of one that didn't run and stores nothing of memory.
#[tokio::test(flavor = "multi_thread")]
async fn t78_a_stop_during_a_held_call() {
    let w = W::holding("stop", &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    let mut quickest = Duration::MAX;
    for part in [mo(A1), ma(&[A1]), mo(A1)] {
        let chat = w.chat(&mut a, "pa").await;
        w.run(&mut a, &chat).await;
        let applied = part["functionCall"]["name"] == "memory_applied";
        let held = if applied { "tree" } else { "PA/k3m9q2xa" };
        let open = crate::support::gate();
        let step = crate::support::Step::Gate(Arc::clone(&open));
        let asked = w.tt.model_requests().len();
        w.tt.push(turn(&[part, mo(A2)], "STOP").with_step(0, step));
        let mut c = w.c().await;
        let sent = c.say(&chat, "go").await;
        c.answer(sent).await;
        until("the request", || w.tt.model_requests().len() > asked).await;
        w.steps.hold(held);
        open.add_permits(1);
        w.steps.held(held).await;
        let began = Instant::now();
        assert_eq!(c.on("chat.cancel", &chat).await["result"], json!({}));
        w.quiet().await;
        quickest = quickest.min(began.elapsed());
        w.steps.release();
        let got = results(&w, &chat);
        assert_eq!(got.len(), 2);
        for got in &got {
            assert_eq!(got.outcome, "notRun");
            assert_eq!((&got.memory, &got.at), (&Value::Null, &Value::Null));
        }
        a = w.client().await;
        let got = calls(&w, &mut a, &chat, &[&[mo(A2)], &[ma(&[A2])]]).await;
        assert_eq!(got[0].text, OPEN_BARE);
        assert_eq!(got[1].text, format!("{A2}: recorded"));
    }
    assert!(quickest < Duration::from_secs(4), "{quickest:?}");
    w.stop().await;
}

/// T-M3-101 (UH3, MA2, MO4, TD7, RC2, TQ2): "not available" ends `ok` and is no open: not for what can be recorded, before and after a restart, nor for the record, nor for the next task's history.
#[tokio::test(flavor = "multi_thread")]
async fn t101_not_available_is_no_open() {
    let w = W::holding("no-open", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let turns: [&[Value]; 2] = [&[mo(A2)], &[ma(&[A2])]];
    let got = staged(&w, &mut c, &chat, &turns, |n| {
        if n == 0 {
            lose(&w);
        } else {
            find(&w);
        }
    })
    .await;
    assert_eq!(got[0].answer(), ("ok", OUT));
    let no = format!("{A2}: not recorded\n{ONLY}");
    assert_eq!(got[1].text, no);
    assert_eq!(got[1].memory["refused"][0]["reason"], "notOpened");
    let w = w.restart(&Opts::default()).await;
    let mut c = w.client().await;
    let turns: [&[Value]; 3] = [&[ma(&[A2])], &[mo(A2)], &[ma(&[A2])]];
    let after = calls_and_fin(&w, &mut c, &chat, &turns).await;
    assert_eq!(after[0].text, no);
    assert_eq!(after[1].text, OPEN_BARE);
    assert_eq!(after[2].text, format!("{A2}: recorded"));
    let fm = fm(&w, &chat);
    assert_eq!(fm["opened"], json!([{ "id": A2, "at": after[1].at }]));
    assert_eq!(fm["listed"], json!([]));
    assert_eq!(fm["declared"][0]["opened"], true);
    let req = w.task(&mut c, &chat).await;
    let sent = texts_of(&req, "memory_open");
    assert_eq!(sent, [OUT.to_owned(), stub("memory_open 5b1n0wqe")]);
    w.stop().await;
}

/// A tree whose every memory says which version it is.
fn version(n: usize) -> Files {
    mem().with(|t| {
        for id in OLD_IDS {
            let scope = if [U1, U2, U3].contains(&id) {
                "user"
            } else {
                "PA"
            };
            t.edit(&format!("{scope}/nodes/{id}"), |node| {
                node.title = format!("V{n:03} {id}");
                node.body = format!("V{n:03} body\n");
                node.code_refs.clear();
            });
        }
        t.gone("PA/tombstones/zzzzzzzz");
    })
}

fn versions(text: &str) -> Vec<String> {
    let starts = text.match_indices('V').map(|(at, _)| at);
    let mut found: Vec<String> = starts
        .filter_map(|at| text.get(at..at + 4))
        .filter(|v| v[1..].bytes().all(|b| b.is_ascii_digit()))
        .map(str::to_owned)
        .collect();
    found.sort();
    found.dedup();
    found
}

/// One task of a random script: calls among edits, losses, looks and restarts, each answer the pinned version's or one of the fixed ones.
async fn random_task(mut w: W, rng: &mut Rng, now: &mut usize, chat: &str) -> W {
    let mut c: Client = w.client().await;
    let mut lost = w.repo().status().state != StateName::Ok;
    w.run(&mut c, chat).await;
    let sm = w.sm(chat);
    let pin = (sm["state"] == "ok").then_some(*now);
    let first = w.tt.model_requests().len() - 1;
    let mut gone = false;
    for _ in 0..rng.below(5) + 2 {
        match rng.below(6) {
            0 if !lost => {
                w.edit(&version(*now), &version(*now + 1));
                *now += 1;
            }
            1 if !lost => {
                lose(&w);
                lost = true;
            }
            2 if lost => {
                assert_eq!(find(&w), StateName::Ok);
                lost = false;
            }
            3 if !lost => {
                w = w.restart(&Opts::default()).await;
                c = w.client().await;
            }
            4 if lost && rng.flag() => {
                w.repo().start_fresh().expect("a fresh start");
                *now += 1;
                w.edit(&mem_0(), &version(*now));
                (lost, gone) = (false, true);
            }
            _ => {}
        }
        let id = *rng.pick(&OLD_IDS);
        let turns: [&[Value]; 2] = [&[mo(id), mo("n0n0n0n0")], &[ma(&[id])]];
        let got = calls(&w, &mut c, chat, &turns).await;
        let readable = pin.filter(|_| !lost && !gone);
        if let Some(pin) = readable {
            assert_eq!(got[0].outcome, "ok");
            assert_eq!(versions(&got[0].text), [format!("V{pin:03}")]);
            assert_eq!(got[1].text, NONE);
            assert_eq!(got[2].text, format!("{id}: recorded"));
        } else {
            assert!(got.iter().all(|g| g.answer() == ("ok", OUT)), "{got:#?}");
        }
    }
    w.tt.push(turn(&[mo(A1), finish()], "STOP"));
    ended(&w, &mut c, chat, "finished").await;
    for req in &w.tt.model_requests()[first..] {
        let want: Vec<String> = pin.map(|pin| format!("V{pin:03}")).into_iter().collect();
        let found = versions(&req.body.to_string());
        assert!(
            found.iter().all(|v| want.contains(v)),
            "{found:?} at {want:?}"
        );
    }
    assert_eq!(fm(&w, chat)["state"], sm["state"]);
    w
}

/// T-M3-79 (PN5, MN3, MN7, RC3): over random edits, losses, fresh starts and restarts, every task opens, runs and closes, and no request holds text of any commit but the task's own.
#[tokio::test(flavor = "multi_thread")]
async fn t79_random_scripts() {
    for seed in 0..5 {
        println!("seed {seed}");
        let mut rng = Rng::new(0x4d33_0079 + seed);
        let mut now = 0;
        let mut w = W::holding("random", &version(0), &Opts::default()).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, "pa").await;
        calls_and_fin(&w, &mut c, &chat, &[&[mo(A1)]]).await;
        for _ in 0..3 {
            w = random_task(w, &mut rng, &mut now, &chat).await;
        }
        w.stop().await;
    }
}

/// T-M3-72, 37 (UH2, UH7): the same over the pipe for real faults: a chat that keeps the tools gets no section and the one answer.
#[tokio::test(flavor = "multi_thread")]
async fn t72_real_faults() {
    type Break = fn(&Lab);
    let rows: [(&str, Break); 3] = [
        ("gitMissing", |_| {}),
        ("repoMissing", |lab| {
            std::fs::rename(lab.repo(), lab.dir.join("aside.git")).expect("aside");
        }),
        ("guardFailed", |lab| {
            put(&lab.repo().join("commondir"), "..\n");
        }),
    ];
    for (reason, change) in rows {
        let w = W::holding(reason, &mem(), &Opts::default()).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, "pa").await;
        calls_and_fin(&w, &mut c, &chat, &[&[mo(A1)]]).await;
        let tools = w.tt.model_requests()[0].body["tools"].clone();
        let stopped = w.stop().await;
        change(&stopped.lab);
        let git = (reason != "gitMissing").then(crate::h::real_git);
        let w = stopped
            .on(&Opts {
                git,
                ..Opts::default()
            })
            .await;
        let mut c = w.client().await;
        let before = w.tt.model_requests().len();
        let turns: [&[Value]; 2] = [&[mo(A1), call("list", &json!({}))], &[ma(&[A1])]];
        let got = calls_and_fin(&w, &mut c, &chat, &turns).await;
        let mut want = unavailable(reason);
        want["offered"] = json!(true);
        assert_eq!(w.sm(&chat), want);
        assert_eq!(
            (got[0].answer(), got[1].outcome.as_str()),
            (("ok", OUT), "ok")
        );
        assert_eq!(got[2].answer(), ("ok", OUT));
        for req in &w.tt.model_requests()[before..] {
            assert_eq!(sys(req), prompt(), "{reason}");
            assert_eq!(req.body["tools"], tools, "{reason}");
        }
        w.stop().await;
    }
}
