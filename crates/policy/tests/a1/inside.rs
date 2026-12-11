//! A1-A8: reads and edits inside the clone (T-A1-41, T-A1-42).

use svapna_policy::Mode;

use crate::harness::{Rows, S};

/// T-A1-41: inside the clone.
#[test]
fn t_a1_41_inside_the_clone() {
    let mut rows = Rows::new();
    let rb = S::auto();
    for (a, f) in [
        (r"read:W\src\main.rs", r"W\src\main.rs"),
        (r"read:W\.git\config", r"W\.git\config"),
        (r"read:D:\j\src\main.rs", r"W\src\main.rs"),
        (r"read:W\BUILD-~1.SH", r"W\build-script.sh"),
    ] {
        rows.row(&rb, a, &format!("ALLOW[exactly[insideWorkspace/ri@{f}]]"));
    }
    rows.row(&rb, "read:W", "ALLOW[insideWorkspace/ri]");
    for (a, f) in [
        (r"write:W\src\new.rs", r"W\src\new.rs"),
        (r"write:W\.gitignore", r"W\.gitignore"),
        (r"write:W\newdir\x.rs", r"W\newdir\x.rs"),
        (r"write:W\inlink\new.rs", r"W\src\new.rs"),
        (r"write:C:\w\C1~1\src\new.rs", r"W\src\new.rs"),
    ] {
        rows.row(
            &rb,
            a,
            &format!("ALLOW[exactly[insideWorkspace/wi^allow@{f}]]; offer:none"),
        );
    }
    rows.row(
        &S::ask(),
        r"write:W\src\new.rs",
        "offer:allow write /src/new.rs",
    );
    rows.row(
        &rb,
        r"write:W\link\new.txt",
        r"ASK-HS[outsideWorkspace/wo@O\new.txt]",
    );
    rows.row(
        &S::auto().r(&["u-g=ask write src/gen/**"]),
        r"write:W\src\gen\a.rs",
        "ASK[userAsk:u-g]; offer:none",
    );
    rows.row(
        &S::auto().r(&["u-el=allow read /.env.local"]),
        r"read:W\.env.local",
        "ASK[secretFile/sf]; ev[u-el]",
    );
    rows.row(
        &S::auto().r(&["u-src=allow write src/**"]),
        r"write:W\src\new.rs",
        r"ALLOW[exactly[insideWorkspace/wi@W\src\new.rs]]; ev[u-src]; no:userAllow",
    );
    rows.row(
        &S::auto().r(&["u-rs=allow read src/**"]),
        r"read:W\src\main.rs",
        "ALLOW[insideWorkspace/ri]; ev[u-rs]",
    );
    rows.rows(
        &rb,
        &[r"write:W\.env", r"write:W\sub\.git", r"write:W\hl.sh"],
        "DENY",
    );
    rows.row(
        &S::auto().mode(Mode::AcceptEdits),
        r"write:W\src\new.rs",
        "allow[acceptEdits]",
    );
    rows.done();
}

/// T-A1-42: bare redirects and word-less commands (Q3 as written).
#[test]
fn t_a1_42_bare_redirects() {
    let mut rows = Rows::new();
    let s = S::auto();
    rows.row(
        &s,
        "> out.txt",
        r"ALLOW[exactly[insideWorkspace/wi@W\out.txt]]",
    );
    rows.row(
        &s,
        ">> src/main.rs",
        r"ALLOW[exactly[insideWorkspace/wi@W\src\main.rs]]",
    );
    rows.row(&s, "> /c/other/f", "ASK-HS[outsideWorkspace/wo]");
    rows.row(&s, "> .env", "DENY[secretFile]");
    rows.row(&s, "> .git/x", "DENY[gitFolder]");
    rows.rows(
        &s,
        &["> /dev/null", "2>&1", "< src/main.rs"],
        "ASK-HS; total=0",
    );
    rows.row(&s, "< /c/other/a.txt", "ASK[outsideWorkspace/ro]");
    rows.done();
}
