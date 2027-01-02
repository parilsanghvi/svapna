//! Deleting one picture, one that is missing or damaged, and one that is used again (T-PC-22, 23, 30).

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt as _;
use std::time::Duration;

use serde_json::{Value, json};

use crate::b::*;
use crate::cl::{self, SONNET, says};
use crate::h::{HELIUM, until};
use crate::support::{Client, say};
use crate::sweep::listen;
use crate::turns::reads;

/// The events of one type a window got within a second after the last one.
async fn told(c: &mut Client, chat: &str, kind: &str) -> Vec<Value> {
    let mut found = Vec::new();
    while let Some(note) = c.chat_event(chat, SECOND).await {
        if note["event"]["type"] == kind {
            found.push(note);
        }
    }
    found
}

/// What `chat.get` and a new subscription say of files that are still there.
async fn held(b: &mut B, chat: &str) -> Value {
    let got = b.c.call("chat.get", json!({ "chatId": chat })).await;
    let mut c = b.client().await;
    let opened = json!({ "chatId": chat, "afterSeq": 0 });
    let opened = c.call("chat.subscribe", opened).await;
    let both = [&got, &opened].map(|answer| answer["result"]["picturesHeld"].clone());
    let none = |held: &Value| held.is_null() || *held == json!([]);
    assert!(both[0] == both[1] || both.iter().all(none), "{both:?}");
    both[0].clone()
}

