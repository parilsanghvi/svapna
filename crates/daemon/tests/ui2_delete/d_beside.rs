//! A delete goes on beside its connection, and only requests about its own chat wait for it: T-426-01 to 08, 12 and 14 of i426-repairs-tests.md.

use std::sync::Arc;

use serde_json::{Value, json};
use svapna_daemon_lib::test_support::DeleteStep;

use crate::c::C;
use crate::h24::send_to_prompt;
use crate::s::*;

const STEPS: [DeleteStep; 5] = [
    DeleteStep::Claimed,
    DeleteStep::Checked,
    DeleteStep::Recorded,
    DeleteStep::RecordGone,
    DeleteStep::FolderGone,
];

/// The text of the chat's answers that this window has got.
fn heard_text(c: &C, chat: &str) -> String {
    let events = c.events(chat).into_iter();
    let deltas = events.filter(|e| e["type"] == "textDelta");
    deltas
        .filter_map(|e| e["text"].as_str().map(str::to_owned))
        .collect()
}

/// How the chat's last run ended.
fn why_stopped(d: &D, chat: &str) -> Option<Value> {
    let last = of(&d.messages(chat), "taskState").pop()?;
    (last["state"] == "stopped").then(|| last["reason"].clone())
}

/// An answer that says `one`, then `two` once `first` opens, and goes on until `last` does.
fn in_parts(first: &Arc<tokio::sync::Semaphore>, last: &Arc<tokio::sync::Semaphore>) -> Reply {
    let chunks = [
        chunk(&[text("one ")], None),
        chunk(&[text("two ")], None),
        chunk(&[], Some("STOP")),
    ];
    Reply::sse(&chunks)
        .with_step(1, Step::Gate(Arc::clone(first)))
        .with_step(3, Step::Gate(Arc::clone(last)))
}

/// Starts a run in `chat` that says `one` and waits.
async fn at_work(
    l: &L,
    c: &mut Client,
    chat: &str,
) -> (Arc<tokio::sync::Semaphore>, Arc<tokio::sync::Semaphore>) {
    let (first, last) = (gate(), gate());
    l.d.tt.push(in_parts(&first, &last));
    went_well(&send(c, chat, "go").await);
    until(60, "the answer begins", || {
        !of(&l.d.messages(chat), "textDelta").is_empty()
    })
    .await;
    (first, last)
}

/// T-426-01: at every step of a delete the same window's other chats go on: new text, a permission, a message, two chats opened, a new one, a Stop and the list.
#[tokio::test]
async fn t426_01_the_window_works() {
    for unused in KINDS {
        for step in STEPS {
            let at = format!("ifUnused: {unused}, {step:?}");
            let l = L::new("t426a");
            let mut setup = l.d.client().await;
            let (busy, _) = copied(&l, &mut setup).await;
            let (asks, clone) = copied(&l, &mut setup).await;
            let (idle, _) = copied(&l, &mut setup).await;
            let (gone, _) = left_alone(&l, &mut setup).await;
            let edit = json!({ "path": "src/a.js", "oldString": "SENT-SRC", "newString": "NEW" });
            l.d.tt.push(one("edit_file", &edit));
            let ask = send_to_prompt(&l.d, &mut setup, &asks, "permissionAsked").await;
            let (first, _last) = at_work(&l, &mut setup, &busy).await;
            // The chat with the edit may be reminded of its open changes, which takes one more.
            l.d.tt.push_all([say("ok"), say("ok"), say("ok")]);

            let mut held = Held::at(&l, step);
            let mut c = C::new(l.d.home()).await;
            let other = C::new(l.d.home()).await;
            let delete = c.ask("chat.delete", asking(&gone, unused)).await;
            held.reached().await;

            for chat in [&busy, &idle] {
                let params = json!({ "chatId": chat, "afterSeq": 0 });
                went_well(&c.call("chat.subscribe", params).await);
            }
            open(&first);
            until(60, "the new text", || heard_text(&c, &busy) == "one two ").await;
            let params = json!({
                "chatId": asks, "askId": ask["askId"], "answer": "allowOnce",
            });
            went_well(&c.call("permission.answer", params).await);
            until(60, "the tool has run", || {
                !of(&l.d.messages(&asks), "toolResult").is_empty()
            })
            .await;
            let file = std::fs::read_to_string(clone.join("src/a.js")).expect("a file");
            assert!(file.contains("NEW"), "{at}: {file}");
            let params = json!({ "chatId": idle, "message": spans("hello") });
            went_well(&c.call("chat.send", params).await);
            until(60, "the answer", || heard_text(&c, &idle) == "ok").await;
            let params = json!({ "folder": folder(&l.w.plain) });
            went_well(&c.call("chat.create", params).await);
            went_well(&c.on("chat.cancel", &busy).await);
            until(60, "the Stop", || why_stopped(&l.d, &busy).is_some()).await;
            assert_eq!(why_stopped(&l.d, &busy), Some(json!("userStopped")), "{at}");
            let list = c.call("chat.list", json!({})).await;
            let states = list["result"]["chats"].as_array().expect("chats");
            assert!(states.iter().any(|i| i["chatId"] == idle), "{at}: {list}");

            assert_eq!(c.has(delete), None, "{at}: it is still held");
            held.let_go();
            let left = c.answer(delete).await;
            assert_eq!(left["result"]["deleted"], true, "{at}: {left}");
            for window in [&c, &other] {
                until(60, "chat.deleted", || times_gone(window, &gone) > 0).await;
                assert_eq!(times_gone(window, &gone), 1, "{at}");
            }
        }
    }
}

