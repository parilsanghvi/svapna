//! A daemon whose two models read pictures, the windows' calls for them, and what they leave on the disk.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use svapna_daemon_lib::PictureSeams;
use tokio::sync::Semaphore;

use crate::cl::{self, SONNET};
use crate::h::{BOTH, HELIUM, How, T, until};
use crate::make::{Dice, Kind, Png, jpeg, photo};
use crate::support::{Client, F0, Reply, Step, call_signed, gate, reason, turn};

pub const READERS: &[&str] = &[SONNET, HELIUM];
pub const SECOND: Duration = Duration::from_secs(1);
pub const LONG: Duration = Duration::from_secs(20);

/// Sonnet and Helium read pictures, and a new chat is on this model.
pub fn on(model: &str) -> How {
    seen_by(model, READERS)
}

/// A new chat is on this model, and only these read pictures.
pub fn seen_by(model: &str, models: &'static [&'static str]) -> How {
    let mut how = How::wake(model);
    how.pictures = PictureSeams {
        models,
        ..PictureSeams::default()
    };
    how
}

/// A small PNG that looks like no other.
pub fn png(seed: u64) -> Vec<u8> {
    let noise = Dice::new(seed).bytes(40 * 30 * 3);
    let at = |x: u32, y: u32| {
        let at = crate::make::index((y * 40 + x) * 3);
        [noise[at], noise[at + 1], noise[at + 2], 255]
    };
    Png::of((40, 30), (2, 8), at).file()
}

/// A JPEG of 64x48 with this word in all its hidden places, turned by this flag.
pub fn jpg(turn: u16, word: &str) -> Vec<u8> {
    photo((64, 48), turn, Kind::Plain, word)
}

/// A JPEG so full of detail that every further cleaning changes it.
pub fn detailed_jpg(seed: u64) -> Vec<u8> {
    let noise = Dice::new(seed).bytes(64 * 48 * 3);
    let at = |x: u32, y: u32| {
        let at = crate::make::index((y * 64 + x) * 3);
        [noise[at], noise[at + 1], noise[at + 2], 255]
    };
    jpeg((64, 48), Kind::Halved, at)
}

