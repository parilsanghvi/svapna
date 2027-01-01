//! B2 finding things over the pipe (T-B2-37, 42 to 45, 56 to 61, 68 to 74, 78 to 81, 83 to 92), written by the test agent from b2-finding-things-tests.md: `chat.find`, `chat.search`, `chat.stopSearch` and `chat.files` on in-process daemons whose chats are written straight to a temp home; never the real profile, home or keychain, and no model call but the scripted one.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::too_many_lines,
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
    unused_imports,
    reason = "the P2.4 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_4/h.rs"]
mod h24;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;

mod x;

mod a_find;
mod b_search;
mod c_files;
mod d_guard;
mod e_mcp;
