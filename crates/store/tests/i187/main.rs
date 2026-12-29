//! I187 store tests (T-I187-NN), written by the test agent from i187-checkout-git-hardening-tests.md: the checkout guard module, the store probe on the planted fixture, and the static checks; real git, labs in cargo's target, never the real profile or global git config.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::too_many_lines,
    reason = "test cases favour one case per function"
)]

#[path = "../../../agent/tests/p1_4/lab.rs"]
mod lab;

#[expect(
    dead_code,
    reason = "the fixture builder is shared with the agent's i187 target"
)]
mod fx;

mod guard;
mod probe;
#[path = "../p1_2/recorder_exe.rs"]
mod recorder_exe;
mod statics;
