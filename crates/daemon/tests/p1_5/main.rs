//! P1.5 daemon integration tests (T-P1.5-NN): in-process daemons, or the stand-in binary for crash cases (W18); no real home or network.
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
mod h;

mod cached;
mod crash;
mod meta;
mod repair;
mod resume;
mod rewrite;
mod shutdown;
mod stop;
mod subscribe;
