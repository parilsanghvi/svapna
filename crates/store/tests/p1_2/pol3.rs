//! The user's own name for a chat (pol6 RN3 to RN5, RN7): T-POL3-74, 75 and 77, the store's half.

use std::os::windows::fs::OpenOptionsExt as _;

use serde_json::{Map, Value, json};
use svapna_store::layout::meta_path;
use svapna_store::{ChatId, ChatState, StoreError, USER_MESSAGE_TYPE, title_of};

use super::jsonl::new_chat;
use super::support::{Home, json_file, names, obj, write};

const TWO_JOINERS: &str = "\u{200C}\u{200D}";

fn user(text: &str) -> Map<String, Value> {
    let spans = json!([{ "text": text, "origin": "typed" }]);
    obj(json!({ "type": USER_MESSAGE_TYPE, "spans": spans }))
}

fn on_disk(home: &Home, id: &ChatId) -> Value {
    json_file(&meta_path(home.root(), id))
}

#[track_caller]
fn rename(home: &Home, id: &ChatId, typed: &str) -> Option<String> {
    home.store.rename_chat(id, typed).expect("rename")
}

/// Each typed text gives the name beside it; none for a text with nothing to see.
#[track_caller]
fn all_give(label: &str, rows: &[(&str, Option<&str>)]) {
    let mut home = Home::new(label);
    let id = new_chat(&mut home);
    for (typed, want) in rows {
        rename(&home, &id, "before");
        assert_eq!(rename(&home, &id, typed).as_deref(), *want, "{typed:?}");
        let meta = on_disk(&home, &id);
        assert_eq!(meta.get("name").and_then(Value::as_str), *want, "{typed:?}");
        assert_eq!(meta.get("name").is_some(), want.is_some(), "never null");
    }
}

/// T-POL3-74 (RN3): control, direction and zero-width characters go, white space becomes one space, and joiners stay inside the name.
#[test]
fn t74_cleaning() {
    let woman = "\u{1F469}\u{200D}\u{1F4BB}";
    let persian = "\u{0645}\u{06CC}\u{200C}\u{062E}\u{0648}";
    all_give(
        "p74",
        &[
            ("a\u{0007}b\u{0000}c", Some("abc")),
            (
                "x\u{202E}y\u{2066}z\u{2069}\u{200E}w\u{061C}!",
                Some("xyzw!"),
            ),
            ("  one  \t two\r\n\nthree ", Some("one two three")),
            ("a\u{200B}b\u{FEFF}c\u{2060}d\u{00AD}e", Some("abcde")),
            (woman, Some(woman)),
            (persian, Some(persian)),
            ("ab\u{200D}", Some("ab")),
            ("ab\u{200C}\u{200D}", Some("ab")),
            ("ab \u{200D}", Some("ab")),
            ("ab\u{200D} \u{200B}", Some("ab")),
        ],
    );
}

/// T-POL3-74 (RN3): a joiner never ends the name, also when more joiners and spaces follow it.
#[test]
fn t74_joiners_and_spaces_at_the_end() {
    all_give(
        "p74e",
        &[
            ("ab\u{200D} \u{200D}", Some("ab")),
            ("ab\u{200C} \u{200D} \u{200C}\u{200D}", Some("ab")),
        ],
    );
}

/// T-POL3-74 (RN3): what is left empty, or holds only joiners, is no name.
#[test]
fn t74_nothing_to_see() {
    all_give(
        "p74n",
        &[
            ("", None),
            (" \t\r\n", None),
            ("\u{0000}\u{001B}", None),
            ("\u{200B}\u{FEFF}", None),
            ("\u{202E}\u{2066}\u{200F}", None),
            (TWO_JOINERS, None),
            ("\u{200D} \u{200D}", None),
        ],
    );
}

/// T-POL3-74 (RN3): cut at 80 characters after the cleaning, counted as the automatic title counts them.
#[test]
fn t74_the_cut() {
    let mut home = Home::new("p74c");
    let id = new_chat(&mut home);
    let spaced = format!("{}{}{}", "d".repeat(10), " ".repeat(60), "f".repeat(90));
    for (typed, want) in [
        ("a".repeat(79), "a".repeat(79)),
        ("a".repeat(80), "a".repeat(80)),
        ("a".repeat(81), "a".repeat(80)),
        ("\u{6F22}".repeat(100), "\u{6F22}".repeat(80)),
        ("\u{1F600}".repeat(100), "\u{1F600}".repeat(80)),
        (spaced, format!("{} {}", "d".repeat(10), "f".repeat(69))),
    ] {
        assert_eq!(rename(&home, &id, &typed), Some(want), "{typed:?}");
        assert_eq!(rename(&home, &id, &typed), title_of(&user(&typed)));
    }
    let hidden = "a\u{200B}".repeat(100);
    assert_eq!(rename(&home, &id, &hidden), Some("a".repeat(80)));
    let joined = format!("{}\u{200D}b", "a".repeat(79));
    assert_eq!(rename(&home, &id, &joined), Some("a".repeat(79)));
}