/// The summary that a window shows for the finished task: the one of the `finish_task` call that went well.
fn told_summary(events: &[Value]) -> Option<Value> {
    let calls = of(events, "toolCall").into_iter();
    let call = calls.last().filter(|e| e["name"] == "finish_task")?;
    let results = of(events, "toolResult");
    let went_well = |e: &Value| e["callId"] == call["callId"] && e["outcome"] == "ok";
    results
        .iter()
        .any(went_well)
        .then(|| call["args"]["summary"].clone())
}

/// Waits until this window has the end of the chat's task, and checks that it has all of it.
async fn has_the_end(c: &C, chat: &str) {
    until(60, "the end of the task", || {
        let last = of(&c.events(chat), "taskState").pop();
        last.is_some_and(|e| e["state"] == "finished")
    })
    .await;
    let events = c.events(chat);
    assert_eq!(told_summary(&events), Some(json!("all done")), "{events:?}");
    for kind in ["userMessage", "taskFinished"] {
        assert_eq!(of(&events, kind).len(), 1, "{kind}: {events:?}");
    }
}

/// T-426-02: back from a new, empty chat to one at work, the window gets what is stored and the end of the task before the new one is gone; so does one that comes back only after that end.
#[tokio::test]
async fn t426_02_back_to_a_task() {
    let l = L::new("t426b");
    let mut setup = l.d.client().await;
    let (busy, _) = copied(&l, &mut setup).await;
    let wait = gate();
    let done = one("finish_task", &json!({ "summary": "all done" }));
    l.d.tt.push(crate::h::held(done, &wait));
    went_well(&send(&mut setup, &busy, "go").await);
    requested(&l, 1).await;
    let mut away = C::new(l.d.home()).await;
    let first = away
        .call("chat.subscribe", about("chat.subscribe", &busy))
        .await;
    went_well(&first);
    let last = &first["result"]["lastSeq"];
    until(60, "what is stored so far", || {
        let mut lines = away.got().into_iter();
        lines.any(|n| n["method"] == "chat.event" && n["params"]["seq"] == *last)
    })
    .await;
    went_well(&away.on("chat.unsubscribe", &busy).await);

    let mut c = C::new(l.d.home()).await;
    let made = c
        .call("chat.create", json!({ "folder": folder(&l.w.repo) }))
        .await;
    let (new, _) = ids(&made);
    assert_eq!(settled(&l.d, &new).await, "ready");
    let mut held = Held::at(&l, DeleteStep::RecordGone);
    let params = json!({ "chatId": busy, "afterSeq": 0 });
    let back = c.ask("chat.subscribe", params).await;
    let delete = c.ask("chat.delete", if_unused(&new)).await;
    held.reached().await;
    went_well(&c.answer(back).await);
    open(&wait);
    has_the_end(&c, &busy).await;
    assert_eq!(told_summary(&away.events(&busy)), None, "it was away");
    let params = json!({ "chatId": busy, "afterSeq": last });
    went_well(&away.call("chat.subscribe", params).await);
    has_the_end(&away, &busy).await;
    assert_eq!(c.has(delete), None, "it is still held");
    held.let_go();
    assert_eq!(c.answer(delete).await["result"]["deleted"], true);
}

