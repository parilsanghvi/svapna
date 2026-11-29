//! `svapna-record-fixture` (P1.3 F2, F5): makes one live Gemini call and
//! saves it as a fixture (V22). Dev-only: a bin of svapna-provider built only
//! with the `devtools` feature, never bundled.
//!
//! ```text
//! svapna-record-fixture <request.json> <fixture.json> [--model <name>] [--count-tokens] [--invalid-key]
//! ```
//!
//! - `request.json` is the raw Gemini request body to send.
//! - `fixture.json` is where the fixture goes; an existing file is never
//!   overwritten.
//! - `--model` picks the model (default `gemini-4-hydrogen`); it must pass
//!   the provider's name check (G1).
//! - `--count-tokens` calls `countTokens` instead of `streamGenerateContent`.
//! - `--invalid-key` sends a fixed invalid key instead of the stored one,
//!   to record the invalid-key 400.
//!
//! The key is read from the home-scoped keychain entry, as the daemon reads
//! it (K1), and goes only in the `x-goog-api-key` header through the
//! provider's own transport. Before saving, the scrubber replaces every
//! account identifier with its placeholder (V23), and the recorder refuses
//! to save a file that still holds the key in any form.

use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use svapna_ipc::home::{current_home, home_hash_for};
use svapna_protocol::Secret;
use svapna_provider::fixture::{
    Fixture, FixtureRequest, FixtureResponse, allowed_headers, utf8_chunks,
};
use svapna_provider::gemini::model::{DEFAULT_WAKE_MODEL, is_valid_model_name};
use svapna_provider::gemini::request::{count_tokens_path, stream_path};
use svapna_provider::gemini::{FIRST_BYTE_TIMEOUT, IDLE_TIMEOUT};
use svapna_provider::keychain::{KeyEntry, KeyStore as _, WindowsKeyStore};
use svapna_provider::scrub::{contains_key, scrub, scrub_chunks};
use svapna_provider::transport::{HttpRequest, ReqwestTransport, Transport as _};

/// The key sent with `--invalid-key`. Not a real key, not key-shaped.
const INVALID_KEY: &str = "svapna-invalid-key-for-recording";

/// Exit code for a failure.
const EXIT_FAILED: u8 = 1;
/// Exit code for a bad command line.
const EXIT_USAGE: u8 = 2;

const USAGE: &str = "usage: svapna-record-fixture <request.json> <fixture.json> [--model <name>] [--count-tokens] [--invalid-key]";

struct Args {
    request: PathBuf,
    out: PathBuf,
    model: String,
    count_tokens: bool,
    invalid_key: bool,
}

fn parse_args() -> Option<Args> {
    let mut positional = Vec::new();
    let mut model = DEFAULT_WAKE_MODEL.to_owned();
    let mut count_tokens = false;
    let mut invalid_key = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--model") => model = args.next()?.into_string().ok()?,
            Some("--count-tokens") => count_tokens = true,
            Some("--invalid-key") => invalid_key = true,
            Some(flag) if flag.starts_with("--") => return None,
            _ => positional.push(PathBuf::from(arg)),
        }
    }
    let [request, out]: [PathBuf; 2] = positional.try_into().ok()?;
    Some(Args {
        request,
        out,
        model,
        count_tokens,
        invalid_key,
    })
}

fn fail(code: u8, reason: &str) -> ExitCode {
    println!("failed: {reason}");
    ExitCode::from(code)
}