pub fn encoded(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

pub fn decoded(text: &Value) -> Vec<u8> {
    let text = text.as_str().expect("base64");
    STANDARD.decode(text).expect("base64")
}

pub fn sha(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A daemon, a folder to work in, and one window.
pub struct B {
    pub t: T,
    pub folder: F0,
    pub c: Client,
}

impl std::ops::Deref for B {
    type Target = T;
    fn deref(&self) -> &T {
        &self.t
    }
}

pub async fn raw_add(c: &mut Client, chat: &str, file: &[u8], is_again: bool) -> Value {
    let params = json!({ "chatId": chat, "data": encoded(file), "again": is_again });
    c.call("chat.addPicture", params).await
}

/// A picture is taken into this window's box; its entry.
pub async fn add(c: &mut Client, chat: &str, file: &[u8]) -> Value {
    let taken = raw_add(c, chat, file, false).await;
    let picture = taken["result"]["picture"].clone();
    assert!(picture.is_object(), "chat.addPicture: {taken}");
    picture
}

pub fn id(picture: &Value) -> String {
    picture["id"].as_str().expect("an id").to_owned()
}

pub fn ids(pictures: &[Value]) -> Vec<String> {
    pictures.iter().map(id).collect()
}

pub fn numbers(pictures: &[Value]) -> Vec<u64> {
    let number = |picture: &Value| picture["number"].as_u64().expect("a number");
    pictures.iter().map(number).collect()
}

pub fn typed(text: &str) -> Value {
    json!([{ "text": text, "origin": "typed" }])
}

/// `chat.send` with these ids, once.
pub async fn raw_send(c: &mut Client, chat: &str, text: &str, pictures: &[String]) -> Value {
    let params = json!({ "chatId": chat, "message": typed(text), "pictures": pictures });
    c.call("chat.send", params).await
}

/// `chat.send`, again while a run that ended still holds the chat.
pub async fn send(c: &mut Client, chat: &str, text: &str, pictures: &[String]) -> Value {
    let deadline = Instant::now() + 5 * SECOND;
    loop {
        let sent = raw_send(c, chat, text, pictures).await;
        if reason(&sent) != Some("chatBusy") || Instant::now() > deadline {
            return sent;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

pub async fn raw_queue(c: &mut Client, chat: &str, text: &str, pictures: &[String]) -> Value {
    let params = json!({ "chatId": chat, "spans": typed(text), "pictures": pictures });
    c.call("chat.queue", params).await
}

/// Queued behind the run; the entry's id.
pub async fn queue(c: &mut Client, chat: &str, text: &str, pictures: &[String]) -> String {
    let queued = raw_queue(c, chat, text, pictures).await;
    assert_eq!(queued["result"]["delivered"], false, "{queued}");
    let id = queued["result"]["queueId"].as_str();
    id.expect("its id").to_owned()
}

pub async fn unqueue(c: &mut Client, chat: &str, queue_id: &str) -> Value {
    let params = json!({ "chatId": chat, "queueId": queue_id });
    c.call("chat.unqueue", params).await
}

/// One of the calls that name a chat and a picture.
pub async fn about(c: &mut Client, method: &str, chat: &str, picture: &str) -> Value {
    let params = json!({ "chatId": chat, "pictureId": picture });
    c.call(method, params).await
}

pub fn refused(answer: &Value, why: &str) {
    assert_eq!(reason(answer), Some(why), "{answer}");
}

pub fn done(answer: &Value) {
    assert!(answer.get("result").is_some(), "{answer}");
}

pub async fn switch(c: &mut Client, chat: &str, model: &str) {
    let params = json!({ "chatId": chat, "model": model });
    done(&c.call("chat.setModel", params).await);
}

impl B {
    pub async fn start(label: &str, how: &How) -> Self {
        let t = T::start(label, &BOTH, how);
        let folder = F0::new(&format!("{label}-work"));
        let c = t.client().await;
        Self { t, folder, c }
    }

    pub async fn chat(&mut self) -> String {
        let Self { t, folder, c } = self;
        let chat = t.create(c, &folder.repo).await;
        let opened = json!({ "chatId": chat, "afterSeq": 0 });
        done(&c.call("chat.subscribe", opened).await);
        chat
    }

    /// Adds these files and sends them with a text, to the run's end; the entries.
    pub async fn says(&mut self, chat: &str, text: &str, files: &[Vec<u8>]) -> Vec<Value> {
        let mut pictures = Vec::new();
        for file in files {
            pictures.push(add(&mut self.c, chat, file).await);
        }
        self.sends(chat, text, &ids(&pictures)).await;
        pictures
    }

    pub async fn sends(&mut self, chat: &str, text: &str, pictures: &[String]) {
        done(&send(&mut self.c, chat, text, pictures).await);
        self.ends(chat).await;
    }

    /// The run's end; what was stored meanwhile is read from the disk.
    pub async fn ends(&mut self, chat: &str) {
        loop {
            let note = self.c.chat_event(chat, 3 * LONG / 2).await;
            let event = &note.expect("the run ends")["event"];
            if event["type"] == "taskState" && event["state"] != "running" {
                break;
            }
        }
        self.t.wait_idle(chat).await;
    }

    /// Waits until both providers together were asked this often.
    pub async fn asked(&self, times: usize) {
        let count = || self.tt.model_requests().len() + self.bodies().len();
        until("a request", || count() >= times).await;
    }

    pub async fn restart(self, how: &How) -> Self {
        let Self { t, folder, .. } = self;
        let t = t.restart(how).await;
        let c = t.client().await;
        Self { t, folder, c }
    }

    /// A daemon on a copy of the home as it is now, as after a kill.
    pub async fn killed(&self, how: &How, change: impl FnOnce(&std::path::Path)) -> Self {
        let t = self.t.killed(how, [], change);
        let folder = F0::new("b8-killed-work");
        let c = t.client().await;
        Self { t, folder, c }
    }

    pub fn dir(&self, chat: &str) -> PathBuf {
        self.chat_dir(chat).join("pictures")
    }

    /// The names in the chat's `pictures` folder; none without the folder.
    pub fn files(&self, chat: &str) -> BTreeSet<String> {
        let Ok(entries) = std::fs::read_dir(self.dir(chat)) else {
            return BTreeSet::new();
        };
        let names = entries.map(|entry| entry.expect("an entry").file_name());
        names.map(|name| name.display().to_string()).collect()
    }

    pub fn file(&self, chat: &str, picture: &Value) -> PathBuf {
        self.dir(chat).join(name(picture))
    }

    /// Waits until the folder holds just the files of these pictures.
    pub async fn holds(&self, chat: &str, pictures: &[Value]) {
        let expected: BTreeSet<String> = pictures.iter().map(name).collect();
        let deadline = Instant::now() + LONG;
        while self.files(chat) != expected {
            let files = self.files(chat);
            assert!(Instant::now() < deadline, "{files:?}, not {expected:?}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// The stored messages of the user.
    pub fn users(&self, chat: &str) -> Vec<Value> {
        let all = self.messages(chat).into_iter();
        all.filter(|record| record["type"] == "userMessage")
            .collect()
    }

    pub fn queue_file(&self, chat: &str) -> Option<Value> {
        let file = self.chat_dir(chat).join("queue.json");
        let text = std::fs::read_to_string(file).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// The entries of the queue's file, those that wait and then those that came back.
    pub fn waiting(&self, chat: &str) -> Vec<Value> {
        let queue = self.queue_file(chat).unwrap_or_default();
        let lists = ["pending", "returned"].map(|list| queue[list].as_array().cloned());
        lists.into_iter().flatten().flatten().collect()
    }

    /// The last request Claude got, its user parts in a few words: a text as it is, a picture by its `sha256`.
    pub fn to_claude(&self) -> Vec<String> {
        claude_words(&self.last_body())
    }

    /// The same of Gemini's.
    pub fn to_gemini(&self) -> Vec<String> {
        let last = self.tt.model_requests().pop();
        gemini_words(&last.expect("a request").body)
    }
}

pub fn name(picture: &Value) -> String {
    let end = match picture["type"].as_str() {
        Some("image/png") => "png",
        Some("image/jpeg") => "jpg",
        other => panic!("{other:?} is no type"),
    };
    format!("{}.{end}", id(picture))
}

pub fn claude_words(body: &Value) -> Vec<String> {
    let user = cl::blocks(body).filter(|(holder, _)| *holder == "user");
    user.filter_map(|(_, block)| match block["type"].as_str()? {
        "text" => block["text"].as_str().map(str::to_owned),
        "image" => Some(sha(&decoded(&block["source"]["data"]))),
        _ => None,
    })
    .collect()
}

pub fn gemini_words(body: &Value) -> Vec<String> {
    let contents = body["contents"].as_array().expect("contents");
    let user = contents.iter().filter(|content| content["role"] == "user");
    let parts = user.flat_map(|content| content["parts"].as_array().expect("parts"));
    parts
        .filter_map(|part| {
            let data = &part["inlineData"]["data"];
            if data.is_string() {
                return Some(sha(&decoded(data)));
            }
            part["text"].as_str().map(str::to_owned)
        })
        .collect()
}

/// What a request holds of a message whose pictures all go out.
pub fn whole(pictures: &[Value], text: &str) -> Vec<String> {
    let numbers: Vec<String> = numbers(pictures).iter().map(u64::to_string).collect();
    let line = match numbers.split_last() {
        None => None,
        Some((last, [])) => Some(format!("[picture {last}, added by the user]")),
        Some((last, rest)) => Some(format!(
            "[pictures {} and {last}, added by the user]",
            rest.join(", ")
        )),
    };
    let hash = |picture: &Value| picture["sha256"].as_str().expect("sha256").to_owned();
    let pictures = pictures.iter().map(hash);
    line.into_iter()
        .chain(pictures)
        .chain([text.to_owned()])
        .collect()
}

/// A turn of Gemini's that reads a file, and the gate it waits at.
pub fn held_read(call: &str) -> (Reply, Arc<Semaphore>) {
    let gate = gate();
    let file = json!({ "path": "README.md" });
    let reply = turn(&[call_signed("read_file", &file, "GMSIG-1", call)], "STOP");
    (reply.with_step(0, Step::Gate(Arc::clone(&gate))), gate)
}
