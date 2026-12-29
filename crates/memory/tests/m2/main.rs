//! M2 tests (T-M2-NN), written by the test agent from m2-memory-checker-tests.md: the memory checker, the renderer and the code-ref resolver, on trees and repos in memory, and with real git on temp homes and checkouts.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[path = "../../../store/tests/i187/fx.rs"]
#[expect(
    dead_code,
    clippy::too_many_lines,
    reason = "the store's i187 target uses the rest, and allows its length"
)]
mod fx;
#[path = "../m1/h.rs"]
#[expect(dead_code, reason = "the m1 target uses the rest")]
mod h;
#[path = "../m1/nodes.rs"]
#[expect(dead_code, reason = "the m1 target uses the rest")]
mod nodes;

mod build;
mod co;
mod fake;
mod judge;
mod lab;
mod oracle;
mod rows;
mod valid;

mod accepted;
mod answers;
mod broken;
mod cache;
mod callers;
mod fresh;
mod gather;
mod kept;
mod life;
mod links;
mod order;
mod output;
mod refs;
mod render;
mod repo;
mod resolver;
mod scope;
mod secrets;
mod shortcut;
mod sizes;
mod stale;
mod statics;
mod text;
mod turns;
