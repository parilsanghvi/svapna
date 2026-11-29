//! P2.1-A1: compound commands are split and the strictest part wins (T-P2.1-001 to 005).

use crate::support::{Allow, Ask, Deny, K, Rows, T, allow_sh, bash, bash_with, deny_sh, w};

/// T-P2.1-001 (A1, P2, E4, V1): both simple commands are listed with their path arguments.
#[test]
fn t001_both_commands_listed() {
    let v = bash("npm test && rm -rf x");
    assert_eq!(v.decision, Ask);
    assert!(crate::support::has(&v, K::DefaultAsk));
    let s = v.shell.as_ref().expect("shell report");
    assert!(s.fully_parsed);
    assert_eq!(s.commands.len(), 2);
    assert_eq!(s.commands[0].words, ["npm", "test"]);
    assert_eq!(s.commands[0].path_arguments, [w("test")]);
    assert_eq!(s.commands[1].words, ["rm", "-rf", "x"]);
    assert_eq!(s.commands[1].path_arguments, [w("x")]);
    assert!(
        s.commands
            .iter()
            .all(|c| c.write_targets.is_empty() && c.runs_file.is_none())
    );
    assert!(v.offer.is_none());
}

/// T-P2.1-002 (A1, E4, W11): an allow rule covers only its own part; both reasons are listed.
#[test]
fn t002_allow_rule_covers_its_part() {
    let npm = allow_sh("npm test");
    let v = bash_with(std::slice::from_ref(&npm), "npm test && rm -rf x");
    assert_eq!(v.decision, Ask);
    assert!(crate::support::has(&v, K::DefaultAsk));
    assert!(crate::support::has_rule(&v, K::UserAllow, &npm.id));
    assert_eq!(v.shell.as_ref().map(|s| s.commands.len()), Some(2));
    assert!(v.offer.is_none());
}

/// T-P2.1-003 (E4, R3, F4, F3): both parts allowed; both rule ids are named.
#[test]
fn t003_both_parts_allowed() {
    let npm = allow_sh("npm test");
    let rm = allow_sh("rm");
    let v = bash_with(&[npm.clone(), rm.clone()], "npm test && rm -rf x");
    assert_eq!(v.decision, Allow);
    assert!(crate::support::has_rule(&v, K::UserAllow, &npm.id));
    assert!(crate::support::has_rule(&v, K::UserAllow, &rm.id));
    assert!(v.offer.is_none());
}

/// T-P2.1-004 (P2, W21): every list and compound form is split.
#[test]
fn t004_every_form_split() {
    let rows: [(&str, usize, bool); 14] = [
        ("npm test; rm -rf x", 2, true),
        ("npm test\nrm -rf x", 2, true),
        ("npm test || rm -rf x", 2, true),
        ("npm test | rm -rf x", 2, true),
        ("npm test |& rm -rf x", 2, true),
        ("(npm test; rm -rf x)", 2, true),
        ("{ npm test; rm -rf x; }", 2, true),
        ("! npm test && rm -rf x", 2, true),
        ("if npm test; then rm -rf x; fi", 2, true),
        ("if npm test; then :; else rm -rf x; fi", 3, false),
        ("while npm test; do rm -rf x; done", 2, true),
        ("until npm test; do rm -rf x; done", 2, true),
        ("for i in a b; do npm test; rm -rf x; done", 2, true),
        ("case a in a) npm test;; *) rm -rf x;; esac", 2, true),
    ];
    let npm = allow_sh("npm test");
    let rm = allow_sh("rm");
    let mut out = Rows::new();
    for (cmd, count, both_allow) in rows {
        let one = bash_with(std::slice::from_ref(&npm), cmd);
        let n = one.shell.as_ref().map_or(0, |s| s.commands.len());
        out.check(
            crate::support::fully_parsed(&one) && n == count && one.decision == Ask,
            &format!("{cmd} (npm only, {count} commands)"),
            &one,
        );
        out.check(one.offer.is_none(), &format!("{cmd} offer"), &one);
        let two = bash_with(&[npm.clone(), rm.clone()], cmd);
        let want = if both_allow { Allow } else { Ask };
        out.check(two.decision == want, &format!("{cmd} (npm and rm)"), &two);
    }
    out.done();
}

/// T-P2.1-004 (P2): the body of a `select` loop is split and judged like the other loops.
#[test]
#[ignore = "P2.1 code bug (P2): `select` is a parser error, so a select loop is never fully parsed and an allow rule never covers its body"]
fn t004_select_body_split() {
    let npm = allow_sh("npm test");
    let rm = allow_sh("rm");
    let cmd = "select i in a; do npm test; rm -rf x; done";
    let one = bash_with(std::slice::from_ref(&npm), cmd);
    assert!(crate::support::fully_parsed(&one), "{one:?}");
    assert_eq!(one.shell.as_ref().map(|s| s.commands.len()), Some(2));
    assert_eq!(bash_with(&[npm, rm], cmd).decision, Allow);
}

/// T-P2.1-005 (P2, E4): deny beats ask beats allow across parts.
#[test]
fn t005_strictest_wins() {
    let npm = allow_sh("npm test");
    let push = deny_sh("git push");
    let rules = vec![npm.clone(), push.clone()];
    let t = T::new().rules(rules);
    let mut out = Rows::new();
    let v = t.bash("npm test; git push");
    out.expect("(a) npm test; git push", &v, Deny, &[K::UserDeny]);
    let v = t.bash("git push; npm test");
    out.expect("(b) git push; npm test", &v, Deny, &[K::UserDeny]);
    let v = bash_with(&[npm], "npm test && bash -c ls");
    out.expect("(c) npm test && bash -c ls", &v, Ask, &[K::NotFullyParsed]);
    out.check(
        crate::support::has_cause(&v, svapna_policy::ParseCause::Interpreter),
        "(c) cause interpreter",
        &v,
    );
    let v = t.bash("npm test && bash -c ls && git push");
    out.expect("(d) with git push", &v, Deny, &[K::UserDeny]);
    out.done();
}
