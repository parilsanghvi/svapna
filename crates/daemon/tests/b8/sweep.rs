//! PICSWEEP: what no case may leave behind (b8-pictures-tests.md, Conventions).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use crate::b::{B, claude_words, encoded, gemini_words, id, name, sha};
use crate::support::all_files;

/// Every diagnostics line of this process.
static LINES: Mutex<String> = Mutex::new(String::new());

struct Diagnostics;

struct Line(String);

impl tracing::field::Visit for Line {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        let _ = write!(self.0, " {}={value:?}", field.name());
    }
}

impl tracing::Subscriber for Diagnostics {
    fn enabled(&self, meta: &tracing::Metadata<'_>) -> bool {
        meta.target().starts_with("svapna")
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        let mut line = Line(String::new());
        event.record(&mut line);
        let mut lines = LINES.lock().unwrap_or_else(PoisonError::into_inner);
        lines.push_str(&line.0);
        lines.push('\n');
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// Keeps the lines from now on.
pub fn listen() {
    static SET: OnceLock<()> = OnceLock::new();
    SET.get_or_init(|| {
        tracing::subscriber::set_global_default(Diagnostics).expect("the only subscriber");
    });
}

pub fn lines() -> String {
    let lines = LINES.lock().unwrap_or_else(PoisonError::into_inner);
    lines.clone()
}

/// Finds any run of `whole` bytes that two texts share, by pieces of `piece` bytes.
struct Pieces {
    found: HashMap<Vec<u8>, Vec<(usize, usize)>>,
    sources: Vec<Vec<u8>>,
    piece: usize,
    whole: usize,
}

impl Pieces {
    fn new(sources: Vec<Vec<u8>>, piece: usize, whole: usize) -> Self {
        let mut found: HashMap<Vec<u8>, Vec<(usize, usize)>> = HashMap::new();
        for (of, source) in sources.iter().enumerate() {
            for at in (0..source.len()).step_by(whole + 1 - piece) {
                if let Some(part) = source.get(at..at + piece) {
                    found.entry(part.to_vec()).or_default().push((of, at));
                }
            }
        }
        Self {
            found,
            sources,
            piece,
            whole,
        }
    }

    /// Whether the run around this place is long enough and no mere filling.
    fn is_shared(&self, text: &[u8], at: usize, (of, from): (usize, usize)) -> bool {
        let source = &self.sources[of];
        let back = (1..=at.min(from)).take_while(|n| text[at - n] == source[from - n]);
        let start = back.count();
        let both = text[at..].iter().zip(&source[from..]);
        let end = both.take_while(|(a, b)| a == b).count();
        let run = &text[at - start..at + end];
        run.len() >= self.whole && run.iter().collect::<HashSet<_>>().len() > 4
    }

    fn are_in(&self, text: &[u8]) -> bool {
        text.windows(self.piece).enumerate().any(|(at, part)| {
            let places = self.found.get(part).into_iter().flatten();
            places
                .into_iter()
                .any(|place| self.is_shared(text, at, *place))
        })
    }
}

fn holds(text: &[u8], word: &str) -> bool {
    let word = word.as_bytes();
    let wide: Vec<u8> = word.iter().flat_map(|byte| [*byte, 0]).collect();
    let has = |part: &[u8]| text.windows(part.len()).any(|window| window == part);
    has(word) || has(&wide)
}

fn is_picture(path: &Path) -> bool {
    let parent = path.parent().and_then(Path::file_name);
    parent.is_some_and(|name| name == "pictures")
}

/// The pictures the user deleted.
fn deleted(records: &[Value]) -> HashSet<String> {
    let gone = records.iter().filter(|r| r["type"] == "pictureDeleted");
    gone.map(|record| record["id"].as_str().expect("an id").to_owned())
        .collect()
}

/// The hashes of the pictures the user deleted, which earlier requests may hold.
fn once_sent(records: &[Value]) -> Vec<String> {
    let gone = deleted(records);
    let of = |record: &Value| record["pictures"].as_array().cloned().unwrap_or_default();
    let all = records.iter().flat_map(of);
    all.filter(|picture| gone.contains(&id(picture)))
        .map(|picture| picture["sha256"].as_str().expect("its hash").to_owned())
        .collect()
}

impl B {
    /// Every picture a record or the queue names is there with its hash, but for `lost`, and nothing else is.
    pub fn is_whole(&self, chat: &str, lost: &[String]) {
        let records = self.messages(chat);
        let mut gone = deleted(&records);
        gone.extend(lost.iter().cloned());
        let of = |from: &Value| from["pictures"].as_array().cloned().unwrap_or_default();
        let mut named: Vec<Value> = records
            .iter()
            .filter(|record| record["type"] == "userMessage")
            .flat_map(of)
            .collect();
        let queue = self.queue_file(chat).unwrap_or_default();
        for list in ["pending", "returned"] {
            let entries = queue[list].as_array().into_iter().flatten();
            named.extend(entries.flat_map(of));
        }
        named.retain(|picture| !gone.contains(&id(picture)));
        for picture in &named {
            let file = self.file(chat, picture);
            let bytes = std::fs::read(&file);
            let bytes = bytes.unwrap_or_else(|error| panic!("{}: {error}", file.display()));
            assert_eq!(picture["sha256"], sha(&bytes), "{}", file.display());
            assert_eq!(picture["bytes"], bytes.len());
        }
        let mut numbers: Vec<&Value> = named.iter().map(|picture| &picture["number"]).collect();
        numbers.sort_by_key(|number| number.as_u64());
        numbers.dedup();
        assert_eq!(numbers.len(), named.len(), "two pictures share a number");
        let allowed: HashSet<String> = named.iter().map(name).collect();
        for file in self.files(chat) {
            let is_lost = lost.iter().any(|id| file.starts_with(id));
            assert!(allowed.contains(&file) || is_lost, "{file} is left over");
        }
    }

    /// PICSWEEP over the home, both providers' requests, the events of these chats and the diagnostics; `lost` are pictures a case damaged.
    pub async fn sweep(&mut self, chats: &[&str], words: &[&str], lost: &[String]) {
        for chat in chats {
            self.is_whole(chat, lost);
        }
        let files = all_files(self.still_home());
        let pictures = files.iter().filter(|(path, _)| is_picture(path));
        let pictures: Vec<Vec<u8>> = pictures.map(|(_, bytes)| bytes.clone()).collect();
        let mut hashes: HashSet<String> = pictures.iter().map(|bytes| sha(bytes)).collect();
        for chat in chats {
            hashes.extend(once_sent(&self.messages(chat)));
        }
        let text = pictures.iter().map(|bytes| encoded(bytes).into_bytes());
        let in_text = Pieces::new(text.collect(), 16, 48);
        let in_bytes = Pieces::new(pictures, 8, 32);
        for (path, bytes) in &files {
            for word in words {
                assert!(!holds(bytes, word), "{word} is in {}", path.display());
            }
            if !is_picture(path) {
                let is_bare = in_text.are_in(bytes) || in_bytes.are_in(bytes);
                assert!(!is_bare, "a picture's bytes are in {}", path.display());
            }
        }
        let said = self.events(chats).await;
        for (what, text) in [("an event", said), ("a log line", lines())] {
            assert!(!in_text.are_in(text.as_bytes()), "a picture is in {what}");
            for word in words {
                assert!(!text.contains(word), "{word} is in {what}");
            }
        }
        let gemini = self.tt.model_requests();
        let claude = self.bodies();
        let sent = gemini.iter().map(|r| gemini_words(&r.body));
        let sent = sent.chain(claude.iter().map(claude_words));
        let is_hash = |word: &String| word.len() == 64 && !word.contains(' ');
        for hash in sent.flatten().filter(is_hash) {
            let is_gone = !lost.is_empty();
            assert!(
                hashes.contains(&hash) || is_gone,
                "no stored file is {hash}"
            );
        }
        for body in gemini.iter().map(|r| &r.body) {
            assert_eq!(crate::gemini::refusal(body), None, "Gemini refuses it");
            assert!(body.to_string().len() <= 20_000_000);
        }
        for body in gemini
            .iter()
            .map(|r| r.body.to_string())
            .chain(claude.iter().map(Value::to_string))
        {
            for word in words {
                assert!(!body.contains(word), "{word} is in a request");
            }
        }
        self.done();
    }

    /// Everything a window that opens these chats is sent, and their answers.
    async fn events(&self, chats: &[&str]) -> String {
        let mut c = self.client().await;
        let mut said = String::new();
        for chat in chats {
            let opened = json!({ "chatId": chat, "afterSeq": 0 });
            said.push_str(&c.call("chat.subscribe", opened).await.to_string());
            let got = c.call("chat.get", json!({ "chatId": chat })).await;
            said.push_str(&got.to_string());
        }
        said.push_str(&c.call("chat.list", json!({})).await.to_string());
        while let Some(note) = c.next_note(Duration::from_millis(200)).await {
            said.push_str(&note.to_string());
        }
        said
    }
}
