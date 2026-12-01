//! P1.4 agent tests (T-P1.4-NN); fixtures live under `%TEMP%`, never the real home, keychain or network.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    reason = "test fixtures build their text with plain formatting"
)]

mod fixture;
mod support;

mod contain;
mod context;
mod layer1;
mod list;
mod read;
mod search;
mod secrets;
