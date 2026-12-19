//! O4 gate surface and test-change guard tests (T-O4-NN), automated from o4-gate-surface-tests.md against the public API.
#![expect(
    clippy::disallowed_methods,
    reason = "the static checks read git history"
)]

#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.1 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_1/support.rs"]
mod support;

#[expect(dead_code, reason = "the P2.1 generators serve its fuzz cases too")]
#[path = "../p2_1/fuzz_gen.rs"]
mod fuzz_gen;

mod generate;
mod harness;
mod reference;

mod diff;
mod edge;
mod flag;
mod matcher;
mod matching;
mod present;
mod run_files;
mod size;
mod statics;
mod surface;
