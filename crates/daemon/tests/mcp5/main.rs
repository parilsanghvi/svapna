//! MCP5 daemon tests (T-MCP5-NN), written by the test agent from mcp5-screens-tests.md: what the window gets of the outside tools, with an in-process daemon, a scripted model, and made-up services and programs on this PC; never the internet, a real key, Windows' key store or the real home.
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
#[expect(dead_code, reason = "the mcp4 harness serves its own target too")]
#[path = "../mcp4/r.rs"]
mod r;
#[expect(dead_code, reason = "the mcp3 harness serves its own target too")]
#[path = "../mcp3/s.rs"]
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

mod w;

mod a_lines;
mod b_crash;
mod c_words;
mod d_keys;
mod e_start;
mod f_card;
mod g_lists;
