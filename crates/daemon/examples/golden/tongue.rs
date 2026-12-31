//! How each provider's requests, counts and answers are written, so that a run and its recording are the same for both (Claude C8 G1).

use serde_json::{Value, json};

use crate::recording::{Answer, Used};

/// How Claude's addresses begin.
const CLAUDE: &str = "/v1/messages";
/// What stands between Claude's address and its model in a recorded path.
const MODEL: &str = "#";

/// Whose way a request is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tongue {
    /// Google's.
    Gemini,
    /// Anthropic's.
    Claude,
}

impl Tongue {
    /// The one of an address.
    pub fn of(path: &str) -> Self {
        if path.starts_with(CLAUDE) {
            Self::Claude
        } else {
            Self::Gemini
        }
    }

    /// The address as it is recorded, which names the model; Claude's stands in the body.
    pub fn place(self, path: &str, body: &[u8]) -> String {
        if self == Self::Gemini {
            return path.to_owned();
        }
        let body: Value = serde_json::from_slice(body).unwrap_or_default();
        let model = body["model"].as_str().unwrap_or_default();
        format!("{path}{MODEL}{model}")
    }

    /// What of a body is counted, the same for a request and for the count before it.
    pub fn counted(self, body: &Value, is_count: bool) -> Value {
        match self {
            Self::Gemini => {
                let own = if is_count {
                    &body["generateContentRequest"]
                } else {
                    body
                };
                json!([own["contents"], own["systemInstruction"]])
            }
            Self::Claude => {
                let mut own = body.clone();
                if let Some(own) = own.as_object_mut() {
                    own.remove("max_tokens");
                    own.remove("stream");
                }
                own
            }
        }
    }

    /// The most tokens a request's answer may take.
    pub fn output_limit(self, body: &Value) -> Option<u64> {
        match self {
            Self::Gemini => body["generationConfig"]["maxOutputTokens"].as_u64(),
            Self::Claude => body["max_tokens"].as_u64(),
        }
    }

    /// The parts of a body whose change is worth naming, with their words.
    pub fn named(self, body: &Value) -> [(&'static str, Value); 3] {
        let [thinking, limit, schema] = match self {
            Self::Gemini => {
                let own = &body["generationConfig"];
                ["thinkingConfig", "maxOutputTokens", "responseJsonSchema"]
                    .map(|name| own[name].clone())
            }
            Self::Claude => {
                let own = &body["output_config"];
                [
                    own["effort"].clone(),
                    body["max_tokens"].clone(),
                    own["format"].clone(),
                ]
            }
        };
        [
            ("the thinking level", thinking),
            ("the output limit", limit),
            ("the answer's schema", schema),
        ]
    }

    /// A count as the provider sends it.
    pub fn count(self, tokens: Option<u64>) -> String {
        let name = self.count_name();
        json!({ name: tokens }).to_string()
    }

    /// The count in what a provider sent.
    pub fn read_count(self, sent: &[u8]) -> Option<u64> {
        let count: Value = serde_json::from_slice(sent).ok()?;
        count[self.count_name()].as_u64()
    }

    const fn count_name(self) -> &'static str {
        match self {
            Self::Gemini => "totalTokens",
            Self::Claude => "input_tokens",
        }
    }

    /// An answer as the provider sends it, in one piece.
    pub fn stream(self, answer: &Answer) -> String {
        match self {
            Self::Gemini => gemini(answer),
            Self::Claude => claude(answer),
        }
    }

    /// The whole answer in what a provider streamed; none when it was cut.
    pub fn whole(self, streamed: &[u8]) -> Option<Answer> {
        let text = String::from_utf8_lossy(streamed);
        let chunks = text.lines().filter_map(|line| line.strip_prefix("data:"));
        let chunks = chunks.map(|chunk| serde_json::from_str(chunk.trim()).ok());
        let chunks: Vec<Value> = chunks.collect::<Option<_>>()?;
        match self {
            Self::Gemini => whole_gemini(&chunks),
            Self::Claude => whole_claude(&chunks),
        }
    }
}

