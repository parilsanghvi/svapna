//! MCP3 daemon tests (T-MCP3-NN), written by the test agent from mcp3-finding-and-calling-tests.md: the agent looks up and calls outside tools, with an in-process daemon, a scripted model, and made-up services and programs on this PC; never the internet, a real key, Windows' key store or the real home.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    clippy::many_single_char_names,
    clippy::type_complexity,
    reason = "the shared harnesses favour plain formatting"
)]

#[expect(dead_code, reason = "the A3 harness serves its own target")]
#[path = "../a3/h.rs"]
mod a3;
#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../../../agent/tests/p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "FP's reports serve the svapna-mcp tests too")]
#[path = "../../../mcp/tests/mcp2/fp.rs"]
mod fp;
#[expect(
    dead_code,
    reason = "the made-up service serves the svapna-mcp tests too"
)]
#[path = "../../../mcp/tests/mcp2/fs.rs"]
mod fs;
#[expect(
    dead_code,
    unused_imports,
    reason = "the mcp1 harness serves its own target; this one uses part of it"
)]
#[path = "../mcp1/h.rs"]
mod h;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.4 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_4/h.rs"]
mod h24;
#[expect(dead_code, reason = "the store serves the svapna-mcp tests too")]
#[path = "../../../mcp/tests/mcp1/ks.rs"]
mod ks;
#[path = "../../../agent/tests/mcp3/marks.rs"]
mod marks;
#[path = "../p1_5/rewrite.rs"]
mod rewrite;
mod s;
#[expect(
    dead_code,
    unused_imports,
    reason = "the P1.4 harness serves several targets; this one uses part of it"
)]
#[path = "../p1_4/support.rs"]
mod support;
#[expect(dead_code, reason = "SWEEP serves the svapna-mcp tests too")]
#[path = "../../../mcp/tests/mcp1/sweep.rs"]
mod sweep;

mod a_offered;
mod b_lookup;
mod c_card;
mod d_start_card;
mod e_result;
mod f_broken_off;
mod g_records;