/// Every request about the chat that a window can send, with a second delete last.
async fn ask_all(c: &mut C, chat: &str, unused: bool) -> Vec<i64> {
    let mut all = Vec::new();
    for method in [
        "chat.send",
        "chat.queue",
        "chat.subscribe",
        "chat.setMode",
        "chat.rename",
        "chat.get",
        "chat.cancel",
        "chat.unsubscribe",
        "chat.deletePreview",
        "memory.chatNotices",
    ] {
        all.push(c.ask(method, about(method, chat)).await);
    }
    all.push(c.ask("chat.delete", asking(chat, unused)).await);
    all
}

/// T-426-03, 04, 12 and 14: what is sent to a chat that goes, one deleted by hand at any step and an unused one once its record is gone, brings nothing back, whichever window sends it; it is answered without waiting for the folder, and the window's other chats don't wait with it.
#[tokio::test]
async fn t426_03_and_04_requests_about_it() {
    use DeleteStep::{FolderGone, RecordGone};
    let by_hand = STEPS.map(|step| (false, step));
    for (unused, step) in by_hand
        .into_iter()
        .chain([(true, RecordGone), (true, FolderGone)])
    {
        let at = format!("ifUnused: {unused}, {step:?}");
        let l = L::new("t426c");
        let mut setup = l.d.client().await;
        let (busy, _) = copied(&l, &mut setup).await;
        let (gone, clone) = left_alone(&l, &mut setup).await;
        let (_first, _last) = at_work(&l, &mut setup, &busy).await;
        let requests = l.requests();
        let mut held = Held::at(&l, step);
        let mut windows = [C::new(l.d.home()).await, C::new(l.d.home()).await];
        let delete = windows[0].ask("chat.delete", asking(&gone, unused)).await;
        held.reached().await;
        let mut asked = Vec::new();
        for c in &mut windows {
            let all = ask_all(c, &gone, unused).await;
            is_read(c).await;
            if step == FolderGone {
                until(60, "chat.deleted", || times_gone(c, &gone) > 0).await;
                for id in &all {
                    c.answer(*id).await;
                }
            } else {
                assert!(all.iter().all(|id| c.has(*id).is_none()), "{at}: {all:?}");
                assert_eq!(times_gone(c, &gone), 0, "{at}");
            }
            asked.push(all);
        }
        went_well(&windows[0].on("chat.cancel", &busy).await);
        assert_eq!(windows[0].has(delete), None, "{at}");
        held.let_go();
        let left = windows[0].answer(delete).await;
        let whole = json!({ "deleted": true, "cloneDeleted": true });
        assert_eq!(left["result"], whole, "{at}: {left}");
        assert!(!clone.exists(), "{at}: answered before the folder was gone");
        for (c, all) in windows.iter_mut().zip(&asked) {
            let (again, rest) = all.split_last().expect("a delete");
            for id in rest {
                let r = c.answer(*id).await;
                assert_eq!(reason(&r), Some("unknownChat"), "{at}: {r}");
            }
            let again = c.answer(*again).await;
            if unused {
                assert_eq!(again["result"], stays(), "{at}");
            } else {
                assert_eq!(reason(&again), Some("unknownChat"), "{at}: {again}");
            }
            for id in ask_all(c, &gone, unused).await.iter().take(2) {
                let r = c.answer(*id).await;
                assert_eq!(reason(&r), Some("unknownChat"), "{at}, after it: {r}");
            }
            until(60, "chat.deleted", || times_gone(c, &gone) > 0).await;
            is_read(c).await;
            let lines = c.got();
            let at_its_end = lines.iter().position(|n| n["method"] == "chat.deleted");
            let after = &lines[at_its_end.expect("the end") + 1..];
            let late = after.iter().filter(|n| n["params"]["chatId"] == gone);
            assert_eq!(late.count(), 0, "{at}: {after:?}");
        }
        nothing_left(&l, &mut setup, &gone, Some(&clone), &at).await;
        assert_eq!(l.requests(), requests, "{at}: a run of a dead chat");
    }
}

