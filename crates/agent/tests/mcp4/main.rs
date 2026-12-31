//! MCP4 tests of the rules for outside tools (T-MCP4-NN), written by the test agent from mcp4-remembering-tests.md: the rules book, the list of servers and the files of both in a lab home; never the network, Windows' key store, the real profile or home.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    reason = "the shared fixture favours plain formatting"
)]

#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;
mod h;
#[expect(dead_code, reason = "the store serves the svapna-mcp tests too")]
#[path = "../../../mcp/tests/mcp1/ks.rs"]
mod ks;

mod a_file;
mod b_remember;
mod c_shown;
