//! P1.1 integration tests; each daemon gets its own temp `SVAPNA_HOME`, never the real `~/.svapna`.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

mod support;

mod client_lib;
mod connect;
mod fake;
mod handshake;
mod lifecycle;
mod logging;
mod wire;
