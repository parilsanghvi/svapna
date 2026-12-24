//! D1 PR2 tests (T-D1-01 to 60, 68 to 79, 84 to 86), written by the test agent from d1-dream-state-tests.md: dream state on temp homes with real git, never the real profile, home or global git config, and no model call.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[path = "../../../memory/tests/m1/h.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod h;
#[path = "../../../memory/tests/m1/nodes.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod nodes;
#[path = "../../../memory/tests/m1_write/own.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod own;
#[path = "../../../memory/tests/m1_outside/tools.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod tools;

mod cut;
mod lab;

mod applying;
mod capped;
mod commit;
mod cuts;
mod doubt;
mod files;
mod fresh;
mod heavy;
mod items;
mod ledger;
mod links;
mod nights;
mod quiet;
mod recovery;
mod runs;
mod snapshot;
mod statics;
mod status;
mod trim;
