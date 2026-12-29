//! D1 PR1 tests (T-D1-61 to 65) and the line of commits D3 reads (T-D3-36, 38, 47), written by the test agent from d1-dream-state-tests.md: what dreams add to memory (MA1 to MA3, MA5), on temp homes with real git, never the real profile, home or global git config.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[path = "../m1/h.rs"]
#[expect(dead_code, reason = "the m1 target uses the rest")]
mod h;
#[path = "../m1/nodes.rs"]
#[expect(dead_code, reason = "the m1 target uses the rest")]
mod nodes;
#[path = "../m1_write/own.rs"]
#[expect(dead_code, reason = "the m1_write target uses the rest")]
mod own;
#[path = "../m1_outside/tools.rs"]
#[expect(dead_code, reason = "the m1_outside target uses the rest")]
mod tools;

mod runs;

mod at_live;
mod cuts;
mod find_run;
mod messages;
mod pending;
mod since;
mod writes;
