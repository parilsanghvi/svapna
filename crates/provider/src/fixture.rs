//! The recorded-response fixture format (F1, V22).
//!
//! A fixture is one JSON file: the request's method and path (no headers,
//! no body), the response status, an allow-list of response headers (never
//! authentication ones), and the body as an ordered list of chunks, split
//! as they arrived, each stored as UTF-8 text. Nothing is base64-encoded, so
//! the F3 check can read every byte.
//!
//! ```json
//! {
//!   "request": { "method": "POST", "path": "/v1beta/models/m:streamGenerateContent?alt=sse" },
//!   "response": {
//!     "status": 200,
//!     "headers": [["content-type", "text/event-stream"]],
//!     "chunks": ["data: {...}\r\n\r\n", "data: {...}\r\n\r\n"]
//!   }
//! }
//! ```

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Response headers a fixture may keep (V22). Everything else is dropped
/// when recording.
pub const ALLOWED_HEADERS: [&str; 2] = ["content-type", "retry-after"];

/// One recorded exchange.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fixture {
    /// What was sent.
    pub request: FixtureRequest,
    /// What came back.
    pub response: FixtureResponse,
}

/// The request side of a fixture: method and path only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixtureRequest {
    /// The HTTP method.
    pub method: String,
    /// The path and query.
    pub path: String,
}

/// The response side of a fixture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixtureResponse {
    /// The HTTP status code.
    pub status: u16,
    /// Allow-listed headers as `[name, value]` pairs, names lower-case.
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    /// The body, in the chunks it arrived in.
    #[serde(default)]
    pub chunks: Vec<String>,
}

impl Fixture {
    /// Parses a fixture from its JSON text.
    ///
    /// # Errors
    ///
    /// Fails if the text is not a fixture.
    pub fn from_json(text: &str) -> serde_json::Result<Self> {
        serde_json::from_str(text)
    }

    /// Reads a fixture file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or is not a fixture.
    pub fn load(path: &Path) -> io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Self::from_json(&text).map_err(io::Error::other)
    }

    /// The fixture as pretty JSON with a final newline, as the recorder
    /// writes it.
    ///
    /// # Errors
    ///
    /// Fails only if serialisation fails.
    pub fn to_json(&self) -> serde_json::Result<String> {
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        Ok(text)
    }

    /// The whole body, chunks joined.
    #[must_use]
    pub fn body(&self) -> String {
        self.response.chunks.concat()
    }
}

/// Keeps only the allow-listed headers (V22), names lower-cased.
#[must_use]
pub fn allowed_headers(headers: &[(String, String)]) -> Vec<(String, String)> {
    headers
        .iter()
        .filter(|(name, _)| ALLOWED_HEADERS.iter().any(|a| name.eq_ignore_ascii_case(a)))
        .map(|(name, value)| (name.to_ascii_lowercase(), value.clone()))
        .collect()
}

/// Turns raw network chunks into UTF-8 text chunks (V22). A multi-byte
/// character split across two network chunks is moved whole into the later
/// chunk, so every stored chunk is valid UTF-8; chunk boundaries move by at
/// most three bytes. Empty chunks are dropped.
///
/// # Errors
///
/// Fails if the bytes are not valid UTF-8 as a whole.
pub fn utf8_chunks(raw: &[Vec<u8>]) -> Result<Vec<String>, std::str::Utf8Error> {
    let mut out = Vec::new();
    let mut carry: Vec<u8> = Vec::new();
    for chunk in raw {
        carry.extend_from_slice(chunk);
        let valid = match std::str::from_utf8(&carry) {
            Ok(_) => carry.len(),
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(e) => return Err(e),
        };
        if valid > 0 {
            let rest = carry.split_off(valid);
            let text = String::from_utf8(std::mem::replace(&mut carry, rest))
                .map_err(|e| e.utf8_error())?;
            out.push(text);
        }
    }
    if !carry.is_empty() {
        // An incomplete character at the very end.
        std::str::from_utf8(&carry)?;
    }
    Ok(out)
}
