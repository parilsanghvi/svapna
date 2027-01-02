//! Writing and reading a picture's file, and the record that names it.

use std::collections::HashSet;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_protocol::{ChatPicture, PictureType, SpanOrigin};
use svapna_store::layout::{chat_dir, messages_path, queue_path};
use svapna_store::{ChatId, ChatQueue, QueueEntry, StoreError, new_picture_id};

use crate::p::{
    add, bytes_of, file_link, file_of, folder, junction, new_chat, picture, records, say, span,
    typed,
};
use crate::support::{
    Home, SHARE_READ, SHARE_WRITE, capture, hold, json_file, names, read, read_str, snapshot, write,
};

const NONE: [&str; 0] = [];

/// Sweeps what these ids don't name; gives what couldn't be deleted.
fn left_over(home: &Home, chat: &ChatId, named: &[&str]) -> Vec<String> {
    let named = named.iter().map(|id| (*id).to_owned()).collect();
    home.store.sweep_pictures(chat, &named)
}

/// T-PC-13 (ST1, ST2): a PNG and a JPEG are two files named by their ids, and the record names both with all seven fields beside the same spans as ever.
#[test]
fn t13_the_files_and_the_record() {
    let mut home = Home::new("t13");
    let chat = new_chat(&mut home);
    let (png, photo) = (bytes_of(1), bytes_of(2));
    let first = picture(PictureType::Png, 1, &png);
    let second = picture(PictureType::Jpeg, 2, &photo);
    for (picture, bytes) in [(&first, &png), (&second, &photo)] {
        home.store
            .write_picture(&chat, picture, bytes)
            .expect("the file");
    }
    let mut files = vec![format!("{}.png", first.id), format!("{}.jpg", second.id)];
    files.sort();
    assert_eq!(names(&folder(&home, &chat)), files);
    assert_eq!(read(&file_of(&home, &chat, &first)), png);

    let spans = [typed("see "), span("pasted", SpanOrigin::Pasted)];
    let (id, pictures) = (
        "019ad000-0000-7000-8000-00000000000a",
        [first.clone(), second.clone()],
    );
    home.store
        .record_queued_user_message(&chat, id, None, &spans, &pictures)
        .expect("the message");
    let record = records(&home, &chat).pop().expect("a record");
    assert_eq!(
        record["pictures"],
        json!([
            {
                "id": first.id, "number": 1, "type": "image/png", "width": 640, "height": 480,
                "bytes": png.len(), "sha256": first.sha256,
            },
            {
                "id": second.id, "number": 2, "type": "image/jpeg", "width": 640, "height": 480,
                "bytes": photo.len(), "sha256": second.sha256,
            },
        ])
    );
    assert_eq!(
        record["spans"],
        json!([
            { "text": "see ", "origin": "typed" },
            { "text": "pasted", "origin": "pasted" },
        ])
    );
    let before = snapshot(&folder(&home, &chat));
    home.reopen();
    home.store.load_chat(&chat).expect("load");
    assert_eq!(home.store.read_picture(&chat, &first), Some(png));
    assert_eq!(home.store.read_picture(&chat, &second), Some(photo));
    assert_eq!(snapshot(&folder(&home, &chat)), before);
}

/// T-PC-45 (ST2, PN4): without a picture the record and the queue are written byte for byte as before, and no folder appears.
#[test]
fn t45_without_a_picture() {
    let mut home = Home::new("t45");
    let chat = new_chat(&mut home);
    say(&home, &chat, "hello", &[]);
    let line = read_str(&messages_path(home.root(), &chat));
    assert_eq!(
        line,
        "{\"v\":1,\"seq\":1,\"storedAt\":\"2026-11-29T10:00:00Z\",\"author\":\"user\",\
         \"messageId\":\"019ad000-0000-7000-8000-00000000000a\",\
         \"spans\":[{\"origin\":\"typed\",\"text\":\"hello\"}],\"type\":\"userMessage\"}\n"
    );
    let entry = QueueEntry {
        queue_id: "q1".to_owned(),
        spans: vec![typed("later")],
        pictures: Vec::new(),
    };
    let queue = ChatQueue {
        pending: vec![entry],
        returned: Vec::new(),
    };
    home.store.write_queue(&chat, &queue).expect("the queue");
    assert_eq!(
        json_file(&queue_path(home.root(), &chat)),
        json!({
            "v": 1,
            "pending": [{ "queueId": "q1", "spans": [{ "text": "later", "origin": "typed" }] }],
            "returned": [],
        })
    );
    assert!(!folder(&home, &chat).exists());
    assert_eq!(left_over(&home, &chat, &[]), NONE);
    assert!(!folder(&home, &chat).exists());
}

