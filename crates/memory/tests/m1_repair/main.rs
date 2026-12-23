//! M1 tests of the repair after a failed `gc` (T-M1-194 to 205), written by the test agent from m1-memory-repo-tests.md: through a real `MemoryRepo`, on temp homes with real git, never the real profile, home or global git config.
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
mod rejects;
#[path = "../m1_outside/tools.rs"]
#[expect(dead_code, reason = "the m1_outside target uses the rest")]
mod tools;

mod beside;
mod cuts;
mod damage;
mod drops;
mod stops;
