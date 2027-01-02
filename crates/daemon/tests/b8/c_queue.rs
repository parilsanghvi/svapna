//! Messages that wait, ids that don't fit, a task's limit and a model that can't read pictures (T-PC-16, 17, 25, 31, 33).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};
use svapna_daemon_lib::{Cleaner, PictureSeams};
use svapna_pictures::{Clean, Format};
use tokio::sync::Semaphore;

use crate::b::*;
use crate::cl::{SONNET, says};
use crate::h::{HELIUM, How, until};
use crate::support::{Client, Reply, Step, all_files, call, gate, say, turn};
use crate::sweep::listen;

/// The answer comes once the gate is open.
fn held(reply: Reply) -> (Reply, Arc<Semaphore>) {
    let gate = gate();
    (reply.with_step(0, Step::Gate(Arc::clone(&gate))), gate)
}

fn reads() -> Reply {
    let file = json!({ "path": "README.md" });
    turn(&[call("read_file", &file)], "STOP")
}

async fn add_all(c: &mut Client, chat: &str, seeds: std::ops::Range<u64>) -> Vec<Value> {
    let mut pictures = Vec::new();
    for seed in seeds {
        pictures.push(add(c, chat, &png(seed)).await);
    }
    pictures
}

/// T-PC-16 (ST4): pictures without a word are refused, and stay in the box.
#[tokio::test]
async fn t16_a_picture_needs_words() {
    listen();
    let mut b = B::start("b8t16", &on(SONNET)).await;
    let chat = b.chat().await;
    let picture = add(&mut b.c, &chat, &png(1)).await;
    for spans in [json!([]), typed("")] {
        for (method, field) in [("chat.send", "message"), ("chat.queue", "spans")] {
            let params = json!({ "chatId": chat, field: spans, "pictures": [id(&picture)] });
            let answer = b.c.call(method, params).await;
            assert!(answer.get("error").is_some(), "{method}: {answer}");
        }
    }
    assert_eq!(b.messages(&chat).len(), 0);
    b.push([says("Seen.")]);
    b.sends(&chat, "now", &[id(&picture)]).await;
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-17 (ST5, MG1): delivered after a tool's result and when the answer ends, each message has its own pictures in its order.
#[tokio::test]
async fn t17_delivered() {
    listen();
    let mut b = B::start("b8t17", &on(HELIUM)).await;
    let chat = b.chat().await;
    let ((first, one), (second, two)) = (held(reads()), held(say("Two.")));
    b.tt.push_all([first, second, say("Three.")]);
    done(&raw_send(&mut b.c, &chat, "start", &[]).await);
    b.asked(1).await;
    let pictures = add_all(&mut b.c, &chat, 1..6).await;
    queue(
        &mut b.c,
        &chat,
        "three",
        &ids(&[&pictures[2..3], &pictures[..2]].concat()),
    )
    .await;
    queue(&mut b.c, &chat, "one", &ids(&pictures[3..4])).await;
    one.add_permits(1);
    b.asked(2).await;
    let first_three = [&pictures[2..3], &pictures[..2]].concat();
    let start = vec!["start".to_owned()];
    let mut expected = [
        start,
        whole(&first_three, "three"),
        whole(&pictures[3..4], "one"),
    ]
    .concat();
    assert_eq!(b.to_gemini(), expected);
    queue(&mut b.c, &chat, "last", &ids(&pictures[4..])).await;
    two.add_permits(1);
    b.asked(3).await;
    b.t.wait_idle(&chat).await;
    let sent = b.to_gemini();
    expected = whole(&pictures[4..], "last");
    assert_eq!(sent[sent.len() - expected.len()..], expected);
    assert_eq!(b.waiting(&chat), [Value::Null; 0]);
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-17 (ST5, ST6): another window gets the bytes of a waiting message and then the message, holds its pictures from then on, and can send them once the first window is gone; only one window gets it.
#[tokio::test]
async fn t17_pulled_back_by_another_window() {
    listen();
    let mut b = B::start("b8t17b", &on(HELIUM)).await;
    let chat = b.chat().await;
    let (first, one) = held(say("One."));
    b.tt.push_all([first, say("Two.")]);
    done(&raw_send(&mut b.c, &chat, "start", &[]).await);
    b.asked(1).await;
    let (mut a, mut other) = (b.client().await, b.client().await);
    let pictures = add_all(&mut a, &chat, 1..3).await;
    let entry = queue(&mut a, &chat, "look", &ids(&pictures)).await;
    for picture in &pictures {
        let got = about(&mut other, "chat.picture", &chat, &id(picture)).await;
        assert_eq!(sha(&decoded(&got["result"]["data"])), picture["sha256"]);
    }
    let (theirs, mine) = tokio::join!(
        unqueue(&mut a, &chat, "01a2d632-751b-756e-bd5d-000000000000"),
        unqueue(&mut other, &chat, &entry)
    );
    refused(&theirs, "notQueued");
    assert_eq!(mine["result"]["pictures"], json!(pictures));
    assert_eq!(mine["result"]["spans"], typed("look"));
    refused(&unqueue(&mut a, &chat, &entry).await, "notQueued");
    let not_mine = raw_queue(&mut a, &chat, "look", &ids(&pictures)).await;
    refused(&not_mine, "unknownPicture");
    a.close();
    b.holds(&chat, &pictures).await;
    queue(&mut other, &chat, "look now", &ids(&pictures)).await;
    one.add_permits(1);
    b.asked(2).await;
    b.t.wait_idle(&chat).await;
    let sent = b.to_gemini();
    assert_eq!(sent[sent.len() - 4..], whole(&pictures, "look now"));
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-17, 18 (ST5, ST6): a message that is removed takes its files along.
#[tokio::test]
async fn t17_removed() {
    listen();
    let mut b = B::start("b8t17r", &on(HELIUM)).await;
    let chat = b.chat().await;
    let (first, one) = held(say("One."));
    b.tt.push(first);
    done(&raw_send(&mut b.c, &chat, "start", &[]).await);
    b.asked(1).await;
    let pictures = add_all(&mut b.c, &chat, 1..3).await;
    let entry = queue(&mut b.c, &chat, "look", &ids(&pictures)).await;
    done(&unqueue(&mut b.c, &chat, &entry).await);
    for picture in &pictures {
        done(&about(&mut b.c, "chat.dropPicture", &chat, &id(picture)).await);
    }
    assert_eq!(b.files(&chat).len(), 0);
    one.add_permits(1);
    b.ends(&chat).await;
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-17 (ST5): a Stop gives three messages of five pictures back; they wait in the file without a window and through a restart, then one window holds all seventeen and sends five at a time.
#[tokio::test]
async fn t17_a_stop_gives_them_back() {
    listen();
    let how = on(HELIUM);
    let mut b = B::start("b8t17s", &how).await;
    let chat = b.chat().await;
    let (first, _never) = held(say("x"));
    b.tt.push(first);
    done(&raw_send(&mut b.c, &chat, "start", &[]).await);
    b.asked(1).await;
    let mut all = Vec::new();
    for from in [1, 11, 21] {
        let pictures = add_all(&mut b.c, &chat, from..from + 5).await;
        queue(&mut b.c, &chat, &format!("from {from}"), &ids(&pictures)).await;
        all.extend(pictures);
    }
    done(&b.c.call("chat.cancel", json!({ "chatId": chat })).await);
    b.t.wait_idle(&chat).await;
    until("they come back", || b.waiting(&chat).len() == 3).await;
    b.c.close();
    tokio::time::sleep(SECOND / 5).await;
    b.holds(&chat, &all).await;
    let mut b = b.restart(&how).await;
    b.c = b.t.window(&chat).await;
    b.is_whole(&chat, &[]);
    let back = b.waiting(&chat);
    let texts: Vec<&Value> = back
        .iter()
        .map(|entry| &entry["spans"][0]["text"])
        .collect();
    assert_eq!(texts, ["from 1", "from 11", "from 21"]);
    all.extend(add_all(&mut b.c, &chat, 31..33).await);
    for entry in &back {
        let entry = entry["queueId"].as_str().expect("its id");
        done(&unqueue(&mut b.c, &chat, entry).await);
    }
    b.holds(&chat, &all).await;
    refused(
        &raw_send(&mut b.c, &chat, "all of it", &ids(&all)).await,
        "tooManyPictures",
    );
    for part in all.chunks(5).take(2) {
        b.tt.push(say("Seen."));
        b.sends(&chat, "look", &ids(part)).await;
    }
    for picture in &all[10..] {
        done(&about(&mut b.c, "chat.dropPicture", &chat, &id(picture)).await);
    }
    b.holds(&chat, &all[..10]).await;
    b.sweep(&[&chat], &[], &[]).await;
}

/// What is in the chat's folder of a queue file that was set aside.
fn aside(b: &B, chat: &str) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(b.chat_dir(chat)).expect("the chat's folder");
    let paths = entries.map(|entry| entry.expect("an entry").path());
    let is_aside = |path: &PathBuf| {
        let name = path.file_name().expect("a name").display().to_string();
        name.starts_with("queue.json.damaged-")
    };
    paths.filter(is_aside).collect()
}

/// T-PC-17, 24 (ST6), with the plant's case: a queue file that is cut, empty or a newer svapna's is set aside, and the pictures it may name stay through three starts, while one the user deleted goes; put right again by hand, the message is back with its picture, and what nothing names goes.
#[tokio::test]
async fn t17_a_damaged_queue() {
    listen();
    let how = on(HELIUM);
    let mut b = B::start("b8t17d", &how).await;
    let chat = b.chat().await;
    b.tt.push(say("Seen."));
    let sent = b.says(&chat, "look", &[png(1), png(2)]).await;
    let deleted_bytes = std::fs::read(b.file(&chat, &sent[1])).expect("its file");
    done(&about(&mut b.c, "chat.deletePicture", &chat, &id(&sent[1])).await);
    b.holds(&chat, &sent[..1]).await;
    b.tt.push(held(say("x")).0);
    done(&send(&mut b.c, &chat, "go on", &[]).await);
    b.asked(2).await;
    let queued = vec![
        add(&mut b.c, &chat, &png(3)).await,
        add(&mut b.c, &chat, &detailed_jpg(4)).await,
    ];
    queue(&mut b.c, &chat, "these two", &ids(&queued)).await;
    done(&b.c.call("chat.cancel", json!({ "chatId": chat })).await);
    let is_back = || {
        b.queue_file(&chat)
            .is_some_and(|q| q["returned"][0].is_object())
    };
    until("it comes back", is_back).await;
    b.t.wait_idle(&chat).await;
    let unsent = add(&mut b.c, &chat, &png(5)).await;
    let text = b.queue_file(&chat).expect("the queue").to_string();
    let mut newer: Value = serde_json::from_str(&text).expect("JSON");
    newer["v"] = json!(99);
    let named = [&sent[..1], &queued].concat();
    let all = [&named[..], std::slice::from_ref(&unsent)].concat();
    for (what, damaged) in [
        ("cut", text[..text.len() / 2].to_owned()),
        ("newer", newer.to_string()),
        ("empty", String::new()),
    ] {
        let mut after = b
            .killed(&how, |home| {
                let dir = home.join("chats").join(&chat);
                std::fs::write(dir.join("queue.json"), &damaged).expect("damaged");
                let file = dir.join("pictures").join(name(&sent[1]));
                std::fs::write(file, &deleted_bytes).expect("cut off before its file went");
            })
            .await;
        for start in 1..=3 {
            println!("{what}, start {start}");
            after.holds(&chat, &all).await;
            assert_eq!(after.waiting(&chat), Vec::<Value>::new());
            let files = aside(&after, &chat);
            assert_eq!(files.len(), 1, "{files:?}");
            assert_eq!(std::fs::read_to_string(&files[0]).expect("kept"), damaged);
            for picture in &all {
                let bytes = std::fs::read(after.file(&chat, picture)).expect("its file");
                assert_eq!(picture["sha256"], sha(&bytes));
            }
            if start < 3 {
                after = after.restart(&how).await;
            }
        }
        let shown = about(&mut after.c, "chat.picture", &chat, &id(&sent[0])).await;
        assert_eq!(sha(&decoded(&shown["result"]["data"])), sent[0]["sha256"]);
        if what == "cut" {
            let right = after
                .killed(&how, |home| {
                    let dir = home.join("chats").join(&chat);
                    let damaged = aside(&after, &chat).remove(0);
                    let damaged = damaged.file_name().expect("a name");
                    std::fs::remove_file(dir.join(damaged)).expect("no longer aside");
                    std::fs::write(dir.join("queue.json"), &text).expect("put right");
                })
                .await;
            right.holds(&chat, &named).await;
            assert_eq!(right.waiting(&chat)[0]["pictures"], json!(queued));
        }
    }
    done(&about(&mut b.c, "chat.dropPicture", &chat, &id(&unsent)).await);
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-25 (WA1), with the plant's case: an id that doesn't fit is refused with the message, nothing is stored and no file changes, and the good picture can still be sent.
#[tokio::test]
async fn t25_ids_that_dont_fit() {
    listen();
    let mut b = B::start("b8t25", &on(HELIUM)).await;
    let (chat, other) = (b.chat().await, b.chat().await);
    b.tt.push_all([say("Seen."), say("Seen.")]);
    let sent = b.says(&chat, "look", &[png(1)]).await;
    let theirs = b.says(&other, "look", &[png(2)]).await;
    let waiting_there = add(&mut b.c, &other, &png(3)).await;
    let mut window = b.client().await;
    let not_ours = add(&mut window, &chat, &png(4)).await;
    let (first, one) = held(say("Busy."));
    b.tt.push_all([first, say("Good.")]);
    done(&send(&mut b.c, &chat, "work", &[]).await);
    b.asked(3).await;
    let queued = add(&mut b.c, &chat, &png(5)).await;
    queue(&mut b.c, &chat, "first", &[id(&queued)]).await;
    let good = add(&mut b.c, &chat, &png(6)).await;
    let home = b.still_home().join("chats");
    let snap = || -> BTreeMap<PathBuf, Vec<u8>> { all_files(&home).into_iter().collect() };
    let before = snap();
    let bad = [
        "f".repeat(32),
        id(&theirs[0]),
        id(&waiting_there),
        id(&sent[0]),
        id(&queued),
        id(&not_ours),
        r"..\..\config".to_owned(),
        String::new(),
        id(&good).to_uppercase(),
        format!("{}.png", id(&good)),
    ];
    let mut rows: Vec<Vec<String>> = bad.iter().map(|id| vec![id.clone()]).collect();
    rows.extend(bad.iter().map(|bad| vec![id(&good), bad.clone()]));
    rows.push(vec![id(&good), id(&good)]);
    for row in rows {
        for answer in [
            raw_send(&mut b.c, &chat, "look", &row).await,
            raw_queue(&mut b.c, &chat, "look", &row).await,
        ] {
            assert_eq!(
                crate::support::reason(&answer),
                Some("unknownPicture"),
                "{row:?}: {answer}"
            );
        }
    }
    for picture in [&theirs[0], &waiting_there, &not_ours] {
        let read = about(&mut b.c, "chat.picture", &chat, &id(picture)).await;
        refused(&read, "unknownPicture");
        for method in ["chat.dropPicture", "chat.deletePicture"] {
            refused(
                &about(&mut b.c, method, &chat, &id(picture)).await,
                "unknownPicture",
            );
        }
    }
    assert_eq!(snap(), before, "a file changed");
    queue(&mut b.c, &chat, "the good one", &[id(&good)]).await;
    one.add_permits(1);
    until("the last answer", || b.tt.remaining() == 0).await;
    b.t.wait_idle(&chat).await;
    let texts: Vec<Value> = b
        .users(&chat)
        .iter()
        .map(|user| user["spans"][0]["text"].clone())
        .collect();
    assert_eq!(texts, ["look", "work", "first", "the good one"]);
    window.close();
    done(&about(&mut b.c, "chat.dropPicture", &other, &id(&waiting_there)).await);
    b.holds(&chat, &[sent, vec![queued, good]].concat()).await;
    b.sweep(&[&chat, &other], &[], &[]).await;
}

/// A cleaner whose PNG is as long as the number in the file says.
fn sized() -> How {
    let clean: Cleaner = Arc::new(|file| {
        let text = String::from_utf8_lossy(file);
        let (size, _) = text.split_once(' ').expect("a size");
        let mut bytes = [b"\x89PNG\r\n\x1a\n".as_slice(), file].concat();
        bytes.resize(size.parse().expect("a number"), 0);
        Ok(Clean {
            format: Format::Png,
            width: 40,
            height: 30,
            bytes,
        })
    });
    let pictures = PictureSeams {
        clean: Some(clean),
        limit: None,
        models: READERS,
    };
    How {
        pictures,
        ..on(HELIUM)
    }
}

fn sized_file(bytes: usize, seed: u64) -> Vec<u8> {
    format!("{bytes} {seed}").into_bytes()
}

/// T-PC-31 (MG6): the 21st picture of a task is refused, those in the queue and the 20 that stay from the last task included; of two at the same moment one gets in; the message that opens the next task starts anew.
#[tokio::test]
async fn t31_twenty_in_one_task() {
    listen();
    let mut b = B::start("b8t31", &sized()).await;
    let chat = b.chat().await;
    let ((first, one), (second, two)) = (held(reads()), held(say("All.")));
    b.tt.push_all([first, second, say("More.")]);
    done(&raw_send(&mut b.c, &chat, "start", &[]).await);
    b.asked(1).await;
    let mut seed = 0;
    let mut files = |count: usize| -> Vec<Vec<u8>> {
        seed += 100;
        (0..count)
            .map(|at| sized_file(200, seed + at as u64))
            .collect()
    };
    for count in [5, 5, 5, 3] {
        let mut pictures = Vec::new();
        for file in files(count) {
            pictures.push(add(&mut b.c, &chat, &file).await);
        }
        queue(&mut b.c, &chat, "look", &ids(&pictures)).await;
    }
    one.add_permits(1);
    b.asked(2).await;
    let in_task = b
        .users(&chat)
        .iter()
        .filter_map(|u| u["pictures"].as_array().map(Vec::len))
        .sum::<usize>();
    assert_eq!(in_task, 18);
    let nineteenth = add(&mut b.c, &chat, &files(1)[0]).await;
    queue(&mut b.c, &chat, "the nineteenth", &[id(&nineteenth)]).await;
    let (mut a, mut other) = (b.client().await, b.client().await);
    let rivals = files(2);
    let (mine, theirs) = tokio::join!(
        raw_add(&mut a, &chat, &rivals[0], false),
        raw_add(&mut other, &chat, &rivals[1], false)
    );
    let taken: Vec<&Value> = [&mine, &theirs]
        .into_iter()
        .filter(|a| a.get("result").is_some())
        .collect();
    assert_eq!(taken.len(), 1, "{mine} {theirs}");
    let turned_away = [&mine, &theirs]
        .into_iter()
        .find(|a| a.get("error").is_some());
    refused(turned_away.expect("the other one"), "picturesFull");
    let (mut winner, taken) = if mine.get("result").is_some() {
        (a, mine)
    } else {
        (other, theirs)
    };
    let twentieth = taken["result"]["picture"].clone();
    queue(&mut winner, &chat, "the twentieth", &[id(&twentieth)]).await;
    refused(
        &raw_add(&mut b.c, &chat, &files(1)[0], false).await,
        "picturesFull",
    );
    two.add_permits(1);
    until("the third answer", || b.tt.remaining() == 0).await;
    b.t.wait_idle(&chat).await;

    let after = add(&mut b.c, &chat, &files(1)[0]).await;
    done(&about(&mut b.c, "chat.dropPicture", &chat, &id(&after)).await);
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-31 (MG4, MG6): 20 that stay from the last task count once a new one is open without a picture; a message that opens the next task with its own isn't held back by 11 MB from before.
#[tokio::test]
async fn t31_what_stays_from_the_last_task() {
    listen();
    let mut b = B::start("b8t31k", &sized()).await;
    let chat = b.chat().await;
    let mib = 1_048_576;
    let sizes = [2 * mib, 2 * mib, 2 * mib, 2 * mib, 2 * mib];
    let (first, one) = held(reads());
    b.tt.push_all([first, say("More.")]);
    let mut own = Vec::new();
    for (seed, size) in (0..).zip(sizes) {
        own.push(add(&mut b.c, &chat, &sized_file(size, seed)).await);
    }
    done(&raw_send(&mut b.c, &chat, "start", &ids(&own)).await);
    b.asked(1).await;
    let sixth = add(&mut b.c, &chat, &sized_file(mib, 6)).await;
    let seventh = raw_add(&mut b.c, &chat, &sized_file(10_240, 7), false).await;
    refused(&seventh, "picturesFull");
    queue(&mut b.c, &chat, "the sixth", &[id(&sixth)]).await;
    one.add_permits(1);
    until("the second answer", || b.tt.remaining() == 0).await;
    b.t.wait_idle(&chat).await;

    let (third, three) = held(say("Three."));
    b.tt.push(third);
    done(&send(&mut b.c, &chat, "a new one without", &[]).await);
    b.asked(3).await;
    let held_now = b.to_gemini().iter().filter(|word| word.len() == 64).count();
    assert_eq!(held_now, 6, "they stay");
    let more = raw_add(&mut b.c, &chat, &sized_file(10_240, 8), false).await;
    refused(&more, "picturesFull");
    three.add_permits(1);
    b.t.wait_idle(&chat).await;
    b.is_whole(&chat, &[]);

    b.tt.push(say("Four."));
    let next = add(&mut b.c, &chat, &sized_file(2 * mib, 9)).await;
    done(&send(&mut b.c, &chat, "opens the next", &[id(&next)]).await);
    until("the fourth answer", || b.tt.remaining() == 0).await;
    b.t.wait_idle(&chat).await;
    let sent: Vec<String> = b
        .to_gemini()
        .into_iter()
        .filter(|w| w.len() == 64)
        .collect();
    assert_eq!(sent, [next["sha256"].as_str().expect("its hash")]);
    b.is_whole(&chat, &[]);
}

const SONNET_ONLY: &[&str] = &[SONNET];

/// T-PC-33 (MG8, ST5): at a switch to a model that can't read pictures the waiting message with one comes back with every message behind it, also without a window and through a restart; that model gets neither; Send is refused until the way back.
#[tokio::test]
async fn t33_a_switch_with_a_queue() {
    listen();
    for has_window in [true, false] {
        let how = seen_by(SONNET, SONNET_ONLY);
        let mut b = B::start("b8t33", &how).await;
        let chat = b.chat().await;
        let listed = b.c.call("chat.list", json!({})).await;
        assert_eq!(listed["result"]["pictureModels"], json!([SONNET]));
        b.door.shut(2);
        b.push([says("One.")]);
        let shown = add(&mut b.c, &chat, &png(1)).await;
        done(&raw_send(&mut b.c, &chat, "start", &[id(&shown)]).await);
        b.asked(1).await;
        queue(&mut b.c, &chat, "text first", &[]).await;
        let picture = add(&mut b.c, &chat, &png(2)).await;
        queue(&mut b.c, &chat, "SHOWNTEXT", &[id(&picture)]).await;
        queue(&mut b.c, &chat, "BEHINDTEXT", &[]).await;
        switch(&mut b.c, &chat, HELIUM).await;
        if !has_window {
            b.c.close();
        }
        b.tt.push(say("Two."));
        b.door.open();
        until("Gemini's answer", || b.tt.remaining() == 0).await;
        b.t.wait_idle(&chat).await;
        let sent = b.to_gemini();
        assert!(sent.contains(&"[picture 1, left out: this model can't read pictures]".to_owned()));
        assert_eq!(sent.last().map(String::as_str), Some("text first"));
        let raw = b.tt.model_requests()[0].body.to_string();
        assert!(
            !raw.contains("SHOWNTEXT") && !raw.contains("BEHINDTEXT"),
            "{raw}"
        );
        let texts = |b: &B| -> Vec<Value> {
            b.waiting(&chat)
                .iter()
                .map(|entry| entry["spans"][0]["text"].clone())
                .collect()
        };
        assert_eq!(texts(&b), ["SHOWNTEXT", "BEHINDTEXT"]);
        let mut b = b.restart(&how).await;
        b.c = b.t.window(&chat).await;
        assert_eq!(texts(&b), ["SHOWNTEXT", "BEHINDTEXT"]);
        b.is_whole(&chat, &[]);
        for entry in b.waiting(&chat) {
            done(&unqueue(&mut b.c, &chat, entry["queueId"].as_str().expect("id")).await);
        }
        for answer in [
            raw_send(&mut b.c, &chat, "look", &[id(&picture)]).await,
            raw_queue(&mut b.c, &chat, "look", &[id(&picture)]).await,
        ] {
            refused(&answer, "picturesUnsupported");
        }
        switch(&mut b.c, &chat, SONNET).await;
        b.push([says("Seen.")]);
        b.sends(&chat, "look", &[id(&picture)]).await;
        let sent = b.to_claude();
        assert_eq!(sent[sent.len() - 3..], whole(&[picture], "look"));
        b.sweep(&[&chat], &[], &[]).await;
    }
}