/// T-PC-17 (ST5): a queued message keeps its pictures in `queue.json`, in order, whether it waits or was given back.
#[test]
fn t17_the_queue_file() {
    let mut home = Home::new("t17");
    let chat = new_chat(&mut home);
    let entry = |queue_id: &str, numbers: &[u32]| QueueEntry {
        queue_id: queue_id.to_owned(),
        spans: vec![typed("look")],
        pictures: numbers.iter().map(|n| add(&home, &chat, *n)).collect(),
    };
    let queue = ChatQueue {
        pending: vec![entry("q1", &[3, 1]), entry("q2", &[])],
        returned: vec![entry("q3", &[2])],
    };
    home.store.write_queue(&chat, &queue).expect("the queue");
    let found = home.store.read_queue(&chat).expect("a queue");
    assert_eq!(found, Some(queue));
}

/// T-PC-17 (ST6): a queue file that was set aside is known by its name, in its own chat alone, until it is gone.
#[test]
fn t17_set_aside() {
    let mut home = Home::new("t17a");
    let (chat, other) = (new_chat(&mut home), new_chat(&mut home));
    let has = |home: &Home| [&chat, &other].map(|chat| home.store.has_queue_aside(chat));
    let dir = folder(&home, &chat).with_file_name("queue.json");
    write(&dir, "{");
    write(&dir.with_file_name("queue.json.old"), "{");
    assert_eq!(has(&home), [false, false]);
    assert!(home.store.read_queue(&chat).is_err());
    let aside = home.store.set_queue_aside(&chat).expect("set aside");
    assert!(!dir.exists());
    assert_eq!(has(&home), [true, false]);
    std::fs::remove_file(aside).expect("gone");
    assert_eq!(has(&home), [false, false]);
}

/// T-PC-25 (ST1, WA1): an id that isn't one of svapna's names no file, neither to write nor to read nor to delete.
#[test]
fn t25_ids_that_are_paths() {
    let mut home = Home::new("t25");
    let chat = new_chat(&mut home);
    let good = add(&home, &chat, 1);
    let secret = chat_dir(home.root(), &chat).join("config.png");
    let bytes = bytes_of(9);
    write(&secret, &bytes);
    let before = snapshot(home.root());
    let upper = good.id.to_uppercase();
    let long = format!("{}0", good.id);
    let odd = [
        "..\\config",
        "../config",
        "",
        ".",
        "config",
        "C:\\x",
        &good.id[..31],
        &upper,
        &long,
        "0123456789abcdef0123456789abcde:",
        "0123456789abcdef0123456789abcd\u{e9}",
    ];
    for id in odd {
        let mut bad = picture(PictureType::Png, 2, &bytes);
        id.clone_into(&mut bad.id);
        assert!(
            home.store.write_picture(&chat, &bad, &bytes).is_err(),
            "{id}"
        );
        assert_eq!(home.store.read_picture(&chat, &bad), None, "{id}");
        home.store.remove_picture(&chat, &bad).expect("nothing");
    }
    assert_eq!(snapshot(home.root()), before);
}

/// T-PC-13 (ST1): ids are random and long, so none can be guessed or come twice.
#[test]
fn t13_random_ids() {
    let ids: HashSet<String> = (0..1_000)
        .map(|_| new_picture_id().expect("random"))
        .collect();
    assert_eq!(ids.len(), 1_000);
    let is_hex = |id: &String| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit());
    assert!(ids.iter().all(is_hex));
}

/// T-PC-14, 18 (ST3, ST6): a sweep takes what no message names and what a cut write left, and nothing else.
#[test]
fn t18_the_sweep() {
    let mut home = Home::new("t18");
    let chat = new_chat(&mut home);
    let (sent, unsent) = (add(&home, &chat, 1), add(&home, &chat, 2));
    let dir = folder(&home, &chat);
    let cut = format!("{}.png.tmp.4711.0011223344556677", unsent.id);
    write(&dir.join(&cut), "half");
    write(&dir.join("notes.txt"), "the user's own");
    assert_eq!(left_over(&home, &chat, &[&sent.id]), NONE);
    let mut want = vec![format!("{}.png", sent.id), "notes.txt".to_owned()];
    want.sort();
    assert_eq!(names(&dir), want);
    assert_eq!(home.store.read_picture(&chat, &sent), Some(bytes_of(1)));
}

