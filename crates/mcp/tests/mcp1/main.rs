//! MCP1 tests of the server list and its keys (T-MCP1-NN), written by the test agent from mcp1-servers-and-keys-tests.md: a book on a temporary home with the key store in memory; never the network, a real key, Windows' key store or the real home.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    reason = "the shared fixture favours plain formatting"
)]

mod disk;
mod env;
#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
mod h;
mod ks;
mod sweep;

mod a_helpers;
mod b_add;
mod c_entry;
mod d_program;
mod e_keys;
mod f_place;
mod g_held;
mod h_back;
mod i_off;
mod j_crash;
mod k_file;
mod l_plain;
mod m_headers;
mod n_secrets;
