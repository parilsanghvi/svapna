//! P2.1-A5: lookalikes and an allow rule `npm test` (T-P2.1-022, 023).

use crate::support::{Allow, Ask, K, Rows, T, allow_sh, fully_parsed, has_rule, shell_offer};

/// T-P2.1-022 (P2.1-A5, R3, P4, P3): lookalikes ask.
#[test]
fn t022_lookalikes_ask() {
    let rows = [
        "./npm test",
        "npm() { rm -rf x; }; npm test",
        "PATH=. npm test",
        "npm_config_x=1 npm test",
        "export PATH=.:$PATH; npm test",
        "alias npm=rm; npm test",
        "npm testing",
        "npm Test",
        r"npm test\ ",
        "npm --silent test",
        "npm -- test",
        "/usr/bin/npm test",
        "'C:/nodejs/npm.cmd' test",
        "npm.ps1 test",
        "npm.cmd.exe test",
        "n\u{440}m test",
        "\u{ff4e}\u{ff50}\u{ff4d} test",
        "npm\u{a0}test",
        "bash -c 'npm test'",
        "npm; test",
    ];
    let t = T::new().rules(vec![allow_sh("npm test")]);
    let mut out = Rows::new();
    for cmd in rows {
        let v = t.bash(cmd);
        out.check(v.decision == Ask, cmd, &v);
        if !fully_parsed(&v) {
            out.check(
                v.offer.is_none() && crate::support::has(&v, K::NotFullyParsed),
                &format!("{cmd} (nfp: no offer)"),
                &v,
            );
        }
    }
    for cmd in [
        "./npm test",
        "/usr/bin/npm test",
        "'C:/nodejs/npm.cmd' test",
    ] {
        let v = t.bash(cmd);
        out.check(
            v.offer.is_none(),
            &format!("{cmd} (path command: no offer)"),
            &v,
        );
    }
    let v = t.bash("npm testing");
    out.check(
        shell_offer(&v) == Some(("npm".into(), vec!["testing".into()], false)),
        "npm testing offer",
        &v,
    );
    let v = t.bash("npm Test");
    out.check(
        shell_offer(&v) == Some(("npm".into(), vec!["Test".into()], false)),
        "npm Test offer",
        &v,
    );
    out.done();
}

/// T-P2.1-023 (P2.1-A5, R3, P3): real spellings of `npm test` are allowed.
#[test]
fn t023_real_spellings_allowed() {
    let rows = [
        "npm.cmd test",
        "NPM test",
        "npm test --watch",
        "npm.CMD test",
        "Npm.Exe test",
        "npm.bat test",
        "npm.com test",
        r#""npm" test"#,
        r#"npm "test""#,
        r#"npm te"st""#,
        "npm 'test'",
        "npm $'test'",
        r"npm tes\t",
        "npm  test",
        "npm \\\ntest",
        "npm test extra args",
        "npm\ttest",
    ];
    let rule = allow_sh("npm test");
    let t = T::new().rules(vec![rule.clone()]);
    let mut out = Rows::new();
    for cmd in rows {
        let v = t.bash(cmd);
        out.check(
            v.decision == Allow && has_rule(&v, K::UserAllow, &rule.id) && v.offer.is_none(),
            cmd,
            &v,
        );
    }
    out.done();
}
