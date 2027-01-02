//! A process that is killed while it stores pictures (T-PC-14).

use std::collections::HashSet;
use std::io::{BufRead as _, BufReader, Write as _};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use svapna_protocol::{ChatPicture, PictureType};
use svapna_store::{ChatId, Store, picture_hash};

use crate::p::{bytes_of, folder, new_chat, picture, records, typed};
use crate::support::{Home, Rng, helper, names, sweep_iterations};

/// Adds pictures and sends a message with every second one, until it is killed.
pub fn run_role(role: &str, root: &Path, arg: &str) {
    assert_eq!(role, "pictures-loop");
    let store = Store::open(root);
    let chat = ChatId::parse(arg).expect("a chat");
    store.load_chat(&chat).expect("load");
    println!("READY");
    std::io::stdout().flush().expect("flush");
    let mut number = 0;
    loop {
        number += 1;
        let bytes = bytes_of(number).repeat(20);
        let picture = picture(PictureType::Jpeg, number, &bytes);
        store
            .write_picture(&chat, &picture, &bytes)
            .expect("the picture");
        if number.is_multiple_of(2) {
            let stored = store.record_queued_user_message(
                &chat,
                "019ad000-0000-7000-8000-00000000000b",
                None,
                &[typed("look")],
                &[picture],
            );
            stored.expect("the message");
        }
    }
}

/// T-PC-14 (ST3, PC-A4): killed at any moment, no record names a picture that isn't there whole, and the next start leaves nothing that no record names.
#[test]
fn t14_killed_at_any_moment() {
    let mut rng = Rng::new(0xB8);
    let mut named_in_all = 0;
    for _ in 0..sweep_iterations() {
        let mut home = Home::new("t14");
        let chat = new_chat(&mut home);
        let mut child = helper("pictures-loop", home.root(), chat.as_str())
            .stdout(Stdio::piped())
            .spawn()
            .expect("a child");
        let mut lines = BufReader::new(child.stdout.take().expect("its output")).lines();
        assert!(lines.any(|line| line.expect("a line").contains("READY")));
        std::thread::sleep(Duration::from_millis(rng.below(120)));
        child.kill().expect("kill");
        child.wait().expect("gone");

        home.reopen();
        home.store.load_chat(&chat).expect("the chat loads");
        let mut named = HashSet::new();
        for record in records(&home, &chat) {
            let pictures = record["pictures"].clone();
            let pictures: Vec<ChatPicture> = serde_json::from_value(pictures).expect("a list");
            for picture in pictures {
                let bytes = home.store.read_picture(&chat, &picture).expect("its file");
                assert_eq!(picture_hash(&bytes), picture.sha256);
                named.insert(picture.id);
            }
        }
        assert_eq!(
            home.store.sweep_pictures(&chat, &named),
            Vec::<String>::new()
        );
        let mut want: Vec<String> = named.iter().map(|id| format!("{id}.jpg")).collect();
        want.sort();
        assert_eq!(names(&folder(&home, &chat)), want);
        named_in_all += named.len();
    }
    assert!(named_in_all > 0, "no child got as far as a message");
}
