//! M1 PR3 tests (T-M1-NN), written by the test agent from m1-memory-repo-tests.md: memory's writes, state, start-up and repair through a real `MemoryRepo`, on temp homes with real git, never the real profile, home or global git config.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::too_many_lines,
    reason = "test cases favour one case per function"
)]

#[path = "../m1/h.rs"]
#[expect(dead_code, reason = "the m1 target uses the rest")]
mod h;
mod messages;
#[path = "../m1/nodes.rs"]
#[expect(dead_code, reason = "the m1 target uses the rest")]
mod nodes;
mod own;

mod big;
mod copies;
mod cuts;
mod found;
mod guarded;
mod refused;
mod start;
mod states;
mod writes;