/// T-PC-22 (ST8): the sweep says which files another program still holds.
#[test]
fn t22_a_held_file_is_named() {
    let mut home = Home::new("t22");
    let chat = new_chat(&mut home);
    let held = add(&home, &chat, 1);
    let free = add(&home, &chat, 2);
    let hand = hold(
        &file_of(&home, &chat, &held),
        SHARE_READ | SHARE_WRITE,
        Duration::from_millis(600),
    );
    assert_eq!(left_over(&home, &chat, &[]), [held.id.as_str()]);
    assert!(!file_of(&home, &chat, &free).exists());
    assert!(home.store.remove_picture(&chat, &held).is_err());
    hand.join().expect("let go");
    home.store.remove_picture(&chat, &held).expect("gone");
    assert_eq!(names(&folder(&home, &chat)), NONE);
    home.store
        .remove_picture(&chat, &held)
        .expect("already gone");
}

/// T-PC-23 (ST9): a picture whose file is gone, changed, longer, shorter or another one is not read, and no log line holds any of it.
#[test]
fn t23_damaged() {
    let mut home = Home::new("t23");
    let chat = new_chat(&mut home);
    let good = bytes_of(1);
    let mut one_byte = good.clone();
    one_byte[500] ^= 1;
    let rows: [(&str, Option<Vec<u8>>); 6] = [
        ("one byte", Some(one_byte)),
        ("another picture", Some(bytes_of(2))),
        ("a byte more", Some([good.as_slice(), b"x"].concat())),
        ("a byte less", Some(good[..good.len() - 1].to_vec())),
        ("empty", Some(Vec::new())),
        ("gone", None),
    ];
    let picture = add(&home, &chat, 1);
    let file = file_of(&home, &chat, &picture);
    for (what, bytes) in rows {
        match bytes {
            Some(bytes) => write(&file, bytes),
            None => std::fs::remove_file(&file).expect("delete"),
        }
        let (found, lines) = capture(|| home.store.read_picture(&chat, &picture));
        assert_eq!(found, None, "{what}");
        let log = lines.concat();
        assert!(!log.is_empty() && !log.contains("of this test"), "{log}");
        write(&file, &good);
        let again = home.store.read_picture(&chat, &picture);
        assert_eq!(again.as_ref(), Some(&good), "{what}");
    }
    std::fs::remove_dir_all(folder(&home, &chat)).expect("the folder");
    assert_eq!(home.store.read_picture(&chat, &picture), None);
}

/// T-PC-23 (ST9): a file another program holds for a moment is read once it is free.
#[test]
fn t23_held_for_a_moment() {
    let mut home = Home::new("t23h");
    let chat = new_chat(&mut home);
    let picture = add(&home, &chat, 1);
    let file = file_of(&home, &chat, &picture);
    let hand = hold(&file, 0, Duration::from_millis(700));
    let found = home.store.read_picture(&chat, &picture);
    hand.join().expect("let go");
    assert_eq!(found, Some(bytes_of(1)));
    let hand = hold(&file, 0, Duration::from_secs(4));
    assert_eq!(home.store.read_picture(&chat, &picture), None);
    hand.join().expect("let go");
    assert_eq!(home.store.read_picture(&chat, &picture), Some(bytes_of(1)));
}

/// Stores a picture while another thread opens the file it is written to first and keeps it for `held`; `None` when that thread came too late.
fn write_while_scanned(
    home: &Home,
    chat: &ChatId,
    new: &ChatPicture,
    bytes: &[u8],
    held: Duration,
) -> Option<Result<(), StoreError>> {
    let dir = folder(home, chat);
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let scanner = scope.spawn(|| {
            while !stop.load(Ordering::Relaxed) {
                let temp = names(&dir).into_iter().find(|name| name.contains(".tmp."));
                let open = temp.and_then(|name| {
                    let mut options = std::fs::OpenOptions::new();
                    options.read(true).share_mode(SHARE_READ | SHARE_WRITE);
                    options.open(dir.join(name)).ok()
                });
                if let Some(file) = open {
                    std::thread::sleep(held);
                    drop(file);
                    return true;
                }
            }
            false
        });
        let begun = Instant::now();
        let stored = home.store.write_picture(chat, new, bytes);
        let took = begun.elapsed();
        stop.store(true, Ordering::Relaxed);
        let was_open = scanner.join().expect("the scanner");
        (was_open && took > Duration::from_millis(500)).then_some(stored)
    })
}

