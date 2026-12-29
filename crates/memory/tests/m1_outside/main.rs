//! M1 PR4 tests (T-M1-NN), written by the test agent from m1-memory-repo-tests.md: outside changes, starting fresh and housekeeping through a real `MemoryRepo`, on temp homes with real git, never the real profile, home or global git config.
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
mod tools;

mod accept;
mod check;
mod cuts;
mod earlier;
mod fresh;
mod gc;
mod refs;
mod revert;
mod statics;
