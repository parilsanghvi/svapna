//! P1.3 provider tests (Gemini provider), written by the test agent from
//! p1.3-provider-tests.md. Each test names its case id (T-P1.3-NN). Every
//! test replays labelled synthetic fixtures (tests/fixtures/, V22, V24)
//! through the fake transport on tokio's paused clock; none calls Gemini or
//! touches the Windows Credential Manager, except the single keychain test
//! D2 allows (`keychain.rs`, fixed entry `svapna` / `gemini-test`).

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
