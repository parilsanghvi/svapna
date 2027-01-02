//! P1.6 daemon integration tests (queueing, usage push, tool results, key presence, state changes, wider resume), written by the test agent from p1.6-app-tests.md; each test names its case ids (T-P1.6-NN).
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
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
#[expect(dead_code, reason = "each test module uses part of the harness")]
#[path = "../p1_4/support.rs"]
mod support;

#[expect(dead_code, reason = "each test module uses part of the harness")]
#[path = "../p1_5/h.rs"]
mod h;

mod h6;

mod info;
mod opened;
mod queue;
mod seeds;
mod sidebar;
mod try_again;
mod unstored;
