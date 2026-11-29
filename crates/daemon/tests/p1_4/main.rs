//! P1.4 daemon integration tests (the agent loop end to end), written by
//! the test agent from p1.4-agent-loop-tests.md. Each test names its case
//! ids (T-P1.4-NN). Every daemon runs in this process through the test-only
//! constructor with its own absolute temp `SVAPNA_HOME`, an in-memory key
//! store and a test-owned transport; nothing spawns the real daemon,
//! touches the Credential Manager or reaches the network.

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
