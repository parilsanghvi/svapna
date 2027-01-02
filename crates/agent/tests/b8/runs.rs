//! Real runs of `run_task` with pictures on both providers: read anew for each request, and what they count (T-PC-28, 31, 33, 37).

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};
use svapna_agent::RunOutcome;
use svapna_agent::copy::CONTEXT_LIMIT;
use svapna_protocol::{ChatPicture, StopReason};
use svapna_store::{new_picture_id, picture_hash};

use crate::cl::{self, SONNET, answer, read, says};
use crate::gm;
use crate::rig::{Chat, HELIUM, Hook, Rig, With, lock};

pub const BOTH: &[&str] = &[SONNET, HELIUM];
const TOO_LONG: RunOutcome = RunOutcome::Stopped(StopReason::ContextLimit);
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Puts a new picture of 1920x1080 and this many bytes into the next message.
pub fn add(rig: &Rig, chat: &Chat, number: u32, bytes: usize) -> ChatPicture {
    let mut data = PNG.to_vec();
    data.extend(number.to_be_bytes());
    data.resize(bytes, b'x');
    let picture = json!({
        "id": new_picture_id().expect("an id"), "number": number, "type": "image/png",
        "width": 1_920, "height": 1_080, "bytes": bytes, "sha256": picture_hash(&data),
    });
    let picture: ChatPicture = serde_json::from_value(picture).expect("a picture");
    let stored = rig.store.write_picture(&chat.id, &picture, &data);
    stored.expect("its file");
    lock(&rig.kept.pictures).push(picture.clone());
    picture
}

fn file(rig: &Rig, chat: &Chat, picture: &ChatPicture) -> PathBuf {
    let chat = chat.id.as_str();
    let dir = rig.root.path.join("home").join("chats").join(chat);
    let file = dir.join("pictures").join(format!("{}.png", picture.id));
    assert!(file.exists(), "{}", file.display());
    file
}

/// The user's blocks of a request to Claude: texts as they are, pictures as `<picture>`.
fn blocks(body: &Value) -> Vec<String> {
    let user = cl::blocks(body).filter(|(holder, _)| *holder == "user");
    user.filter_map(|(_, block)| match block["type"].as_str()? {
        "text" => block["text"].as_str().map(str::to_owned),
        "image" => Some("<picture>".to_owned()),
        _ => None,
    })
    .collect()
}

fn long(bytes: usize) -> String {
    "word ".repeat(bytes / 5)
}

/// T-PC-28, 23 (MG3, ST9): each request opens the file anew, so one that is damaged or back shows in the very next request.
#[tokio::test]
async fn t28_each_request_reads_anew() {
    let script = ["c1", "c2"].map(|id| answer(&[read(id, "a.txt")], "tool_use"));
    let rig = Rig::reading("b8t28", script.into_iter().chain([says("Done.")]), BOTH);
    let chat = rig.chat();
    let picture = add(&rig, &chat, 1, 5_000);
    let file = file(&rig, &chat, &picture);
    let whole = std::fs::read(&file).expect("its bytes");
    let seen = AtomicUsize::new(0);
    let hook: Hook = Box::new(move |event, _| {
        if event["type"] != "toolResult" {
            return;
        }
        let bytes = if seen.fetch_add(1, Ordering::SeqCst) == 0 {
            b"x".as_slice()
        } else {
            &whole
        };
        std::fs::write(&file, bytes).expect("the file");
    });
    let with = With {
        hook: Some(hook),
        stops_in_tool: false,
    };
    let ran = rig.run(&chat, Some("look"), with).await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    rig.done();
    let there = ["[picture 1, added by the user]", "<picture>", "look"];
    let gone = ["[picture 1, left out: it can't be read]", "look"];
    let seen: Vec<Vec<String>> = rig.bodies().iter().map(blocks).collect();
    assert_eq!(seen, [&there[..], &gone, &there]);
}

/// T-PC-33 (MG8): the switch between a tool's result and the next request gives a model that can't read pictures the line alone.
#[tokio::test]
async fn t33_a_switch_in_the_middle() {
    let script = [answer(&[read("c1", "a.txt")], "tool_use")];
    let rig = Rig::reading("b8t33", script, &[SONNET]);
    let chat = rig.chat();
    add(&rig, &chat, 1, 5_000);
    rig.gm.push([gm::say("Done.")]);
    let menu = rig.menu(&chat);
    let hook: Hook = Box::new(move |event, _| {
        if event["type"] == "toolResult" {
            menu.pick(HELIUM);
        }
    });
    let with = With {
        hook: Some(hook),
        stops_in_tool: false,
    };
    let ran = rig.run(&chat, Some("look"), with).await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    rig.done();
    let to_gemini = rig.gm.requests().pop().expect("a request").to_string();
    assert!(to_gemini.contains("[picture 1, left out: this model can't read pictures]"));
    assert!(!to_gemini.contains("inlineData"));
}

