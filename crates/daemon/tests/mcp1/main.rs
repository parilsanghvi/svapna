//! MCP1 daemon tests (T-MCP1-NN), written by the test agent from mcp1-servers-and-keys-tests.md: `toolServers.*` over the pipe with an in-process daemon, two windows, an agent-process probe, the diagnostics log and a key store in memory; never the network, a real key, Windows' key store or the real home.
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

mod a_wire;
mod b_refused;
mod c_told;
mod d_agent;
mod e_sweeps;
