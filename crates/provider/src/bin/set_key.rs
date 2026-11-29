//! `svapna-set-key` (P1.3 K5, D1): stores the Gemini key before the app
//! exists. Dev-only: a bin of svapna-provider built only with the `devtools`
//! feature, never bundled.
//!
//! It refuses any command-line argument, prompts once on the console and
//! reads the key from the console with no echo (never from the environment
//! or redirected stdin). It honours `SVAPNA_HOME` only to choose which
//! home-scoped entry it writes, as the daemon does (K1); checks the key as
//! `provider.setKey` does (V17); writes it through the same keyring code as
//! the daemon, reads it back, and prints only `stored` or the failure.

use std::process::ExitCode;

use svapna_ipc::home::{current_home, home_hash_for};
use svapna_provider::keychain::{KeyEntry, KeyStore as _, WindowsKeyStore, validate_key};

/// Exit code for a failure.
const EXIT_FAILED: u8 = 1;
/// Exit code for a refused command line.
const EXIT_USAGE: u8 = 2;

fn fail(code: u8, reason: &str) -> ExitCode {
    println!("failed: {reason}");
    ExitCode::from(code)
}

fn main() -> ExitCode {
    if std::env::args_os().len() > 1 {
        return fail(EXIT_USAGE, "svapna-set-key takes no arguments");
    }
    let entry = match current_home().and_then(|home| home_hash_for(&home)) {
        Ok(hash) => KeyEntry::gemini(&hash),
        Err(_) => return fail(EXIT_FAILED, "svapna home could not be resolved"),
    };
    let Ok(raw) = svapna_winsys::console::read_secret("Gemini API key: ") else {
        return fail(EXIT_FAILED, "the key could not be read from the console");
    };
    let key = match validate_key(&raw) {
        Ok(key) => key,
        Err(rejection) => return fail(EXIT_FAILED, &rejection.to_string()),
    };
    drop(raw);
    let store = match WindowsKeyStore::new() {
        Ok(store) => store,
        Err(e) => return fail(EXIT_FAILED, &e.to_string()),
    };
    if let Err(e) = store.set(&entry, &key) {
        return fail(EXIT_FAILED, &e.to_string());
    }
    match store.get(&entry) {
        Ok(Some(back)) if back == key => {
            println!("stored");
            ExitCode::SUCCESS
        }
        Ok(_) => fail(EXIT_FAILED, "the key did not read back"),
        Err(e) => fail(EXIT_FAILED, &e.to_string()),
    }
}
