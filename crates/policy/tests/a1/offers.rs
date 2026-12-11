//! A1-A11: the rule offer in Auto (T-A1-49 to T-A1-51).

use svapna_policy::RulePattern;

use crate::harness::{P, Rows, S};

/// T-A1-49: the exact command is offered.
#[test]
fn t_a1_49_exact_command_offered() {
    let mut rows = Rows::new();
    for (a, auto, ask) in [
        ("npm test", "allow! shell npm test", "allow shell npm test"),
        (
            "npm test --watch",
            "allow! shell npm test --watch",
            "allow shell npm test",
        ),
        (
            "npm run build",
            "allow! shell npm run build",
            "allow shell npm run build",
        ),
        (
            "cargo build --release",
            "allow! shell cargo build --release",
            "allow shell cargo build",
        ),
        (
            r#"git commit -m "a b""#,
            r#"allow! shell git commit -m "a b""#,
            "allow shell git commit",
        ),
    ] {
        rows.row(&S::auto(), a, &format!("JUDGE; offer:{auto}"));
        rows.row(&S::ask(), a, &format!("offer:{ask}"));
    }
    for a in [
        "git status",
        "make",
        "ls",
        "cd src",
        "npm run",
        "find . -name x",
        "npm.cmd test",
        "NPM test",
    ] {
        rows.row(&S::auto(), a, &format!("JUDGE; offer:allow! shell {a}"));
    }
    for a in ["rm build/out.txt", ":"] {
        rows.row(&S::auto(), a, &format!("JUDGE; offer:allow! shell {a}"));
        let auto = S::auto().raw(a).v.offer;
        let ask = S::ask().raw(a).v.offer;
        if auto != ask {
            rows.fail(format!("{a}: Auto offer {auto:?}, Ask offer {ask:?}"));
        }
    }
    if let Some(o) = S::auto().raw(r#"git commit -m "a b""#).v.offer {
        let want = RulePattern::Shell {
            command: "git".into(),
            args: vec!["commit".into(), "-m".into(), "a b".into()],
            exact: true,
        };
        if o.pattern != want {
            rows.fail(format!("git commit offer {:?}", o.pattern));
        }
    }
    let exact = S::auto().r(&["u-e=allow! shell npm test"]);
    rows.row(&exact, "npm test --watch", "JUDGE; ev[]");
    rows.row(
        &exact.clone().mode(svapna_policy::Mode::Ask),
        "npm test --watch",
        "ask",
    );
    rows.done();
}

/// T-A1-50: no offer.
#[test]
fn t_a1_50_no_offer() {
    let mut rows = Rows::new();
    let t = S::auto().p(P::T);
    rows.rows(
        &t,
        &[
            "npx tsc",
            "python tools/x.py",
            "./x.sh",
            "git --no-pager log",
            "npm test | tee x",
            "npm test > out.txt",
            "npm test 2>&1",
            "time npm test",
            "(npm test)",
            "npm test; npm test",
            "[[ -f x ]]",
            "dotnet build",
            "java -jar x.jar",
            "pnpx x",
        ],
        "JUDGE; offer:none",
    );
    rows.row(
        &S::auto().r(&["u-npm=allow shell npm test"]),
        "npm test",
        "JUDGE; offer:none; ev[u-npm]",
    );
    rows.row(
        &S::auto().r(&["u-ro=allow read C:/other/**"]),
        r"read:O\a.txt",
        "JUDGE; offer:none; ev[u-ro]",
    );
    rows.row(&S::auto(), "python x.py", "ASK-HS; offer:none");
    rows.row(&S::auto(), "cat < /c/other/a.txt", "ASK; offer:none");
    rows.row(
        &S::auto().r(&["u-el=allow read /.env.local"]),
        r"read:W\.env.local",
        "ASK; offer:none; ev[u-el]",
    );
    rows.rows(
        &S::auto(),
        &[r"write:W\src\new.rs", r"read:W\src\main.rs", "> out.txt"],
        "ALLOW; offer:none",
    );
    rows.rows(
        &S::auto(),
        &["cat .env", r"write:W\.git\config"],
        "DENY; offer:none",
    );
    rows.row(
        &S::auto().r(&["u-cp=ask shell cargo publish"]),
        "cargo publish",
        "ASK[userAsk]; offer:none",
    );
    rows.done();
}

/// T-A1-51: file drafts.
#[test]
fn t_a1_51_file_drafts() {
    let mut rows = Rows::new();
    for (a, o) in [
        (r"read:O\a.txt", "allow read C:/other/a.txt"),
        (r"read:W\link\a.txt", "allow read C:/other/a.txt"),
        (
            r"read:C:\Users\me\notes.txt",
            "allow read C:/Users/me/notes.txt",
        ),
    ] {
        rows.row(&S::auto(), a, &format!("ASK; offer:{o}"));
        let auto = S::auto().raw(a).v.offer;
        let ask = S::ask().raw(a).v.offer;
        if auto != ask {
            rows.fail(format!("{a}: Auto offer {auto:?}, Ask offer {ask:?}"));
        }
    }
    let added = S::auto().r(&["u-o=allow read C:/other/a.txt"]);
    rows.row(&added, r"read:O\a.txt", "JUDGE[autoJudge/ro]; ev[u-o]");
    rows.row(
        &added.clone().mode(svapna_policy::Mode::Ask),
        r"read:O\a.txt",
        "allow[userAllow:u-o]",
    );
    rows.row(&added, r"read:O\b.txt", "ASK[outsideWorkspace/ro]; ev[]");
    rows.rows(
        &S::auto(),
        &[r"write:W\src\new.rs", r"write:O\x.txt"],
        "offer:none",
    );
    rows.done();
}
