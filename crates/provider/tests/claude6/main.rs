//! Claude C6 provider tests (T-C6-31 to 37), written by the test agent from claude6-checks-tests.md: the test sign-in over ANT, a stand-in for `ant`, and CL in its sign-in mode; no network, no real `ant` and no real sign-in folder.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../claude2/cl.rs"]
mod cl;
#[expect(dead_code, reason = "the P1.3 harness serves its own target")]
#[path = "../p1_3/support.rs"]
mod p13;
#[expect(dead_code, reason = "the C2 rig serves its own target")]
#[path = "../claude2/rig.rs"]
mod rig;
#[path = "../claude2/schema.rs"]
mod schema;

mod door;

mod ended;
mod keyless;
mod secret;
mod time;
mod workspace;
