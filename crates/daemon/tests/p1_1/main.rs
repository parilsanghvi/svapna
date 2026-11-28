//! P1.1 integration tests (protocol, named pipe and daemon lifecycle), written
//! by the test agent from docs/specs/p1.1-protocol-tests.md. Each test names
//! its case id (T-P1.1-NN). Every daemon runs with its own temp
//! `SVAPNA_HOME`; the real `~/.svapna` and any real daemon are never touched.

mod support;

mod client_lib;
mod connect;
mod fake;
mod handshake;
mod lifecycle;
mod logging;
mod wire;
