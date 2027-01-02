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
mod tongue;
mod wire;

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use svapna_daemon_lib::provider::gemini::ENDPOINT;
use svapna_daemon_lib::provider::{
    KeyEntry, KeyStore, KeyStoreError, ProviderId, ReqwestTransport, Transport, provider_of,
};
use svapna_protocol::Secret;

/// Where a paid key is given, as for the judge's own measurement.
const KEY: &str = "SVAPNA_EVAL_PAID_KEY";
/// A replay asks nobody, but the daemon wants a key before it asks; what a key says is hidden in every text, so this is said nowhere else.
const NO_KEY: &str = "a-replay-needs-no-key-7f3a9c";
/// The models a dream uses unless the user chose others.
const MODEL: &str = "gemini-helium";
/// Claude's, whose run decides whether dreams are offered there.
const CLAUDE_MODEL: &str = "claude-sonnet-5-6";

/// The one key of a run; it is stored nowhere.
struct OneKey(Option<Secret>);

impl KeyStore for OneKey {
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        // The key is Google's; Claude is reached by the sign-in alone.
        let is_claudes = entry.user.starts_with("claude-");
        Ok(if is_claudes {
            Some(Secret::new(NO_KEY.to_owned()))
        } else {
            self.0.clone()
        })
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
    match model {
        "gemini-helium" | "gemini-4-hydrogen" => Some((1.5, 7.5)),
        "claude-sonnet-5-6" => Some((2.0, 10.0)),
        "claude-opus-5-6" => Some((4.0, 20.0)),
        _ => None,
    }
}

/// The way to Claude on our own test sign-in, once it is checked for free (Claude C6 R8).
#[cfg(feature = "test-seam")]
async fn claude() -> Result<Arc<dyn Transport>, String> {
    use svapna_daemon_lib::provider::sign_in::{SignIn, SignInParts};
    use svapna_daemon_lib::provider::{Secrets, TokioClock};
    let parts = SignInParts::from_environment(Arc::new(TokioClock::new()))
        .ok_or("a live run on Claude needs the test sign-in: set SVAPNA_TEST_ANT to ant's path")?;
    let sign_in = SignIn::new(parts, Secrets::default());
    sign_in.ready().await.map_err(|why| why.to_string())?;
    Ok(sign_in.transport())
}

#[cfg(not(feature = "test-seam"))]
#[expect(
    clippy::unused_async,
    reason = "the other build asks before it answers"
)]
async fn claude() -> Result<Arc<dyn Transport>, String> {
    Err("this build has no test sign-in: build it with --features test-seam".to_owned())
}

#[tokio::main]
async fn main() -> ExitCode {
    let not_run = |why: String| {
        let end = report::End::NotRun(why);
        println!("{end}");
        ExitCode::from(end.code())
    };
    let (model, args) = match args::model(std::env::args().skip(1).collect()) {
        Ok(read) => read,
        Err(why) => return not_run(why),
    };
    let model = model.unwrap_or_else(|| MODEL.to_owned());
    let on_claude = provider_of(&model) == ProviderId::Claude;
    let is_live = matches!(
        args::read(&args),
        Ok(args::Wish::Live { .. } | args::Wish::Proof { .. })
    );
    let claude = if on_claude && is_live {
        match claude().await {
            Ok(way) => Some(way),
            Err(why) => return not_run(why),
        }
    } else {
        None
    };
    let key = std::env::var(KEY).ok();
    let held = key.clone().unwrap_or_else(|| NO_KEY.to_owned());
    let crate_folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let now = svapna_store::rfc3339_utc(std::time::SystemTime::now());
    let lab = std::env::temp_dir().join(format!("svapna-lab-d11-{}", now.replace(':', "-")));
    let world = run::World {
        golden: crate_folder.join("golden"),
        // Only the start model's run decides what is offered, so another one never takes its place.
        of: match model.as_str() {
            MODEL => String::new(),
            CLAUDE_MODEL => "-claude".to_owned(),
            other => format!("-{other}"),
        },
        lab: lab.clone(),
        models: (model.clone(), model),
        inner: Arc::new(wire::Both {
            gemini: Arc::new(wire::NoFlex(ReqwestTransport::new(ENDPOINT))),
            claude,
        }),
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
