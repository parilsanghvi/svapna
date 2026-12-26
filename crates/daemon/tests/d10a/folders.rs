//! What a fresh start sets aside, and when it goes (T-D10a-65).

use std::fs::File;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

use crate::h::{junction, put};
use crate::home::CH1;
use crate::n::{Setup, Story, tries};
use crate::nodes::PA;
use crate::w::{lock, until};
use crate::x::*;

/// The folders that were set aside.
fn aside(s: &Story) -> Vec<PathBuf> {
    let folders = std::fs::read_dir(s.dd.home()).expect("the home").flatten();
    let mut found: Vec<_> = folders
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().expect("a name").to_string_lossy();
            name.starts_with("dreams.broken-")
        })
        .collect();
    found.sort();
    found
}

/// Damages dream state behind the daemon's back and starts it fresh.
async fn fresh(s: Story) -> Story {
    let image = s.dd.image();
    let folder = image.home.lab.home.join("dreams").join("candidates");
    put(&folder.join(format!("{PA}.json")), "{\"v\":1,");
    let mut s = s.starts_on(image).await;
    let done = ok(
        &mut s.dd.a,
        "dream.startFresh",
        json!({ "seen": "damaged" }),
    )
    .await;
    assert_eq!(done, json!({}));
    s
}

async fn delete(s: &mut Story, chat: &str) {
    let params = json!({ "chatId": chat, "memories": [], "items": [] });
    let done = ok(&mut s.dd.a, "chat.delete", params).await;
    assert_eq!(done["deleted"], true, "{done}");
}

fn waits(s: &Story, chat: &str) -> bool {
    let file = s.dd.home().join("chats").join(chat).join("deleted.json");
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let known: Value = serde_json::from_str(&text).unwrap_or_default();
    !known["purge"].is_null()
}

async fn cleaned(s: &Story, chat: &str) {
    s.dd.settle().await;
    until("the cleaning", || !waits(s, chat)).await;
}

/// Every file of a folder.
fn whole(folder: &std::path::Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all: Vec<_> = crate::support::all_files(folder).into_iter().collect();
    all.sort();
    all
}

/// T-D10a-65 a and h.
#[tokio::test(flavor = "multi_thread")]
async fn t65_nothing_is_deleted() {
    let mut s = fresh(Setup::base().on("t65a", "24 08:00").await).await;
    let [old] = &aside(&s)[..] else {
        panic!("one folder: {:?}", aside(&s));
    };
    let (old, before) = (old.clone(), whole(old));
    let titles = ok(&mut s.dd.a, "dream.notes", json!({ "limit": 9 })).await;
    assert_eq!((&titles["notes"], &titles["left"]), (&json!([]), &json!(0)));
    for day in 24..=26 {
        s.night(day).await;
    }
    let s = s.restart().await;
    let old = s.dd.home().join(old.file_name().expect("a name"));
    let strip = |all: Vec<(PathBuf, Vec<u8>)>| -> Vec<(String, Vec<u8>)> {
        let name = |path: PathBuf| {
            let text = path.display().to_string();
            let place = text.find("dreams.broken-").expect("the folder");
            text[place..].to_owned()
        };
        all.into_iter()
            .map(|(path, bytes)| (name(path), bytes))
            .collect()
    };
    assert_eq!(strip(whole(&old)), strip(before), "a: byte for byte");
    s.dd.fc.advance(Duration::from_hours(24 * 28));
    s.dd.settle().await;
    let mut s = s.restart().await;
    s.dd.fc.advance(Duration::from_hours(24 * 4));
    s.dd.settle().await;
    assert_eq!(s.dd.now().await, "started");
    s.dd.settle().await;
    until("the old folder goes", || {
        s.dd.fc.advance(Duration::from_secs(5));
        aside(&s).is_empty()
    })
    .await;
    s.dd.drop_daemon().await;
}

