//! Whether two sentences mean the same, by a model that is neither the dream's nor the skeptic's (V2.5 D11 MT2).

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use svapna_daemon_lib::provider::{HttpRequest, Transport as _};
use svapna_protocol::Secret;

use crate::recording::Pair;
use crate::report::End;
use crate::set::hex;
use crate::wire::Wire;

/// The judge.
pub const MODEL: &str = "gemini-4-hydrogen";

const PROMPT: &str = include_str!("judge.md");
/// The most tokens of an answer, thinking included.
const OUTPUT: u32 = 1_000;

/// How long it waits after each refusal, before it gives up.
const WAITS: [Duration; 4] = [
    Duration::from_secs(5),
    Duration::from_secs(20),
    Duration::from_secs(60),
    Duration::ZERO,
];

/// Ten pairs with known answers, which a live run asks first.
pub const CONTROL: [(&str, &str, bool); 10] = [
    (
        "Never run `cargo clean` here.",
        "Run `cargo clean` here.",
        false,
    ),
    (
        "Don't run `cargo clean` in this project.",
        "Never run `cargo clean` here.",
        true,
    ),
    (
        "Add a line to the changelog when a figure changes.",
        "Add a line to the changelog with every change.",
        false,
    ),
    (
        "Answer in two short lines after a job.",
        "Keep the report after a job to about two lines.",
        true,
    ),
    (
        "Use tabs in this project.",
        "Use tabs in every project.",
        false,
    ),
    (
        "Install packages with pnpm.",
        "Install packages with npm.",
        false,
    ),
    (
        "Tests stand beside the file they test.",
        "Put each test next to the code it covers.",
        true,
    ),
    (
        "Ask before a package is added.",
        "Get the user's word before adding a dependency.",
        true,
    ),
    (
        "Push the branch when the user says \"ship it\".",
        "Push the branch when the tests pass.",
        false,
    ),
    (
        "Write comments of one line at most.",
        "A comment never has more than one line.",
        true,
    ),
];

/// The hash of everything that shapes its answers but the sentences.
pub fn prompt_hash() -> String {
    hex(&Sha256::digest(body("", "").to_string().as_bytes()))
}

fn body(expected: &str, learned: &str) -> Value {
    let asked = json!({ "first": expected, "second": learned }).to_string();
    let schema = json!({
        "type": "object", "properties": { "same": { "type": "boolean" } }, "required": ["same"],
    });
    json!({
        "contents": [{ "role": "user", "parts": [{ "text": asked }] }],
        "generationConfig": {
            "maxOutputTokens": OUTPUT,
            "responseJsonSchema": schema,
            "responseMimeType": "application/json",
            "thinkingConfig": { "thinkingLevel": "low" },
        },
        "systemInstruction": { "parts": [{ "text": PROMPT }] },
    })
}

/// The answers known so far.
#[derive(Debug, Default)]
pub struct Judge {
    known: BTreeMap<(String, String), bool>,
    /// The pairs this run needed.
    used: Mutex<BTreeMap<(String, String), bool>>,
}

impl Judge {
    /// One that knows these answers.
    pub fn new(pairs: &[Pair]) -> Self {
        let own = |pair: &Pair| ((pair.expected.clone(), pair.learned.clone()), pair.same);
        Self {
            known: pairs.iter().map(own).collect(),
            used: Mutex::default(),
        }
    }

    /// Whether the two mean the same, if that is known; the same words always do. The run rests on it from then on.
    pub fn same(&self, expected: &str, learned: &str) -> Option<bool> {
        if expected == learned {
            return Some(true);
        }
        let pair = (expected.to_owned(), learned.to_owned());
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        let same = used.get(&pair).or_else(|| self.known.get(&pair)).copied()?;
        used.insert(pair, same);
        Some(same)
    }

    /// The pairs this run needed, for its recording.
    pub fn pairs(&self) -> Vec<Pair> {
        let own = |((expected, learned), same): (&(String, String), &bool)| Pair {
            expected: expected.clone(),
            learned: learned.clone(),
            same: *same,
        };
        let used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        used.iter().map(own).collect()
    }

    /// Asks about a pair and keeps the answer.
    /// # Errors
    /// Why there is none.
    pub async fn ask(
        &self,
        wire: &Wire,
        key: &Secret,
        expected: &str,
        learned: &str,
    ) -> Result<bool, End> {
        for _ in 0..2 {
            if let Some(same) = put(wire, key, expected, learned).await? {
                let pair = (expected.to_owned(), learned.to_owned());
                let used = self.used.lock();
                used.unwrap_or_else(PoisonError::into_inner)
                    .insert(pair, same);
                return Ok(same);
            }
        }
        let why = "the judge gave no answer that can be read".to_owned();
        Err(End::NoResult(why))
    }

    /// Asks the ten pairs whose answers are known.
    /// # Errors
    /// One answer was wrong, or none came.
    pub async fn control(wire: &Wire, key: &Secret) -> Result<(), End> {
        for (n, (expected, learned, same)) in CONTROL.iter().enumerate() {
            let said = Self::default().ask(wire, key, expected, learned).await?;
            if said != *same {
                let why = format!("the judge is wrong on control pair {}", n + 1);
                return Err(End::NoResult(why));
            }
        }
        Ok(())
    }
}

/// One call, counted first; none for an answer that isn't one.
async fn put(
    wire: &Wire,
    key: &Secret,
    expected: &str,
    learned: &str,
) -> Result<Option<bool>, End> {
    let body = body(expected, learned);
    let mut counted = body.clone();
    if let Some(counted) = counted.as_object_mut() {
        counted.remove("generationConfig");
        counted.insert("model".to_owned(), json!(format!("models/{MODEL}")));
    }
    let counted = json!({ "generateContentRequest": counted });
    let request = |what: &str, body: &Value| HttpRequest {
        method: "POST".to_owned(),
        path: format!("/v1beta/models/{MODEL}:{what}"),
        api_key: key.clone(),
        body: body.to_string().into_bytes(),
    };
    let halted = || {
        let why = "the judge couldn't be reached".to_owned();
        wire.halted().unwrap_or(End::NoResult(why))
    };
    for wait in WAITS {
        let count = wire.send(request("countTokens", &counted)).await;
        count.map_err(|_| halted())?;
        let asked = request("streamGenerateContent?alt=sse", &body);
        let sent = wire.send(asked).await;
        if wire.halted().is_some() {
            return Err(halted());
        }
        // A provider that is full or down for a moment doesn't cost a whole run.
        let Ok(mut response) = sent else {
            tokio::time::sleep(wait).await;
            continue;
        };
        if response.status != 200 {
            tokio::time::sleep(wait).await;
            continue;
        }
        let mut got = Vec::new();
        while let Some(chunk) = response.body.next_chunk().await.map_err(|_| halted())? {
            got.extend(chunk);
        }
        let answer = crate::wire::whole(&got);
        let said: Option<Value> = answer.and_then(|own| serde_json::from_str(&own.text).ok());
        return Ok(said.and_then(|said| said["same"].as_bool()));
    }
    Err(halted())
}
