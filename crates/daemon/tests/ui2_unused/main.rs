//! UI-2 daemon tests of `chat.delete` with `ifUnused` (U2-NN), written by the test agent from ui2-stage1-daemon-tests.md: what may go, what stays, who has the chat open, and two calls at once, over the pipe with an in-process daemon; never the network, the real profile, home or keychain.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    reason = "the shared harnesses favour plain formatting and short local names"
)]

mod a_goes;
mod b_stays;
#[path = "../ui2/body.rs"]
mod body;
mod c_at_once;
mod d_open;
mod e_copy;
mod f_set_up;
#[expect(
    dead_code,
    reason = "the proposals and repositories are shared with the agent's O7 tests"
)]
#[path = "../../../agent/tests/o7/fix.rs"]
mod fix;
#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
mod g_plain;
#[expect(
    dead_code,
    unused_imports,
    reason = "the O7 harness serves its own target; this one uses part of it"
)]
#[path = "../o7/h.rs"]
mod h;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.4 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_4/h.rs"]
mod h24;
#[expect(dead_code, reason = "O2's tests also wait for its end")]
#[path = "../o2/process.rs"]
mod process;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;
mod u;
