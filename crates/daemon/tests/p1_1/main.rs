//! P1.1 integration tests; each daemon gets its own temp `SVAPNA_HOME`, never the real `~/.svapna`.

mod support;

mod client_lib;
mod connect;
mod fake;
mod handshake;
mod lifecycle;
mod logging;
mod wire;
