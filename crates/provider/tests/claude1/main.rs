//! Claude C1 and C4 provider tests (T-C1-01 to 12, 14, 16, 23, 27, T-C4-18), written by the test agent from claude1-neutral-tests.md and claude4-switching-tests.md, on the fake transport; only `addresses` opens a socket, to 127.0.0.1.

#[expect(dead_code, reason = "the A2 harness serves its own target")]
#[path = "../a2/support.rs"]
mod a2;
#[expect(dead_code, reason = "the P1.3 harness serves its own target")]
#[path = "../p1_3/support.rs"]
mod p13;

mod addresses;
mod endings;
mod history;
mod keys;
mod placeholder;
mod sizes;
mod statics;
mod who;
