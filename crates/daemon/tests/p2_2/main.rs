//! P2.2 daemon integration tests (T-P2.2-NN): chat clones made in the background, `chat.workspace`, `chat.delete` and the start-up recovery, in-process daemons only.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::similar_names,
    reason = "test cases favour short local names, plain formatting and one case per function"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(
    dead_code,
    reason = "the agent's P2.2 harness builds the fixture repos"
)]
#[path = "../../../agent/tests/p2_2/h.rs"]
mod h;
#[expect(dead_code, reason = "each test module uses part of the harness")]
#[path = "../p1_4/support.rs"]
mod support;

mod ws;
