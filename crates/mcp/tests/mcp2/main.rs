//! MCP2 tests of the connections to tool servers (T-MCP2-NN), written by the test agent from mcp2-connecting-tests.md and mcp2-service-faults-tests.md: `ToolConnections` with a made-up program and a made-up service on this PC; never the internet, a real key, Windows' key store or the real home.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    reason = "the shared fixture favours plain formatting"
)]

#[expect(dead_code, reason = "serves the mcp1 tests too")]
#[path = "../mcp1/disk.rs"]
mod disk;
#[expect(dead_code, reason = "serves the mcp1 tests too")]
#[path = "../mcp1/env.rs"]
mod env;
mod fa;
#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "serves the mcp3 tests of the daemon too")]
mod fp;
mod fs;
mod h;
#[expect(
    dead_code,
    unused_imports,
    reason = "the mcp1 harness serves its own target; this one uses its servers as sent"
)]
#[path = "../mcp1/h.rs"]
mod h1;
#[expect(dead_code, reason = "the store serves the mcp1 tests too")]
#[path = "../mcp1/ks.rs"]
mod ks;
mod p;
#[expect(dead_code, reason = "SWEEP serves the mcp1 tests too")]
#[path = "../mcp1/sweep.rs"]
mod sweep;

mod a_start;
mod b_life;
mod c_ends;
mod d_service;
mod e_answers;
mod f_lists;
mod g_saved;
mod i_off;
mod j_alone;
mod k_older;
mod l_headers;
mod m_shared;
mod n_faults;
mod p_browser;
mod p_find;
mod p_kept;
mod p_net;
mod p_out;
mod p_use;
