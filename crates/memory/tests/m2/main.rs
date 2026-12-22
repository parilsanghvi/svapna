//! M2 PR1 tests (T-M2-NN), written by the test agent from m2-memory-checker-tests.md: the memory checker and the renderer, on trees in memory, and through a real `MemoryRepo` on temp homes with real git.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[path = "../m1/h.rs"]
#[expect(dead_code, reason = "the m1 target uses the rest")]
mod h;
#[path = "../m1/nodes.rs"]
#[expect(dead_code, reason = "the m1 target uses the rest")]
mod nodes;

mod build;
mod judge;
mod lab;
mod oracle;
mod rows;
mod valid;

mod accepted;
mod broken;
mod cache;
mod callers;
mod kept;
mod life;
mod links;
mod order;
mod output;
mod refs;
mod render;
mod repo;
mod scope;
mod secrets;
mod shortcut;
mod sizes;
mod statics;
mod text;
