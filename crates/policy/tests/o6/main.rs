//! O6 PR1's pure review floor tests (T-O6-NN), automated from o6-review-floor-tests.md against the public API.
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

#[expect(dead_code, reason = "the O4 harness serves its own target too")]
#[path = "../o4/harness.rs"]
mod gate;

mod harness;

mod paths;
mod properties;
mod statics;
mod table;
