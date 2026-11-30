//! P1.4 daemon integration tests (T-P1.4-NN): in-process daemons only; no real daemon, Credential Manager or network.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::too_many_lines,
    reason = "test cases favour short local names, plain formatting and one case per function"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "each test module uses part of the harness")]
mod support;

mod basic;
mod caps;
mod contain;
mod context;
mod errors;
mod layer1;
mod meter;
mod methods;
mod misc;
mod sigs;
