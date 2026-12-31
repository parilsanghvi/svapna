//! What a task's records keep of its memory calls (RC, TD7), and one task from end to end: T-M3-46, 47, 85, 86, 88 to 90, 94 and 100.

use std::path::Path;

use serde_json::{Value, json};
use svapna_store::ChatId;

use crate::a_open::in_git;
use crate::fix::*;
use crate::h::snap;
use crate::h24::clone_of;
use crate::h25::{keep_messages, keep_tasks};
use crate::j_tools::rewrite;
use crate::support::{Client, call, jsonl, turn};
use crate::t::*;
use crate::w::*;

/// T-M3-46, 47 (TD7, CB3 to CB5, UH3, M3-A17): in later tasks every memory that was opened is its stub, however short, and every other answer is sent as it was, or as any long one.
#[tokio::test(flavor = "multi_thread")]
async fn t46_t47_the_next_task() {
    let w = W::holding("stubs", &mem_c(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let long: Vec<String> = (0..50)
        .map(|n| format!("{:<64}", format!("n{n}")).replace(' ', "x"))
        .collect();
    let long: Vec<&str> = long.iter().map(String::as_str).collect();
    let turns: [&[Value]; 6] = [
        &[mo(A2)],
        &[mo(A1)],
        &[mo("n0n0n0n0")],
        &[noted(&[A1, A4], "used it")],
        &[ma(&long)],
        &[mo(A2)],
    ];
    let got = staged(&w, &mut c, &chat, &turns, |n| {
        if n == 5 {
            lose(&w);
        }
    })
    .await;
    assert_eq!(got[0].outcome, "ok");
    assert!(
        got[0].text.len() < 400,
        "far under what is shortened by itself"
    );
    assert_eq!(got[5].answer(), ("ok", OUT));
    let within = w.tt.model_requests().pop().expect("a request");
    let texts: Vec<String> = responses(&within)
        .into_iter()
        .map(|(.., text)| text)
        .collect();
    let stored: Vec<String> = got.iter().map(|g| g.text.clone()).collect();
    assert_eq!(texts, stored, "nothing is shortened within the task");
    find(&w);
    calls_and_fin(&w, &mut c, &chat, &[]).await;
    let edited = mem_c().with(|t| t.edit("PA/nodes/0d4vh8tr", |n| n.body = "edited\n".into()));
    w.edit(&mem_c(), &edited);
    let two = w.task(&mut c, &chat).await;
    let sent = responses(&two);
    let mut want: Vec<(String, bool, String)> = got
        .iter()
        .map(|g| (g.name.clone(), g.outcome == "ok", g.text.clone()))
        .collect();
    want[0].2 = stub("memory_open 5b1n0wqe");
    want[1].2 = stub("memory_open 0d4vh8tr");
    want[4].2 = stub("memory_applied: 0 recorded, 50 not recorded");
    assert_eq!(sent[..6], want);
    let contents = two.body["contents"].to_string();
    for canary in [
        "NODE-TEXT-5b1n0wqe",
        "NODE-TEXT-0d4vh8tr",
        "NODE-TEXT-9c3t6fyz",
    ] {
        assert!(!contents.contains(canary), "{canary} in {contents}");
    }
    let three = w.task(&mut c, &chat).await;
    let part = |req: &crate::support::Req| {
        let all = req.body["contents"].as_array().expect("contents").clone();
        all[..12].to_vec()
    };
    assert_eq!(part(&three), part(&two));
    let kept = results(&w, &chat);
    assert_eq!(kept[0], got[0], "the record keeps the whole answer");
    w.stop().await;
}

fn list(section: &Value, name: &str) -> Vec<Value> {
    section[name].as_array().expect("a list").clone()
}

/// T-M3-86's script, in one run, up to the close.
fn script() -> Vec<Vec<Value>> {
    vec![
        vec![mo(A1)],
        vec![mo(A3)],
        vec![mo(A1)],
        vec![noted(&[A1, A4, "n0n0n0n0"], "n")],
        vec![ma(&[A4, U1])],
    ]
}

/// What that script leaves in the `finished` record, from its results' times and the start record.
fn expected(sm: &Value, got: &[Got], model: &Value) -> Value {
    let mut want = sm.clone();
    let declared = |id: &str, scope: &str, opened: bool, at: &Value| json!({ "id": id, "scope": scope, "inRoot": true, "opened": opened, "at": at, "model": model });
    let mut first = declared(A1, "project", true, &got[3].at);
    first["note"] = json!("n");
    let refused = |id: &str, reason: &str| json!({ "id": id, "reason": reason, "at": got[3].at, "model": model });
    want["listed"] = json!([
        { "id": A2, "by": [A1] },
        { "id": A3, "by": [A1] },
        { "id": A4, "by": [A1, A3] },
        { "id": A1, "by": [A3] },
    ]);
    want["opened"] = json!([{ "id": A1, "at": got[0].at }, { "id": A3, "at": got[1].at }]);
    want["declared"] = json!([first, declared(U1, "user", false, &got[4].at)]);
    want["refused"] = json!([refused(A4, "notOpened"), refused("n0n0n0n0", "unknown")]);
    want
}

/// T-M3-85, 86 (RC1 to RC3, IF3): the times go forward, and the close puts together what the task was shown and did, first things first.
#[tokio::test(flavor = "multi_thread")]
async fn t86_the_finished_record() {
    let w = W::holding("section", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let script = script();
    let turns: Vec<&[Value]> = script.iter().map(Vec::as_slice).collect();
    let got = calls_and_fin(&w, &mut c, &chat, &turns).await;
    let model = w.starts(&chat)[0]["model"].clone();
    let sm = w.sm(&chat);
    assert_eq!(fm(&w, &chat), expected(&sm, &got, &model));
    let times: Vec<&str> = got[..5]
        .iter()
        .map(|g| g.at.as_str().expect("a time"))
        .collect();
    let shape =
        |time: &&str| time.len() >= 20 && time.as_bytes()[10] == b'T' && time.ends_with('Z');
    assert!(times.iter().all(shape), "{times:?}");
    assert!(times.windows(2).all(|pair| pair[0] <= pair[1]), "{times:?}");
    let events = w.d().messages(&chat);
    let close = events
        .iter()
        .find(|r| r["type"] == "taskFinished")
        .expect("a close");
    assert_eq!(close["taskRecord"]["memory"], fm(&w, &chat));
    nothing_stored_is_sent(&w, &mut c, &chat).await;
    w.stop().await;
}

/// T-M3-85 (RC1, RC7): each result has the model of the run that made it.
#[tokio::test(flavor = "multi_thread")]
async fn t85_each_runs_own_model() {
    let w = W::holding("models", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let one = calls(&w, &mut c, &chat, &[&[ma(&[A1])]]).await;
    let change = json!({ "type": "modelChanged", "model": "gemini-4-other" });
    let id = ChatId::parse(&chat).expect("the chat's id");
    w.d()
        .daemon
        .store()
        .append_message(&id, change.as_object().expect("a record"))
        .expect("the chat's new model");
    let w = w.restart(&Opts::default()).await;
    let mut c = w.client().await;
    let two = calls_and_fin(&w, &mut c, &chat, &[&[ma(&[U1, A4])], &[mo(A1)]]).await;
    let first = one[0].memory["model"].clone();
    assert_ne!(first, "gemini-4-other");
    assert_eq!(two[0].memory["model"], "gemini-4-other");
    assert_eq!(two[1].memory["model"], "gemini-4-other");
    let fm = fm(&w, &chat);
    let models: Vec<Value> = list(&fm, "declared")
        .iter()
        .map(|d| d["model"].clone())
        .collect();
    assert_eq!(models, [first, json!("gemini-4-other")]);
    assert_eq!(fm["refused"][0]["model"], "gemini-4-other");
    w.stop().await;
}

/// T-M3-88 (RC2, RC3, RC5, MN7): each kind of close writes the section, also when memory is gone; a task without memory's field has none.
#[tokio::test(flavor = "multi_thread")]
async fn t88_every_close() {
    for (method, closed_as) in [
        ("", "done"),
        ("task.markDone", "done"),
        ("task.close", "abandoned"),
    ] {
        for (label, used, away) in [
            ("used", true, false),
            ("away", true, true),
            ("unused", false, false),
        ] {
            let what = format!("{method} {label}");
            let w = W::holding(label, &mem(), &Opts::default()).await;
            let mut c = w.client().await;
            let chat = w.chat(&mut c, "pa").await;
            let script = if used { script() } else { vec![] };
            let turns: Vec<&[Value]> = script.iter().map(Vec::as_slice).collect();
            let got = calls(&w, &mut c, &chat, &turns).await;
            if away {
                lose(&w);
            }
            w.steps.taken();
            if method.is_empty() {
                calls_and_fin(&w, &mut c, &chat, &[]).await;
            } else {
                let r = c.call(method, json!({ "chatId": chat })).await;
                assert!(r.get("result").is_some(), "{what}: {r}");
                w.quiet().await;
                assert_eq!(w.steps.taken(), Vec::<String>::new(), "{what}: no read");
            }
            let sm = w.sm(&chat);
            let want = if used {
                expected(&sm, &got, &w.starts(&chat)[0]["model"])
            } else {
                let mut want = sm.clone();
                for name in ["listed", "opened", "declared", "refused"] {
                    want[name] = json!([]);
                }
                want
            };
            assert_eq!(fm(&w, &chat), want, "{what}");
            let names = used.then(|| named(&[A1, U1]));
            let event = closed(&w, &chat);
            assert_eq!(event.get("memories"), names.as_ref(), "{what}");
            let closed = finished(&w, &chat).pop().expect("a close");
            assert_eq!(closed["closedAs"], closed_as, "{what}");
            w.stop().await;
        }
    }

    let w = W::holding("late-open", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.steps.hold("check");
    w.task(&mut c, &chat).await;
    w.steps.release();
    let fm = fm(&w, &chat);
    assert_eq!(fm["state"], "notReady");
    assert!(fm.get("commit").is_none());
    w.run(&mut c, &chat).await;
    let stopped = w.stop().await;
    rewrite(&stopped.lab.home, &chat, "tasks.jsonl", |mut all| {
        let last = all.last_mut().expect("a task").as_object_mut();
        last.expect("a record").remove("memory").expect("memory");
        all
    });
    let w = stopped.on(&Opts::default()).await;
    let mut c = w.client().await;
    calls_and_fin(&w, &mut c, &chat, &[]).await;
    assert!(finished(&w, &chat)[1].get("memory").is_none());
    w.stop().await;
}

fn seq_of(records: &[Value], kind: &str) -> u64 {
    let found = records.iter().find(|r| r["type"] == kind);
    found.expect("the record")["seq"].as_u64().expect("a seq")
}

/// T-M3-89 (RC3, C7, M3-A16): a crash before the close leaves the task open, and closing it gives the same section; at any point after it, repair writes the very record the close would have, once.
#[tokio::test(flavor = "multi_thread")]
async fn t89_after_a_crash() {
    for cut in ["before", "at", "mirror", "result"] {
        let w = W::holding(cut, &mem(), &Opts::default()).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, "pa").await;
        let script = script();
        let turns: Vec<&[Value]> = script.iter().map(Vec::as_slice).collect();
        let got = calls_and_fin(&w, &mut c, &chat, &turns).await;
        let whole = finished(&w, &chat);
        let want = expected(&w.sm(&chat), &got, &w.starts(&chat)[0]["model"]);
        assert_eq!(whole.len(), 1);
        assert_eq!(whole[0]["memory"], want);
        let names = named(&[A1, U1]);
        assert_eq!(closed(&w, &chat)["memories"], names);
        let close = seq_of(&w.d().messages(&chat), "taskFinished");
        let stopped = w.stop().await;
        let home = stopped.lab.home.clone();
        let upto = match cut {
            "before" => close - 1,
            "at" | "mirror" => close,
            _ => close + 1,
        };
        keep_messages(&home, &chat, |r| r["seq"].as_u64() <= Some(upto));
        if matches!(cut, "before" | "at") {
            keep_tasks(&home, &chat, |r| r["type"] != "finished");
        }
        let config = crate::h25::NO_RESUME.to_owned();
        let opts = Opts {
            config,
            ..Opts::default()
        };
        let mut w = stopped.on(&opts).await;
        let mut c = w.client().await;
        if cut == "before" {
            assert_eq!(finished(&w, &chat), Vec::<Value>::new());
            let r = c.call("task.markDone", json!({ "chatId": chat })).await;
            assert!(r.get("result").is_some(), "{r}");
            assert_eq!(fm(&w, &chat), want);
        } else {
            let line = |record: &Value| record.to_string();
            assert_eq!(
                finished(&w, &chat).iter().map(line).collect::<Vec<_>>(),
                [line(&whole[0])],
                "{cut}"
            );
        }
        assert_eq!(closed(&w, &chat)["memories"], names, "{cut}: T-M3-95");
        let once = (w.d().messages(&chat), w.d().tasks(&chat));
        w = w.restart(&opts).await;
        assert_eq!(
            (w.d().messages(&chat), w.d().tasks(&chat)),
            once,
            "{cut}: twice"
        );
        w.stop().await;
    }
}

/// T-M3-90 (RC4, P1.5 R2, N1, M3-A12): of a turn cut off by a crash, the call that ended counts and the others are not run, then or later.
#[tokio::test(flavor = "multi_thread")]
async fn t90_cut_off_by_a_crash() {
    let w = W::holding("cut", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.run(&mut c, &chat).await;
    let open = crate::support::gate();
    let step = crate::support::Step::Gate(std::sync::Arc::clone(&open));
    let parts = [mo(A2), mo(A4), ma(&[A2])];
    let asked = w.tt.model_requests().len();
    w.tt.push(turn(&parts, "STOP").with_step(0, step));
    let sent = w.d().send(&mut c, &chat, "go").await;
    assert!(sent.get("result").is_some(), "{sent}");
    until("the request", || w.tt.model_requests().len() > asked).await;
    // The first call reads the memory and then every visible one; the second reads its own alone.
    w.steps.before("PA/k3m9q2xa", {
        let steps = w.steps.clone();
        move || {
            let steps = steps.clone();
            std::thread::spawn(move || steps.hold("PA/k3m9q2xa"));
        }
    });
    open.add_permits(1);
    until("the first result", || results(&w, &chat).len() == 1).await;
    w.steps.held("PA/k3m9q2xa").await;
    let config = crate::h25::NO_RESUME.to_owned();
    let crashed = w
        .crashed(&Opts {
            config,
            ..Opts::default()
        })
        .await;
    w.steps.release();
    let got = results(&crashed, &chat);
    assert_eq!(got[0].text, OPEN_BARE);
    for cut in &got[1..] {
        assert_eq!(cut.outcome, "notRun");
        assert_eq!(cut.record.get("memory"), None);
    }
    assert_eq!(got.len(), 3);
    crashed.steps.taken();
    let mut c = crashed.client().await;
    let after = calls_and_fin(&crashed, &mut c, &chat, &[&[ma(&[A2, A4])]]).await;
    assert_eq!(
        after[0].text,
        format!("{A2}: recorded\n{A4}: not recorded\n{ONLY}")
    );
    assert_eq!(after[0].memory["applied"][0]["opened"], true);
    let fm = fm(&crashed, &chat);
    assert_eq!(fm["opened"], json!([{ "id": A2, "at": got[0].at }]));
    assert_eq!(crashed.steps.count("PA/k3m9q2xa"), 0, "it isn't run again");
    crashed.stop().await;
    w.stop().await;
}

/// T-M3-94 (RC8, MN9): a memory call's failed read is one line, the log keeps the full answer and goes with the chat, and no line has a memory's text or the note.
#[tokio::test(flavor = "multi_thread")]
async fn t94_of_the_tools() {
    if !alone("o_records::t94_of_the_tools") {
        return;
    }
    let logged = Logged::start();
    let w = W::holding("tool-lines", &mem_c(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let turns: [&[Value]; 4] = [
        &[mo(A1)],
        &[noted(&[A1, A4], "NODE-TEXT-NOTE")],
        &[mo(A1)],
        &[ma(&[A1])],
    ];
    let failed = || {
        logged
            .lines("memory could not be read for a memory call")
            .len()
    };
    let got = staged(&w, &mut c, &chat, &turns, |n| match n {
        2 => {
            assert_eq!(failed(), 0);
            lose(&w);
        }
        3 => assert_eq!(failed(), 1),
        _ => {}
    })
    .await;
    assert_eq!(failed(), 2);
    assert_eq!(got[2].answer(), ("ok", OUT));
    let calls = w.d().log(&chat);
    let full = calls
        .iter()
        .find(|r| r["type"] == "toolCall" && r["name"] == "memory_open");
    let full = full.expect("the call's record");
    assert_eq!(full["fullResult"], got[0].text);
    find(&w);
    let folder = w.d().chat_dir(&chat);
    let r = c.call("chat.delete", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    let log = folder.join("log.jsonl");
    assert!(!log.exists(), "the log goes with the chat");
    w.stop().await;
    let text = logged.text();
    let leaked: Vec<&str> = text.lines().filter(|l| l.contains("NODE-TEXT")).collect();
    assert!(leaked.is_empty(), "{leaked:?}");
}

/// T-M3-100 (Q15, M3-A5, M3-A18, MN2, MN3): a whole task reads the versions it opened on while they are edited, and the next one the new ones; nothing but the edit writes to memory.
#[tokio::test(flavor = "multi_thread")]
async fn t100_end_to_end() {
    let w = W::holding("whole", &mem_c(), &Opts::default()).await;
    in_git(&w.folder("pa"));
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    clone_of(w.d(), &chat).await.expect("a clone");
    let r = crate::h3::set_mode(&mut c, &chat, "ask").await;
    assert!(r.get("result").is_some(), "{r}");
    let edited = mem_c().with(|t| {
        for id in [A1, A2] {
            t.edit(&format!("PA/nodes/{id}"), |n| {
                n.title = format!("SECOND {id}");
                n.summary = "SECOND s".to_owned();
                n.open_when = "SECOND w".to_owned();
                n.body = "SECOND body\n".to_owned();
            });
        }
    });
    let edit = json!({ "path": "a.txt", "oldString": "one", "newString": "two" });
    let mut gates = Vec::new();
    for parts in [
        vec![mo(A1), mo(A2)],
        vec![
            call("read_file", &json!({ "path": "a.txt" })),
            call("edit_file", &edit),
        ],
        vec![mo(A1), noted(&[A1], "ran with UPDATE=0")],
        vec![finish()],
    ] {
        let open = crate::support::gate();
        let step = crate::support::Step::Gate(std::sync::Arc::clone(&open));
        w.tt.push(turn(&parts, "STOP").with_step(0, step));
        gates.push(open);
    }
    let sent = w.d().send(&mut c, &chat, "do it").await;
    assert!(sent.get("result").is_some(), "{sent}");
    let repo = w.lab().repo();
    let mut before = snap(&repo);
    let d = w.d();
    let work = async {
        for (n, open) in gates.iter().enumerate() {
            until("the request", || w.tt.model_requests().len() > n).await;
            if n == 1 {
                assert!(snap(&repo) == before, "a read changed memory");
                w.edit(&mem_c(), &edited);
                before = snap(&repo);
            }
            open.add_permits(1);
        }
    };
    let allow = |event: &Value| (event["type"] == "permissionAsked").then_some("allowOnce");
    let (events, ()) = tokio::join!(d.collect_answering(&mut c, &chat, allow), work);
    let asked = events
        .iter()
        .filter(|(_, e)| e["type"] == "permissionAsked")
        .count();
    assert_eq!(asked, 1, "for the edit alone");
    w.quiet().await;
    assert!(snap(&repo) == before, "the task changed memory");
    let got = results(&w, &chat);
    assert!(got.iter().all(|g| g.outcome == "ok"), "{got:#?}");
    assert_eq!(got[0].text, got[4].text, "the same bytes after the edit");
    assert!(
        w.tt.model_requests()
            .iter()
            .all(|r| !r.body.to_string().contains("SECOND"))
    );
    let one = fm(&w, &chat);
    assert_eq!(list(&one, "opened").len(), 2);
    assert_eq!(one["declared"][0]["note"], "ran with UPDATE=0");

    let asked = w.tt.model_requests().len();
    let next = calls_and_fin(&w, &mut c, &chat, &[&[mo(A1)]]).await;
    assert!(next[0].text.contains("SECOND body"));
    for req in &w.tt.model_requests()[asked..] {
        let text = req.body.to_string();
        assert!(!text.contains("NODE-TEXT-0d4vh8tr"), "{text}");
        assert!(!text.contains("NODE-TEXT-5b1n0wqe"), "{text}");
    }
    let two = fm(&w, &chat);
    assert_eq!(two["opened"], json!([{ "id": A1, "at": next[0].at }]));
    assert_eq!(two["declared"], json!([]));
    assert_ne!(two["commit"], one["commit"]);
    nothing_stored_is_sent(&w, &mut c, &chat).await;
    w.stop().await;
}

/// T-M3-37 (TD1, RC4): a memory call the crash cut off before it ran still counts for the chat's next task.
#[tokio::test(flavor = "multi_thread")]
async fn t37_a_call_that_never_ran() {
    let w = W::holding("never-ran", &mem(), &Opts::default()).await;
    let mut c: Client = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    calls_and_fin(&w, &mut c, &chat, &[&[mo(A1)]]).await;
    let stopped = w.stop().await;
    let home: &Path = &stopped.lab.home;
    let records = jsonl(&home.join("chats").join(&chat).join("messages.jsonl"));
    let result = seq_of(&records, "toolResult");
    keep_messages(home, &chat, |r| r["seq"].as_u64() < Some(result));
    keep_tasks(home, &chat, |r| r["type"] != "finished");
    let config = crate::h25::NO_RESUME.to_owned();
    let w = stopped
        .on(&Opts {
            config,
            ..Opts::default()
        })
        .await;
    let mut c = w.client().await;
    let cut = results(&w, &chat);
    assert_eq!((cut.len(), cut[0].outcome.as_str()), (1, "notRun"));
    let r = c.call("task.markDone", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    assert_eq!(fm(&w, &chat)["opened"], json!([]));
    w.edit(&mem(), &emptied(&mem(), &["user", "PA"]));
    let req = w.task(&mut c, &chat).await;
    assert_eq!(w.sm(&chat)["offered"], true);
    assert_eq!(tool_names(&req), names(true));
    w.stop().await;
}
