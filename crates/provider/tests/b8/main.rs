//! B8 provider tests (T-PC-NN), written by the test agent from b8-pictures-tests.md: pictures in both providers' requests, what they count, and Gemini's limit for a request; stand-ins only.

#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../claude2/cl.rs"]
mod cl;
#[expect(dead_code, reason = "the P1.3 harness serves its own target")]
#[path = "../p1_3/support.rs"]
mod p13;
#[expect(dead_code, reason = "the C2 target uses the rest of the rig")]
#[path = "../claude2/rig.rs"]
mod rig;
#[path = "../claude2/schema.rs"]
mod schema;

mod bodies;
mod counts;
