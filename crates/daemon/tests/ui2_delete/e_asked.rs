//! An unused chat that is asked for while it is being deleted stays as long as its record is there: T-426-10, 11, 13, 15 and 16 of i426-repairs-tests.md.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::test_support::DeleteStep;

use crate::c::C;
use crate::s::*;

/// The steps before the chat's record goes.
const BEFORE: [DeleteStep; 3] = [
    DeleteStep::Claimed,
    DeleteStep::Checked,
    DeleteStep::Recorded,
];

/// Asks for the chat as the window does, and has the request read while the delete is held.
async fn ask_held(c: &mut C, method: &str, params: Value, at: &str) -> i64 {
    let id = c.ask(method, params).await;
    is_read(c).await;
    assert_eq!(c.has(id), None, "{at}: it waits for the delete");
    id
}

/// What the request did to the chat, as on any other day.
async fn is_done(l: &L, c: &mut Client, chat: &str, method: &str, r: &Value, at: &str) {
    assert!(r.get("result").is_some(), "{at}: {r}");
    match method {
        "chat.send" | "chat.queue" => {
            until(60, "the message and its answer", || {
                let stored = l.d.messages(chat);
                !of(&stored, "userMessage").is_empty() && !of(&stored, "textDelta").is_empty()
            })
            .await;
            idle(c, chat).await;
            let told = of(&l.d.messages(chat), "userMessage");
            assert_eq!(told.len(), 1, "{at}: {told:?}");
        }
        "chat.subscribe" => assert_eq!(r["result"]["lastSeq"], 0, "{at}"),
        "chat.setMode" => assert_eq!(info(c, chat).await["mode"], "acceptEdits", "{at}"),
        "chat.rename" => assert_eq!(info(c, chat).await["title"], "Mine", "{at}"),
        _ => {}
    }
}

/// T-426-10 a: each request that shows that somebody wants the chat keeps it, from the window that deletes it and from another, at every step before the record goes.
#[tokio::test]
async fn t426_10_it_stays() {
    for step in BEFORE {
        let l = L::new("t426i");
        l.d.tt.route(|_| Some(say("ok")));
        let mut setup = l.d.client().await;
        let mut windows = [C::new(l.d.home()).await, C::new(l.d.home()).await];
        let mut held = Held::at(&l, step);
        for method in [
            "chat.send",
            "chat.queue",
            "chat.subscribe",
            "chat.setMode",
            "chat.rename",
            "chat.get",
        ] {
            for from in 0..2 {
                let at = format!("{step:?}, {method} from window {from}");
                let (chat, clone) = left_alone(&l, &mut setup).await;
                let was = snap(&clone);
                let delete = windows[0].ask("chat.delete", if_unused(&chat)).await;
                held.reached().await;
                let asked = ask_held(&mut windows[from], method, about(method, &chat), &at).await;
                assert_eq!(windows[0].has(delete), None, "{at}");
                held.let_go();
                let left = windows[0].answer(delete).await;
                assert_eq!(left["result"], stays(), "{at}: {left}");
                let r = windows[from].answer(asked).await;
                is_done(&l, &mut setup, &chat, method, &r, &at).await;
                assert!(is_listed(&mut setup, &chat).await, "{at}");
                assert_eq!(pending(&l.d), [] as [String; 0], "{at}: an entry is left");
                if !matches!(method, "chat.send" | "chat.queue") {
                    kept_whole(&was, &clone, &at);
                }
                for c in &mut windows {
                    is_read(c).await;
                    assert_eq!(times_gone(c, &chat), 0, "{at}");
                }
                let left = delete_now(&mut setup, &chat).await;
                let whole = json!({ "deleted": true, "cloneDeleted": true });
                assert_eq!(left["result"], whole, "{at}, later: {left}");
                nothing_left(&l, &mut setup, &chat, Some(&clone), &at).await;
                held.hold_again();
            }
        }
    }
}

/// A delete by hand of a chat that may still be letting its last run go.
async fn delete_now(c: &mut Client, chat: &str) -> Value {
    crate::u::delete(c, &asking(chat, false)).await
}

