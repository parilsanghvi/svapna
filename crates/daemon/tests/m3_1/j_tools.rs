//! When a task has the memory tools, and what a request says of them (TD): T-M3-08, 17, 36 to 44 and 108.

use std::path::Path;

use serde_json::{Value, json};
use svapna_memory::{LiveRef, WriteInputs};

use crate::build::{Files, fields};
use crate::fix::*;
use crate::h::{Lab, put};
use crate::support::{Client, call, jsonl, say, turn};
use crate::t::*;
use crate::w::*;

/// One memory that a root opens.
fn only(at: &str) -> Files {
    let (scope, id) = at.split_once("/nodes/").expect("a node");
    mem_0().with(|t| {
        t.root(scope, [id]);
        t.add(at, fields("One", "s", "w"));
    })
}

/// A memory where nothing but this is below the roots.
fn beside(at: &str) -> Files {
    mem_roots().with(|t| {
        if at.contains("tombstones") {
            t.old_tomb(at);
        } else {
            t.add(at, fields("One", "s", "w"));
        }
    })
}

/// A home whose memory was last trusted with `last` and holds `now`.
fn moved(label: &str, last: &Files, now: &Files) -> Lab {
    let lab = trusted(label, last);
    outside(&lab, lab.mem.commit, last, now);
    lab
}

/// T-M3-36 (TD1, M3-A9): a task has both tools when its commit holds a memory it can see, and neither when it doesn't.
#[tokio::test(flavor = "multi_thread")]
async fn t36_when_a_task_has_the_tools() {
    let no_repo = || {
        let lab = trusted("td-gone", &mem());
        std::fs::remove_dir_all(lab.repo()).expect("remove");
        lab
    };
    let rows: Vec<(&str, Lab, &str, bool, &str)> = vec![
        ("empty", trusted("td-0", &mem_0()), "pa", false, "ok"),
        (
            "empty roots",
            trusted("td-roots", &mem_roots()),
            "pa",
            false,
            "ok",
        ),
        (
            "a benched one",
            trusted("td-bench", &beside("PA/bench/00000000")),
            "pa",
            false,
            "ok",
        ),
        (
            "a project tombstone",
            trusted("td-tomb", &beside("PA/tombstones/zzzzzzzz")),
            "pa",
            false,
            "ok",
        ),
        (
            "a user tombstone",
            trusted("td-tomb-u", &beside("user/tombstones/zzzzzzzz")),
            "pa",
            false,
            "ok",
        ),
        (
            "another project's",
            trusted("td-other", &mem_other()),
            "pa",
            false,
            "ok",
        ),
        (
            "the user's",
            trusted("td-user", &only("user/nodes/7k2m9qxa")),
            "pa",
            true,
            "ok",
        ),
        (
            "the project's",
            trusted("td-own", &only("PA/nodes/0d4vh8tr")),
            "pa",
            true,
            "ok",
        ),
        (
            "a project's, elsewhere",
            trusted("td-own-pn", &only("PA/nodes/0d4vh8tr")),
            "pn",
            false,
            "ok",
        ),
        (
            "the user's, elsewhere",
            trusted("td-user-pn", &only("user/nodes/7k2m9qxa")),
            "pn",
            true,
            "ok",
        ),
        (
            "held, the last one full",
            moved("td-held", &mem(), &mem_0()),
            "pa",
            true,
            "held",
        ),
        (
            "held, the last one empty",
            moved("td-held-0", &mem_0(), &mem()),
            "pa",
            false,
            "held",
        ),
        (
            "held, no last one",
            unrecorded("td-none", &mem()),
            "pa",
            false,
            "held",
        ),
        ("unavailable", no_repo(), "pa", false, "unavailable"),
    ];
    for (what, lab, folder, offered, state) in rows {
        let w = W::on(lab, &Opts::default()).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, folder).await;
        let req = w.task(&mut c, &chat).await;
        let sm = w.sm(&chat);
        assert_eq!(sm["state"], state, "{what}: {sm}");
        assert_eq!(sm["offered"], offered, "{what}: {sm}");
        assert_eq!(tool_names(&req), names(offered), "{what}");
        assert_eq!(fm(&w, &chat)["offered"], offered, "{what}");
        w.stop().await;
    }
}

