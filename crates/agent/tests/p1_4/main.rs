//! P1.4 agent tests (the read-only tools, containment, secrets, layer 1,
//! the context builder and history), written by the test agent from
//! p1.4-agent-loop-tests.md. Each test names its case ids (T-P1.4-NN).
//! Folder fixtures are built under `%TEMP%` at run time; nothing touches
//! the real svapna home, the Credential Manager or the network.

#![expect(
    clippy::format_collect,
    clippy::format_push_string,
    reason = "test fixtures build their text with plain formatting"
)]

mod fixture;
mod support;

mod contain;
mod context;
mod layer1;
mod list;
mod read;
mod search;
mod secrets;
