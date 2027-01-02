//! The pictures' files and the records that name them (T-PC-13 to 15, 18 to 21, 24, 30).

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use svapna_daemon_lib::{Cleaner, PictureSeams};
use svapna_pictures::{Clean, Format};

use crate::b::*;
use crate::cl::{SONNET, says};
use crate::h::{HELIUM, How, lock, until};
use crate::support::{Step, gate, say};
use crate::sweep::listen;

/// T-PC-13 (ST1, ST2): two files with the right endings, seven true fields in the record, the spans as without pictures, and the files never change.
#[tokio::test]
async fn t13_the_files_and_the_record() {
    listen();
    let mut b = B::start("b8t13", &on(SONNET)).await;
    let chat = b.chat().await;
    let pictures = [
        add(&mut b.c, &chat, &png(1)).await,
        add(&mut b.c, &chat, &jpg(6, "LEAKWORD")).await,
    ];
    let spans = json!([
        { "text": "see ", "origin": "typed" }, { "text": "a\nb", "origin": "pasted" },
    ]);
    b.push([says("Seen."), says("Yes.")]);
    let params = json!({ "chatId": chat, "message": spans, "pictures": ids(&pictures) });
    done(&b.c.call("chat.send", params).await);
    b.ends(&chat).await;
    let record = &b.users(&chat)[0];
    assert_eq!(record["spans"], spans);
    assert_eq!(record["pictures"], json!(pictures));
    for (picture, size) in pictures.iter().zip([(40, 30), (64, 48)]) {
        let fields = picture.as_object().expect("an entry");
        assert_eq!(fields.len(), 7, "{picture}");
        assert_eq!(
            (&picture["width"], &picture["height"]),
            (&json!(size.0), &json!(size.1))
        );
        let name = id(picture);
        assert!(name.len() == 32 && name.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    let files = || {
        let read = |picture| std::fs::read(b.file(&chat, picture)).expect("its file");
        pictures.iter().map(read).collect::<Vec<_>>()
    };
    let before = files();
    assert!(before[0].starts_with(b"\x89PNG") && before[1].starts_with(b"\xff\xd8"));
    b.sends(&chat, "once more", &[]).await;
    switch(&mut b.c, &chat, HELIUM).await;
    let mut b = b.restart(&on(SONNET)).await;
    b.tt.push(say("Here."));
    let chat_again = json!({ "chatId": chat, "afterSeq": 0 });
    done(&b.c.call("chat.subscribe", chat_again).await);
    done(&send(&mut b.c, &chat, "and now?", &[]).await);
    b.t.wait_idle(&chat).await;
    until("the answer", || b.tt.remaining() == 0).await;
    b.t.wait_idle(&chat).await;
    let after: Vec<Vec<u8>> = pictures
        .iter()
        .map(|picture| std::fs::read(b.file(&chat, picture)).expect("its file"))
        .collect();
    assert_eq!(after, before);
    b.sweep(&[&chat], &["LEAKWORD"], &[]).await;
}

/// Cuts the last record of a chat's messages in the middle of its line.
fn cut_last_record(home: &Path, chat: &str) {
    let file = home.join("chats").join(chat).join("messages.jsonl");
    let text = std::fs::read(&file).expect("the records");
    let whole = text.trim_ascii_end();
    let start = whole
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |at| at + 1);
    let middle = start + (whole.len() - start) / 2;
    std::fs::write(&file, &text[..middle]).expect("the cut");
}

/// T-PC-14 (ST3, PC-A4): killed after adding, while writing, in the middle of the message's record and after it; no record names a missing file, and no file is left that nothing names.
#[tokio::test]
async fn t14_killed_around_a_message() {
    listen();
    let how = on(SONNET);
    let mut b = B::start("b8t14", &how).await;
    let chat = b.chat().await;
    let pictures = vec![
        add(&mut b.c, &chat, &png(1)).await,
        add(&mut b.c, &chat, &jpg(1, "x")).await,
    ];
    let added = b
        .killed(&how, |home| {
            let dir = home.join("chats").join(&chat).join("pictures");
            std::fs::write(
                dir.join(format!("{}.png.tmp.77.ab12", "a".repeat(32))),
                b"half",
            )
            .expect("half");
        })
        .await;
    added.holds(&chat, &[]).await;
    assert_eq!(added.users(&chat), [Value::Null; 0]);

    let held = gate();
    switch(&mut b.c, &chat, HELIUM).await;
    b.tt.push(say("Seen.").with_step(0, Step::Gate(Arc::clone(&held))));
    done(&raw_send(&mut b.c, &chat, "look", &ids(&pictures)).await);
    b.asked(1).await;
    let after = b.killed(&how, |_| {}).await;
    after.is_whole(&chat, &[]);
    assert_eq!(after.files(&chat).len(), 2);
    assert_eq!(after.users(&chat).len(), 1);

    let whole = std::fs::read(b.chat_dir(&chat).join("messages.jsonl")).expect("the records");
    let upto = |kind: &str| {
        let text = String::from_utf8_lossy(&whole).into_owned();
        let at = text
            .lines()
            .position(|line| line.contains(kind))
            .expect(kind);
        text.lines()
            .take(at + 1)
            .map(|line| format!("{line}\n"))
            .collect::<String>()
    };
    let only_message = upto("\"userMessage\"");
    let half = b
        .killed(&how, |home| {
            let file = home.join("chats").join(&chat).join("messages.jsonl");
            std::fs::write(file, only_message).expect("the records");
            cut_last_record(home, &chat);
        })
        .await;
    let mut half = half;
    half.holds(&chat, &[]).await;
    let got = half.c.call("chat.get", json!({ "chatId": chat })).await;
    done(&got);
    assert!(!got.to_string().contains("userMessage"), "{got}");
    held.add_permits(1);
    b.ends(&chat).await;
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-14 (ST3, ST5): killed while a message waits in the queue, and between its record and the queue's new file; it is there once, with its pictures.
#[tokio::test]
async fn t14_killed_around_the_queue() {
    listen();
    let how = on(HELIUM);
    let mut b = B::start("b8t14q", &how).await;
    let chat = b.chat().await;
    let held = gate();
    let first = say("One.").with_step(0, Step::Gate(Arc::clone(&held)));
    b.tt.push_all([first, say("Two.")]);
    done(&raw_send(&mut b.c, &chat, "start", &[]).await);
    b.asked(1).await;
    let picture = add(&mut b.c, &chat, &png(1)).await;
    let one = std::slice::from_ref(&picture);
    queue(&mut b.c, &chat, "look", &ids(one)).await;
    let waiting = b.killed(&how, |_| {}).await;
    waiting.is_whole(&chat, &[]);
    assert_eq!(waiting.files(&chat).len(), 1);
    assert_eq!(waiting.waiting(&chat)[0]["pictures"], json!(one));

    let old_queue = std::fs::read(b.chat_dir(&chat).join("queue.json")).expect("the queue");
    held.add_permits(1);
    until("the second answer", || b.tt.remaining() == 0).await;
    b.t.wait_idle(&chat).await;
    let delivered = b
        .killed(&how, |home| {
            let file = home.join("chats").join(&chat).join("queue.json");
            std::fs::write(file, old_queue).expect("the old queue");
        })
        .await;
    delivered.is_whole(&chat, &[]);
    let with_pictures = |b: &B| {
        let users = b.users(&chat);
        users
            .iter()
            .filter(|user| user["pictures"] == json!(one))
            .count()
    };
    assert_eq!(with_pictures(&delivered), 1);
    assert_eq!(delivered.waiting(&chat), [Value::Null; 0]);
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-15 (ST1, WI7): with a file in the folder's place a picture is refused and nothing is written; once it is gone everything works.
#[tokio::test]
async fn t15_a_file_in_the_folders_place() {
    listen();
    let mut b = B::start("b8t15", &on(SONNET)).await;
    let chat = b.chat().await;
    std::fs::write(b.dir(&chat), b"in the way").expect("a file");
    let answer = raw_add(&mut b.c, &chat, &png(1), false).await;
    assert!(answer.get("error").is_some(), "{answer}");
    assert_eq!(
        std::fs::read(b.dir(&chat)).expect("the file"),
        b"in the way"
    );
    std::fs::remove_file(b.dir(&chat)).expect("out of the way");
    b.push([says("Seen.")]);
    b.says(&chat, "look", &[png(1)]).await;
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-18 (ST6): what is taken out goes at once, a window's own go with its connection, 30 times over, and another window's stay.
#[tokio::test]
async fn t18_not_sent_so_not_kept() {
    listen();
    let mut b = B::start("b8t18", &on(SONNET)).await;
    let chat = b.chat().await;
    let mut theirs = Vec::new();
    for seed in 1..=3 {
        theirs.push(add(&mut b.c, &chat, &png(seed)).await);
    }
    for round in 0..30 {
        let mut window = b.client().await;
        let out = add(&mut window, &chat, &png(100)).await;
        done(&about(&mut window, "chat.dropPicture", &chat, &id(&out)).await);
        b.holds(&chat, &theirs).await;
        let most = if round == 0 { 5 } else { 1 };
        for seed in 0..most {
            add(&mut window, &chat, &png(200 + seed)).await;
        }
        assert_eq!(
            b.files(&chat).len(),
            3 + usize::try_from(most).expect("few")
        );
        window.close();
        b.holds(&chat, &theirs).await;
    }
    b.push([says("Three.")]);
    b.sends(&chat, "look", &ids(&theirs)).await;
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-18 (ST6), with the plant's case: the start keeps a picture that only the oldest part of a long chat names, one in the queue and one that came back, and nothing else.
#[tokio::test]
async fn t18_the_start_keeps_what_is_named() {
    listen();
    let how = on(HELIUM);
    let mut b = B::start("b8t18s", &how).await;
    let chat = b.chat().await;
    b.tt.push(say("Seen."));
    let old = b.says(&chat, "look", &[png(1)]).await;
    let note =
        json!({ "type": "textDelta", "messageId": "m", "partIndex": 0, "text": "x".repeat(4_000) });
    let store = b.daemon.store().clone();
    let chat_id = svapna_store::ChatId::parse(&chat).expect("an id");
    for _ in 0..600 {
        let note = note.as_object().expect("a record");
        store.append_message(&chat_id, note).expect("stored");
    }
    let held = gate();
    b.tt.push(say("x").with_step(0, Step::Gate(held)));
    done(&send(&mut b.c, &chat, "go on", &[]).await);
    b.asked(2).await;
    let queued = add(&mut b.c, &chat, &png(2)).await;
    queue(
        &mut b.c,
        &chat,
        "this one",
        &ids(std::slice::from_ref(&queued)),
    )
    .await;
    add(&mut b.c, &chat, &png(3)).await;
    done(&b.c.call("chat.cancel", json!({ "chatId": chat })).await);
    let back = || {
        b.queue_file(&chat)
            .is_some_and(|q| q["returned"][0].is_object())
    };
    until("it comes back", back).await;
    b.t.wait_idle(&chat).await;
    let named = [old[0].clone(), queued];
    let after = b.killed(&how, |_| {}).await;
    after.holds(&chat, &named).await;
    after.is_whole(&chat, &[]);
    drop(after);
    let mut b = b.restart(&how).await;
    b.holds(&chat, &named).await;
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-19 (ST6, WA1): after a dropped connection the window adds the same bytes again; type, size and hash stay, a JPEG's included, though the task is full by now, and the count is made at Send.
#[tokio::test]
async fn t19_the_connection_drops() {
    listen();
    let mut b = B::start("b8t19", &on(HELIUM)).await;
    let chat = b.chat().await;
    let mut window = b.client().await;
    let mut before = vec![
        add(&mut window, &chat, &png(1)).await,
        add(&mut window, &chat, &jpg(3, "x")).await,
    ];
    let bytes = |chat: &str, picture: &Value| std::fs::read(b.file(chat, picture)).expect("bytes");
    let kept: Vec<Vec<u8>> = before.iter().map(|picture| bytes(&chat, picture)).collect();
    for _ in 0..2 {
        window.close();
        b.holds(&chat, &[]).await;
        window = b.client().await;
        refused(
            &raw_send(&mut window, &chat, "look", &ids(&before)).await,
            "unknownPicture",
        );
        let mut again = Vec::new();
        for file in &kept {
            let taken = raw_add(&mut window, &chat, file, true).await;
            again.push(taken["result"]["picture"].clone());
        }
        for (old, new) in before.iter().zip(&again) {
            for field in ["type", "width", "height", "bytes", "sha256"] {
                assert_eq!(old[field], new[field]);
            }
            assert_ne!(old["id"], new["id"]);
        }
        before = again;
    }
    let held = gate();
    let first = say("One.").with_step(0, Step::Gate(Arc::clone(&held)));
    b.tt.push_all([first, say("All.")]);
    done(&raw_send(&mut b.c, &chat, "start", &[]).await);
    b.asked(1).await;
    window.close();
    b.holds(&chat, &[]).await;
    for from in [10, 20, 30, 40] {
        let mut pictures = Vec::new();
        for seed in from..from + 5 {
            pictures.push(add(&mut b.c, &chat, &png(seed)).await);
        }
        queue(&mut b.c, &chat, "more", &ids(&pictures)).await;
    }
    let mut window = b.client().await;
    let new = raw_add(&mut window, &chat, &kept[1], false).await;
    refused(&new, "picturesFull");
    let again = raw_add(&mut window, &chat, &kept[1], true).await;
    let again = again["result"]["picture"].clone();
    let late = raw_queue(&mut window, &chat, "look", &[id(&again)]).await;
    refused(&late, "picturesFull");
    assert!(b.file(&chat, &again).exists(), "it stays in the box");
    done(&about(&mut window, "chat.dropPicture", &chat, &id(&again)).await);
    held.add_permits(1);
    until("the second answer", || b.tt.remaining() == 0).await;
    b.t.wait_idle(&chat).await;
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-20 (ST6, WA1), with the plant's case: neither the x, a second Send nor the end of the connection touches a picture that a record or the queue names.
#[tokio::test]
async fn t20_sent_ones_are_safe() {
    listen();
    let mut b = B::start("b8t20", &on(HELIUM)).await;
    let chat = b.chat().await;
    let held = gate();
    let first = say("One.").with_step(0, Step::Gate(Arc::clone(&held)));
    b.tt.push_all([first, say("Two.")]);
    let mut window = b.client().await;
    let sent = add(&mut window, &chat, &png(1)).await;
    done(&raw_send(&mut window, &chat, "look", &[id(&sent)]).await);
    b.asked(1).await;
    let queued = add(&mut window, &chat, &png(2)).await;
    queue(&mut window, &chat, "and this", &[id(&queued)]).await;
    let draft = add(&mut window, &chat, &png(3)).await;
    for named in [&sent, &queued] {
        let dropped = about(&mut window, "chat.dropPicture", &chat, &id(named)).await;
        refused(&dropped, "unknownPicture");
        let again = raw_queue(&mut window, &chat, "look", &[id(named), id(&draft)]).await;
        refused(&again, "unknownPicture");
    }
    for unsent in [&queued, &draft] {
        let deleted = about(&mut window, "chat.deletePicture", &chat, &id(unsent)).await;
        refused(&deleted, "unknownPicture");
    }
    let bytes = about(&mut window, "chat.picture", &chat, &id(&sent)).await;
    let bytes = decoded(&bytes["result"]["data"]);
    let copy = add(&mut window, &chat, &bytes).await;
    done(&about(&mut window, "chat.dropPicture", &chat, &id(&copy)).await);
    window.close();
    b.holds(&chat, &[sent, queued]).await;
    held.add_permits(1);
    until("the second answer", || b.tt.remaining() == 0).await;
    b.t.wait_idle(&chat).await;
    assert_eq!(b.users(&chat).len(), 2);
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-20 (ST3, ST6): the connection ends while the message is being stored; it is there with its picture, or neither is.
#[tokio::test]
async fn t20_gone_while_it_is_stored() {
    listen();
    let mut b = B::start("b8t20c", &on(HELIUM)).await;
    b.tt.route(|_| Some(say("Seen.")));
    let mut chats = Vec::new();
    for wait in [0, 1, 2, 3, 5, 8, 13, 21, 34, 55] {
        let chat = b.chat().await;
        let mut window = b.client().await;
        let picture = add(&mut window, &chat, &png(wait)).await;
        let named = ids(std::slice::from_ref(&picture));
        let sends = raw_send(&mut window, &chat, "look", &named);
        let _ = tokio::time::timeout(std::time::Duration::from_millis(wait), sends).await;
        drop(window);
        chats.push((chat, picture));
    }
    tokio::time::sleep(SECOND).await;
    for (chat, picture) in &chats {
        let is_stored = !b.users(chat).is_empty();
        let files = if is_stored {
            vec![picture.clone()]
        } else {
            Vec::new()
        };
        b.holds(chat, &files).await;
        b.t.wait_idle(chat).await;
    }
    let chats: Vec<&str> = chats.iter().map(|(chat, _)| chat.as_str()).collect();
    b.sweep(&chats, &[], &[]).await;
}

async fn delete_chat(c: &mut crate::support::Client, chat: &str) -> Value {
    c.call("chat.delete", json!({ "chatId": chat })).await
}

/// T-PC-21 (ST7): a chat goes with its 50 pictures, those in another window's box and a file svapna didn't make; while another program holds one, nothing goes and the chat works.
#[tokio::test]
async fn t21_the_whole_chat() {
    listen();
    let mut b = B::start("b8t21", &on(SONNET)).await;
    let chat = b.chat().await;
    let mut sent = Vec::new();
    for from in (0..50).step_by(5) {
        b.push([says("Seen.")]);
        let files: Vec<Vec<u8>> = (from..from + 5).map(png).collect();
        sent.extend(b.says(&chat, "look", &files).await);
    }
    let mut window = b.client().await;
    sent.push(add(&mut window, &chat, &png(99)).await);
    std::fs::write(b.dir(&chat).join("notes.txt"), b"mine").expect("an extra file");
    let before = b.files(&chat);
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(b.file(&chat, &sent[30]))
        .expect("held open");
    let answer = delete_chat(&mut b.c, &chat).await;
    assert!(answer.get("error").is_some(), "{answer}");
    assert_eq!(b.files(&chat), before, "not one file is gone");
    b.push([says("Still here.")]);
    b.sends(&chat, "are you there?", &[]).await;
    drop(held);
    done(&delete_chat(&mut b.c, &chat).await);
    assert!(!b.dir(&chat).exists());
    let gone = raw_add(&mut window, &chat, &png(1), false).await;
    assert!(gone.get("error").is_some(), "{gone}");
    assert!(!b.dir(&chat).exists());
    b.done();
}

/// T-PC-21 (ST7): a picture that is being taken in while the chat is deleted brings no folder back.
#[tokio::test]
async fn t21_a_late_picture() {
    listen();
    let (go, held) = std::sync::mpsc::channel::<()>();
    let (told, waits) = std::sync::mpsc::channel::<()>();
    let held = Mutex::new((held, told));
    let clean: Cleaner = Arc::new(move |file| {
        let held = lock(&held);
        let _ = held.1.send(());
        let _ = held.0.recv();
        Ok(Clean {
            format: Format::Png,
            width: 40,
            height: 30,
            bytes: file.to_vec(),
        })
    });
    let how = How {
        pictures: PictureSeams {
            clean: Some(clean),
            limit: None,
            models: READERS,
        },
        ..on(SONNET)
    };
    let mut b = B::start("b8t21l", &how).await;
    let chat = b.chat().await;
    let (mut window, late) = (b.client().await, chat.clone());
    let adds = tokio::spawn(async move { raw_add(&mut window, &late, &png(1), false).await });
    until("the library works", || waits.try_recv().is_ok()).await;
    done(&delete_chat(&mut b.c, &chat).await);
    go.send(()).expect("it goes on");
    let answer = adds.await.expect("an answer");
    assert!(answer.get("error").is_some(), "{answer}");
    assert!(!b.dir(&chat).exists(), "the folder is back");
    b.done();
}

/// T-PC-24 (ST2, ST5, ST7, PC-A6), as far as the old build's traces go: pictures it left in a deleted chat go at the start, those of a queue file it wrote anew too, and a sent one shows again.
#[tokio::test]
async fn t24_after_an_older_svapna() {
    listen();
    let how = on(HELIUM);
    let mut b = B::start("b8t24", &how).await;
    let (chat, doomed) = (b.chat().await, b.chat().await);
    b.tt.push_all([say("Seen."), say("Seen.")]);
    b.says(&doomed, "look", &[png(9)]).await;
    let sent = b.says(&chat, "look", &[png(1)]).await;
    let held = gate();
    b.tt.push(say("x").with_step(0, Step::Gate(held)));
    done(&send(&mut b.c, &chat, "go on", &[]).await);
    b.asked(3).await;
    let queued = add(&mut b.c, &chat, &png(2)).await;
    queue(&mut b.c, &chat, "this one", &[id(&queued)]).await;
    done(&delete_chat(&mut b.c, &doomed).await);
    let mut after = b
        .killed(&how, |home| {
            let chats = home.join("chats");
            let dir = chats.join(&doomed).join("pictures");
            std::fs::create_dir_all(&dir).expect("left behind");
            std::fs::write(dir.join(format!("{}.png", "a".repeat(32))), png(3)).expect("a file");
            let file = chats.join(&chat).join("queue.json");
            let text = std::fs::read_to_string(&file).expect("the queue");
            let mut queue: Value = serde_json::from_str(&text).expect("JSON");
            let entry = queue["pending"][0].as_object_mut().expect("an entry");
            assert!(entry.remove("pictures").is_some());
            std::fs::write(&file, queue.to_string()).expect("written anew");
        })
        .await;
    after.holds(&chat, &sent).await;
    assert!(
        !after.dir(&doomed).exists(),
        "the old folder is still there"
    );
    assert_eq!(after.waiting(&chat)[0]["spans"], typed("this one"));
    let shown = about(&mut after.c, "chat.picture", &chat, &id(&sent[0])).await;
    assert_eq!(sha(&decoded(&shown["result"]["data"])), sent[0]["sha256"]);
    done(&b.c.call("chat.cancel", json!({ "chatId": chat })).await);
    b.t.wait_idle(&chat).await;
}