/// Whether a request only counts.
pub fn is_count(path: &str) -> bool {
    path.contains(":countTokens") || path.contains("/count_tokens")
}

/// The model in a recorded address.
pub fn model_of(path: &str) -> &str {
    if let Some((_, model)) = path.split_once(MODEL) {
        return model;
    }
    let after = path.split_once("/models/").map_or(path, |(_, after)| after);
    after.split_once(':').map_or(after, |(model, _)| model)
}

fn gemini(answer: &Answer) -> String {
    let Answer { text, finish, used } = answer;
    let chunk = json!({
        "candidates": [{
            "content": { "parts": [{ "text": text }], "role": "model" },
            "finishReason": finish, "index": 0,
        }],
        "usageMetadata": {
            "promptTokenCount": used.input, "candidatesTokenCount": used.output,
            "totalTokenCount": used.all(),
        },
    });
    format!("data: {chunk}\r\n\r\n")
}

fn claude(answer: &Answer) -> String {
    let Answer { text, finish, used } = answer;
    let events = [
        json!({ "type": "message_start", "message": {
            "id": "msg_recorded", "type": "message", "role": "assistant", "content": [],
            "usage": { "input_tokens": used.input, "output_tokens": 0 },
        } }),
        json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "" } }),
        json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": text } }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "message_delta", "delta": { "stop_reason": finish }, "usage": { "output_tokens": used.output } }),
        json!({ "type": "message_stop" }),
    ];
    let one = |event: &Value| {
        let name = event["type"].as_str().unwrap_or_default();
        format!("event: {name}\ndata: {event}\n\n")
    };
    events.iter().map(one).collect()
}

fn whole_gemini(chunks: &[Value]) -> Option<Answer> {
    let (mut text, mut finish, mut used) = (String::new(), None, None);
    for chunk in chunks {
        let candidate = &chunk["candidates"][0];
        let parts = candidate["content"]["parts"].as_array();
        for part in parts.into_iter().flatten() {
            if part["thought"] != true {
                text.push_str(part["text"].as_str().unwrap_or_default());
            }
        }
        if let Some(word) = candidate["finishReason"].as_str() {
            finish = Some(word.to_owned());
        }
        let count = |name: &str| chunk["usageMetadata"][name].as_u64();
        if let (Some(input), Some(all)) = (count("promptTokenCount"), count("totalTokenCount")) {
            let output = all.saturating_sub(input);
            used = Some(Used { input, output });
        }
    }
    Some(Answer {
        text,
        finish: finish?,
        used: used?,
    })
}

fn whole_claude(chunks: &[Value]) -> Option<Answer> {
    let (mut text, mut finish, mut used) = (String::new(), None, Used::default());
    let mut is_over = false;
    for event in chunks {
        let input = |usage: &Value| {
            let count = |name: &str| usage[name].as_u64();
            let kept = count("cache_read_input_tokens").unwrap_or(0);
            let written = count("cache_creation_input_tokens").unwrap_or(0);
            count("input_tokens").map(|own| own + kept + written)
        };
        match event["type"].as_str().unwrap_or_default() {
            "message_start" => used.input = input(&event["message"]["usage"])?,
            "content_block_delta" => {
                let more = event["delta"]["text"].as_str();
                text.push_str(more.unwrap_or_default());
            }
            "message_delta" => {
                finish = event["delta"]["stop_reason"].as_str().map(str::to_owned);
                used.output = event["usage"]["output_tokens"].as_u64()?;
                used.input = input(&event["usage"]).unwrap_or(used.input);
            }
            "message_stop" => is_over = true,
            _ => {}
        }
    }
    let finish = finish.filter(|_| is_over)?;
    Some(Answer { text, finish, used })
}
