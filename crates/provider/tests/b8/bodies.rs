//! Where a request's pictures stand, and what never shows them.

use serde_json::{Value, json};
use svapna_provider::types::{PictureData, PictureType};
use svapna_provider::{CacheUse, CallRequest, Message, Part, Role};

use crate::cl::{blocks, says};
use crate::p13::{self, H, respond};
use crate::rig::{R, asked, model, of, ok, request, result, tools, words};

/// Bytes that start as the type says, in base64.
pub fn data(kind: PictureType, tail: &str) -> String {
    let start = match kind {
        PictureType::Png => "iVBORw0KGgo",
        PictureType::Jpeg => "/9j/",
    };
    format!("{start}{tail}")
}

pub fn picture(kind: PictureType, size: (u32, u32), tail: &str) -> Part {
    Part::Picture {
        id: "0123456789abcdef0123456789abcdef".to_owned(),
        media_type: kind,
        width: size.0,
        height: size.1,
        data: PictureData::new(data(kind, tail)),
    }
}

const SIZE: (u32, u32) = (640, 480);

/// A tool call with its result, then two messages with pictures.
fn history() -> Vec<Message> {
    vec![
        of(Role::User, vec![words("Look at a.txt.")]),
        model(vec![asked("call_a")]),
        result("call_a", ok("text of a")),
        of(
            Role::User,
            vec![
                words("[pictures 1 and 2, added by the user]"),
                picture(PictureType::Png, SIZE, "ONE"),
                picture(PictureType::Jpeg, SIZE, "TWO"),
                words("the first message"),
            ],
        ),
        of(
            Role::User,
            vec![
                words("[picture 3, added by the user]"),
                picture(PictureType::Png, SIZE, "THREE"),
                words("the second message"),
            ],
        ),
    ]
}

fn with_tools(mut asking: CallRequest) -> CallRequest {
    asking.tools = tools();
    asking
}

/// T-PC-28 (MG1, MG2): Claude gets the tool's result first, then each message's line, pictures and text as a group of its own, the bytes in the request itself.
#[tokio::test(start_paused = true)]
async fn t28_claude() {
    let r = R::new([says("fine")]);
    let mut asking = with_tools(request(history()));
    asking.options.cache = CacheUse::Conversation {
        previous_task: 1,
        current_task: 4,
    };
    r.run(asking).await;
    let body = r.cl.seen()[0].json();
    let last = body["messages"].as_array().expect("messages").last();
    let shape: Vec<String> = last.expect("a message")["content"]
        .as_array()
        .expect("blocks")
        .iter()
        .map(|block| match block["type"].as_str() {
            Some("text") => block["text"].as_str().expect("text").to_owned(),
            Some("image") => block["source"]["data"].as_str().expect("data").to_owned(),
            other => other.expect("a type").to_owned(),
        })
        .collect();
    assert_eq!(
        shape,
        [
            "tool_result",
            "[pictures 1 and 2, added by the user]",
            "iVBORw0KGgoONE",
            "/9j/TWO",
            "the first message",
            "[picture 3, added by the user]",
            "iVBORw0KGgoTHREE",
            "the second message",
        ]
    );
    let images = blocks(&body).filter(|(_, block)| block["type"] == "image");
    let images: Vec<&Value> = images.map(|(_, block)| block).collect();
    assert_eq!(
        *images[1],
        json!({
            "type": "image",
            "source": { "type": "base64", "media_type": "image/jpeg", "data": "/9j/TWO" },
        })
    );
    let text = r.cl.seen()[0].text();
    assert!(!text.contains("file_id") && !text.contains("\"url\""));
}

/// T-PC-28 (MG1, MG2): Gemini gets each message as a content of its own, its line, pictures and text in order, and nothing is stored there.
#[tokio::test(start_paused = true)]
async fn t28_gemini() {
    let h = H::new(vec![respond("synthetic-text-answer")]);
    h.run(p13::request(history())).await;
    let body = p13::body_json(&h.requests()[0]);
    let contents = body["contents"].as_array().expect("contents");
    let parts: Vec<&Value> = contents
        .iter()
        .skip(3)
        .flat_map(|content| content["parts"].as_array().expect("parts"))
        .collect();
    let inline =
        |kind: &str, data: &str| json!({ "inlineData": { "mimeType": kind, "data": data } });
    let want = [
        json!({ "text": "[pictures 1 and 2, added by the user]" }),
        inline("image/png", "iVBORw0KGgoONE"),
        inline("image/jpeg", "/9j/TWO"),
        json!({ "text": "the first message" }),
        json!({ "text": "[picture 3, added by the user]" }),
        inline("image/png", "iVBORw0KGgoTHREE"),
        json!({ "text": "the second message" }),
    ];
    assert_eq!(parts, want.iter().collect::<Vec<_>>());
    assert_eq!(body["store"], false);
    assert!(!body.to_string().contains("fileData"));
}

/// T-PC-39 (PN3): neither a request's debug text nor a stored part holds a picture's bytes.
#[test]
fn t39_bytes_are_not_shown() {
    let tail = "QUJDRA".repeat(20);
    let part = picture(PictureType::Png, SIZE, &tail);
    let asking = request(vec![of(Role::User, vec![part.clone()])]);
    let stored = serde_json::to_string(&part).expect("json");
    for shown in [format!("{part:?}"), format!("{asking:?}"), stored] {
        assert!(!shown.contains("QUJD"), "{shown}");
        assert!(!shown.contains("iVBOR"), "{shown}");
    }
}
