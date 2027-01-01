//! What a new task records of memory (PN1 to PN9): T-M3-01, 03 to 06, 12 to 17 and 20.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::cancel::CancelToken;
use svapna_agent::memory::{MEMORY_FIELD, READ_LIMIT, Shown, StartMemory, StartState, open_task};
use svapna_memory::{RepoState, StateName, UnavailableReason, render_entry};
use svapna_store::ProjectId;

use crate::d_text::hostile;
use crate::fix::*;
use crate::h::{end_process, put};
use crate::nodes::PA;
use crate::support::{Step, gate, reason, say};
use crate::t::*;
use crate::w::*;

const ALL: [&str; 8] = [
    "check",
    "tree",
    "user/root",
    "PA/root",
    "user/7k2m9qxa",
    "user/p8d2r7wc",
    "PA/0d4vh8tr",
    "PA/9c3t6fyz",
];

/// T-M3-01: the fixtures are memory svapna takes, at its start and after a restart, and the hostile one isn't.
#[tokio::test(flavor = "multi_thread")]
async fn t01_the_fixtures_are_real_memory() {
    for (label, tree) in [
        ("mem", mem()),
        ("mem-x", mem_x()),
        ("mem-p", mem_p()),
        ("mem-cap", mem_cap()),
        ("mem-c", mem_c()),
        ("mem-roots", mem_roots()),
        ("mem-other", mem_other()),
    ] {
        let w = W::holding(label, &tree, &Opts::default()).await;
        let w = w.restart(&Opts::default()).await;
        assert_eq!(w.repo().status().state, StateName::Ok, "{label}");
        w.stop().await;
    }
    let w = W::on(trusted("mem-bad", &hostile()), &Opts::default()).await;
    let status = w.repo().status();
    let refused = matches!(
        status.reason,
        Some(UnavailableReason::StartCheckFailed { .. })
    );
    assert!(refused, "{status:?}");
    w.stop().await;
    let u = U::of("mem-bad-any", &hostile());
    assert_eq!(u.open(PA, 2_000).await.start.state, StartState::Ok);

    let tree = mem();
    for (at, bytes) in [
        ("user/nodes/7k2m9qxa", 99),
        ("user/nodes/p8d2r7wc", 88),
        ("PA/nodes/0d4vh8tr", 114),
        ("PA/nodes/5b1n0wqe", 104),
        ("PA/nodes/9c3t6fyz", 113),
        ("PA/nodes/k3m9q2xa", 113),
    ] {
        assert_eq!(render_entry(&tree.node(at)).len(), bytes, "{at}");
    }
}

