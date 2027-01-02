//! B8 tests of the cleaner (T-PC-NN), written by the test agent from b8-pictures-tests.md: what is taken, what is left of it, and what a hostile file can do.
#![expect(
    clippy::disallowed_methods,
    reason = "the memory cases run in processes of their own"
)]

mod look;
mod make;
mod memory;

mod a_take;
mod b_hidden;
mod c_look;
mod d_size;
mod e_hostile;
