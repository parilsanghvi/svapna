//! I187 agent tests (T-I187-NN), written by the test agent from i187-checkout-git-hardening-tests.md: the agent runner's checkout calls on the planted fixture, through the public workspace flows and the spy git; real git, labs in cargo's target.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    clippy::too_many_lines,
    reason = "test cases favour plain formatting and one case per function"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../p1_4/fixture.rs"]
mod fixture;
#[expect(
    dead_code,
    reason = "the fixture builder is shared with the store's i187 target"
)]
#[path = "../../../store/tests/i187/fx.rs"]
mod fx;
#[expect(
    dead_code,
    reason = "the P2.2 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_2/h.rs"]
mod h;
mod k;

mod calls;
mod flows;
