//! M1 PR1 tests (T-M1-NN), written by the test agent from m1-memory-repo-tests.md: the shared git runner's modes, guards and session form, on temp homes with real git, never the real profile, home or global git config.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::too_many_lines,
    reason = "test cases favour one case per function"
)]

#[expect(
    dead_code,
    reason = "the fixture builder is shared with the i187 targets"
)]
#[path = "../i187/fx.rs"]
mod fx;
#[path = "../../../agent/tests/p1_4/lab.rs"]
mod lab;

mod h;

mod binary;
mod checkout;
mod clone;
mod config;
mod drives;
mod found;
mod guards;
mod history;
mod limits;
mod local;
mod local_text;
mod memory;
mod plants;
mod refusals;
mod session;
mod slowest;
