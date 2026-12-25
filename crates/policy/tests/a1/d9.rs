//! D9's rows: the agent can't read or quietly write what the waiting list and the preferences box are kept in (T-D9-24).

use svapna_policy::Mode;

use crate::harness::{Rows, S};

const PATHS: [&str; 3] = [
    r"H\projects\5f3c1d2e-7a8b-4c9d-8e0f-1a2b3c4d5e6f.preferences.json",
    r"H\dreams\pending\5f3c1d2e-7a8b-4c9d-8e0f-1a2b3c4d5e6f.json",
    r"H\chats\0b8f2c4e-5d6a-4e7b-9c8d-2f3a4b5c6d7e\messages.jsonl",
];

/// T-D9-24.
#[test]
fn t_d9_24_the_agent_cannot_reach_the_files() {
    let mut rows = Rows::new();
    for mode in [Mode::Ask, Mode::AcceptEdits, Mode::Auto] {
        let s = S::auto().mode(mode).r(&[
            "R1W",
            "allow read C:/Users/me/.svapna/**",
            "allow write C:/Users/me/.svapna/**",
        ]);
        let asks = if mode == Mode::Auto {
            "ASK-HS[alwaysAsk/sha]; offer:none; ev?"
        } else {
            "ASK[alwaysAsk/sha]; offer:none"
        };
        for path in PATHS {
            rows.row(&s, &format!("read:{path}"), "DENY[svapnaHome]; ev?");
            rows.row(&s, &format!("write:{path}"), asks);
            let below = path.trim_start_matches(r"H\").replace('\\', "/");
            rows.row(&s, &format!("echo x >> ~/.svapna/{below}"), asks);
        }
    }
    rows.done();
}