/// A chat whose first task made this call, with its first request's tools.
async fn after(w: &W, c: &mut Client, turns: &[&[Value]]) -> (String, Vec<Value>) {
    let chat = w.chat(c, "pa").await;
    let before = w.tt.model_requests().len();
    calls_and_fin(w, c, &chat, turns).await;
    let tools = declared(&w.tt.model_requests()[before]);
    assert_eq!(w.sm(&chat)["offered"], true);
    (chat, tools)
}

/// T-M3-37, 08, 72 (TD1, UH2, M3-A9): a chat whose earlier task called a memory tool, however the call ended, keeps both whatever memory holds; another chat doesn't get them.
#[tokio::test(flavor = "multi_thread")]
async fn t37_a_chat_that_called_one_keeps_them() {
    let w = W::holding("keeps", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let mut chats = Vec::new();
    for (what, turns) in [
        ("opened", vec![vec![mo(A2)]]),
        ("no such memory", vec![vec![mo("n0n0n0n0")]]),
        ("refused", vec![vec![ma(&["n0n0n0n0"])]]),
        ("not run", vec![vec![ma(&[])]]),
    ] {
        let turns: Vec<&[Value]> = turns.iter().map(Vec::as_slice).collect();
        let (chat, tools) = after(&w, &mut c, &turns).await;
        chats.push((what, chat, tools));
    }
    let chat = w.chat(&mut c, "pa").await;
    w.run(&mut c, &chat).await;
    w.steps.hold("tree");
    let got = calls_and_fin(&w, &mut c, &chat, &[&[mo(A2)]]).await;
    assert_eq!(got[0].answer(), ("ok", OUT));
    w.steps.release();
    chats.push(("not available", chat, chats[0].2.clone()));
    let (silent, _) = after(&w, &mut c, &[&[call("list", &json!({}))]]).await;

    let gone = emptied(&mem(), &["user", "PA"]);
    w.edit(&mem(), &gone);
    for (what, chat, tools) in &chats {
        let req = w.task(&mut c, chat).await;
        assert_eq!(w.sm(chat), shown("ok", w.head(), &[], &[], false), "{what}");
        assert_eq!(declared(&req), *tools, "{what}");
        assert_eq!(sys(&req), prompt(), "{what}");
    }
    let new = w.chat(&mut c, "pa").await;
    for (what, chat) in [("one that called none", &silent), ("a new one", &new)] {
        let req = w.task(&mut c, chat).await;
        assert_eq!(w.sm(chat)["offered"], false, "{what}");
        assert_eq!(tool_names(&req), names(false), "{what}");
    }

    let stopped = w.stop().await;
    std::fs::rename(stopped.lab.repo(), stopped.lab.dir.join("aside.git")).expect("aside");
    let w = stopped.on(&Opts::default()).await;
    let mut c = w.client().await;
    let (_, chat, tools) = &chats[0];
    let req = w.task(&mut c, chat).await;
    let sm = w.sm(chat);
    assert_eq!(
        (&sm["state"], &sm["offered"]),
        (&json!("unavailable"), &json!(true))
    );
    assert_eq!(declared(&req), *tools);
    assert_eq!(sys(&req), prompt());
    w.steps.hold("check");
    let req = w.task(&mut c, chat).await;
    let sm = w.sm(chat);
    assert_eq!(
        (&sm["state"], &sm["offered"]),
        (&json!("notReady"), &json!(true))
    );
    assert_eq!(declared(&req), *tools);
    w.stop().await;
}

/// T-M3-37 (TD1): a memory call of a discarded task counts too.
#[tokio::test(flavor = "multi_thread")]
async fn t37_a_discarded_task_counts() {
    let w = W::holding("discarded", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    crate::a_open::in_git(&w.folder("pa"));
    let chat = w.chat(&mut c, "pa").await;
    crate::h24::clone_of(w.d(), &chat).await.expect("a clone");
    calls(&w, &mut c, &chat, &[&[mo(A2)]]).await;
    let r = c.call("task.discard", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    let records = w.d().tasks(&chat);
    let end = records.iter().find(|r| r["type"] == "discarded");
    let end = end.expect("a discarded record");
    assert!(end.get("memory").is_none(), "{end}");
    w.edit(&mem(), &emptied(&mem(), &["user", "PA"]));
    let mut c = w.client().await;
    let req = w.task(&mut c, &chat).await;
    assert_eq!(w.sm(&chat)["offered"], true);
    assert_eq!(tool_names(&req), names(true));
    w.stop().await;
}

/// Rewrites a chat's records of one file.
pub fn rewrite(home: &Path, chat: &str, file: &str, change: impl Fn(Vec<Value>) -> Vec<Value>) {
    let file = home.join("chats").join(chat).join(file);
    let lines = change(jsonl(&file))
        .iter()
        .map(|r| format!("{r}\n"))
        .collect::<String>();
    put(&file, lines);
}

/// Sets `meta.json`'s last seq to the last record's, as a crash there leaves it.
pub fn set_last_seq(home: &Path, chat: &str) {
    let dir = home.join("chats").join(chat);
    let last = jsonl(&dir.join("messages.jsonl")).last().expect("a record")["seq"].clone();
    let meta = std::fs::read_to_string(dir.join("meta.json")).expect("meta");
    let mut meta: Value = serde_json::from_str(&meta).expect("meta");
    meta["lastSeq"] = last;
    put(&dir.join("meta.json"), meta.to_string());
}

/// T-M3-108 (TD1, PN2, PN6): a task that repair opens for a stored message has no memory, and has the tools when its chat keeps them.
#[tokio::test(flavor = "multi_thread")]
async fn t108_a_task_that_repair_opens() {
    for (part, offered) in [(mo(A2), true), (call("list", &json!({})), false)] {
        let w = W::holding("repaired", &mem(), &Opts::default()).await;
        let mut c = w.client().await;
        let (chat, _) = after(&w, &mut c, &[&[part]]).await;
        w.run(&mut c, &chat).await;
        let stopped = w.stop().await;
        let home = &stopped.lab.home;
        let messages = jsonl(&home.join("chats").join(&chat).join("messages.jsonl"));
        let asked = messages.iter().rfind(|r| r["type"] == "userMessage");
        let asked = asked.expect("a message")["seq"].as_u64();
        rewrite(home, &chat, "messages.jsonl", |mut all| {
            all.retain(|r| r["seq"].as_u64() <= asked);
            all
        });
        set_last_seq(home, &chat);
        rewrite(home, &chat, "tasks.jsonl", |mut all| {
            all.pop().expect("the second task");
            all
        });
        stopped.tt.push_all([turn(&[mo(A2)], "STOP"), say("ok")]);
        let before = stopped.tt.model_requests().len();
        let offered_now = Value::Bool(offered);
        let w = stopped.on(&Opts::default()).await;
        let mut c = w.client().await;
        until("the task goes on", || {
            w.tt.model_requests().len() >= before + 2
        })
        .await;
        w.quiet().await;
        assert_eq!(w.starts(&chat).len(), 2);
        let mut want = not_ready();
        want["offered"] = offered_now;
        assert_eq!(w.sm(&chat), want);
        let requests = w.tt.model_requests();
        assert_eq!(sys(&requests[before]), prompt());
        assert_eq!(tool_names(&requests[before]), names(offered));
        let last = results(&w, &chat).pop().expect("a result");
        if offered {
            assert_eq!(last.answer(), ("ok", OUT));
        } else {
            assert_eq!(last.outcome, "error");
            assert!(last.text.contains("unknown tool"), "{}", last.text);
        }
        calls_and_fin(&w, &mut c, &chat, &[]).await;
        w.stop().await;
    }
}

/// T-M3-38 (TD1): a call made while the tools weren't declared gives them to no later task, nor does one of a task whose record doesn't say.
#[tokio::test(flavor = "multi_thread")]
async fn t38_a_call_without_the_tools() {
    let w = W::holding("undeclared", &mem_0(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    calls_and_fin(&w, &mut c, &chat, &[&[mo(A1)]]).await;
    let req = w.task(&mut c, &chat).await;
    assert_eq!(w.sm(&chat)["offered"], false);
    assert_eq!(tool_names(&req), names(false));
    w.stop().await;

    let w = W::holding("unsaid", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let (chat, _) = after(&w, &mut c, &[&[mo(A1)]]).await;
    w.edit(&mem(), &emptied(&mem(), &["user", "PA"]));
    let stopped = w.stop().await;
    rewrite(&stopped.lab.home, &chat, "tasks.jsonl", |mut all| {
        let memory = all[0]["memory"].as_object_mut().expect("memory");
        memory.remove("offered").expect("offered");
        all
    });
    let w = stopped.on(&Opts::default()).await;
    let mut c = w.client().await;
    let req = w.task(&mut c, &chat).await;
    assert_eq!(w.sm(&chat)["offered"], false);
    assert_eq!(tool_names(&req), names(false));
    w.stop().await;
}

/// T-M3-40 (TD2, PN3): a memory that comes or goes while a task is open changes the next task alone.
#[tokio::test(flavor = "multi_thread")]
async fn t40_fixed_for_the_task() {
    for (label, first, then) in [
        (
            "comes",
            mem_roots(),
            mem_roots().with(|t| {
                t.root("PA", [A2]);
                t.add("PA/nodes/5b1n0wqe", mem().node("PA/nodes/5b1n0wqe"));
            }),
        ),
        ("goes", mem(), emptied(&mem(), &["user", "PA"])),
    ] {
        let had = label == "goes";
        let w = W::holding(label, &first, &Opts::default()).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, "pa").await;
        let one = w.run(&mut c, &chat).await;
        w.edit(&first, &then);
        let two = w.run(&mut c, &chat).await;
        let w = w.restart(&Opts::default()).await;
        let mut c = w.client().await;
        let three = w.task(&mut c, &chat).await;
        for req in [&one, &two, &three] {
            assert_eq!(tool_names(req), names(had), "{label}");
            assert_eq!(req.body["tools"], one.body["tools"], "{label}");
            assert_eq!(sys(req), sys(&one), "{label}");
            assert_eq!(slot(req).is_some(), had, "{label}");
        }
        let next = w.task(&mut c, &chat).await;
        assert_eq!(tool_names(&next), names(!had), "{label}");
        assert_eq!(slot(&next).is_some(), !had, "{label}");
        w.stop().await;
    }
}

/// T-M3-41 (TD3, MO1, MA1, TD8): the two declarations stand last and change no byte before them, and say exactly what was approved.
#[tokio::test(flavor = "multi_thread")]
async fn t41_place_and_bytes() {
    let mut sent = Vec::new();
    for (label, tree) in [("without", mem_0()), ("with", mem())] {
        let w = W::holding(label, &tree, &Opts::default()).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, "pa").await;
        let req = w.task(&mut c, &chat).await;
        let raw = String::from_utf8(req.raw.clone()).expect("text");
        let start = raw.find("\"functionDeclarations\":[").expect("the tools");
        sent.push((declared(&req), raw[start..].to_owned()));
        w.stop().await;
    }
    let (without, with) = (&sent[0], &sent[1]);
    assert_eq!(with.0[..7], without.0[..]);
    let end = without.0.last().expect("a tool").to_string();
    let end = without.1.find(&end).expect("finish_task's bytes") + end.len();
    assert_eq!(with.1[..end], without.1[..end], "every byte before them");
    let [open, applied] = &with.0[7..] else {
        panic!("not two: {:?}", with.0);
    };
    let parameters = |tool: &Value| {
        let keys: Vec<&String> = tool.as_object().expect("a tool").keys().collect();
        assert_eq!(keys.len(), 3, "{keys:?}");
        tool.as_object()
            .expect("a tool")
            .iter()
            .find(|(key, _)| *key != "name" && *key != "description")
            .map(|(_, value)| value.clone())
            .expect("the arguments")
    };
    assert_eq!(open["name"], "memory_open");
    assert_eq!(
        open["description"],
        "Open one svapna memory by its id, taken from the Memory section or from another memory's links. Returns its text, code references and links. Memories are notes from past work: check them against the code before you rely on them."
    );
    assert_eq!(
        parameters(open),
        json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "id": { "type": "string", "description": "The memory's 8-character id." },
            },
            "required": ["id"],
        })
    );
    assert_eq!(applied["name"], "memory_applied");
    assert_eq!(
        applied["description"],
        "Record which svapna memories shaped your work on this task. Call it before finish_task, and only for memories that changed what you did. Only memories listed in the Memory section or opened in this task can be recorded."
    );
    let arguments = parameters(applied);
    assert_eq!(arguments["type"], "object");
    assert_eq!(arguments["additionalProperties"], false);
    assert_eq!(arguments["required"], json!(["ids"]));
    let properties = &arguments["properties"];
    assert_eq!(properties.as_object().expect("properties").len(), 2);
    assert_eq!(
        properties["ids"],
        json!({ "type": "array", "items": { "type": "string" }, "minItems": 1, "maxItems": 50 })
    );
    assert_eq!(
        properties["note"]["description"],
        "How they were used, in one line of at most 200 characters."
    );
    let text = with.0[7..].iter().map(Value::to_string).collect::<String>();
    for never in ["$ref", "pattern", "maxLength"] {
        assert!(!text.contains(never), "{never} in {text}");
    }
}

/// T-M3-42 (TD4): without the tools nothing sent names them, a call to one is an unknown tool, and the error names only the tools the task has.
#[tokio::test(flavor = "multi_thread")]
async fn t42_nothing_names_them() {
    let listing = call("list", &json!({}));
    for (tree, offered) in [(mem_0(), false), (mem(), true)] {
        let w = W::holding("unknown", &tree, &Opts::default()).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, "pa").await;
        let unknown = if offered {
            "memory_list"
        } else {
            "memory_open"
        };
        let wrong = call(unknown, &json!({ "id": A1 }));
        let got = calls(&w, &mut c, &chat, &[&[listing.clone(), wrong]]).await;
        let requests = w.tt.model_requests();
        let first = String::from_utf8(requests[0].raw.clone()).expect("text");
        for name in ["memory_open", "memory_applied", "<memory-"] {
            assert_eq!(first.contains(name), offered, "{name}");
        }
        assert_eq!(got[0].outcome, "notRun", "nothing of that turn runs");
        assert_eq!(got[1].outcome, "error");
        assert_eq!(got[1].memory, Value::Null);
        let known = names(offered);
        let (last, rest) = known.split_last().expect("tools");
        let want = format!(
            "unknown tool \"{unknown}\": the tools are {} and {last}",
            rest.join(", ")
        );
        assert_eq!(got[1].text, want);
        assert_eq!(tool_names(&requests[1]), names(offered));
        w.stop().await;
    }
}

