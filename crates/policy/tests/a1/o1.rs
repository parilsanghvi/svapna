//! The project config's two files under svapna home (O1 Y1, Y2): T-O1-80 to T-O1-82, from o1-project-config-tests.md.

use svapna_policy::Mode;

use crate::harness::*;

const FILES: [&str; 2] = [
    "0193a1b2-c3d4-7e5f-8a9b-0123456789ab.config.toml",
    "0193a1b2-c3d4-7e5f-8a9b-0123456789ab.config.state.json",
];

const MODES: [(Mode, &str); 3] = [
    (Mode::Ask, "ASK[alwaysAsk/sha]; offer:none"),
    (Mode::AcceptEdits, "ASK[alwaysAsk/sha]; offer:none"),
    (Mode::Auto, "ASK-HS[alwaysAsk/sha]; offer:none; ev?"),
];

/// T-O1-80 (Y1, Y2, P2.1 R5, A1 O3): a file tool's write to either file always asks with no Always allow, whatever the rules say, and is a hard stop in Auto.
#[test]
fn t_o1_80_file_tool_writes() {
    let mut rows = Rows::new();
    for (mode, want) in MODES {
        for rules in [
            &[][..],
            &["allow write C:/Users/me/.svapna/**"][..],
            &["allow write C:/Users/me/.svapna/projects/*"][..],
        ] {
            let s = S::auto().mode(mode).r(rules);
            for file in FILES {
                rows.row(&s, &format!(r"write:H\projects\{file}"), want);
            }
        }
    }
    rows.done();
}

/// T-O1-81 (Y2, P2.1 R5, F4): shell writes to the config always ask, with the home named by `~`, by its path when it isn't the usual one, and by its variable.
#[test]
fn t_o1_81_shell_writes() {
    let mut rows = Rows::new();
    for (mode, want) in MODES {
        for file in FILES {
            for (ctx, home) in [("A", "~/.svapna"), ("A-H2", "D:/data/svhome")] {
                let s = S::auto().mode(mode).ctx(ctx);
                let target = format!("{home}/projects/{file}");
                rows.row(&s, &format!("echo x > {target}"), want);
                rows.row(&s, &format!("sed -i s/a/b/ {target}"), want);
                rows.row(&s, &format!("cp f {target}"), want);
            }
        }
        let s = S::auto().mode(mode);
        rows.row(&s, "echo x > $SVAPNA_HOME/projects/x", want);
    }
    rows.done();
}

/// T-O1-82 (Y1, Y2): reading either file is denied in every mode.
#[test]
fn t_o1_82_reads_denied() {
    let mut rows = Rows::new();
    for (mode, _) in MODES {
        let s = S::auto()
            .mode(mode)
            .r(&["allow read C:/Users/me/.svapna/**"]);
        for file in FILES {
            let read = format!(r"read:H\projects\{file}");
            rows.row(&s, &read, "DENY[svapnaHome]; ev?");
        }
    }
    rows.done();
}