/// T-PC-22 (ST8), with the plant's case: deleted in the running task from two windows at once; one event with its own `seq` in both and in the replay, the file is gone, and the next request has the line in its place.
#[tokio::test]
async fn t22_during_a_request() {
    listen();
    let mut b = B::start("b8t22", &on(HELIUM)).await;
    let chat = b.chat().await;
    let (first, one) = held_read("g1");
    b.tt.push_all([first, say("Done."), say("Next.")]);
    let pictures = [
        add(&mut b.c, &chat, &png(1)).await,
        add(&mut b.c, &chat, &png(2)).await,
    ];
    done(&raw_send(&mut b.c, &chat, "look", &ids(&pictures)).await);
    b.asked(1).await;
    let mut other = b.t.window(&chat).await;
    let doomed = id(&pictures[1]);
    let (mine, theirs) = tokio::join!(
        about(&mut b.c, "chat.deletePicture", &chat, &doomed),
        about(&mut other, "chat.deletePicture", &chat, &doomed)
    );
    let taken = [&mine, &theirs].map(|answer| answer.get("result").is_some());
    assert!(taken[0] != taken[1], "{mine} {theirs}");
    refused(if taken[0] { &theirs } else { &mine }, "unknownPicture");
    b.holds(&chat, &pictures[..1]).await;
    let stored = b.messages(&chat);
    let event: Vec<&Value> = stored
        .iter()
        .filter(|r| r["type"] == "pictureDeleted")
        .collect();
    assert_eq!(event.len(), 1);
    assert_eq!(
        (&event[0]["id"], &event[0]["number"]),
        (&json!(doomed), &json!(2))
    );
    for window in [&mut b.c, &mut other] {
        let told = told(window, &chat, "pictureDeleted").await;
        assert_eq!(told.len(), 1);
        assert_eq!(told[0]["seq"], event[0]["seq"]);
    }
    let read = about(&mut b.c, "chat.picture", &chat, &doomed).await;
    refused(&read, "unknownPicture");
    one.add_permits(1);
    b.asked(2).await;
    b.t.wait_idle(&chat).await;
    let lines = "[picture 2, left out: deleted by the user]\n[picture 1, added by the user]";
    let hash = pictures[0]["sha256"].as_str().expect("its hash");
    assert_eq!(b.to_gemini()[..3], [lines, hash, "look"]);
    done(&send(&mut b.c, &chat, "and now?", &[]).await);
    b.asked(3).await;
    b.t.wait_idle(&chat).await;
    assert_eq!(b.to_gemini()[..3], [lines, hash, "look"]);
    let sent = b.tt.model_requests()[2].body.to_string();
    assert!(!sent.contains("pictureDeleted") && !sent.contains(&doomed));
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-22 (ST8, C3 R3): on Claude with its reasoning stored a delete costs at most one refusal and one repeat.
#[tokio::test]
async fn t22_with_reasoning_on_claude() {
    listen();
    let mut b = B::start("b8t22c", &on(SONNET)).await;
    let chat = b.chat().await;
    b.door.shut(1);
    b.push([reads("SEAL-1", "c1", "README.md"), says("Done.")]);
    let picture = add(&mut b.c, &chat, &png(1)).await;
    done(&raw_send(&mut b.c, &chat, "look", &[id(&picture)]).await);
    b.asked(1).await;
    done(&about(&mut b.c, "chat.deletePicture", &chat, &id(&picture)).await);
    b.door.open();
    until("the last answer", || b.cl.left() == 0).await;
    b.t.wait_idle(&chat).await;
    assert!(b.cl.refused().len() <= 1, "{:?}", b.cl.refused());
    assert!(b.bodies().len() <= 3, "{}", b.bodies().len());
    let sent = b.to_claude();
    assert_eq!(sent, ["[picture 1, left out: deleted by the user]", "look"]);
    let seen = b.bodies().iter().map(|body| cl::blocks(body).count()).max();
    assert!(seen > Some(3), "the call and its result came along");
    b.is_whole(&chat, &[]);
    assert_eq!(b.files(&chat).len(), 0);
}

/// T-PC-22 (ST8): a file another program holds is tried again; until it is gone, `chat.get` and a new window name it, then `pictureFileGone` comes, which no record holds.
#[tokio::test]
async fn t22_a_held_file() {
    listen();
    let mut b = B::start("b8t22h", &on(HELIUM)).await;
    let chat = b.chat().await;
    b.tt.push(say("Seen."));
    let picture = b.says(&chat, "look", &[png(1)]).await.remove(0);
    let file = b.file(&chat, &picture);
    let hold = || {
        OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&file)
            .expect("held")
    };
    let program = hold();
    done(&about(&mut b.c, "chat.deletePicture", &chat, &id(&picture)).await);
    assert_eq!(held(&mut b, &chat).await, json!([id(&picture)]));
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert!(file.exists());
    assert_eq!(held(&mut b, &chat).await, json!([id(&picture)]));
    drop(program);
    until("the second try", || !file.exists()).await;
    let gone = told(&mut b.c, &chat, "pictureFileGone").await;
    assert_eq!(gone.len(), 1);
    assert_eq!(
        gone[0]["event"],
        json!({ "type": "pictureFileGone", "id": id(&picture) })
    );
    let none = held(&mut b, &chat).await;
    assert!(none.is_null() || none == json!([]), "{none}");
    let stored = std::fs::read_to_string(b.chat_dir(&chat).join("messages.jsonl"));
    assert!(!stored.expect("the records").contains("pictureFileGone"));
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-22 (ST8): held until the next start, and cut off between the event and the file; the start finishes both.
#[tokio::test]
async fn t22_the_next_start_finishes_it() {
    listen();
    let how = on(HELIUM);
    let mut b = B::start("b8t22s", &how).await;
    let chat = b.chat().await;
    b.tt.push(say("Seen."));
    let pictures = b.says(&chat, "look", &[png(1), png(2)]).await;
    let file = b.file(&chat, &pictures[0]);
    let program = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&file)
        .expect("held");
    done(&about(&mut b.c, "chat.deletePicture", &chat, &id(&pictures[0])).await);
    let cut = b.killed(&how, |_| {}).await;
    cut.holds(&chat, &pictures[1..]).await;
    drop(cut);
    let mut b = b.restart(&how).await;
    assert!(file.exists());
    b.c = b.t.window(&chat).await;
    assert_eq!(held(&mut b, &chat).await, json!([id(&pictures[0])]));
    drop(program);
    until("the start's own tries", || !file.exists()).await;
    assert_eq!(told(&mut b.c, &chat, "pictureFileGone").await.len(), 1);
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-30, 22 (MG5, WA1, ST8): what is used again is a copy with its own id and number and the same bytes, a detailed JPEG's too, and stays when the original is deleted, also while the other window is adding it.
#[tokio::test]
async fn t30_used_again() {
    listen();
    let mut b = B::start("b8t30", &on(SONNET)).await;
    let chat = b.chat().await;
    b.push([says("Seen."), says("Again.")]);
    let first = b.says(&chat, "look", &[detailed_jpg(1)]).await.remove(0);
    let read = about(&mut b.c, "chat.picture", &chat, &id(&first)).await;
    assert_eq!(read["result"]["type"], "image/jpeg");
    let bytes = decoded(&read["result"]["data"]);
    let mut other = b.client().await;
    let original = id(&first);
    let (copy, deleted) = tokio::join!(
        raw_add(&mut b.c, &chat, &bytes, false),
        about(&mut other, "chat.deletePicture", &chat, &original)
    );
    done(&deleted);
    let copy = copy["result"]["picture"].clone();
    assert_eq!(copy["sha256"], first["sha256"]);
    assert_eq!((&first["number"], &copy["number"]), (&json!(1), &json!(2)));
    assert_ne!(copy["id"], first["id"]);
    b.holds(&chat, std::slice::from_ref(&copy)).await;
    assert_eq!(
        std::fs::read(b.file(&chat, &copy)).expect("its file"),
        bytes
    );
    b.sends(&chat, "once more", &[id(&copy)]).await;
    let sent = b.to_claude();
    assert_eq!(sent[sent.len() - 3..], whole(&[copy], "once more"));
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-23 (ST9), with the plant's case: gone, one byte changed, another picture in its place, held, and the whole folder gone, each while a task runs; the request has the line, the window the reason, the run goes on, and the file is used again once it is right.
#[tokio::test]
async fn t23_missing_or_damaged() {
    listen();
    for row in ["gone", "changed", "another", "held", "no folder"] {
        let mut b = B::start("b8t23", &on(HELIUM)).await;
        let chat = b.chat().await;
        let ((first, one), (second, two)) = (held_read("g1"), held_read("g2"));
        b.tt.push_all([first, second, say("Done."), say("Next.")]);
        let picture = add(&mut b.c, &chat, &png(1)).await;
        done(&raw_send(&mut b.c, &chat, "look", &[id(&picture)]).await);
        b.asked(1).await;
        let (file, dir) = (b.file(&chat, &picture), b.dir(&chat));
        let bytes = std::fs::read(&file).expect("its bytes");
        let mut program = None;
        let damage = || match row {
            "gone" => std::fs::remove_file(&file).expect("removed"),
            "changed" => {
                let mut changed = bytes.clone();
                let middle = changed.len() / 2;
                changed[middle] ^= 1;
                std::fs::write(&file, changed).expect("changed");
            }
            "another" => std::fs::write(&file, png(2)).expect("replaced"),
            "no folder" => std::fs::remove_dir_all(&dir).expect("removed"),
            _ => {}
        };
        damage();
        if row == "held" {
            let alone = OpenOptions::new().read(true).share_mode(0).open(&file);
            program = Some(alone.expect("held"));
        }
        let read = about(&mut b.c, "chat.picture", &chat, &id(&picture)).await;
        refused(&read, "pictureUnreadable");
        one.add_permits(1);
        b.asked(2).await;
        let line = ["[picture 1, left out: it can't be read]", "look"];
        assert_eq!(b.to_gemini()[..2], line, "{row}");
        drop(program.take());
        std::fs::create_dir_all(&dir).expect("the folder");
        std::fs::write(&file, &bytes).expect("as it was");
        two.add_permits(1);
        b.asked(3).await;
        b.t.wait_idle(&chat).await;
        let back = whole(std::slice::from_ref(&picture), "look");
        assert_eq!(b.to_gemini()[..3], back, "{row}");
        damage();
        if row != "held" {
            done(&send(&mut b.c, &chat, "the next task", &[]).await);
            b.asked(4).await;
            b.t.wait_idle(&chat).await;
            assert_eq!(b.to_gemini()[..2], line, "{row}");
            b.sweep(&[&chat], &[], &[id(&picture)]).await;
        }
    }
}
