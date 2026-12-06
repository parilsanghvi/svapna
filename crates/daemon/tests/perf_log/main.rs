//! Perf PR 0 diagnostics lines (T-PERF-01 to 09, perf-speed-tests.md): the real log is installed in this binary, cases run one at a time and each reads only the lines it added.
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::too_many_lines,
    reason = "the shared harnesses use plain formatting; a case runs its rows in one function"
)]
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(
    dead_code,
    reason = "the P2.2 harness serves its own target; this one uses part of it"
)]
#[path = "../../../agent/tests/p2_2/h.rs"]
mod h;
#[expect(dead_code, reason = "shared with the p1_4 binary")]
#[path = "../p1_4/support.rs"]
mod support;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.8 harness serves its own target; this one uses part of it"
)]
#[path = "../../../agent/tests/p2_8/w.rs"]
mod w;

mod l;

mod a_workspace;
mod b_probe;
mod c_model;
mod d_session;
