//! A2 judge tests on the fake provider, the real Gemini client over the fake transport, and the paused clock.
#![expect(
    clippy::similar_names,
    clippy::too_many_lines,
    reason = "test cases favour short local names and one case per function"
)]

mod support;

mod flow;
mod input;
mod light;
mod roles;
mod strong;
mod table;
