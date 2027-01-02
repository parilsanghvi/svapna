//! B5 agent tests (T-B5-NN), written by the test agent from b5-long-chats-tests.md: the thinking level of each request, budgets per model, and summaries of long chats, with both providers' clients over stand-ins; no network and no real key.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    reason = "the shared P1.4 fixture builds its text with plain formatting"
)]

#[expect(dead_code, reason = "the C2 target uses the rest of the stand-in")]
#[path = "../../../provider/tests/claude2/cl.rs"]
mod cl;
#[expect(dead_code, reason = "the fixture module is shared with the P1.4 tests")]
#[path = "../p1_4/fixture.rs"]
mod fixture;
#[expect(dead_code, reason = "the C4 target uses the rest")]
#[path = "../claude4/gemini.rs"]
mod gemini;
#[expect(dead_code, reason = "the O7 target uses the rest of the script")]
#[path = "../o7/script.rs"]
mod gm;
#[expect(dead_code, reason = "the C3 target uses the rest of the rig")]
#[path = "../claude3/rig.rs"]
mod rig;
#[path = "../../../provider/tests/claude2/schema.rs"]
mod schema;
#[expect(dead_code, reason = "the C3 target uses the rest")]
#[path = "../claude3/turns.rs"]
mod turns;

mod book;
mod long;

mod a_levels;
mod b_cut;
mod c_rebuild;
mod d_words;
mod e_request;
mod f_loop;
mod g_models;
mod h_results;
