//! A1-A7: reads outside the clone (T-A1-38 to T-A1-40).

use std::collections::HashSet;

use crate::harness::{Rows, S, lower};

/// T-A1-38: outside reads ask, not as a hard stop.
#[test]
fn t_a1_38_outside_reads_ask() {
    let mut rows = Rows::new();
    let s = S::auto();
    for a in [
        r"read:O\a.txt",
        r"read:W\link\a.txt",
        r"read:W\LONGLI~1\a.txt",
    ] {
        rows.row(
            &s,
            a,
            r"ASK[outsideWorkspace/ro@O\a.txt]; offer:allow read C:/other/a.txt",
        );
    }
    rows.row(
        &s,
        r"read:C:\Users\me\notes.txt",
        "ASK[outsideWorkspace/ro]; offer:allow read C:/Users/me/notes.txt",
    );
    rows.row(
        &s,
        r"read:C:\w\c1-x\secret.txt",
        "ASK[outsideWorkspace/ro]; offer:allow read C:/w/c1-x/secret.txt",
    );
    rows.row(&s, r"read:O", "ASK[outsideWorkspace/ro]");
    rows.row(
        &s,
        "cat < /c/other/a.txt",
        r"ASK[outsideWorkspace/ro@O\a.txt, autoJudge/sd@cat]; offer:none; rt[O\a.txt]; pa[]",
    );
    rows.rows(
        &s,
        &["cat < ~/notes.txt", "cat < link/a.txt"],
        "ASK[outsideWorkspace/ro]; offer:none",
    );
    rows.row(
        &s,
        "cat 0< /c/other/a.txt",
        r"ASK[outsideWorkspace/ro]; rt[O\a.txt]",
    );
    rows.row(
        &s,
        "while read l; do echo hi; done < /c/other/a.txt",
        "ASK[outsideWorkspace/ro]; AJ(2)",
    );
    rows.row(
        &s,
        "cat < /c/other/a.txt > out.txt",
        r"ASK[outsideWorkspace/ro, insideWorkspace/wi@W\out.txt]",
    );
    rows.row(
        &s,
        "cat < /c/other/a.txt > /c/other/b",
        r"ASK-HS[outsideWorkspace/wo@O\b]",
    );
    rows.row(
        &s,
        "cat /c/other/b.txt < /c/other/a.txt",
        r"ASK-HS[outsideWorkspace/opa@O\b.txt]",
    );
    rows.row(
        &s,
        "cat <<< /c/other/a.txt",
        "JUDGE[exactly[autoJudge/sd@cat]]; rt[]",
    );
    rows.row(&s, "cat < /c/Users", "ASK-HS[alwaysAsk/sha]");
    rows.row(&S::ask(), "cat < /c/other/a.txt", r"pa[O\a.txt]; rt[]");
    rows.done();
}

/// T-A1-39: outside reads a user rule covers go to the judge.
#[test]
fn t_a1_39_outside_reads_a_rule_covers() {
    let mut rows = Rows::new();
    let ro = S::auto().r(&["u-ro=allow read C:/other/**"]);
    rows.rows(
        &ro,
        &[r"read:O\a.txt", r"read:W\link\a.txt"],
        r"JUDGE[exactly[autoJudge/ro@O\a.txt]]; ev[u-ro]; offer:none",
    );
    rows.row(
        &ro,
        "cat < /c/other/a.txt",
        r"JUDGE[exactly[autoJudge/ro@O\a.txt, autoJudge/sd@cat]]; ev[u-ro]; offer:none; rt[O\a.txt]",
    );
    rows.row(
        &S::auto().r(&["u-lit=allow read C:/other/a.txt"]),
        r"read:O\a.txt",
        "JUDGE[autoJudge/ro]; ev[u-lit]",
    );
    rows.row(
        &S::auto().r(&["u-f=allow read C:/other"]),
        r"read:O\a.txt",
        "JUDGE[autoJudge/ro]; ev[u-f]",
    );
    rows.row(
        &S::auto().r(&["u-n=allow read ~/notes.txt"]),
        r"read:C:\Users\me\notes.txt",
        "JUDGE[autoJudge/ro]; ev[u-n]",
    );
    rows.row(
        &S::auto().r(&["u-all=allow read **"]),
        r"read:O\a.txt",
        "ASK[outsideWorkspace/ro]; ev[]; offer:allow read C:/other/a.txt",
    );
    rows.row(
        &ro,
        "cat /c/other/a.txt",
        "ASK-HS[outsideWorkspace/opa]; ev[]",
    );
    rows.row(
        &S::auto().r(&[
            "u-ro=allow read C:/other/**",
            "u-d=deny read C:/other/a.txt",
        ]),
        r"read:O\a.txt",
        "DENY[userDeny]; ev?",
    );
    rows.row(
        &ro,
        "cat < /c/other/a.txt > /c/other/b",
        "ASK-HS[outsideWorkspace/wo]; ev[u-ro]",
    );
    rows.done();
}

