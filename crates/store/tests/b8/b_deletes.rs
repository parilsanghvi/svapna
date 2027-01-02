//! What deleting a chat does with its pictures.

use std::time::Duration;

use serde_json::json;
use svapna_store::layout::{chat_dir, deleted_path, messages_path, meta_path};
use svapna_store::{ChatId, StoreError};

use crate::p::{add, bytes_of, file_of, folder, junction, new_chat, say};
use crate::support::{Home, SHARE_READ, hold, names, obj, snapshot, write};

fn with_pictures(home: &mut Home, count: u32) -> (ChatId, Vec<svapna_protocol::ChatPicture>) {
    let chat = new_chat(home);
    let task = obj(json!({ "task": "t1" }));
    home.store.append_task(&chat, &task).expect("a task");
    let pictures: Vec<_> = (1..=count).map(|number| add(home, &chat, number)).collect();
    for (number, picture) in pictures.iter().enumerate() {
        let text = format!("message {number}");
        say(home, &chat, &text, std::slice::from_ref(picture));
    }
    (chat, pictures)
}

/// T-PC-21 (ST7, PC-A5): a chat with 50 pictures goes with all of them, also those no message names and a file that isn't svapna's; only the task records stay.
#[test]
fn t21_everything_goes() {
    let mut home = Home::new("t21a");
    let (chat, _) = with_pictures(&mut home, 50);
    add(&home, &chat, 51);
    write(&folder(&home, &chat).join("extra.txt"), "extra");
    home.store.check_deletable(&chat).expect("free");
    home.store.delete_chat(&chat).expect("delete");
    assert_eq!(
        names(&chat_dir(home.root(), &chat)),
        ["deleted.json", "tasks.jsonl"]
    );
}

/// T-PC-21 (ST7): a folder that somebody made in `pictures` doesn't keep a chat from being deleted, as one in the chat's folder doesn't.
#[test]
fn t21_an_extra_folder() {
    for place in ["", "pictures\\"] {
        let mut home = Home::new("t21x");
        let (chat, _) = with_pictures(&mut home, 2);
        let extra = chat_dir(home.root(), &chat).join(format!("{place}mine\\x.txt"));
        write(&extra, "extra");
        let free = home.store.check_deletable(&chat);
        assert!(free.is_ok(), "in '{place}': {free:?}");
        home.store.delete_chat(&chat).expect("delete");
        assert_eq!(
            names(&chat_dir(home.root(), &chat)),
            ["deleted.json", "tasks.jsonl"]
        );
    }
}

/// T-PC-21 (ST7, PC-A5): with one picture held by another program the check says so before the first file goes, and a later delete succeeds.
#[test]
fn t21_one_held() {
    let mut home = Home::new("t21h");
    let (chat, pictures) = with_pictures(&mut home, 20);
    let file = file_of(&home, &chat, &pictures[13]);
    let before = snapshot(home.root());
    let hand = hold(&file, SHARE_READ, Duration::from_secs(4));
    let refused = home.store.check_deletable(&chat);
    let Err(StoreError::DeleteIncomplete { remaining, .. }) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(remaining, [file]);
    assert_eq!(snapshot(home.root()), before);
    hand.join().expect("let go");
    home.store.check_deletable(&chat).expect("free");
    home.store.delete_chat(&chat).expect("delete");
    assert!(!folder(&home, &chat).exists());
}

/// T-PC-21, 24 (ST7, PC-A5, PC-A6): a `pictures` folder left in a deleted chat goes at the next look; a chat whose delete was cut off or that still lives keeps its own.
#[test]
fn t21_left_behind() {
    let mut home = Home::new("t21l");
    let (gone, _) = with_pictures(&mut home, 2);
    let left = home.dir.dir("left");
    for entry in names(&folder(&home, &gone)) {
        let from = folder(&home, &gone).join(&entry);
        std::fs::copy(from, left.join(&entry)).expect("copy");
    }
    home.store.delete_chat(&gone).expect("delete");
    std::fs::rename(&left, folder(&home, &gone)).expect("as an older svapna leaves it");

    let (live, kept) = with_pictures(&mut home, 2);
    let (doubt, _) = with_pictures(&mut home, 1);
    write(
        &deleted_path(home.root(), &doubt),
        r#"{"v":1,"deletedAt":"2026-11-29T10:00:00Z","projectId":null}"#,
    );
    std::fs::remove_file(messages_path(home.root(), &doubt)).expect("cut off here");
    assert!(meta_path(home.root(), &doubt).exists());
    let plain = new_chat(&mut home);

    home.reopen();
    let mut found = home.store.chats_with_pictures().expect("a list");
    found.sort();
    let mut want = vec![live.clone(), doubt.clone()];
    want.sort();
    assert_eq!(found, want);
    assert!(!folder(&home, &gone).exists());
    assert!(deleted_path(home.root(), &gone).exists());
    assert!(folder(&home, &doubt).exists());
    assert!(!folder(&home, &plain).exists());
    for (number, picture) in (1..).zip(&kept) {
        let found = home.store.read_picture(&live, picture);
        assert_eq!(found, Some(bytes_of(number)));
    }
}

/// T-PC-21 (ST1, ST7): links in a deleted chat's `pictures`, or in its place, go without what they name.
#[test]
fn t21_links_go_alone() {
    for is_folder_itself in [true, false] {
        let mut home = Home::new("t21j");
        let (chat, _) = with_pictures(&mut home, 1);
        let away = home.dir.dir("away");
        write(&away.join("keep.txt"), "not svapna's");
        let link = if is_folder_itself {
            std::fs::remove_dir_all(folder(&home, &chat)).expect("the folder");
            folder(&home, &chat)
        } else {
            folder(&home, &chat).join("0123456789abcdef0123456789abcdef.png")
        };
        junction(&link, &away);
        let before = snapshot(&away);
        home.store.check_deletable(&chat).expect("nothing holds it");
        home.store.delete_chat(&chat).expect("delete");
        assert!(!folder(&home, &chat).exists(), "{is_folder_itself}");
        assert_eq!(snapshot(&away), before, "{is_folder_itself}");
    }
}
