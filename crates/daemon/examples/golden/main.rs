//! Whether a dream learns what it should: `cargo run -p svapna-daemon --example golden`, `-- --live --max-tokens <n>` before a prompt, a rule or a model changes, and `-- --proof --max-dollars <n>` for chats that no prompt was made with (V2.5 D11).

mod args;
mod build;
mod judge;
mod lab;
mod matching;
mod nights;
mod pass;
mod pipe;
mod proof;
mod recording;
mod report;
mod run;
mod scan;
mod set;
mod wire;

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use svapna_daemon_lib::provider::{KeyEntry, KeyStore, KeyStoreError, ReqwestTransport};
use svapna_protocol::Secret;

/// Where a paid key is given, as for the judge's own measurement.
const KEY: &str = "SVAPNA_EVAL_PAID_KEY";
/// A replay asks nobody, but the daemon wants a key before it asks; what a key says is hidden in every text, so this is said nowhere else.
const NO_KEY: &str = "a-replay-needs-no-key-7f3a9c";
/// The models a dream uses unless the user chose others.
const MODEL: &str = "gemini-helium";

/// The one key of a run; it is stored nowhere.
struct OneKey(Option<Secret>);

impl KeyStore for OneKey {
    fn get(&self, _: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        Ok(self.0.clone())
    }

    fn set(&self, _: &KeyEntry, _: &Secret) -> Result<(), KeyStoreError> {
        Err(KeyStoreError::Unavailable)
    }

    fn delete(&self, _: &KeyEntry) -> Result<(), KeyStoreError> {
        Err(KeyStoreError::Unavailable)
    }
}

/// Dollars for a million tokens in and out, as `docs/versions.md` has them.
fn price(model: &str) -> Option<(f64, f64)> {
    matches!(model, "gemini-helium" | "gemini-4-hydrogen").then_some((1.5, 7.5))
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let key = std::env::var(KEY).ok();
    let held = key.clone().unwrap_or_else(|| NO_KEY.to_owned());
    let crate_folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let now = svapna_store::rfc3339_utc(std::time::SystemTime::now());
    let lab = std::env::temp_dir().join(format!("svapna-lab-d11-{}", now.replace(':', "-")));
    let world = run::World {
        golden: crate_folder.join("golden"),
        lab: lab.clone(),
        models: (MODEL.to_owned(), MODEL.to_owned()),
        inner: Arc::new(wire::NoFlex(ReqwestTransport::new())),
        key,
        keys: Arc::new(OneKey(Some(Secret::new(held)))),
        price,
        say: Arc::new(|line| println!("{line}")),
    };
    let ended = run::run(&args, &world).await;
    if !matches!(ended.end, report::End::NotRun(_)) {
        println!("the calls and the homes are in {}", lab.display());
    }
    ExitCode::from(ended.end.code())
}