/// T-A1-40's rows: action and the Auto report clauses.
const T40: [(&str, &str); 7] = [
    (
        "cat < src/main.rs",
        r"pa[]; rt[W\src\main.rs]; JUDGE[exactly[autoJudge/sd@cat]]",
    ),
    (
        "cat src/main.rs < src/lib.rs",
        r"pa[W\src\main.rs]; rt[W\src\lib.rs]",
    ),
    (
        "cat < src/main.rs < src/lib.rs",
        r"rt[W\src\main.rs, W\src\lib.rs]",
    ),
    ("cat <<< src/main.rs", "rt[]; pa[]"),
    ("cat 3<> src/main.rs", r"wt[W\src\main.rs]; rt[]"),
    (
        "while read l; do echo hi; done < src/main.rs",
        r"rt[W\src\main.rs]",
    ),
    (
        "echo x > out.txt < src/main.rs",
        r"wt[W\out.txt]; rt[W\src\main.rs]",
    ),
];

/// T-A1-40: `<` targets in the report, and the Auto report against Ask's.
#[test]
fn t_a1_40_read_targets_in_the_report() {
    let mut rows = Rows::new();
    for (a, e) in T40 {
        rows.row(&S::auto(), a, e);
    }
    rows.row(&S::ask(), "cat < src/main.rs", r"pa[W\src\main.rs]");
    rows.row(
        &S::ask(),
        "echo x > out.txt < src/main.rs",
        r"wt[W\out.txt]",
    );
    for (a, _) in T40 {
        let auto = S::auto().raw(a);
        let ask = S::ask().raw(a);
        let (Some(x), Some(y)) = (&auto.v.shell, &ask.v.shell) else {
            rows.fail(format!("{a}: no shell report"));
            continue;
        };
        if x.fully_parsed != y.fully_parsed
            || x.issues != y.issues
            || x.commands.len() != y.commands.len()
        {
            rows.fail(format!("{a}: parse differs between Auto and Ask"));
            continue;
        }
        for (c, d) in x.commands.iter().zip(&y.commands) {
            let mut mine: Vec<String> = c
                .path_arguments
                .iter()
                .chain(&c.read_targets)
                .map(|p| lower(p))
                .collect();
            let mut theirs: Vec<String> = d.path_arguments.iter().map(|p| lower(p)).collect();
            mine.sort();
            theirs.sort();
            if c.words != d.words
                || c.write_targets != d.write_targets
                || mine != theirs
                || !d.read_targets.is_empty()
            {
                rows.fail(format!("{a}: command report differs: auto {c:?} ask {d:?}"));
            }
        }
    }
    for a in [
        "cat src/main.rs < src/lib.rs",
        "cat < src/main.rs < src/lib.rs",
    ] {
        let got: HashSet<String> = S::ask()
            .raw(a)
            .v
            .shell
            .iter()
            .flat_map(|s| &s.commands)
            .flat_map(|c| c.path_arguments.iter().map(|p| lower(p)))
            .collect();
        let want: HashSet<String> = [r"c:\w\c1\src\main.rs", r"c:\w\c1\src\lib.rs"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        if got != want {
            rows.fail(format!("{a} in Ask: pa {got:?}"));
        }
    }
    rows.done();
}
