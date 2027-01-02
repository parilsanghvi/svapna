//! What the models and the other readers get of a chat with pictures (T-PC-26 to 28, 34, 39).

use std::sync::Arc;

use serde_json::{Value, json};
use svapna_daemon_lib::{Cleaner, PictureSeams};
use svapna_pictures::{Clean, Format};

use crate::b::*;
use crate::cl::{SONNET, says};
use crate::h::{HELIUM, How, until};
use crate::support::{Step, call, call_signed, gate, say, text, turn};
use crate::sweep::listen;
use crate::turns::{cut, reads, refusal};

/// T-PC-28 (MG1, MG2, PC-A1): one chat through a tool, a queued message, Stop, a restart, Continue on the other model and a switch back between a tool's result and the next request; both providers take every request, and each message keeps its line, its pictures and its text in order.
#[tokio::test]
async fn t28_a_whole_chat() {
    listen();
    let how = on(SONNET);
    let mut b = B::start("b8t28", &how).await;
    let chat = b.chat().await;
    b.door.shut(1);
    let half = cut(&[crate::cl::text("Half a")]);
    b.push([reads("SEAL-1", "c1", "README.md"), half]);
    let pictures = vec![
        add(&mut b.c, &chat, &png(1)).await,
        add(&mut b.c, &chat, &jpg(6, "x")).await,
    ];
    done(&raw_send(&mut b.c, &chat, "look", &ids(&pictures)).await);
    b.asked(1).await;
    let mut expected = whole(&pictures, "look");
    assert_eq!(b.to_claude(), expected);
    let queued = add(&mut b.c, &chat, &png(3)).await;
    queue(&mut b.c, &chat, "and this", &[id(&queued)]).await;
    b.door.open();
    b.asked(2).await;
    expected.extend(whole(std::slice::from_ref(&queued), "and this"));
    assert_eq!(b.to_claude(), expected);
    until("some text", || {
        b.messages(&chat).iter().any(|r| r["text"] == "Half a")
    })
    .await;
    done(&b.c.call("chat.cancel", json!({ "chatId": chat })).await);
    b.t.wait_idle(&chat).await;

    let mut b = b.restart(&how).await;
    b.c = b.t.window(&chat).await;
    switch(&mut b.c, &chat, HELIUM).await;
    let (tool, go) = held_read("g1");
    b.tt.push(tool);
    done(&b.c.call("chat.resume", json!({ "chatId": chat })).await);
    b.asked(3).await;
    assert_eq!(b.to_gemini()[..expected.len()], expected);
    switch(&mut b.c, &chat, SONNET).await;
    b.push([says("Done."), says("Yes.")]);
    go.add_permits(1);
    b.asked(4).await;
    b.t.wait_idle(&chat).await;
    assert_eq!(b.to_claude()[..expected.len()], expected);
    done(&send(&mut b.c, &chat, "sure?", &[]).await);
    b.asked(5).await;
    b.t.wait_idle(&chat).await;
    assert_eq!(b.to_claude()[..expected.len()], expected);
    for request in b.tt.model_requests() {
        assert_eq!(request.body["store"], json!(false));
    }
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-34 (MG9), with the plant's case: of a message Claude declined no later Claude request holds the text, a picture or its line; Gemini gets all of it.
#[tokio::test]
async fn t34_a_declined_message() {
    listen();
    let mut b = B::start("b8t34", &on(SONNET)).await;
    let chat = b.chat().await;
    b.push([refusal(&[], None), says("Fine.")]);
    let pictures = b.says(&chat, "DECLINEDTEXT", &[png(1), png(2)]).await;
    b.sends(&chat, "something else", &[]).await;
    let sent = b.to_claude();
    assert_eq!(
        sent,
        ["[left out: Claude declined this message]", "something else"]
    );
    switch(&mut b.c, &chat, HELIUM).await;
    b.tt.push(say("All of it."));
    b.sends(&chat, "and you?", &[]).await;
    let expected = whole(&pictures, "DECLINEDTEXT");
    assert_eq!(b.to_gemini()[..expected.len()], expected);
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-39 (OR4): the title and the search know the text alone.
#[tokio::test]
async fn t39_title_and_search() {
    listen();
    let mut b = B::start("b8t39", &on(SONNET)).await;
    let chat = b.chat().await;
    b.push([says("Blue.")]);
    let picture = b.says(&chat, "which colour", &[png(1)]).await.remove(0);
    let list = b.c.call("chat.list", json!({})).await;
    let title = list["result"]["chats"][0]["title"]
        .as_str()
        .expect("a title")
        .to_owned();
    assert!(
        title.contains("which colour") && !title.to_lowercase().contains("picture"),
        "{title}"
    );
    let hits = async |b: &mut B, query: &str| {
        let found = b.c.call("chat.search", json!({ "query": query })).await;
        found["result"]["chats"].as_array().expect("chats").len()
    };
    assert_eq!(hits(&mut b, "colour").await, 1);
    for query in ["picture", "image", &id(&picture), "40x30"] {
        assert_eq!(hits(&mut b, query).await, 0, "{query}");
    }
    b.sweep(&[&chat], &[], &[]).await;
}

/// T-PC-26 (WA3): the agent's file tools reach a stored picture as little as the rest of svapna's folder.
#[tokio::test]
async fn t26_the_file_tools() {
    listen();
    let mut b = B::start("b8t26", &on(HELIUM)).await;
    let chat = b.chat().await;
    b.tt.push(say("Seen."));
    let picture = b.says(&chat, "look", &[png(1)]).await.remove(0);
    let file = b.file(&chat, &picture).display().to_string();
    let dir = b.dir(&chat).display().to_string();
    let calls = [
        call_signed("read_file", &json!({ "path": file }), "GMSIG-1", "g1"),
        call("read_file", &json!({ "path": file.replace('\\', "/") })),
        call("list", &json!({ "path": dir })),
        call("search", &json!({ "pattern": "PNG", "path": dir })),
    ];
    b.tt.push_all([turn(&calls, "STOP"), say("No way in.")]);
    b.sends(&chat, "read it yourself", &[]).await;
    let records = b.messages(&chat);
    let results: Vec<&Value> = records
        .iter()
        .filter(|r| r["type"] == "toolResult")
        .collect();
    assert_eq!(results.len(), 4);
    for result in results {
        assert_ne!(result["outcome"], "ok", "{result}");
        let copy = result["modelCopy"].to_string();
        assert!(
            !copy.contains("IHDR") && !copy.contains(&encoded(&png(1))[..40]),
            "{copy}"
        );
    }
    b.sweep(&[&chat], &[], &[]).await;
}

/// The cleaner gives a file back as it is, but at most 300 KB of it.
fn quick() -> How {
    let clean: Cleaner = Arc::new(|file| {
        Ok(Clean {
            format: Format::Png,
            width: 40,
            height: 30,
            bytes: file[..file.len().min(300_000)].to_vec(),
        })
    });
    How {
        pictures: PictureSeams {
            clean: Some(clean),
            limit: None,
            models: READERS,
        },
        ..on(HELIUM)
    }
}

/// T-PC-27 (WA1, WA2, WA4): five files of 10 MB from each of two windows at once, then 200 pictures read while another chat streams; nobody is cut off, no piece is lost, and an older window gets the usual answer.
#[tokio::test]
async fn t27_large_ones_through_the_pipe() {
    listen();
    let mut b = B::start("b8t27", &quick()).await;
    let (chat, other) = (b.chat().await, b.chat().await);
    let adds = |mut c: crate::support::Client, seed: u8| {
        let chat = chat.clone();
        async move {
            let mut pictures = Vec::new();
            for at in 0..5 {
                let mut file = png(u64::from(seed + at));
                file.extend(crate::make::Dice::new(u64::from(seed + at)).bytes(300_000));
                file.resize(10_485_760, seed);
                pictures.push(add(&mut c, &chat, &file).await);
            }
            (c, pictures)
        }
    };
    let (one, two) = (b.client().await, b.client().await);
    let (mut one, mut two) = tokio::join!(adds(one, 1), adds(two, 101));
    let go = gate();
    let pieces: Vec<Value> = (0..400).map(|n| text(&format!("<{n}>"))).collect();
    let stream = turn(&pieces, "STOP").with_step(0, Step::Gate(Arc::clone(&go)));
    b.tt.push(stream);
    let mut watcher = b.t.window(&other).await;
    done(&raw_send(&mut b.c, &other, "stream", &[]).await);
    go.add_permits(1);
    for round in 0..100 {
        for (c, pictures) in [&mut one, &mut two] {
            let picture = &pictures[round % 5];
            let read = about(c, "chat.picture", &chat, &id(picture)).await;
            let length = read["result"]["data"].as_str().map(str::len);
            assert_eq!(length, Some(400_000), "round {round}");
        }
    }
    for c in [&mut b.c, &mut watcher] {
        let mut said = String::new();
        loop {
            let note = c.next_note(LONG).await.expect("the stream goes on");
            assert_ne!(note["method"], "chat.subscriptionEnded", "{note}");
            let event = &note["params"]["event"];
            if event["type"] == "textDelta" && note["params"]["chatId"] == *other {
                said.push_str(event["text"].as_str().expect("a piece"));
            }
            if event["type"] == "taskState" && event["state"] == "finished" {
                break;
            }
        }
        let expected: String = (0..400).map(|n| format!("<{n}>")).collect();
        assert_eq!(said, expected);
    }
    let wrong = about(&mut one.0, "chat.picture", &other, &id(&one.1[0])).await;
    refused(&wrong, "unknownPicture");
    let pipe = svapna_ipc::home::pipe_name_for_home(b.home()).expect("the pipe");
    let mut old = crate::support::Client::open(&pipe).await;
    let token = std::fs::read_to_string(b.home().join("daemon").join("token")).expect("token");
    let hello = json!({
        "protocolVersion": crate::support::PROTO - 1, "token": token.trim(),
        "clientVersion": { "semver": "0.1.0", "buildId": "before" },
    });
    let answer = old.call("daemon.hello", hello).await;
    assert!(answer.get("error").is_some(), "{answer}");
}