/// T-POL3-75 (RN4, RN5): the name stands beside the title, which goes on as before; an empty name brings the title back.
#[test]
fn t75_beside_the_title() {
    let mut home = Home::new("p75");
    let id = new_chat(&mut home);
    assert_eq!(rename(&home, &id, ""), None);
    assert_eq!(rename(&home, &id, "Mine").as_deref(), Some("Mine"));
    assert!(on_disk(&home, &id).get("title").is_none());
    home.store
        .append_message(&id, &user("fix the bug"))
        .expect("append");
    let meta = on_disk(&home, &id);
    assert_eq!(
        (&meta["title"], &meta["name"]),
        (&json!("fix the bug"), &json!("Mine"))
    );
    home.reopen();
    let loaded = home.store.load_chat(&id).expect("load").meta;
    assert_eq!(loaded.name.as_deref(), Some("Mine"));
    assert_eq!(loaded.title.as_deref(), Some("fix the bug"));
    assert_eq!(loaded.shown_title(), Some("Mine"));
    assert_eq!(home.store.sidebar_fields(&id).1.as_deref(), Some("Mine"));
    assert_eq!(rename(&home, &id, " ").as_deref(), Some("fix the bug"));
    assert!(on_disk(&home, &id).get("name").is_none());
    home.reopen();
    let shown = home.store.sidebar_fields(&id).1;
    assert_eq!(shown.as_deref(), Some("fix the bug"));
}

/// T-POL3-75, 76 (RN5, RN6): a rename changes nothing else of the file, also hours later, and every later write keeps the name.
#[test]
fn t75_nothing_else_moves() {
    let mut home = Home::new("p75m");
    let id = new_chat(&mut home);
    home.store.append_message(&id, &user("hello")).expect("one");
    home.store
        .set_chat_state(&id, ChatState::Running)
        .expect("running");
    let mut want = on_disk(&home, &id);
    home.clock.set("2026-11-30T18:00:00Z");
    rename(&home, &id, "Mine");
    want["name"] = json!("Mine");
    assert_eq!(on_disk(&home, &id), want);

    home.store
        .append_message_quiet(&id, &user("again"))
        .expect("quiet");
    home.store.flush_meta(&id).expect("flush");
    assert_eq!(on_disk(&home, &id)["name"], "Mine");
    home.store
        .set_chat_state(&id, ChatState::Idle)
        .expect("idle");
    let meta = on_disk(&home, &id);
    assert_eq!(
        (&meta["name"], &meta["title"]),
        (&json!("Mine"), &json!("hello"))
    );
    assert_eq!(meta["lastSeq"], 2);
}

/// T-POL3-75 (RN5): a file from before names reads as before, and one an older svapna wrote again has lost only the name.
#[test]
fn t75_an_older_file() {
    let mut home = Home::new("p75o");
    let id = new_chat(&mut home);
    home.store.append_message(&id, &user("hello")).expect("one");
    let older = on_disk(&home, &id);
    assert!(older.get("name").is_none(), "no name, no key: {older}");
    rename(&home, &id, "Mine");
    let bytes = serde_json::to_vec_pretty(&older).expect("json");
    write(&meta_path(home.root(), &id), bytes);
    home.reopen();
    let loaded = home.store.load_chat(&id).expect("load").meta;
    assert_eq!((loaded.name.as_deref(), loaded.last_seq), (None, 1));
    assert_eq!(loaded.shown_title(), Some("hello"));
    assert_eq!(rename(&home, &id, "Mine").as_deref(), Some("Mine"));
}

/// T-POL3-75 (RN8): a write that fails leaves the old name, in the store and on the disk, and the next one works.
#[test]
fn t75_a_failed_write() {
    let mut home = Home::new("p75f");
    let id = new_chat(&mut home);
    rename(&home, &id, "Mine");
    let file = meta_path(home.root(), &id);
    let dir = file.parent().expect("the chat's folder").to_owned();
    let (was, files) = (on_disk(&home, &id), names(&dir));
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&file)
        .expect("hold");
    let failed = home.store.rename_chat(&id, "Other");
    let meta = home.store.chat_meta(&id).expect("meta");
    drop(held);
    assert!(
        matches!(failed, Err(StoreError::Locked { .. })),
        "{failed:?}"
    );
    assert_eq!(meta.name.as_deref(), Some("Mine"));
    assert_eq!((on_disk(&home, &id), names(&dir)), (was, files));
    assert_eq!(rename(&home, &id, "Other").as_deref(), Some("Other"));
}

/// T-POL3-77 (RN7): the delete of an unused chat refuses a named one and touches nothing, also in a store that hasn't read it yet; without the name it goes.
#[test]
fn t77_an_unused_chat_with_a_name() {
    let mut home = Home::new("p77");
    let id = new_chat(&mut home);
    rename(&home, &id, "Mine");
    home.reopen();
    let file = meta_path(home.root(), &id);
    let dir = file.parent().expect("the chat's folder").to_owned();
    let (was, files) = (on_disk(&home, &id), names(&dir));
    let e = home.store.delete_unused_chat(&id).expect_err("named");
    assert!(
        matches!(&e, StoreError::ChatNamed(chat) if *chat == id),
        "{e:?}"
    );
    assert!(!e.to_string().contains("Mine"), "{e}");
    assert_eq!((on_disk(&home, &id), names(&dir)), (was, files));
    assert!(!home.store.is_being_deleted(&id));
    assert_eq!(rename(&home, &id, ""), None);
    home.store.delete_unused_chat(&id).expect("delete");
    let e = home.store.rename_chat(&id, "Late").expect_err("gone");
    assert!(
        matches!(&e, StoreError::ChatNotFound(chat) if *chat == id),
        "{e:?}"
    );
    assert!(!file.exists(), "a rename brought it back");
}

/// T-POL3-77 (RN7): the name keeps a chat only from the delete of unused ones.
#[test]
fn t77_a_plain_delete() {
    let mut home = Home::new("p77d");
    let id = new_chat(&mut home);
    rename(&home, &id, "Mine");
    home.store.delete_chat(&id).expect("delete");
    let e = home.store.rename_chat(&id, "Late").expect_err("gone");
    assert!(
        matches!(&e, StoreError::ChatNotFound(chat) if *chat == id),
        "{e:?}"
    );
}
