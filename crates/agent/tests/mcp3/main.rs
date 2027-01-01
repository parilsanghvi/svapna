//! MCP3 tests of the pure parts of svapna-agent (T-MCP3-NN), written by the test agent from mcp3-finding-and-calling-tests.md: an input checked against its description, the paths in it, the marks around outside text, and what the two tools take; labs in cargo's target, never the network, the real profile or home.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    reason = "the shared fixture favours plain formatting"
)]

#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;
mod marks;

mod a_input;
mod b_paths;
mod c_marks;
mod d_args;
