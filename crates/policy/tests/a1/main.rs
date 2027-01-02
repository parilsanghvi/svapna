//! A1 Auto mode tests (T-A1-01 to T-A1-79), automated from a1-auto-engine-tests.md against the public API with the fake resolver FR and the fake predicate KP. A case the code disagrees with stays `#[ignore = "A1 mismatch: <id>"]` and is reported, never bent.
#![expect(
    clippy::disallowed_methods,
    reason = "the static checks read git history"
)]
#![expect(
    clippy::format_collect,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    reason = "test cases favour plain formatting, row tables and one case per function"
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

#[expect(dead_code, reason = "the golden harness serves its own target too")]
#[path = "../a1_golden/corpus.rs"]
mod corpus;
#[expect(dead_code, reason = "the golden harness serves its own target too")]
#[path = "../a1_golden/fixtures.rs"]
mod fixtures;
#[path = "../a1_golden/rows_e.rs"]
mod rows_e;
#[expect(dead_code, reason = "the golden harness serves its own target too")]
#[path = "../a1_golden/store.rs"]
mod store;

#[expect(dead_code, reason = "each section uses part of the harness")]
mod harness;

mod d1;
mod d9;
mod deny;
mod evidence;
mod forms;
mod fuzz;
mod golden;
mod hard_stops;
mod inside;
mod judge;
mod m1;
mod more_forms;
mod o1;
mod offers;
mod other;
mod outside;
mod providers;
mod run_files;
mod scripts;
mod types;
mod user_ask;