/// T-M3-03, 04, 20 (PN1, PN3, PN9): a task's opening message makes one check and its reads, each once; a continue, a Stop and a restart make no check.
#[tokio::test(flavor = "multi_thread")]
async fn t03_one_check_at_the_opening_message() {
    let w = W::holding("one-check", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.run(&mut c, &chat).await;
    assert_eq!(w.steps.taken(), ALL, "the opening message");
    let first = w.sm(&chat);
    w.run(&mut c, &chat).await;
    assert_eq!(w.steps.taken(), ALL[4..], "a continue reads what was shown");
    assert_eq!(w.starts(&chat).len(), 1);

    let open = gate();
    w.tt.push(say("held").with_step(0, Step::Gate(open)));
    let sent = w.d().send(&mut c, &chat, "go on").await;
    assert!(sent.get("result").is_some(), "{sent}");
    until("the request", || w.tt.model_requests().len() == 3).await;
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert_eq!(r["result"], json!({}), "{r}");
    w.d().collect(&mut c, &chat).await;
    w.quiet().await;
    w.run(&mut c, &chat).await;
    assert_eq!(w.steps.count("check"), 0, "a Stop, then a continue");

    let w = w.restart(&Opts::default()).await;
    let mut c = w.client().await;
    w.run(&mut c, &chat).await;
    assert_eq!(w.steps.count("check"), 0, "a continue after a restart");
    assert_eq!(w.starts(&chat).len(), 1);
    assert_eq!(w.sm(&chat), first, "written once");

    w.task(&mut c, &chat).await;
    assert_eq!(w.steps.count("check"), 0);
    w.steps.taken();
    w.task(&mut c, &chat).await;
    assert_eq!(w.steps.taken(), ALL, "the next task");
    assert_eq!(w.starts(&chat).len(), 2);
    w.stop().await;
}

/// T-M3-03 (PN1): the resume of a cut-off task makes no check, and keeps the section.
#[tokio::test(flavor = "multi_thread")]
async fn t03_a_resume_makes_no_check() {
    let w = W::holding("resume", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let never = gate();
    w.tt.push(say("cut").with_step(0, Step::Gate(never)));
    let sent = w.d().send(&mut c, &chat, "hi").await;
    assert!(sent.get("result").is_some(), "{sent}");
    until("the request", || !w.tt.model_requests().is_empty()).await;
    let before = w.sm(&chat);
    let resume = svapna_daemon_lib::ResumeGate::new();
    let opts = Opts {
        gate: Some(resume.clone()),
        ..Opts::default()
    };
    let after = w.crashed(&opts).await;
    let mut c = after.client().await;
    after.tt.push(say("on again"));
    let r = c
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    resume.open();
    until("the resumed run's request", || {
        !after.tt.model_requests().is_empty()
    })
    .await;
    after.quiet().await;
    assert_eq!(after.steps.count("check"), 0);
    assert_eq!(after.starts(&chat).len(), 1);
    assert_eq!(after.sm(&chat), before);
    assert_eq!(slot(&after.tt.model_requests()[0]), Some(mem_in_pa()));
    after.stop().await;
    w.stop().await;
}

/// T-M3-04 (PN1, PN4): at the check and at every read the chat answers others and its write lock is free, and nothing of the message is stored.
#[tokio::test(flavor = "multi_thread")]
async fn t04_no_read_holds_the_chat() {
    let w = W::holding("no-lock", &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    let mut b = w.c().await;
    for step in ALL {
        let chat = w.chat(&mut a, "pa").await;
        w.tt.push(say("ok"));
        w.steps.hold(step);
        let mut c = w.c().await;
        let sent = c.say(&chat, "hi").await;
        w.steps.held(step).await;
        let got = b.on("chat.get", &chat).await;
        assert_eq!(got["result"]["events"], json!([]), "{step}: {got}");
        // An answer to no card is refused only once the chat's write lock was had.
        let probe = json!({ "chatId": chat, "cardId": "none", "answer": "keepWorking" });
        let probed = b.call("gate.answer", probe).await;
        assert_eq!(reason(&probed), Some("unknownCard"), "{step}: {probed}");
        assert_eq!(w.d().messages(&chat), Vec::<Value>::new(), "{step}");
        assert_eq!(w.d().tasks(&chat), Vec::<Value>::new(), "{step}");
        assert_eq!(c.has(sent), None, "{step}: answered early");
        w.steps.release();
        let answer = c.answer(sent).await;
        assert!(answer.get("result").is_some(), "{step}: {answer}");
        w.quiet().await;
        assert_eq!(w.sm(&chat)["state"], "ok", "{step}");
    }
    w.stop().await;
}

fn row(w: &W, chat: &str, what: &str, want: &Value) {
    assert_eq!(w.sm(chat), *want, "{what}");
}

type Move<'a> = Box<dyn Fn() + 'a>;

/// T-M3-06, 70 (PN2, PN5, UH1): ok, held with a trusted commit in each of its forms, and held with none.
#[tokio::test(flavor = "multi_thread")]
async fn t06_ok_and_held() {
    let w = W::holding("held", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let live = w.head();
    let chat = w.chat(&mut c, "pa").await;
    let before = w.task(&mut c, &chat).await;
    let ids = |state| shown(state, live, &[U1, U2], &[A1, A3], false);
    row(&w, &chat, "ok", &ids("ok"));
    assert_eq!(slot(&before), Some(mem_in_pa()));

    let edited = mem().with(|t| t.edit("PA/nodes/0d4vh8tr", |n| n.title = "OUTSIDE".to_owned()));
    outside(w.lab(), live, &mem(), &edited);
    let missing = "ab".repeat(32);
    let live_file = w.lab().live_file();
    let forms: [(&str, Move<'_>); 4] = [
        ("moved", Box::new(|| {})),
        (
            "deleted",
            Box::new(|| std::fs::remove_file(&live_file).expect("no live")),
        ),
        (
            "symbolic",
            Box::new(|| put(&live_file, "ref: refs/heads/other\n")),
        ),
        (
            "missing",
            Box::new(|| put(&live_file, format!("{missing}\n"))),
        ),
    ];
    for (what, change) in forms {
        change();
        let chat = w.chat(&mut c, "pa").await;
        let after = w.task(&mut c, &chat).await;
        row(&w, &chat, what, &ids("held"));
        assert_eq!(sys(&after), sys(&before), "{what}");
        assert_eq!(after.body["tools"], before.body["tools"], "{what}");
        let body = String::from_utf8_lossy(&after.raw);
        assert!(!body.contains("OUTSIDE"), "{what}");
        let mut records = w.d().messages(&chat);
        for record in &mut records {
            record
                .as_object_mut()
                .expect("a record")
                .remove("taskRecord");
        }
        let records = serde_json::to_string(&records).expect("json");
        assert!(!records.contains("OUTSIDE") && !records.contains("\"held\""));
    }
    w.stop().await;

    let w = W::on(unrecorded("held0", &mem()), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let req = w.task(&mut c, &chat).await;
    let want = json!({
        "state": "held", "shown": { "user": [], "project": [] },
        "cut": false, "offered": false,
    });
    row(&w, &chat, "held with nothing trusted", &want);
    assert_eq!(sys(&req), prompt());
    w.stop().await;
}

/// T-M3-12 (PN4): one bound over all the reads; released inside it the task has its section, past it none, and the next task has it again.
#[tokio::test(flavor = "multi_thread")]
async fn t12_five_seconds_in_all() {
    assert_eq!(READ_LIMIT, Duration::from_secs(5));
    let w = W::holding("bound", &mem(), &Opts::default()).await;
    let mut a = w.client().await;
    for step in ["check", "tree", "user/root", "PA/root", "PA/0d4vh8tr"] {
        for (wait, late) in [(Duration::from_secs(2), false), (HANG, true)] {
            let chat = w.chat(&mut a, "pa").await;
            w.tt.push(say("ok"));
            w.steps.hold(step);
            let mut c = w.c().await;
            let began = Instant::now();
            let sent = c.say(&chat, "hi").await;
            w.steps.held(step).await;
            if late {
                c.answer(sent).await;
                let took = began.elapsed();
                assert!(took >= Duration::from_millis(4_900), "{step}: {took:?}");
                w.quiet().await;
                w.steps.release();
                assert_eq!(w.sm(&chat), not_ready(), "{step}, late");
                let requests = w.tt.model_requests();
                assert_eq!(sys(requests.last().expect("a request")), prompt());
            } else {
                tokio::time::sleep(wait).await;
                assert_eq!(c.has(sent), None, "{step}: answered while held");
                w.steps.release();
                c.answer(sent).await;
                w.quiet().await;
                assert_eq!(w.sm(&chat)["state"], "ok", "{step}, in time");
                let requests = w.tt.model_requests();
                let last = requests.last().expect("a request");
                assert_eq!(slot(last), Some(mem_in_pa()), "{step}");
            }
        }
    }
    let chat = w.chat(&mut a, "pa").await;
    let req = w.task(&mut a, &chat).await;
    assert_eq!(slot(&req), Some(mem_in_pa()), "the next task");
    w.stop().await;
}

/// T-M3-12 (PN4), the sixth row: reads that are each short enough are too long together.
#[tokio::test(flavor = "multi_thread")]
async fn t12_the_bound_covers_the_reads_together() {
    let u = U::of("together", &mem());
    for step in ["check", "user/root", "PA/0d4vh8tr"] {
        u.steps
            .before(step, || std::thread::sleep(Duration::from_secs(2)));
    }
    let began = Instant::now();
    let opened = u.open(PA, 2_000).await;
    assert!(began.elapsed() >= Duration::from_millis(4_900));
    assert_eq!(opened.start, StartMemory::not_ready());
    assert_eq!(opened.section, "");
}

/// T-M3-13 (PN4): a task opened while memory starts, or while it is packed, goes on without it, and the next one has it.
#[tokio::test(flavor = "multi_thread")]
async fn t13_while_memory_is_busy() {
    let opts = Opts::default();
    opts.repo_steps.hold("repo FirstRecorded");
    let lab = crate::h::Lab::empty("starting");
    std::fs::remove_dir(lab.home.join("memory-tmp")).expect("memory-tmp");
    let w = W::stopped(lab).start(&opts);
    w.repo_steps.held("repo FirstRecorded").await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let req = w.task(&mut c, &chat).await;
    assert_eq!(w.sm(&chat), not_ready(), "starting");
    assert_eq!(sys(&req), prompt());
    w.repo_steps.release();
    w.ready().await;
    w.task(&mut c, &chat).await;
    assert_eq!(w.sm(&chat), nothing_stored(w.head()));
    w.stop().await;

    let w = W::holding("packing", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.repo_steps.hold("repo ReaderStopped");
    let repo = w.repo();
    let packing = tokio::task::spawn_blocking(move || repo.gc());
    w.repo_steps.held("repo ReaderStopped").await;
    w.task(&mut c, &chat).await;
    assert_eq!(w.sm(&chat), not_ready(), "packing");
    w.repo_steps.release();
    packing.await.expect("a thread").expect("gc");
    assert_eq!(w.repo().status().state, StateName::Ok);
    let req = w.task(&mut c, &chat).await;
    assert_eq!(slot(&req), Some(mem_in_pa()));
    w.stop().await;
}

/// T-M3-15 (PN6): the field, exactly, for each kind of answer.
#[tokio::test(flavor = "multi_thread")]
async fn t15_the_field_golden() {
    let u = U::of("golden", &mem());
    let live = u.lab.mem.commit;
    let text = |start: &StartMemory| serde_json::to_string(start).expect("json");
    let in_pa = u.open(PA, 2_000).await.start;
    assert_eq!(
        text(&in_pa),
        format!(
            r#"{{"state":"ok","commit":"{live}","shown":{{"user":["7k2m9qxa","p8d2r7wc"],"project":["0d4vh8tr","9c3t6fyz"]}},"cut":false,"offered":true}}"#
        )
    );
    let full = live.to_string();
    assert!(full.len() == 64 && full.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
    assert_eq!(
        text(&u.open(PN, 2_000).await.start),
        format!(
            r#"{{"state":"ok","commit":"{live}","shown":{{"user":["7k2m9qxa","p8d2r7wc"],"project":[]}},"cut":false,"offered":true}}"#
        )
    );
    assert_eq!(
        text(&u.open(PA, 261).await.start),
        format!(
            r#"{{"state":"ok","commit":"{live}","shown":{{"user":["7k2m9qxa","p8d2r7wc"],"project":["0d4vh8tr"]}},"cut":true,"offered":true}}"#
        )
    );
    let empty = r#""shown":{"user":[],"project":[]},"cut":false,"offered":false}"#;
    assert_eq!(
        text(&StartMemory::not_ready()),
        format!(r#"{{"state":"notReady",{empty}"#)
    );
    let reason = UnavailableReason::CorruptObject;
    let gone = U::on(u.lab, RepoState::Unavailable { reason });
    assert_eq!(
        text(&gone.open(PA, 2_000).await.start),
        format!(r#"{{"state":"unavailable","reason":"corruptObject",{empty}"#)
    );

    let mut old: Value = serde_json::to_value(&in_pa).expect("json");
    old.as_object_mut().expect("fields").remove("offered");
    let read: StartMemory = serde_json::from_value(old).expect("a record");
    assert!(
        in_pa.offered && !read.offered,
        "no `offered` reads as false"
    );
    let with = StartMemory {
        offered: true,
        ..read.clone()
    };
    assert_eq!(with, in_pa, "and nothing else differs");
    let ids = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        read.shown,
        Shown {
            user: ids(&[U1, U2]),
            project: ids(&[A1, A3])
        }
    );
}

/// The keys of every object in a value; a job's `offered` lists models, and only Memory's is a yes or no.
fn keys(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                if key != "offered" || value.is_boolean() {
                    out.push(key.clone());
                }
                keys(value, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| keys(item, out)),
        _ => {}
    }
}

/// T-M3-15 (PN6, RC1): the field is in the open record's own line, no later one changes it, and nothing on the wire has it.
#[tokio::test(flavor = "multi_thread")]
async fn t15_stored_once_and_never_sent() {
    let w = W::holding("stored", &mem_c(), &Opts::default()).await;
    let mut a = w.client().await;
    let mut c = w.c().await;
    let chat = w.chat(&mut a, "pa").await;
    let r = c
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    w.run(&mut a, &chat).await;
    w.task(&mut a, &chat).await;
    let records = w.d().tasks(&chat);
    let with: Vec<&Value> = records
        .iter()
        .filter(|r| r.get(MEMORY_FIELD).is_some() && r["type"] != "finished")
        .collect();
    assert_eq!(with.len(), 1, "{records:?}");
    for field in ["taskId", "requestSeq", "systemPromptVersion", "model"] {
        assert!(with[0].get(field).is_some(), "{field}: {records:?}");
    }
    let start = gate_field(&records[0]);
    assert!(
        start,
        "the config's fields are in the same line: {records:?}"
    );
    for method in ["chat.get", "chat.list"] {
        c.on(method, &chat).await;
    }
    let mut again = w.c().await;
    let r = again
        .call("chat.subscribe", json!({ "chatId": chat, "afterSeq": 0 }))
        .await;
    assert!(r.get("result").is_some(), "{r}");
    until("the replay", || {
        let events = again.events(&chat);
        events.iter().any(|e| e["state"] == "finished")
    })
    .await;
    let live = w.head().to_string();
    for line in c.got().iter().chain(&again.got()) {
        if line["method"]
            .as_str()
            .is_some_and(|m| m.starts_with("memory."))
        {
            continue;
        }
        let text = line.to_string();
        assert!(!text.contains(CANARY) && !text.contains(&live), "{text}");
        let mut all = Vec::new();
        keys(line, &mut all);
        for key in [MEMORY_FIELD, "shown", "offered", "cut"] {
            assert!(!all.iter().any(|k| k == key), "{key} in {text}");
        }
    }
    w.stop().await;
}

/// Whether an open record has the config's state (O3 W3).
fn gate_field(record: &Value) -> bool {
    let fields = record.as_object().expect("a record");
    fields.keys().any(|key| key.starts_with("config"))
}

/// T-M3-16 (PN6): closed, discarded, cut off or failed, a task keeps its field, and only the open record has it.
#[tokio::test(flavor = "multi_thread")]
async fn t16_kept_whatever_happens() {
    let w = W::holding("kept", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let want = shown("ok", w.head(), &[U1, U2], &[A1, A3], false);
    in_git(&w.folder("pa"));
    for method in ["task.close", "task.discard", "task.markDone"] {
        let chat = w.chat(&mut c, "pa").await;
        w.run(&mut c, &chat).await;
        w.quiet().await;
        let r = c.call(method, json!({ "chatId": chat })).await;
        assert!(r.get("result").is_some(), "{method}: {r}");
        assert_eq!(w.sm(&chat), want, "{method}");
        let records = w.d().tasks(&chat);
        let later = records.iter().skip(1);
        for record in later.filter(|r| r["type"] != "finished") {
            assert!(record.get(MEMORY_FIELD).is_none(), "{method}: {record}");
        }
    }

    let chat = w.chat(&mut c, "pa").await;
    let refused =
        json!({ "error": { "code": 400, "message": "no", "status": "INVALID_ARGUMENT" } });
    w.tt.push(crate::support::Reply::error(400, &refused));
    let events = w.d().run(&mut c, &chat, "hi").await;
    assert_eq!(events.last().expect("an end").1["state"], "stopped");
    assert_eq!(w.sm(&chat), want, "a provider error");

    let chat = w.chat(&mut c, "pa").await;
    w.tt.push(crate::h24::one("list", &json!({})));
    let never = gate();
    w.tt.push(say("mid").with_step(1, Step::Gate(never)));
    let requests = w.tt.model_requests().len();
    let sent = w.d().send(&mut c, &chat, "hi").await;
    assert!(sent.get("result").is_some(), "{sent}");
    until("the second request", || {
        w.tt.model_requests().len() == requests + 2
    })
    .await;
    let opts = Opts {
        config: "[tasks]\nresume_after_restart = false\n".to_owned(),
        ..Opts::default()
    };
    let after = w.crashed(&opts).await;
    assert_eq!(after.sm(&chat), want, "cut off mid-run");
    after.stop().await;
    w.stop().await;
}

/// T-M3-16 (PN1, PN6): cut off right after the open record, the task resumes with what it recorded; cut off just before it, the task that repair opens is `notReady`.
#[tokio::test(flavor = "multi_thread")]
async fn t16_cut_off_before_the_first_call() {
    let w = W::holding("cut-early", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.run(&mut c, &chat).await;
    let want = w.sm(&chat);
    let stopped = w.stop().await;
    let dir = stopped.lab.home.join("chats").join(&chat);
    let cut = |file: &str, keep: usize| {
        let text = std::fs::read_to_string(dir.join(file)).expect("a store file");
        let kept: Vec<&str> = text.split_inclusive('\n').take(keep).collect();
        put(&dir.join(file), kept.concat());
    };
    cut("messages.jsonl", 1);
    cut("tasks.jsonl", 1);
    let section = Some(mem_in_pa());
    let stopped = resumes_with(stopped, &chat, &want, section).await;
    cut("messages.jsonl", 1);
    cut("tasks.jsonl", 0);
    resumes_with(stopped, &chat, &not_ready(), None).await;
}

/// The cut-off task resumes by itself as one task with this record and this section, and checks nothing.
async fn resumes_with(
    stopped: Stopped,
    chat: &str,
    want: &Value,
    section: Option<String>,
) -> Stopped {
    let resume = svapna_daemon_lib::ResumeGate::new();
    let opts = Opts {
        gate: Some(resume.clone()),
        ..Opts::default()
    };
    let w = stopped.on(&opts).await;
    let _c = w.client().await;
    let before = w.tt.model_requests().len();
    w.tt.push(say("on again"));
    resume.open();
    until("the resumed run", || w.tt.model_requests().len() > before).await;
    w.quiet().await;
    assert_eq!(w.starts(chat).len(), 1, "no second task");
    assert_eq!(w.sm(chat), *want);
    assert_eq!(slot(&w.tt.model_requests()[before]), section);
    assert_eq!(w.steps.count("check"), 0);
    w.stop().await
}

/// T-M3-17 (PN7): a task that opened without the field runs without memory until the chat's next task.
#[tokio::test(flavor = "multi_thread")]
async fn t17_a_task_from_before_memory() {
    let w = W::holding("older", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.run(&mut c, &chat).await;
    let stopped = w.stop().await;
    let file = stopped
        .lab
        .home
        .join("chats")
        .join(&chat)
        .join("tasks.jsonl");
    let mut out = String::new();
    for mut record in crate::support::jsonl(&file) {
        record
            .as_object_mut()
            .expect("a record")
            .remove(MEMORY_FIELD);
        out.push_str(&format!("{record}\n"));
    }
    put(&file, &out);
    let w = stopped.on(&Opts::default()).await;
    let mut c = w.client().await;
    let req = w.run(&mut c, &chat).await;
    assert_eq!(sys(&req), prompt(), "a continue");
    assert_eq!(tool_names(&req), names(false));
    let asked = calls_and_fin(&w, &mut c, &chat, &[&[mo(A1)]]).await;
    assert!(asked[0].text.contains("unknown tool"), "{asked:?}");
    let last = w.tt.model_requests().pop().expect("a request");
    assert_eq!(sys(&last), prompt(), "its last run");
    assert!(finished(&w, &chat)[0].get(MEMORY_FIELD).is_none());
    assert_eq!(w.steps.log(), Vec::<String>::new(), "no read at all");
    let records = w.d().tasks(&chat);
    let none = records.iter().all(|r| r.get(MEMORY_FIELD).is_none());
    assert!(none, "{records:?}");
    let req = w.task(&mut c, &chat).await;
    assert_eq!(slot(&req), Some(mem_in_pa()), "the next task");
    assert_eq!(tool_names(&req), names(true));
    assert_eq!(w.sm(&chat)["state"], "ok");
    w.stop().await;
}

/// Makes a folder a git repo with its files committed.
pub fn in_git(folder: &std::path::Path) {
    for args in [
        &["init", "-q"][..],
        &["add", "-A"],
        &["commit", "-q", "-m", "c1"],
    ] {
        crate::fixture::git(folder, args);
    }
}

/// T-M3-17 (PN7, O7 R1): an onboarding run asks nothing of memory, and has none.
#[tokio::test(flavor = "multi_thread")]
async fn t17_onboarding_has_no_memory() {
    let w = W::holding("onboarding", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let folder = w.folder("pa");
    in_git(&folder);
    w.tt.push(crate::support::turn(&[mo(A1)], "STOP"));
    w.tt.push(say("nothing to propose"));
    w.tt.push(say("nothing to propose"));
    let folder = folder.display().to_string();
    let r = c
        .call("onboarding.start", json!({ "folder": folder }))
        .await;
    let chat = r["result"]["chatId"].as_str().expect("a chat").to_owned();
    assert_eq!(r["result"]["projectId"], PA, "{r}");
    until("onboarding's end", || {
        let log = w.d().log(&chat);
        log.iter().any(|r| r["type"] == "onboardingEnded")
    })
    .await;
    assert_eq!(w.steps.log(), Vec::<String>::new());
    let requests = w.tt.model_requests();
    assert!(requests.len() >= 2);
    let answer = responses(&requests[1]);
    assert_eq!(answer.len(), 1, "{answer:?}");
    assert!(answer[0].2.contains("unknown tool"), "{answer:?}");
    for req in &requests {
        assert!(!sys(req).contains("## Memory\n"));
        let names: Vec<&str> = req.body["tools"][0]["functionDeclarations"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        let want = ["read_file", "list", "search", "propose_project_config"];
        assert_eq!(names, want);
    }
    for record in w.d().tasks(&chat) {
        assert!(record.get(MEMORY_FIELD).is_none(), "{record}");
    }
    w.stop().await;
}

/// T-M3-20 (PN9): a task open starts no process; with the reader's process gone it starts one, and still has its section.
#[tokio::test(flavor = "multi_thread")]
async fn t20_processes() {
    let u = U::of("cost", &mem());
    assert_eq!(u.open(PA, 2_000).await.start.state, StartState::Ok);
    let pids = u.reader.process_ids();
    assert_ne!(pids, Vec::<u32>::new());
    for _ in 0..3 {
        assert_eq!(u.open(PA, 2_000).await.section, mem_in_pa());
    }
    assert_eq!(u.reader.process_ids(), pids, "the same processes");
    for pid in &pids {
        end_process(*pid);
    }
    let opened = u.open(PA, 2_000).await;
    assert_eq!(opened.section, mem_in_pa(), "after the reader died");
    assert_eq!(opened.start.state, StartState::Ok);
    let next = u.reader.process_ids();
    assert_eq!(next.len(), pids.len());
    assert!(next.iter().all(|pid| !pids.contains(pid)));
}

/// T-M3-20: the time a warm open takes at the caps, printed beside its 50 ms target; only a generous bound is asserted.
#[tokio::test(flavor = "multi_thread")]
async fn t20_time() {
    let u = U::of("time", &mem_cap());
    u.open(PA, 2_000).await;
    let mut best = HANG;
    for _ in 0..5 {
        let began = Instant::now();
        let opened = u.open(PA, 2_000).await;
        best = best.min(began.elapsed());
        assert_eq!(opened.start.shown.user.len(), 10);
        assert_eq!(opened.start.shown.project.len(), 20);
    }
    println!("a task open at the caps: {best:?} (target 50 ms)");
    assert!(best < Duration::from_secs(2), "{best:?}");
}

/// T-M3-14 (PN4): a reader that isn't there, and a Stop before anything was read.
#[tokio::test(flavor = "multi_thread")]
async fn t14_no_reader_or_stopped() {
    let project = ProjectId::parse(PA).expect("a project id");
    let none = open_task(None, project.clone(), 2_000, &CancelToken::new()).await;
    assert_eq!(none.start, StartMemory::not_ready());
    let u = U::of("stopped", &mem());
    u.steps.hold("check");
    let cancel = CancelToken::new();
    cancel.cancel();
    let began = Instant::now();
    let stopped = open_task(Some(u.lent()), project, 2_000, &cancel).await;
    assert_eq!(stopped.start, StartMemory::not_ready());
    assert_eq!(stopped.section, "");
    assert!(
        began.elapsed() < Duration::from_secs(4),
        "no wait for memory"
    );
    u.steps.release();
}