/// T-426-10 b, c: two windows that ask at once both get what they asked for; one that has closed its connection since leaves the chat whole or gone, never half.
#[tokio::test]
async fn t426_10_two_windows_and_a_closed_one() {
    for step in BEFORE {
        let l = L::new("t426j");
        l.d.tt.route(|_| Some(say("ok")));
        let mut setup = l.d.client().await;
        let mut one = C::new(l.d.home()).await;
        let mut two = C::new(l.d.home()).await;
        let mut held = Held::at(&l, step);

        let at = format!("{step:?}, both windows");
        let (chat, _) = left_alone(&l, &mut setup).await;
        let delete = one.ask("chat.delete", if_unused(&chat)).await;
        held.reached().await;
        let params = about("chat.subscribe", &chat);
        let back = ask_held(&mut two, "chat.subscribe", params, &at).await;
        let sent = ask_held(&mut one, "chat.send", about("chat.send", &chat), &at).await;
        held.let_go();
        assert_eq!(one.answer(delete).await["result"], stays(), "{at}");
        went_well(&two.answer(back).await);
        is_done(
            &l,
            &mut setup,
            &chat,
            "chat.send",
            &one.answer(sent).await,
            &at,
        )
        .await;
        until(60, "the message in the other window", || {
            !of(&two.events(&chat), "userMessage").is_empty()
        })
        .await;
        held.hold_again();

        let at = format!("{step:?}, a closed window");
        let (chat, clone) = left_alone(&l, &mut setup).await;
        let was = snap(&clone);
        let delete = one.ask("chat.delete", if_unused(&chat)).await;
        held.reached().await;
        let params = about("chat.subscribe", &chat);
        ask_held(&mut two, "chat.subscribe", params, &at).await;
        drop(two);
        is_read(&mut one).await;
        held.let_go();
        let left = one.answer(delete).await;
        if left["result"]["deleted"] == true {
            nothing_left(&l, &mut setup, &chat, Some(&clone), &at).await;
        } else {
            assert_eq!(left["result"], stays(), "{at}: {left}");
            assert!(is_listed(&mut setup, &chat).await, "{at}");
            assert_eq!(pending(&l.d), [] as [String; 0], "{at}");
            kept_whole(&was, &clone, &at);
            goes_by_itself(&mut one, &chat).await;
        }
    }
}