/// T-426-04: when the chat stays, for what waits and for a file of the user's in its copy, what waited is done in order.
#[tokio::test]
async fn t426_04_it_stays_after_all() {
    let l = L::new("t426d");
    let mut setup = l.d.client().await;
    let (chat, clone) = left_alone(&l, &mut setup).await;
    put(&clone, "mine.txt", "work of the user's\n");
    // For each message one, and one more when its task is reminded of the file.
    l.d.tt
        .push_all([say("ok"), say("ok"), say("ok"), say("ok")]);
    let mut held = Held::at(&l, DeleteStep::Claimed);
    let mut c = C::new(l.d.home()).await;
    let delete = c.ask("chat.delete", if_unused(&chat)).await;
    held.reached().await;
    let params = json!({ "chatId": chat, "afterSeq": 0 });
    let back = c.ask("chat.subscribe", params).await;
    let sent = c.say(&chat, "first").await;
    let queued = c.line_up(&chat, "second").await;
    went_well(&c.call("chat.list", json!({})).await);
    for id in [back, sent, queued] {
        assert_eq!(c.has(id), None, "it waits");
    }
    held.let_go();
    assert_eq!(c.answer(delete).await["result"], stays());
    assert_eq!(c.answer(back).await["result"]["lastSeq"], 0);
    for id in [sent, queued] {
        went_well(&c.answer(id).await);
    }
    until(60, "both messages", || {
        of(&c.events(&chat), "userMessage").len() == 2
    })
    .await;
    crate::u::idle(&mut setup, &chat).await;
    let told = of(&l.d.messages(&chat), "userMessage");
    let texts: Vec<&Value> = told.iter().map(|m| &m["spans"][0]["text"]).collect();
    assert_eq!(texts, ["first", "second"]);
    assert!(clone.join("mine.txt").exists());
    assert_eq!(pending(&l.d), [] as [String; 0]);
    assert_eq!(times_gone(&c, &chat), 0);
}

/// Whether this window's list has the chat.
async fn lists(c: &mut C, chat: &str) -> bool {
    let list = c.call("chat.list", json!({})).await;
    let chats = list["result"]["chats"].as_array().expect("chats");
    chats.iter().any(|one| one["chatId"] == chat)
}

/// T-426-06: the delete is finished although its window is gone, and the others are told once; a window that connects after they were told has a list without the chat and is told nothing.
#[tokio::test]
async fn t426_06_the_window_drops() {
    for unused in KINDS {
        for step in STEPS {
            let at = format!("ifUnused: {unused}, {step:?}");
            let l = L::new("t426e");
            let mut setup = l.d.client().await;
            let (chat, clone) = left_alone(&l, &mut setup).await;
            let mut held = Held::at(&l, step);
            let mut c = C::new(l.d.home()).await;
            let other = C::new(l.d.home()).await;
            c.ask("chat.delete", asking(&chat, unused)).await;
            held.reached().await;
            drop(c);
            let mut c = C::new(l.d.home()).await;
            let is_late = step == DeleteStep::FolderGone;
            let is_gone = is_late || step == DeleteStep::RecordGone;
            assert_eq!(lists(&mut c, &chat).await, !is_gone, "{at}");
            let times = if is_late { [0, 1] } else { [1, 1] };
            held.let_go();
            for (window, times) in [&c, &other].into_iter().zip(times) {
                let what = format!("{at}: chat.deleted");
                until(60, &what, || times_gone(window, &chat) >= times).await;
            }
            until(60, "the copy", || {
                !clone.exists() && pending(&l.d).is_empty()
            })
            .await;
            nothing_left(&l, &mut setup, &chat, Some(&clone), &at).await;
            assert!(!lists(&mut c, &chat).await, "{at}");
            let told = [&c, &other].map(|window| times_gone(window, &chat));
            assert_eq!(told, times, "{at}");
        }
    }
}

/// T-426-07: Quit in the middle gets to its end with the delete still held, stops a task beside it as the user's Stop, and the next start has nothing of the chat; for a daemon that dies there, see U2-70.
#[tokio::test]
async fn t426_07_a_quit() {
    for unused in KINDS {
        for step in STEPS {
            let at = format!("ifUnused: {unused}, {step:?}");
            let l = L::new("t426f");
            let mut setup = l.d.client().await;
            let (busy, _) = copied(&l, &mut setup).await;
            let (chat, clone) = left_alone(&l, &mut setup).await;
            let (_first, _last) = at_work(&l, &mut setup, &busy).await;
            let record = l.d.chat_dir(&chat).join("meta.json");
            let mut held = Held::at(&l, step);
            let mut c = C::new(l.d.home()).await;
            c.ask("chat.delete", asking(&chat, unused)).await;
            held.reached().await;
            let L { w, d } = l;
            let D {
                daemon,
                tt,
                keys,
                home,
                key,
            } = d;
            let token = home.path.join("daemon").join("token");
            let release = async {
                until(60, "Quit while it is held", || !token.exists()).await;
                held.let_go();
            };
            let (stopped, ()) = tokio::join!(daemon.stop(), release);
            let _ = stopped.expect("stop");
            // The tests' daemon goes on with it, as its process is still there.
            until(60, "the delete", || !clone.exists() && !record.exists()).await;
            drop((c, setup));
            let d = crate::h24::start_on(&w, home, tt, keys, key, &Opts::default());
            let l = L { w, d };
            let mut c = l.d.client().await;
            until(60, "the sweep", || pending(&l.d).is_empty()).await;
            nothing_left(&l, &mut c, &chat, Some(&clone), &at).await;
            assert_eq!(why_stopped(&l.d, &busy), Some(json!("userStopped")), "{at}");
        }
    }
}

