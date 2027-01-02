//! When a call counts as sent (T-USE-01, 13 and 16 at the provider's clients), written by the test agent from usage-and-limits-tests.md: both clients over scripted transports, on a paused clock; no network and no paid call.

#[path = "../claude2/cl.rs"]
#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
mod cl;
#[path = "../claude2/schema.rs"]
mod schema;

mod marked;
mod rig;