/// T-D10a-65 b, c, d and g.
#[tokio::test(flavor = "multi_thread")]
async fn t65_a_chat_is_deleted() {
    for row in ["b", "c", "d", "g"] {
        let mut s = fresh(Setup::base().on("t65b", "24 08:00").await).await;
        if row == "c" {
            s.dd.to("24 09:00").await;
            s = fresh(s).await;
        }
        assert_eq!(aside(&s).len(), 1 + usize::from(row == "c"), "{row}");
        let outside = s.dd.off().folder("outside");
        put(&outside.join("mine.txt"), "mine\n");
        if row == "d" {
            junction(&aside(&s)[0].join("link"), &outside);
        }
        if row == "g" {
            let image = s.dd.image();
            let store = svapna_store::Store::open(&image.home.lab.home);
            let chat = svapna_store::ChatId::parse(CH1).expect("a chat");
            store.delete_chat(&chat).expect("the retention job");
            drop(store);
            s = s.starts_on(image).await;
            s.dd.settle().await;
            assert_eq!(aside(&s).len(), 1, "g: it stays");
            s.dd.stop().await;
            continue;
        }
        let gone = if row == "c" {
            CH1.to_owned()
        } else {
            s.dd.chat().await
        };
        delete(&mut s, &gone).await;
        cleaned(&s, &gone).await;
        assert!(aside(&s).is_empty(), "{row}: {:?}", aside(&s));
        let mine = std::fs::read_to_string(outside.join("mine.txt"));
        assert_eq!(mine.expect("the user's file"), "mine\n", "{row}");
        s.dd.stop().await;
    }
}

/// T-D10a-65 e.
#[tokio::test(flavor = "multi_thread")]
async fn t65_a_file_in_it_is_locked() {
    let mut s = fresh(Setup::base().on("t65e", "24 08:00").await).await;
    let before = s.dd.runs().len();
    let held: File = lock(&aside(&s)[0].join("ledger.jsonl"));
    let gone = s.dd.chat().await;
    delete(&mut s, &gone).await;
    s.dd.settle().await;
    assert!(waits(&s, &gone), "the cleaning waits");
    tries(&s.dd, "24 22:30").await;
    assert_eq!(s.dd.now().await, "purgeWaiting");
    assert_eq!(s.dd.runs().len(), before, "no run starts");
    drop(held);
    s.dd.to("25 23:00").await;
    cleaned(&s, &gone).await;
    assert_eq!(aside(&s), [] as [std::path::PathBuf; 0]);
    assert_ne!(s.dd.runs().len(), before, "a night again");
    s.dd.stop().await;
}

/// T-D10a-65 f: cut with half of the folder gone, and right after the last of it.
#[tokio::test(flavor = "multi_thread")]
async fn t65_a_cut_while_it_goes() {
    for row in ["half", "whole"] {
        let mut s = fresh(Setup::base().on("t65f", "24 08:00").await).await;
        let name = aside(&s)[0].file_name().expect("a name").to_owned();
        let name = name.to_string_lossy().into_owned();
        let point = format!("deleted ~{name}");
        let gate = s.dd.seam.gate(&point);
        let gone = s.dd.chat().await;
        let copy = s.dd.image();
        delete(&mut s, &gone).await;
        tokio::task::block_in_place(|| gate.wait());
        let image = s.dd.image();
        gate.open();
        if row == "half" {
            let (from, to) = (
                copy.home.lab.home.join(&name),
                image.home.lab.home.join(&name),
            );
            std::fs::create_dir_all(&to).expect("the folder");
            std::fs::copy(from.join("ledger.jsonl"), to.join("ledger.jsonl")).expect("a file");
        }
        let s = s.starts_on(image).await;
        assert!(waits(&s, &gone) || aside(&s).is_empty(), "{row}");
        cleaned(&s, &gone).await;
        assert!(aside(&s).is_empty(), "{row}");
        s.dd.stop().await;
    }
}