/// An `ifUnused` delete takes the chat in the end: no request that is over, and no window that is closed, stands against it.
async fn goes_by_itself(c: &mut C, chat: &str) {
    let end = Instant::now() + Duration::from_secs(20);
    while c.call("chat.delete", if_unused(chat)).await["result"]["deleted"] != true {
        assert!(Instant::now() < end, "{chat} can't go any more");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// T-426-11: a Stop, an unsubscribe, another delete and what a window asks by itself don't keep the chat, from either window.
#[tokio::test]
async fn t426_11_what_does_not_keep_it() {
    for step in BEFORE {
        let l = L::new("t426k");
        let mut setup = l.d.client().await;
        let mut windows = [C::new(l.d.home()).await, C::new(l.d.home()).await];
        let mut held = Held::at(&l, step);
        for (method, unused) in [
            ("chat.cancel", false),
            ("chat.unsubscribe", false),
            ("chat.deletePreview", false),
            ("memory.chatNotices", false),
            ("chat.delete", false),
            ("chat.delete", true),
        ] {
            for from in 0..2 {
                let at = format!("{step:?}, {method} (ifUnused: {unused}) from window {from}");
                let chat = read_only(&l, &mut setup).await;
                went_well(&on_chat(&mut setup, "chat.unsubscribe", &chat).await);
                let delete = windows[0].ask("chat.delete", if_unused(&chat)).await;
                held.reached().await;
                let params = if unused {
                    if_unused(&chat)
                } else {
                    about(method, &chat)
                };
                let asked = ask_held(&mut windows[from], method, params, &at).await;
                held.let_go();
                let left = windows[0].answer(delete).await;
                assert_eq!(left["result"]["deleted"], true, "{at}: {left}");
                let r = windows[from].answer(asked).await;
                if unused {
                    assert_eq!(r["result"], stays(), "{at}: {r}");
                } else {
                    assert_eq!(reason(&r), Some("unknownChat"), "{at}: {r}");
                }
                for c in &windows {
                    until(60, "chat.deleted", || times_gone(c, &chat) > 0).await;
                    assert_eq!(times_gone(c, &chat), 1, "{at}");
                }
                nothing_left(&l, &mut setup, &chat, None, &at).await;
                held.hold_again();
            }
        }
    }
}

/// T-426-11: a window that leaves the chat, deletes it once more and then opens it has it open.
#[tokio::test]
async fn t426_11_in_front_of_one_that_keeps_it() {
    let l = L::new("t426l");
    let mut setup = l.d.client().await;
    let (chat, clone) = left_alone(&l, &mut setup).await;
    let was = snap(&clone);
    let mut held = Held::at(&l, DeleteStep::Checked);
    let mut c = C::new(l.d.home()).await;
    let delete = c.ask("chat.delete", if_unused(&chat)).await;
    held.reached().await;
    let mut leaves = Vec::new();
    for method in ["chat.unsubscribe", "chat.cancel", "memory.chatNotices"] {
        leaves.push(ask_held(&mut c, method, about(method, &chat), method).await);
    }
    let again = ask_held(&mut c, "chat.delete", if_unused(&chat), "again").await;
    let params = about("chat.subscribe", &chat);
    let back = ask_held(&mut c, "chat.subscribe", params, "back").await;
    held.let_go();
    assert_eq!(c.answer(delete).await["result"], stays());
    for id in leaves {
        let r = c.answer(id).await;
        assert_ne!(reason(&r), Some("unknownChat"), "{r}");
    }
    assert_eq!(c.answer(again).await["result"], stays());
    assert_eq!(c.answer(back).await["result"]["lastSeq"], 0);
    assert!(is_listed(&mut setup, &chat).await);
    assert_eq!(pending(&l.d), [] as [String; 0]);
    kept_whole(&was, &clone, "opened again");
    assert_eq!(times_gone(&c, &chat), 0);
}

/// T-426-11: a window that waited to open the chat gets it in every round, whichever of two other windows' deletes that waited beside it goes on first; once it has left, the chat goes.
#[tokio::test]
async fn t426_11_against_later_deletes() {
    let l = L::new("t426m");
    let mut setup = l.d.client().await;
    let mut one = C::new(l.d.home()).await;
    let mut two = C::new(l.d.home()).await;
    let mut others = [C::new(l.d.home()).await, C::new(l.d.home()).await];
    let mut held = Held::at(&l, DeleteStep::Checked);
    for round in 0..if full() { 200 } else { 40 } {
        let at = format!("round {round}");
        let chat = read_only(&l, &mut setup).await;
        went_well(&on_chat(&mut setup, "chat.unsubscribe", &chat).await);
        let delete = one.ask("chat.delete", if_unused(&chat)).await;
        held.reached().await;
        let mut again = Vec::new();
        for c in &mut others {
            again.push(ask_held(c, "chat.delete", if_unused(&chat), &at).await);
        }
        let params = about("chat.subscribe", &chat);
        let back = ask_held(&mut two, "chat.subscribe", params, &at).await;
        held.let_go();
        assert_eq!(one.answer(delete).await["result"], stays(), "{at}");
        let back = two.answer(back).await;
        assert_eq!(back["result"]["lastSeq"], 0, "{at}: {back}");
        for (c, id) in others.iter().zip(again) {
            assert_eq!(c.answer(id).await["result"], stays(), "{at}");
        }
        assert!(is_listed(&mut setup, &chat).await, "{at}");
        went_well(&two.on("chat.unsubscribe", &chat).await);
        let left = one.call("chat.delete", if_unused(&chat)).await;
        assert_eq!(left["result"]["deleted"], true, "{at}, left: {left}");
        held.hold_again();
    }
}

/// Deletes a chat whose folder can't go while a file of it is open; whether both windows had their answers and were told while it still stood, and it went afterwards.
async fn told_before_the_folder(unused: bool) -> bool {
    let at = format!("ifUnused: {unused}");
    let l = L::new("t426n");
    let mut setup = l.d.client().await;
    let (chat, clone) = left_alone(&l, &mut setup).await;
    let mut one = C::new(l.d.home()).await;
    let mut two = C::new(l.d.home()).await;
    let mut held = Held::at(&l, DeleteStep::RecordGone);
    let delete = one.ask("chat.delete", asking(&chat, unused)).await;
    held.reached().await;
    let sent = ask_held(&mut one, "chat.send", about("chat.send", &chat), &at).await;
    let params = about("chat.subscribe", &chat);
    let back = ask_held(&mut two, "chat.subscribe", params, &at).await;
    let file = locked(&clone.join("src/a.js"));
    held.let_go();
    for r in [one.answer(sent).await, two.answer(back).await] {
        assert_eq!(reason(&r), Some("unknownChat"), "{at}: {r}");
    }
    for c in [&one, &two] {
        until(60, "chat.deleted", || times_gone(c, &chat) > 0).await;
    }
    let stood = one.has(delete).is_none() && clone.exists();
    drop(file);
    let left = one.answer(delete).await;
    let went = !clone.exists() && pending(&l.d).is_empty();
    let whole = json!({ "deleted": true, "cloneDeleted": true });
    assert_eq!(left["result"], whole, "{at}: {left}");
    for c in [&one, &two] {
        assert_eq!(times_gone(c, &chat), 1, "{at}");
    }
    stood && went
}

/// T-426-13: what waits is answered and every window is told while the folder is still being removed. The removal gives up after 2 seconds, so a slow machine has three tries.
#[tokio::test]
async fn t426_13_a_slow_folder() {
    for unused in KINDS {
        let mut is_right = false;
        for _ in 0..3 {
            is_right = is_right || told_before_the_folder(unused).await;
        }
        assert!(is_right, "ifUnused: {unused}: told only after the folder");
    }
}

/// Keeps whoever reads the file waiting until it is dropped, or 2 seconds.
fn locked(file: &Path) -> std::fs::File {
    let mut open = std::fs::OpenOptions::new();
    let open = open.read(true).share_mode(0);
    open.open(file).expect("a lock")
}

/// Sends a request that is taken up and then reads the chat's queue, which takes until the file is dropped, and a delete that holds the chat meanwhile.
async fn ask_then_delete(
    l: &L,
    (one, two): (&mut C, &mut C),
    held: &mut Held,
    (chat, method): (&str, &str),
    queue: &str,
) -> (i64, i64) {
    let path = l.d.chat_dir(chat).join("queue.json");
    std::fs::write(&path, queue).expect("a queue");
    let file = locked(&path);
    let asked = two.ask(method, about(method, chat)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let delete = one.ask("chat.delete", if_unused(chat)).await;
    held.reached().await;
    assert_eq!(two.has(asked), None, "{method}: it reads the queue");
    drop(file);
    (asked, delete)
}

/// Whether the chat's damaged queue has been set aside, which a request does just before it claims the chat.
fn is_set_aside(l: &L, chat: &str) -> bool {
    let files = std::fs::read_dir(l.d.chat_dir(chat)).expect("the chat's folder");
    files.flatten().any(|file| {
        let name = file.file_name();
        name.to_string_lossy().starts_with("queue.json.damaged-")
    })
}

/// T-426-15: a request that was taken up before the delete began, and only then finds the chat held by it, keeps the chat. One that came too late to be taken up before waits with the others and never sets the queue aside; it is tried again.
#[tokio::test]
async fn t426_15_already_on_its_way() {
    let l = L::new("t426o");
    l.d.tt.route(|_| Some(say("ok")));
    let mut setup = l.d.client().await;
    let mut one = C::new(l.d.home()).await;
    let mut two = C::new(l.d.home()).await;
    let mut held = Held::at(&l, DeleteStep::Claimed);
    for method in ["chat.send", "chat.queue", "chat.subscribe"] {
        let mut is_met = false;
        for _ in 0..3 {
            let (chat, clone) = left_alone(&l, &mut setup).await;
            let windows = (&mut one, &mut two);
            let what = (chat.as_str(), method);
            let (asked, delete) = ask_then_delete(&l, windows, &mut held, what, "damaged").await;
            let end = Instant::now() + Duration::from_secs(5);
            while !is_set_aside(&l, &chat) && Instant::now() < end {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            is_met = is_set_aside(&l, &chat);
            for _ in 0..5 {
                is_read(&mut one).await;
            }
            assert_eq!(two.has(asked), None, "{method}: it waits for the delete");
            held.let_go();
            let left = one.answer(delete).await;
            assert_eq!(left["result"], stays(), "{method}: {left}");
            let r = two.answer(asked).await;
            is_done(&l, &mut setup, &chat, method, &r, method).await;
            assert!(clone.exists(), "{method}: its copy");
            assert_eq!(pending(&l.d), [] as [String; 0], "{method}");
            assert_eq!(times_gone(&one, &chat), 0, "{method}");
            held.hold_again();
            if is_met {
                break;
            }
        }
        assert!(is_met, "{method}: never taken up before the delete");
    }
}

/// T-426-15: such a request also stands against the deletes of two other windows that waited beside it, until it is through. It may reach the claim too late and lose to the first delete, but not each time.
#[tokio::test]
async fn t426_15_against_later_deletes() {
    let l = L::new("t426s");
    l.d.tt.route(|_| Some(say("ok")));
    let mut setup = l.d.client().await;
    let mut one = C::new(l.d.home()).await;
    let mut two = C::new(l.d.home()).await;
    let mut others = [C::new(l.d.home()).await, C::new(l.d.home()).await];
    let mut held = Held::at(&l, DeleteStep::Claimed);
    let empty = json!({ "v": 1, "pending": [], "returned": [] }).to_string();
    for method in ["chat.send", "chat.queue", "chat.subscribe"] {
        let mut kept = 0;
        for round in 0..if full() { 40 } else { 8 } {
            let at = format!("{method}, round {round}");
            let chat = read_only(&l, &mut setup).await;
            went_well(&on_chat(&mut setup, "chat.unsubscribe", &chat).await);
            let windows = (&mut one, &mut two);
            let what = (chat.as_str(), method);
            let (asked, delete) = ask_then_delete(&l, windows, &mut held, what, &empty).await;
            let mut again = Vec::new();
            for c in &mut others {
                again.push(ask_held(c, "chat.delete", if_unused(&chat), &at).await);
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
            held.let_go();
            let left = one.answer(delete).await;
            let r = two.answer(asked).await;
            for (c, id) in others.iter().zip(again) {
                assert_eq!(c.answer(id).await["result"], stays(), "{at}");
            }
            if left["result"]["deleted"] == true {
                assert_eq!(reason(&r), Some("unknownChat"), "{at}: {r}");
            } else {
                kept += 1;
                is_done(&l, &mut setup, &chat, method, &r, &at).await;
                assert!(is_listed(&mut setup, &chat).await, "{at}");
            }
            held.hold_again();
        }
        assert!(kept > 0, "{method}: it lost each time");
    }
}

/// The states of the chat's workspace that this window was told, from its `skip`th line on.
fn states(c: &C, chat: &str, skip: usize) -> Vec<String> {
    let lines = c.got().into_iter().skip(skip);
    let own = lines.filter(|n| n["method"] == "chat.workspace" && n["params"]["chatId"] == chat);
    own.map(|n| n["params"]["state"].as_str().expect("a state").to_owned())
        .collect()
}

/// Where the chat's copy is, or is being made.
fn copy_path(l: &L, chat: &str) -> PathBuf {
    let record = l.d.daemon.store().read_workspace(&chat_id(chat));
    let record = record.expect("read").expect("a record");
    PathBuf::from(record.path.expect("a path"))
}

/// A new chat that no window has open and whose copy is being made, its folder there already.
async fn half_copied(l: &L, c: &mut Client) -> (String, Hold) {
    let slow = Hold::new(&l.w.repo, 30);
    let (chat, _) = new_chat(c, &l.w.repo).await;
    went_well(&on_chat(c, "chat.unsubscribe", &chat).await);
    until(60, "the copy is begun", || {
        ws(&l.d, &chat).as_deref() == Some("preparing") && copy_path(l, &chat).exists()
    })
    .await;
    (chat, slow)
}

/// T-426-16 a: asked for before the delete has stopped the copying, the chat stays and its copy is made on, not once more.
#[tokio::test]
async fn t426_16_the_copying_goes_on() {
    for method in ["chat.subscribe", "chat.get", "chat.setMode"] {
        let l = L::new("t426p");
        let mut setup = l.d.client().await;
        let mut one = C::new(l.d.home()).await;
        let mut two = C::new(l.d.home()).await;
        let mut watch = C::new(l.d.home()).await;
        let mut held = Held::at(&l, DeleteStep::Claimed);
        let (chat, slow) = half_copied(&l, &mut setup).await;
        let clone = copy_path(&l, &chat);
        is_read(&mut watch).await;
        let heard = watch.got().len();
        let delete = one.ask("chat.delete", if_unused(&chat)).await;
        held.reached().await;
        let asked = ask_held(&mut two, method, about(method, &chat), method).await;
        held.let_go();
        let left = one.answer(delete).await;
        assert_eq!(left["result"], stays(), "{method}: {left}");
        let r = two.answer(asked).await;
        is_done(&l, &mut setup, &chat, method, &r, method).await;
        slow.release();
        assert_eq!(settled(&l.d, &chat).await, "ready", "{method}");
        until(60, "the window hears that it is ready", || {
            states(&watch, &chat, heard).contains(&"ready".to_owned())
        })
        .await;
        assert_eq!(states(&watch, &chat, heard), ["ready"], "{method}");
        assert_eq!(copy_path(&l, &chat), clone, "{method}");
        assert_eq!(clones(&l.w).len(), 1, "{method}: {:?}", clones(&l.w));
    }
}

/// T-426-16 b: the copy got ready by itself while the delete looked at the chat; asked for after that, the chat has this one copy.
#[tokio::test]
async fn t426_16_ready_meanwhile() {
    let l = L::new("t426q");
    let mut setup = l.d.client().await;
    let mut c = C::new(l.d.home()).await;
    let mut held = Held::at_each(&l, &[DeleteStep::Claimed, DeleteStep::Checked]);
    let (chat, slow) = half_copied(&l, &mut setup).await;
    let clone = copy_path(&l, &chat);
    let delete = c.ask("chat.delete", if_unused(&chat)).await;
    held.reached().await;
    slow.release();
    assert_eq!(settled(&l.d, &chat).await, "ready");
    held.let_one_go();
    held.reached().await;
    let params = about("chat.subscribe", &chat);
    let back = ask_held(&mut c, "chat.subscribe", params, "checked").await;
    held.let_go();
    assert_eq!(c.answer(delete).await["result"], stays());
    went_well(&c.answer(back).await);
    l.d.tt.route(|_| Some(say("ok")));
    went_well(&send(&mut setup, &chat, "hello").await);
    idle(&mut setup, &chat).await;
    assert_eq!(settled(&l.d, &chat).await, "ready");
    assert_eq!(clones(&l.w).len(), 1, "a second copy: {:?}", clones(&l.w));
    assert_eq!(copy_path(&l, &chat), clone);
}

/// T-426-16 c, d: with nobody asking, or deleted by hand, the chat goes with its half copy.
#[tokio::test]
async fn t426_16_it_goes_half_copied() {
    for (unused, method) in [(true, "memory.chatNotices"), (false, "chat.subscribe")] {
        let at = format!("ifUnused: {unused}");
        let l = L::new("t426r");
        let mut setup = l.d.client().await;
        let mut c = C::new(l.d.home()).await;
        let mut held = Held::at(&l, DeleteStep::Claimed);
        let (chat, slow) = half_copied(&l, &mut setup).await;
        let clone = copy_path(&l, &chat);
        let delete = c.ask("chat.delete", asking(&chat, unused)).await;
        held.reached().await;
        let asked = ask_held(&mut c, method, about(method, &chat), &at).await;
        held.let_go();
        let left = c.answer(delete).await;
        assert_eq!(left["result"]["deleted"], true, "{at}: {left}");
        let r = c.answer(asked).await;
        assert_eq!(reason(&r), Some("unknownChat"), "{at}: {r}");
        slow.release();
        nothing_left(&l, &mut setup, &chat, Some(&clone), &at).await;
        assert_eq!(clones(&l.w), [] as [String; 0], "{at}");
    }
}
