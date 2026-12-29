#![expect(
    clippy::similar_names,
    clippy::too_many_lines,
    reason = "test cases favour short local names and one case per function"
)]

#[expect(dead_code, reason = "each test module uses part of the harness")]
mod support;

mod call;
mod input;
mod statics;
mod verdict;
