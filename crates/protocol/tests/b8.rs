//! Pictures on the wire (T-PC-NN), written by the test agent from b8-pictures-tests.md: shapes, names, and what stays as it was without a picture.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use svapna_protocol::{
    ChatAddPictureParams, ChatEvent, ChatPicture, ChatPictureParams, ChatPictureResult,
    ChatQueueParams, ChatSendParams, ChatSubscribeResult, ChatUnqueueResult, InvalidParamsReason,
    MAX_MESSAGE_PICTURES, PROTOCOL_VERSION, PictureType, QueuedMessage, method,
};

fn wire<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("json")
}

/// Read and written again, it is the same.
#[track_caller]
fn same<T: Serialize + DeserializeOwned>(json: &Value) -> T {
    let value: T = serde_json::from_value(json.clone()).expect("it reads");
    assert_eq!(wire(&value), *json);
    value
}

fn picture() -> Value {
    json!({
        "id": "0123456789abcdef0123456789abcdef", "number": 2, "type": "image/jpeg",
        "width": 1920, "height": 1080, "bytes": 123_456, "sha256": "ab",
    })
}

/// T-PC-13 (ST2): an entry has seven fields and no other, and each is needed.
#[test]
fn t13_an_entry() {
    let entry: ChatPicture = same(&picture());
    assert_eq!(entry.kind, PictureType::Jpeg);
    assert_eq!(entry.kind.name(), "image/jpeg");
    assert_eq!(PictureType::Png.name(), "image/png");
    let whole = picture();
    let fields = whole.as_object().expect("fields");
    assert_eq!(fields.len(), 7);
    for name in fields.keys() {
        let mut cut = fields.clone();
        cut.remove(name);
        let read = serde_json::from_value::<ChatPicture>(Value::Object(cut));
        assert!(read.is_err(), "{name}");
    }
    let mut gif = whole.clone();
    gif["type"] = json!("image/gif");
    assert!(serde_json::from_value::<ChatPicture>(gif).is_err());
}

/// T-PC-45 (PN4, ST2): without a picture every message, queue entry and result is what it was, and the old form still reads.
#[test]
fn t45_no_field_without_a_picture() {
    let spans = json!([{ "text": "hello", "origin": "typed" }]);
    let message = json!({ "type": "userMessage", "messageId": "m", "spans": spans });
    let ChatEvent::UserMessage { pictures, .. } = same(&message) else {
        panic!("another event");
    };
    assert_eq!(pictures, []);
    same::<ChatSendParams>(&json!({ "chatId": "c", "message": spans }));
    same::<ChatQueueParams>(&json!({ "chatId": "c", "spans": spans }));
    same::<ChatUnqueueResult>(&json!({ "spans": spans }));
    same::<QueuedMessage>(&json!({ "queueId": "q", "spans": spans }));
    same::<ChatSubscribeResult>(&json!({ "lastSeq": 4 }));
}

/// T-PC-13, 17, 25 (ST2, ST5, WA1): a message names its pictures by id on the way in, and by entry on the way out.
#[test]
fn t13_with_pictures() {
    let spans = json!([{ "text": "hello", "origin": "typed" }]);
    let ids = json!(["a", "b"]);
    let sent: ChatSendParams = same(&json!({ "chatId": "c", "message": spans, "pictures": ids }));
    assert_eq!(sent.pictures, ["a", "b"]);
    same::<ChatQueueParams>(&json!({ "chatId": "c", "spans": spans, "pictures": ids }));
    let entries = json!([picture()]);
    same::<ChatEvent>(&json!({
        "type": "userMessage", "messageId": "m", "spans": spans, "pictures": entries,
    }));
    same::<QueuedMessage>(&json!({ "queueId": "q", "spans": spans, "pictures": entries }));
    same::<ChatUnqueueResult>(&json!({ "spans": spans, "pictures": entries }));
    same::<ChatSubscribeResult>(&json!({ "lastSeq": 4, "picturesHeld": ["a"] }));
    assert_eq!(MAX_MESSAGE_PICTURES, 5);
}

/// T-PC-22 (ST8): deleting is an event with the id and the number; that the file is gone is one with the id alone.
#[test]
fn t22_the_events() {
    same::<ChatEvent>(&json!({ "type": "pictureDeleted", "id": "a", "number": 2 }));
    same::<ChatEvent>(&json!({ "type": "pictureFileGone", "id": "a" }));
}

/// T-PC-27 (WA1, WA2, WA4): the four methods' names, the next protocol number, and a reason for each refusal.
#[test]
fn t27_names() {
    assert_eq!(PROTOCOL_VERSION, 28);
    let names = [
        method::CHAT_ADD_PICTURE,
        method::CHAT_DROP_PICTURE,
        method::CHAT_DELETE_PICTURE,
        method::CHAT_PICTURE,
    ];
    assert_eq!(
        names,
        [
            "chat.addPicture",
            "chat.dropPicture",
            "chat.deletePicture",
            "chat.picture"
        ]
    );
    let reasons = [
        (InvalidParamsReason::UnknownPicture, "unknownPicture"),
        (InvalidParamsReason::TooManyPictures, "tooManyPictures"),
        (InvalidParamsReason::PicturesFull, "picturesFull"),
        (
            InvalidParamsReason::PicturesUnsupported,
            "picturesUnsupported",
        ),
        (InvalidParamsReason::NotAPicture, "notAPicture"),
        (
            InvalidParamsReason::PictureTooManyBytes,
            "pictureTooManyBytes",
        ),
        (
            InvalidParamsReason::PictureTooManyPixels,
            "pictureTooManyPixels",
        ),
        (InvalidParamsReason::PictureUnreadable, "pictureUnreadable"),
        (
            InvalidParamsReason::PictureStaysTooLarge,
            "pictureStaysTooLarge",
        ),
        (InvalidParamsReason::PictureTooSlow, "pictureTooSlow"),
        (InvalidParamsReason::PicturesOff, "picturesOff"),
    ];
    for (reason, name) in reasons {
        assert_eq!(wire(&reason), name);
    }
    same::<ChatPictureParams>(&json!({ "chatId": "c", "pictureId": "a" }));
}

/// T-PC-19, 27 (WA1, PN3): a picture's bytes travel only in the two calls made for them, and neither shows them in a log.
#[test]
fn t27_bytes_are_not_shown() {
    let bytes = "QUJDRA==".repeat(20);
    let added: ChatAddPictureParams = same(&json!({ "chatId": "c", "data": bytes }));
    assert!(!added.again);
    let again: ChatAddPictureParams = same(&json!({ "chatId": "c", "data": bytes, "again": true }));
    assert!(again.again);
    let given: ChatPictureResult = same(&json!({ "type": "image/png", "data": bytes }));
    for shown in [
        format!("{added:?}"),
        format!("{again:?}"),
        format!("{given:?}"),
    ] {
        assert!(!shown.contains("QUJD"), "{shown}");
    }
}
