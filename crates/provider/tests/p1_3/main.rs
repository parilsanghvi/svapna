//! P1.3 provider tests on synthetic fixtures and the fake transport; only `keychain.rs` touches the OS (D2).
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

mod support;

mod dream;
mod errors;
mod gv;
mod keychain;
mod keys;
mod levels;
mod limits;
mod requests;
mod retry;
mod scrub;
mod sse;
mod statics;
mod stream;
mod usage;
