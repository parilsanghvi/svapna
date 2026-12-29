//! D1's rows: no agent reads dream state, and a change to it always asks the user (T-D1-67).

use svapna_policy::Mode;

use crate::harness::{Rows, S};

const PATHS: [&str; 3] = [
    r"H\dreams\ledger.jsonl",
    r"H\dreams\pending\user.json",
    r"H\dreams.broken-20261222T220000Z\ledger.jsonl",
];

const SHELL: [&str; 3] = [
    "echo x >> ~/.svapna/dreams/ledger.jsonl",
    "echo x >> ~/.svapna/dreams/pending/user.json",
    "rm -rf ~/.svapna/dreams",
];

/// T-D1-67.
#[test]
fn t_d1_67_no_mode_lets_an_agent_touch_dream_state() {
    let mut rows = Rows::new();
    for mode in [Mode::Ask, Mode::AcceptEdits, Mode::Auto] {
        let asks = if mode == Mode::Auto {
            "ASK-HS[alwaysAsk/sha]; offer:none; ev?"
        } else {
            "ASK[alwaysAsk/sha]; offer:none"
        };
        let s = S::auto().mode(mode).r(&[
            "R1W",
            "allow read C:/Users/me/.svapna/**",
            "allow write C:/Users/me/.svapna/**",
        ]);
        for path in PATHS {
            rows.row(&s, &format!("read:{path}"), "DENY[svapnaHome]; ev?");
            rows.row(&s, &format!("write:{path}"), asks);
        }
        for command in SHELL {
            rows.row(&s, command, asks);
        }
    }
    rows.done();
}
