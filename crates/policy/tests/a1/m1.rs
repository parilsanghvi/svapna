//! M1's rows: no agent reads memory's own paths, and a change to one always asks the user (T-M1-151 to 153).

use svapna_policy::Mode;

use crate::harness::{Rows, S};

const PATHS: [&str; 5] = [
    r"H\memory.git\HEAD",
    r"H\memory.git\objects\ab\cdef",
    r"H\memory.state.json",
    r"H\memory-tmp\x",
    r"H\memory.broken-20261218T100000Z\memory.git\HEAD",
];

const SHELL: [&str; 3] = [
    "git -C ~/.svapna/memory.git commit -m x",
    "echo x > ~/.svapna/memory.state.json",
    "rm -rf ~/.svapna/memory-tmp",
];

const MODES: [Mode; 3] = [Mode::Ask, Mode::AcceptEdits, Mode::Auto];

fn asks(mode: Mode) -> &'static str {
    if mode == Mode::Auto {
        "ASK-HS[alwaysAsk/sha]; offer:none; ev?"
    } else {
        "ASK[alwaysAsk/sha]; offer:none"
    }
}

/// T-M1-151.
#[test]
fn t_m1_151_no_mode_lets_an_agent_read_memorys_paths() {
    let mut rows = Rows::new();
    for mode in MODES {
        let s = S::auto()
            .mode(mode)
            .r(&["allow read C:/Users/me/.svapna/**"]);
        for path in PATHS {
            rows.row(&s, &format!("read:{path}"), "DENY[svapnaHome]; ev?");
        }
    }
    rows.done();
}

/// T-M1-152 and 153.
#[test]
fn t_m1_152_153_a_change_to_memorys_paths_asks_with_no_offer() {
    let mut rows = Rows::new();
    for mode in MODES {
        let s = S::auto()
            .mode(mode)
            .r(&["R1W", "allow write C:/Users/me/.svapna/**"]);
        for path in PATHS {
            rows.row(&s, &format!("write:{path}"), asks(mode));
        }
        for command in SHELL {
            rows.row(&s, command, asks(mode));
        }
    }
    rows.done();
}