/// T-PC-15 (ST1): a virus scanner that holds the new file for a second only delays it; one that holds it longer leaves an error, nothing half done, and the next try works.
#[test]
fn t15_a_scanner_holds_the_new_file() {
    for (held, works) in [(1_000, true), (5_000, false)] {
        let mut home = Home::new("t15s");
        let chat = new_chat(&mut home);
        let first = add(&home, &chat, 1);
        let bytes = bytes_of(2).repeat(100);
        let mut tries = (0..200).filter_map(|_| {
            let new = picture(PictureType::Png, 2, &bytes);
            let held = Duration::from_millis(held);
            let stored = write_while_scanned(&home, &chat, &new, &bytes, held)?;
            Some((new, stored))
        });
        let (new, stored) = tries.next().expect("the scanner was fast enough once");
        assert_eq!(stored.is_ok(), works, "{stored:?}");
        assert_eq!(home.store.read_picture(&chat, &first), Some(bytes_of(1)));
        if !works {
            assert!(!file_of(&home, &chat, &new).exists());
            let again = home.store.write_picture(&chat, &new, &bytes);
            again.expect("the next try");
        }
        assert_eq!(home.store.read_picture(&chat, &new), Some(bytes));
    }
}

/// T-PC-15 (ST1): a file with the folder's name gives an error and stays; once it is gone, adding works.
#[test]
fn t15_a_file_in_the_folders_place() {
    let mut home = Home::new("t15f");
    let chat = new_chat(&mut home);
    let dir = folder(&home, &chat);
    write(&dir, "the user's own");
    let bytes = bytes_of(1);
    let picture = picture(PictureType::Png, 1, &bytes);
    let refused = home.store.write_picture(&chat, &picture, &bytes);
    assert!(refused.is_err());
    assert_eq!(read_str(&dir), "the user's own");
    std::fs::remove_file(&dir).expect("remove");
    home.store
        .write_picture(&chat, &picture, &bytes)
        .expect("works now");
}

/// A folder behind a link, with a file that looks like a picture of the chat.
fn behind(home: &Home) -> PathBuf {
    let away = home.dir.dir("away");
    write(&away.join("keep.txt"), "not svapna's");
    away
}

/// T-PC-15, 18, 23 (ST1, ST9): through a link in the place of `pictures` nothing is written, read or deleted.
#[test]
fn t15_a_link_in_the_folders_place() {
    let mut home = Home::new("t15j");
    let chat = new_chat(&mut home);
    let sent = add(&home, &chat, 1);
    let away = behind(&home);
    let name = format!("{}.png", sent.id);
    std::fs::copy(file_of(&home, &chat, &sent), away.join(&name)).expect("copy");
    std::fs::remove_dir_all(folder(&home, &chat)).expect("the folder");
    junction(&folder(&home, &chat), &away);
    let before = snapshot(&away);

    let bytes = bytes_of(2);
    let new = picture(PictureType::Png, 2, &bytes);
    assert!(home.store.write_picture(&chat, &new, &bytes).is_err());
    assert_eq!(home.store.read_picture(&chat, &sent), None);
    let _ = home.store.sweep_pictures(&chat, &HashSet::new());
    let _ = home.store.remove_picture(&chat, &sent);
    assert_eq!(snapshot(&away), before);
}

/// T-PC-22, 23 (ST1, ST8, ST9): a link in a file's place is not followed: nothing behind it is read, and a delete takes only the link.
#[test]
fn t22_a_link_in_a_files_place() {
    let mut home = Home::new("t22l");
    let chat = new_chat(&mut home);
    let away = behind(&home);
    let same = away.join("same.png");
    write(&same, bytes_of(1));
    for kind in ["a file link", "a folder link"] {
        let picture = add(&home, &chat, 1);
        let file = file_of(&home, &chat, &picture);
        std::fs::remove_file(&file).expect("its file");
        if kind == "a folder link" {
            junction(&file, &away);
        } else if !file_link(&file, &same) {
            eprintln!("no file links on this PC (no Developer Mode)");
            continue;
        }
        let before = snapshot(&away);
        assert_eq!(home.store.read_picture(&chat, &picture), None, "{kind}");
        home.store
            .remove_picture(&chat, &picture)
            .unwrap_or_else(|error| panic!("{kind} stays: {error}"));
        assert!(std::fs::symlink_metadata(&file).is_err(), "{kind}");
        assert_eq!(snapshot(&away), before, "{kind}");
    }
}

/// T-PC-21 (ST7): a picture that is ready after its chat was deleted brings no folder back.
#[test]
fn t21_a_late_picture() {
    let mut home = Home::new("t21");
    let chat = new_chat(&mut home);
    add(&home, &chat, 1);
    home.store.delete_chat(&chat).expect("delete");
    let before = names(&chat_dir(home.root(), &chat));
    let bytes = bytes_of(2);
    let late = picture(PictureType::Png, 2, &bytes);
    let refused = home.store.write_picture(&chat, &late, &bytes);
    assert!(
        matches!(refused, Err(StoreError::ChatNotFound(_))),
        "{refused:?}"
    );
    assert_eq!(names(&chat_dir(home.root(), &chat)), before);
}