fn main() -> ExitCode {
    let Some(args) = parse_args() else {
        println!("{USAGE}");
        return ExitCode::from(EXIT_USAGE);
    };
    if !is_valid_model_name(&args.model) {
        return fail(EXIT_USAGE, "invalid model name");
    }
    if args.out.exists() {
        return fail(EXIT_FAILED, "the fixture file already exists");
    }
    let Ok(body) = std::fs::read(&args.request) else {
        return fail(EXIT_FAILED, "the request file could not be read");
    };
    if serde_json::from_slice::<serde_json::Value>(&body).is_err() {
        return fail(EXIT_FAILED, "the request file is not JSON");
    }
    let key = if args.invalid_key {
        Secret::new(INVALID_KEY.to_owned())
    } else {
        match read_key() {
            Ok(key) => key,
            Err(reason) => return fail(EXIT_FAILED, reason),
        }
    };
    let path = if args.count_tokens {
        count_tokens_path(&args.model)
    } else {
        stream_path(&args.model)
    };
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return fail(EXIT_FAILED, "the async runtime could not start");
    };
    let request = HttpRequest {
        method: "POST".to_owned(),
        path: path.clone(),
        api_key: key.clone(),
        body,
    };
    let recorded = match runtime.block_on(record(request)) {
        Ok(recorded) => recorded,
        Err(reason) => return fail(EXIT_FAILED, reason),
    };
    let Ok(chunks) = utf8_chunks(&recorded.chunks) else {
        return fail(EXIT_FAILED, "the response is not UTF-8; not saved");
    };
    let k = key.expose();
    let fixture = Fixture {
        request: FixtureRequest {
            method: "POST".to_owned(),
            path: scrub(&path, k),
        },
        response: FixtureResponse {
            status: recorded.status,
            headers: allowed_headers(&recorded.headers)
                .into_iter()
                .map(|(name, value)| (name, scrub(&value, k)))
                .collect(),
            chunks: scrub_chunks(&chunks, k),
        },
    };
    let Ok(text) = fixture.to_json() else {
        return fail(EXIT_FAILED, "the fixture could not be encoded");
    };
    // F2: never save a file that still holds the key.
    if contains_key(&text, k) {
        return fail(EXIT_FAILED, "the fixture still holds the key; not saved");
    }
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&args.out)
        .and_then(|mut file| file.write_all(text.as_bytes()));
    if written.is_err() {
        return fail(EXIT_FAILED, "the fixture file could not be written");
    }
    println!(
        "saved: HTTP {}, {} chunks",
        fixture.response.status,
        fixture.response.chunks.len()
    );
    ExitCode::SUCCESS
}

fn read_key() -> Result<Secret, &'static str> {
    let hash = current_home()
        .and_then(|home| home_hash_for(&home))
        .map_err(|_| "svapna home could not be resolved")?;
    let store = WindowsKeyStore::new().map_err(|_| "the credential store could not be opened")?;
    match store.get(&KeyEntry::gemini(&hash)) {
        Ok(Some(key)) if !key.expose().is_empty() => Ok(key),
        Ok(_) => Err("no key is stored; run svapna-set-key first"),
        Err(_) => Err("the key could not be read"),
    }
}

struct Recorded {
    status: u16,
    headers: Vec<(String, String)>,
    chunks: Vec<Vec<u8>>,
}

/// Sends the request and keeps every body chunk as it arrived.
async fn record(request: HttpRequest) -> Result<Recorded, &'static str> {
    let transport = ReqwestTransport::new();
    let response = tokio::time::timeout(FIRST_BYTE_TIMEOUT, transport.send(request))
        .await
        .map_err(|_| "no response within the first-byte timeout")?
        .map_err(|_| "the request failed")?;
    let mut recorded = Recorded {
        status: response.status,
        headers: response.headers,
        chunks: Vec::new(),
    };
    let mut body = response.body;
    let mut limit: Duration = FIRST_BYTE_TIMEOUT;
    loop {
        match tokio::time::timeout(limit, body.next_chunk()).await {
            Ok(Ok(Some(chunk))) => {
                if !chunk.is_empty() {
                    recorded.chunks.push(chunk);
                    limit = IDLE_TIMEOUT;
                }
            }
            Ok(Ok(None)) => return Ok(recorded),
            Ok(Err(_)) => return Err("the body failed part way; not saved"),
            Err(_) => return Err("the body timed out; not saved"),
        }
    }
}
