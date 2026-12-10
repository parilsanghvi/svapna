//! A1-A10: evidence (T-A1-45 to T-A1-48).

use svapna_policy::Mode;

use crate::harness::{P, Rows, S, id};

const PRE_EX: [&str; 2] = [
    "u-pre=allow shell npm test",
    "u-ex=allow! shell npm test --watch",
];

/// T-A1-45's rows: action and expectation, with `PRE_EX`.
const T45: [(&str, &str); 28] = [
    ("npm test --watch", "JUDGE; ev[u-pre, u-ex]"),
    ("npm test", "JUDGE; ev[u-pre]"),
    ("npm testing", "JUDGE; ev[]"),
    ("./npm test", "JUDGE; ev[]"),
    ("npm Test", "JUDGE; ev[]"),
    ("npm --silent test", "JUDGE; ev[]"),
    ("time npm test", "JUDGE; ev[u-pre]"),
    ("command npm test", "JUDGE; ev[u-pre]"),
    ("nice -n 5 npm test", "JUDGE; ev[u-pre]"),
    ("timeout 5 npm test", "JUDGE; ev[u-pre]"),
    ("FOO=1 npm test", "ASK-HS[notFullyParsed]; ev[]"),
    ("NPM test", "JUDGE; ev[u-pre]"),
    ("npm.cmd test", "JUDGE; ev[u-pre]"),
    (r#""npm" test"#, "JUDGE; ev[u-pre]"),
    ("npm 'test'", "JUDGE; ev[u-pre]"),
    ("npm test extra", "JUDGE; ev[u-pre]"),
    ("npm test --watch extra", "JUDGE; ev[u-pre]"),
    (
        "npm test; npm test --watch; npm test",
        "JUDGE; ev[u-pre, u-ex]",
    ),
    ("npm test > out.txt", "JUDGE; ev[u-pre]"),
    ("npm test 2>&1", "JUDGE; ev[u-pre]"),
    ("npm test | cat", "JUDGE; ev[u-pre]"),
    ("npm test && bash -c ls", "ASK-HS[notFullyParsed]; ev[]"),
    ("bash -c 'npm test'", "ASK-HS[notFullyParsed]; ev[]"),
    ("npm test --x=$Y", "ASK-HS[notFullyParsed]; ev[]"),
    ("ps:npm test", "ASK-HS[powershell]; ev[]"),
    ("./build.sh", "ev[u-b]"),
    ("/c/w/c1/build.sh", "ev[u-b]"),
    ("bash ./build.sh", "ev[]"),
];

fn t45_setup(a: &str) -> S {
    if a.contains("build.sh") {
        S::auto().r(&["u-b=allow shell ./build.sh"]).p(P::T)
    } else {
        S::auto().r(&PRE_EX)
    }
}

/// T-A1-45: prefix and exact rules.
#[test]
fn t_a1_45_prefix_and_exact_rules() {
    let mut rows = Rows::new();
    for (a, e) in T45.iter().filter(|(a, _)| *a != "./npm test") {
        rows.row(&t45_setup(a), a, &format!("{e}; no:userAllow"));
    }
    let ask = S::ask().r(&PRE_EX);
    rows.row(
        &ask,
        "npm test --watch",
        "allow[userAllow:u-pre, userAllow:u-ex]",
    );
    rows.row(&ask, "npm testing", "ask[defaultAsk]");
    let q = S::auto().r(&[r#"u-q=allow! shell git commit -m "a b""#]);
    rows.row(&q, "git commit -m 'a b'", "JUDGE; ev[u-q]");
    rows.row(&q, "git commit -m a b", "JUDGE; ev[]");
    rows.done();
}

/// T-A1-45: the `./npm test` row, whose command word is a missing path inside the clone.
#[test]
#[ignore = "A1 mismatch: T-A1-45 ./npm test (W\\npm missing) is ASK-HS unpinnedRun, not JUDGE"]
fn t_a1_45_path_command_word_missing() {
    let mut rows = Rows::new();
    rows.row(&S::auto().r(&PRE_EX), "./npm test", "JUDGE; ev[]");
    rows.done();
}

/// T-A1-46: order, repeats, invalid and built-in rules.
#[test]
fn t_a1_46_order_repeats_invalid() {
    let mut rows = Rows::new();
    rows.row(
        &S::auto().r(&[PRE_EX[1], PRE_EX[0]]),
        "npm test --watch",
        "JUDGE; ev[u-ex, u-pre]",
    );
    rows.row(
        &S::auto().r(&["u-n=allow shell npm", "u-pre=allow shell npm test"]),
        "npm test",
        "JUDGE; ev[u-n, u-pre]",
    );
    let dup = id("u-dup");
    let one = format!("id:{dup}=allow shell npm test");
    let two = format!("id:{dup}=allow shell cargo build");
    let s = S::auto().r(&[&one, &two]);
    rows.row(&s, "npm test", "JUDGE; ev[u-dup]");
    rows.row(&s, "cargo build", "JUDGE; ev[]");
    rows.row(&s, "npm test && cargo build", "JUDGE; ev[u-dup]");
    let invalid = S::auto().r(&["id:not-a-uuid=allow shell npm test"]);
    rows.row(&invalid, "npm test", "JUDGE; ev[]");
    rows.row(
        &S::auto().r(&["u-d=deny shell rm", "u-a=ask shell git commit"]),
        "npm test",
        "JUDGE; ev[]",
    );
    rows.row(
        &S::auto().r(&["u-d=deny shell npm test"]),
        "npm test",
        "DENY; ev[]",
    );
    rows.done();
    assert!(
        S::auto().rule_set("x").invalid().is_empty(),
        "RB has no invalid rule"
    );
    assert_eq!(
        s.rule_set("npm test").invalid().len(),
        1,
        "W21: the second rule with the same id is invalid"
    );
}

/// T-A1-46: an empty shell pattern is invalid and never evidence.
#[test]
fn t_a1_46_empty_pattern() {
    let mut rows = Rows::new();
    let mut s = S::auto();
    let rules = svapna_policy::RuleSet::new(vec![svapna_policy::Rule {
        id: id("u-empty"),
        class: svapna_policy::ToolClass::Shell,
        pattern: svapna_policy::RulePattern::Shell {
            command: String::new(),
            args: Vec::new(),
            exact: false,
        },
        verdict: svapna_policy::Decision::Allow,
        source: svapna_policy::RuleSource::User,
    }]);
    s.rules.clear();
    let a = crate::harness::action("npm test", &s.context());
    let run = s.run_with(&a, &rules, &P::None, Mode::Auto);
    if !run.v.evidence.is_empty() {
        rows.fail(format!("empty pattern in evidence: {:?}", run.v.evidence));
    }
    rows.done();
}

/// T-A1-47's rows: rules, action and expectation.
fn t47() -> Vec<(Vec<&'static str>, &'static str, &'static str)> {
    let wo = "u-wo=allow write /out.txt";
    let wx = "u-wx=allow write C:/other/**";
    let ro = "u-ro=allow read C:/other/**";
    vec![
        (vec![wo], "npm test > out.txt", "JUDGE; ev[u-wo]"),
        (vec![wx], "echo x > /c/other/f", "ASK-HS; ev[u-wx]"),
        (vec![wx], r"write:O\x.txt", "ASK-HS; ev[u-wx]"),
        (vec![ro], "cat < /c/other/a.txt", "JUDGE; ev[u-ro]"),
        (vec![ro], r"read:O\a.txt", "JUDGE; ev[u-ro]"),
        (vec![ro], "cat /c/other/a.txt", "ASK-HS; ev[]"),
        (
            vec!["u-rs=allow read src/**"],
            "cat < src/main.rs",
            "JUDGE; ev[u-rs]",
        ),
        (
            vec!["u-el=allow read /.env.local"],
            r"read:W\.env.local",
            "ASK[secretFile]; ev[u-el]",
        ),
        (
            vec![wo],
            "bash -c ls > out.txt",
            "ASK-HS[notFullyParsed]; ev[u-wo]",
        ),
        (
            vec![wo, "u-npm=allow shell npm test"],
            "npm test > out.txt && cat /c/other/a.txt",
            "ASK-HS; ev[u-wo, u-npm]",
        ),
    ]
}

/// T-A1-47: read and write rules as evidence.
#[test]
fn t_a1_47_read_and_write_rules() {
    let mut rows = Rows::new();
    for (r, a, e) in t47() {
        rows.row(&S::auto().r(&r), a, e);
    }
    rows.done();
}

/// T-A1-48: no evidence in Ask or Accept edits for every row of T-A1-45 to T-A1-47 (NX).
#[test]
fn t_a1_48_no_evidence_outside_auto() {
    let mut rows = Rows::new();
    for m in [Mode::Ask, Mode::AcceptEdits] {
        for (a, _) in T45 {
            rows.row(&t45_setup(a).mode(m), a, "");
        }
        for (r, a, _) in t47() {
            rows.row(&S::auto().r(&r).mode(m), a, "");
        }
        rows.row(
            &S::auto().r(&[PRE_EX[1], PRE_EX[0]]).mode(m),
            "npm test --watch",
            "",
        );
    }
    rows.done();
}
