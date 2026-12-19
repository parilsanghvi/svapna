//! O3 library tests (T-O3-NN), written by the test agent from o3-gate-runner-tests.md: a check's output cut, the gate's texts, its book, `TaskGate`, the mirror and the config-edit facts; the gate itself runs in the daemon's O3 tests.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    clippy::too_many_lines,
    reason = "test cases favour plain formatting and one case per function"
)]

#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "the P2.2 harness serves its own target")]
#[path = "../p2_2/h.rs"]
mod lab;

#[path = "../../src/shell/output.rs"]
#[expect(dead_code, reason = "the cases use a check's copy only")]
mod output;

/// The redaction entry the included `output` module takes from its neighbour.
mod env {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Redaction {
        pub value: String,
        pub placeholder: String,
    }
}

/// The text helpers the included `output` module takes from the crate.
mod tools {
    #[path = "../../../src/tools/text.rs"]
    #[expect(dead_code, reason = "the output module uses two of them")]
    pub mod text;
}

mod a_output;
mod b_texts;
mod c_book;
mod d_edits;
mod e_tree;
