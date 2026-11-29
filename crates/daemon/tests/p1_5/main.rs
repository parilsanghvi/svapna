//! P1.5 daemon integration tests (stop, replay and resume), written by the
//! test agent from p1.5-resume-tests.md. Each test names its case ids
//! (T-P1.5-NN). Every daemon runs in this process through the test-only
//! constructor with its own absolute temp `SVAPNA_HOME`, an in-memory key
//! store and a test-owned transport, except the crash cases, which run the
//! stand-in test binary as a real daemon process (W18) with the same parts;
//! nothing touches the Credential Manager, the real svapna home or the
//! network.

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
#[path = "../p1_4/support.rs"]
mod support;

#[expect(dead_code, reason = "each test module uses part of the harness")]
mod h;

mod cached;
mod crash;
mod meta;
mod repair;
mod resume;
mod shutdown;
mod stop;
mod subscribe;
