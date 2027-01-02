//! What the B8 store cases share: chats, pictures of any bytes, and links.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use svapna_protocol::{ChatPicture, PictureType, SpanOrigin, UserMessageSpan};
use svapna_store::layout::{messages_path, pictures_dir};
use svapna_store::{ChatId, ProjectId, new_picture_id, picture_hash};

use crate::support::{Home, json_lines};

pub fn new_chat(home: &mut Home) -> ChatId {
    let project = ProjectId::parse("019ad000-0000-7000-8000-000000000001").expect("an id");
    let meta = home.store.create_chat(&project, "C:\\work\\repo");
    let id = meta.expect("a chat").chat_id;
    home.reopen();
    id
}

/// A picture's entry for these bytes; the store doesn't look at what they are.
pub fn picture(kind: PictureType, number: u32, bytes: &[u8]) -> ChatPicture {
    ChatPicture {
        id: new_picture_id().expect("random"),
        number,
        kind,
        width: 640,
        height: 480,
        bytes: bytes.len() as u64,
        sha256: picture_hash(bytes),
    }
}

/// Bytes that no other picture has.
pub fn bytes_of(number: u32) -> Vec<u8> {
    let line = format!("picture {number} of this test, and nothing else. ");
    line.repeat(400).into_bytes()
}

/// A stored picture; its bytes are [`bytes_of`] its number.
pub fn add(home: &Home, chat: &ChatId, number: u32) -> ChatPicture {
    let bytes = bytes_of(number);
    let picture = picture(PictureType::Png, number, &bytes);
    let stored = home.store.write_picture(chat, &picture, &bytes);
    stored.expect("the picture");
    picture
}

pub fn folder(home: &Home, chat: &ChatId) -> PathBuf {
    pictures_dir(home.root(), chat)
}

pub fn file_of(home: &Home, chat: &ChatId, picture: &ChatPicture) -> PathBuf {
    let ending = match picture.kind {
        PictureType::Png => "png",
        PictureType::Jpeg => "jpg",
    };
    folder(home, chat).join(format!("{}.{ending}", picture.id))
}

pub fn typed(text: &str) -> UserMessageSpan {
    span(text, SpanOrigin::Typed)
}

pub fn span(text: &str, origin: SpanOrigin) -> UserMessageSpan {
    serde_json::from_value(json!({ "text": text, "origin": origin })).expect("a span")
}

pub fn say(home: &Home, chat: &ChatId, text: &str, pictures: &[ChatPicture]) {
    let stored = home.store.record_queued_user_message(
        chat,
        "019ad000-0000-7000-8000-00000000000a",
        None,
        &[typed(text)],
        pictures,
    );
    stored.expect("the message");
}

pub fn records(home: &Home, chat: &ChatId) -> Vec<Value> {
    let file = messages_path(home.root(), chat);
    if file.exists() {
        json_lines(&file)
    } else {
        Vec::new()
    }
}

/// A folder link, which needs no rights.
pub fn junction(link: &Path, target: &Path) {
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .expect("mklink");
    let found = std::fs::symlink_metadata(link).expect("the link");
    assert!(found.file_type().is_symlink(), "{made:?}");
}

/// A file link; `false` where Windows doesn't allow one (no Developer Mode).
pub fn file_link(link: &Path, target: &Path) -> bool {
    std::os::windows::fs::symlink_file(target, link).is_ok()
}