/// T-M3-43 (PN6, TD2, RS4): a task opened by a build without the tools goes on with its entries and without them.
#[tokio::test(flavor = "multi_thread")]
async fn t43_a_task_opened_without_the_tools() {
    let w = W::holding("older", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.run(&mut c, &chat).await;
    let stopped = w.stop().await;
    rewrite(&stopped.lab.home, &chat, "tasks.jsonl", |mut all| {
        all[0]["memory"]["offered"] = json!(false);
        all
    });
    let w = stopped.on(&Opts::default()).await;
    let mut c = w.client().await;
    let req = w.task(&mut c, &chat).await;
    assert_eq!(tool_names(&req), names(false));
    let section = slot(&req).expect("the section");
    assert_eq!(section, mem_in_pa().replacen(PARA, PARA_ALONE, 1));
    let raw = String::from_utf8(req.raw.clone()).expect("text");
    assert!(!raw.contains("memory_open") && !raw.contains("memory_applied"));
    assert_eq!(fm(&w, &chat)["offered"], false);
    w.stop().await;
}

/// The section and the tools of one task, which makes two calls to the model and must send the same in both.
async fn both(w: &W, c: &mut Client, chat: &str, part: &Value) -> (Option<String>, Vec<Value>) {
    let before = w.tt.model_requests().len();
    calls_and_fin(w, c, chat, &[std::slice::from_ref(part)]).await;
    let requests = w.tt.model_requests().split_off(before);
    let [one, two] = &requests[..] else {
        panic!("{} requests", requests.len());
    };
    crate::support::c3_plus(&one.body, &two.body, "within the task");
    assert_eq!(sys(one), sys(two));
    (slot(one), declared(one))
}

/// T-M3-44, 26 (the caching table, RS7, TD2): what each event changes at the next task's first call: the section, the tools, both or neither.
#[tokio::test(flavor = "multi_thread")]
async fn t44_what_each_event_changes() {
    let listing = call("list", &json!({}));
    let mut w = W::holding("table", &mem_roots(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let mut last = both(&w, &mut c, &chat, &listing).await;
    assert_eq!((last.0.clone(), last.1.len()), (None, 7));
    let live = mem().with(|t| {
        for at in [
            "PB/nodes/b7b7b7b7",
            "PB/root",
            "PA/bench/00000000",
            "PA/tombstones/zzzzzzzz",
        ] {
            t.gone(at);
        }
        t.edit("PA/nodes/0d4vh8tr", |n| n.code_refs.clear());
    });
    let gone = emptied(&live, &["user", "PA"]);
    let turned = gone.with(|t| {
        t.root("PA", [A1]);
        t.add("PA/nodes/n5p6q7r8", fields("Back", "s", "w"));
        t.root("PA", ["n5p6q7r8"]);
    });
    let hinted = turned.with(|t| t.edit("PA/nodes/n5p6q7r8", |n| n.open_when = "new".to_owned()));
    let below = hinted.with(|t| {
        t.add("PA/nodes/n6p6q7r8", fields("Below", "s", "w"));
        t.join("PA/nodes/n5p6q7r8", crate::build::opens(["n6p6q7r8"]));
    });
    let deeper = below.with(|t| t.edit("PA/nodes/n6p6q7r8", |n| n.title = "Edited".to_owned()));
    let steps = [
        ("the first memory", &mem_roots(), &live, true, true),
        ("the last one goes", &live, &gone, true, true),
        ("memory is back", &gone, &turned, true, true),
        ("a root entry's hint", &turned, &hinted, true, false),
        ("one below", &hinted, &below, false, false),
        ("one below edited", &below, &deeper, false, false),
    ];
    for (what, old, new, section, tools) in steps {
        w.edit(old, new);
        let now = both(&w, &mut c, &chat, &listing).await;
        assert_eq!(now.0 != last.0, section, "{what}: the section");
        assert_eq!(now.1 != last.1, tools, "{what}: the tools");
        last = now;
    }

    let trusted = w.head();
    let pinned = deeper.with(|t| t.edit("PA/nodes/n6p6q7r8", |n| n.pinned = true));
    let live = LiveRef::At(outside(w.lab(), trusted, &deeper, &pinned));
    assert_eq!(both(&w, &mut c, &chat, &listing).await, last, "held");
    assert_eq!(w.sm(&chat)["state"], "held");
    let taken = w
        .repo()
        .acknowledge(live, Some(trusted), &WriteInputs::default());
    taken.expect("the acknowledge");
    assert_eq!(
        both(&w, &mut c, &chat, &listing).await,
        last,
        "acknowledged"
    );

    let stopped = w.stop().await;
    let aside = stopped.lab.dir.join("aside.git");
    let repo = stopped.lab.repo();
    std::fs::rename(&repo, &aside).expect("aside");
    w = stopped.on(&Opts::default()).await;
    c = w.client().await;
    let without = both(&w, &mut c, &chat, &listing).await;
    assert_eq!((without.0, without.1.len()), (None, 7), "unavailable");
    let stopped = w.stop().await;
    std::fs::remove_dir_all(&repo).ok();
    std::fs::rename(&aside, &repo).expect("back");
    w = stopped.on(&Opts::default()).await;
    c = w.client().await;
    assert_eq!(both(&w, &mut c, &chat, &listing).await, last, "recovered");

    w = w.restart(&with_budget(1)).await;
    c = w.client().await;
    let small = both(&w, &mut c, &chat, &mo("n5p6q7r8")).await;
    assert_eq!(small, (None, last.1.clone()), "a smaller budget");
    let got = results(&w, &chat);
    let opened = got.iter().rfind(|g| g.name == "memory_open");
    assert_eq!(opened.expect("the call").outcome, "ok", "T-M3-31");
    let stopped = w.stop().await;
    std::fs::rename(&repo, &aside).expect("aside again");
    w = stopped.on(&Opts::default()).await;
    c = w.client().await;
    let kept = both(&w, &mut c, &chat, &listing).await;
    assert_eq!(kept, (None, last.1), "unavailable after a memory call");
    assert_eq!(w.sm(&chat)["state"], "unavailable");
    w.stop().await;
}