/// T-426-08 a and 05: of many deletes only the held one waits, each has one answer of its own, and a chat at work is refused at once.
#[tokio::test]
async fn t426_08_many_at_once() {
    let l = L::new("t426g");
    let mut setup = l.d.client().await;
    let (busy, _) = copied(&l, &mut setup).await;
    let (slow, clone) = left_alone(&l, &mut setup).await;
    let mut chats = Vec::new();
    let mut clones = vec![clone];
    for _ in 0..3 {
        let (chat, clone) = left_alone(&l, &mut setup).await;
        chats.push(chat);
        clones.push(clone);
    }
    for _ in 0..16 {
        let chat = read_only(&l, &mut setup).await;
        went_well(&on_chat(&mut setup, "chat.unsubscribe", &chat).await);
        chats.push(chat);
    }
    let (_first, _last) = at_work(&l, &mut setup, &busy).await;
    let mut held = Held::of(&l, DeleteStep::RecordGone, Some(&slow));
    let mut c = C::new(l.d.home()).await;
    let first = c.ask("chat.delete", asking(&slow, false)).await;
    held.reached().await;
    let mut asked = Vec::new();
    for (n, chat) in chats.iter().enumerate() {
        asked.push(c.ask("chat.delete", asking(chat, n % 2 == 0)).await);
    }
    let r = c.call("chat.delete", asking(&busy, false)).await;
    assert_eq!(reason(&r), Some("chatBusy"), "{r}");
    let r = c.call("chat.delete", if_unused(&busy)).await;
    assert_eq!(r["result"], stays(), "{r}");
    for id in &asked {
        let r = c.answer(*id).await;
        assert_eq!(r["result"]["deleted"], true, "{r}");
    }
    assert_eq!(c.has(first), None, "it is still held");
    let entry = clones[0].display().to_string();
    assert_eq!(pending(&l.d), [entry], "the held one keeps its entry");
    held.let_go();
    assert_eq!(c.answer(first).await["result"]["deleted"], true);
    asked.push(first);
    for id in asked {
        let lines = c.got();
        let own = lines.iter().filter(|line| line["id"] == id);
        assert_eq!(own.count(), 1, "one answer to {id}");
    }
    until(60, "the copies", || {
        pending(&l.d).is_empty() && clones.iter().all(|clone| !clone.exists())
    })
    .await;
    assert!(is_listed(&mut setup, &busy).await);
}

/// T-426-08 a, its held one unused: a delete by hand of another chat is done meanwhile, and the daemon answers.
#[tokio::test]
async fn t426_08_by_hand_beside_an_unused_one() {
    for step in [DeleteStep::Recorded, DeleteStep::RecordGone] {
        let l = L::new("t426h");
        let mut setup = l.d.client().await;
        let (slow, _) = left_alone(&l, &mut setup).await;
        let (other, _) = left_alone(&l, &mut setup).await;
        let mut held = Held::of(&l, step, Some(&slow));
        let mut c = C::new(l.d.home()).await;
        let mut window = C::new(l.d.home()).await;
        let first = c.ask("chat.delete", if_unused(&slow)).await;
        held.reached().await;
        let second = c.ask("chat.delete", asking(&other, false)).await;
        went_well(&window.call("chat.list", json!({})).await);
        let r = c.answer(second).await;
        assert_eq!(r["result"]["deleted"], true, "{step:?}: {r}");
        assert_eq!(c.has(first), None, "{step:?}: it is still held");
        held.let_go();
        assert_eq!(c.answer(first).await["result"]["deleted"], true);
    }
}
