//! P1.3 provider tests on synthetic fixtures and the fake transport; only `keychain.rs` touches the OS (D2).

mod support;

mod errors;
mod keychain;
mod keys;
mod limits;
mod requests;
mod retry;
mod scrub;
mod sse;
mod statics;
mod stream;
mod usage;
