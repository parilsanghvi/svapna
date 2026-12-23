//! P1.4 agent tests (T-P1.4-NN); fixtures live in the lab folder (`lab.rs`), never the real home, keychain or network.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    reason = "test fixtures build their text with plain formatting"
)]

mod fixture;
#[expect(
    dead_code,
    reason = "the golden-digest module is shared with the P2.2 tests"
)]
mod gold;
mod support;

mod contain;
mod context;
mod ignore_git;
mod labs;
mod layer1;
mod list;
mod perf_fsinfo;
mod perf_search;
mod read;
mod search;
mod secrets;