/// T-PC-31 (MG6): 11 MB of pictures go to Gemini with 4 MB of text, and with 5.5 MB nothing is sent and the run stops as too long.
#[tokio::test]
async fn t31_gemini_and_20_mb() {
    for (text, is_sent) in [(4_000_000, true), (5_500_000, false)] {
        let mut rig = Rig::reading("b8t31", [], BOTH);
        rig.budgets.history = 4_000_000;
        let chat = rig.chat_on(HELIUM);
        for (number, bytes) in [(1, 5_000_000), (2, 5_000_000), (3, 1_000_000)] {
            add(&rig, &chat, number, bytes);
        }
        if is_sent {
            rig.gm.push([gm::counted(500_000), gm::say("Seen.")]);
        }
        let ran = rig.say(&chat, &long(text)).await;
        rig.done();
        let raw = rig.gm.raw();
        let asked: Vec<usize> = raw.iter().map(|(_, body)| body.len()).collect();
        if is_sent {
            assert_eq!(ran.outcome, RunOutcome::Finished, "{asked:?}");
            assert!((18_600_000..20_000_000).contains(&asked[0]), "{asked:?}");
        } else {
            assert_eq!(ran.outcome, TOO_LONG, "{asked:?}");
            assert_eq!(ran.stop().1, CONTEXT_LIMIT);
            assert_eq!(asked, [0; 0], "nothing was sent");
        }
    }
}

/// T-PC-37 (CO2): five pictures of 2 MB count 13,455 in the history's budget, and not one byte of them.
#[tokio::test]
async fn t37_the_historys_budget() {
    for model in BOTH {
        for (budget, fits) in [(27_100, true), (26_700, false)] {
            let mut rig = Rig::reading("b8t37", [], BOTH);
            rig.budgets.history = budget;
            let chat = rig.chat_on(model);
            for number in 1..=5 {
                add(&rig, &chat, number, 2_000_000);
            }
            if fits && *model == SONNET {
                rig.push([says("Seen.")]);
            } else if fits {
                rig.gm.push([gm::say("Seen.")]);
            }
            let ran = rig.say(&chat, &long(40_000)).await;
            let expected = if fits { RunOutcome::Finished } else { TOO_LONG };
            assert_eq!(ran.outcome, expected, "{model}, {budget}");
            rig.done();
            let calls = rig.calls(&chat).len();
            assert_eq!(calls, usize::from(fits), "{model}, {budget}");
        }
    }
}

/// T-PC-37 (CO2, MG8): pictures that a line stands for count as that line, so 40 of them stop nothing; back on a model that reads pictures the full numbers count again before the request.
#[tokio::test]
async fn t37_lines_count_as_text() {
    for why in ["earlier", "deleted", "gone", "blind"] {
        let mut rig = Rig::reading("b8t37b", [], &[SONNET]);
        let chat = rig.chat_on(HELIUM);
        rig.budgets.history = 3_000;
        let pictures: Vec<ChatPicture> = (1..=40).map(|n| add(&rig, &chat, n, 1_000)).collect();
        rig.gm.push([gm::say("One.")]);
        let opening = rig.say(&chat, "look").await;
        assert_eq!(opening.outcome, RunOutcome::Finished, "{why}");
        match why {
            "earlier" => {
                rig.gm.push([gm::say("Two.")]);
                rig.say(&chat, "go on").await;
            }
            "deleted" => {
                for picture in &pictures {
                    let id = &picture.id;
                    let gone =
                        json!({ "type": "pictureDeleted", "id": id, "number": picture.number });
                    rig.put(&chat, &gone);
                }
            }
            "gone" => {
                for picture in &pictures {
                    std::fs::remove_file(file(&rig, &chat, picture)).expect("removed");
                }
            }
            _ => {}
        }
        rig.switch(&chat, SONNET);
        if why == "blind" {
            let ran = rig.say(&chat, "and now?").await;
            assert_eq!(ran.outcome, TOO_LONG, "the full numbers count again");
            rig.done();
            assert_eq!(rig.cl.seen().len(), 0, "nothing was sent");
            continue;
        }
        rig.push([says("Three.")]);
        let ran = rig.say(&chat, "and now?").await;
        assert_eq!(ran.outcome, RunOutcome::Finished, "{why}");
        rig.done();
        let sent = rig.last_body().to_string();
        assert!(!sent.contains("\"image\""), "{why}");
        assert_eq!(sent.matches("left out: ").count(), 40, "{why}");
    }
}
