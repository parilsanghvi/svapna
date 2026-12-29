//! UI-2 daemon tests (U2-NN), written by the test agent from ui2-stage1-daemon-tests.md: the pending gate card, a failing check's output, a task's usage and files, tool labels and stored times, over the pipe with an in-process daemon; never the network, the real profile, home or keychain.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::too_many_lines,
    reason = "test cases favour short local names, plain formatting and one case per function"
)]

mod a_card;
mod b_together;
mod body;
mod c_output;
mod d_usage;
mod e_files;
mod f_labels;
#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
mod g_times;
#[expect(
    dead_code,
    unused_imports,
    reason = "the O3 harness serves its own target; this one uses part of it"
)]
#[path = "../o3/h.rs"]
mod h;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.4 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_4/h.rs"]
mod h24;
#[expect(
    dead_code,
    reason = "the P2.5 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_5/h.rs"]
mod h25;
#[expect(
    clippy::type_complexity,
    dead_code,
    reason = "the A3 harness serves its own target; this one uses its fake judge"
)]
#[path = "../a3/h.rs"]
mod h3;
#[expect(
    dead_code,
    reason = "the O5 harness serves its own target; this one uses part of it"
)]
#[path = "../o5/j.rs"]
mod j;
mod k_requests;
#[expect(
    dead_code,
    reason = "the O6 harness serves its own target; this one uses part of it"
)]
#[path = "../o6/l.rs"]
mod l;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;
mod w;
