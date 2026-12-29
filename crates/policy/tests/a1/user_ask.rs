//! A1-A4 and A1-A16: user ask rules and reasons that add up (T-A1-15, T-A1-16, T-A1-73).

use crate::harness::{P, Rows, S};

fn cargo() -> S {
    S::auto().r(&["u-cp=ask shell cargo publish", "u-cargo=allow shell cargo"])
}

/// T-A1-15: a user ask rule over an allow rule.
#[test]
fn t_a1_15_user_ask_over_allow() {
    let mut rows = Rows::new();
    let s = cargo();
    rows.rows(
        &s,
        &[
            "cargo publish",
            "cargo publish --dry-run",
            "cargo --verbose publish",
        ],
        "ASK[userAsk:u-cp]; offer:none; ev[u-cargo]",
    );
    rows.row(&s, "echo cargo publish", "ASK[userAsk:u-cp]; offer:none");
    rows.row(
        &s,
        "cargo build",
        "JUDGE[autoJudge/sd@cargo build]; ev[u-cargo]; offer:none",
    );
    rows.done();
}

/// T-A1-15 (H2): a user ask hit beside a hard stop in another unit is a hard stop.
#[test]
fn t_a1_15_user_ask_beside_a_hard_stop() {
    let mut rows = Rows::new();
    rows.row(
        &cargo(),
        "cargo publish && rm -rf /c/other",
        r"ASK-HS[userAsk:u-cp, outsideWorkspace/opa@O]; ev[u-cargo]; offer:none",
    );
    rows.row(
        &cargo(),
        "ps:cargo publish",
        "ASK-HS[userAsk:u-cp, powershell]; offer:none",
    );
    rows.done();
}

/// T-A1-16: user ask rules against every later step.
#[test]
fn t_a1_16_user_ask_against_later_steps() {
    let mut rows = Rows::new();
    rows.row(
        &S::auto().r(&["ask shell python", "allow shell python"]),
        "python -c 1",
        "ASK-HS[userAsk, notFullyParsed]",
    );
    rows.row(
        &S::auto().r(&["ask read C:/other/**"]),
        r"read:O\a.txt",
        "ASK[userAsk]; offer:none",
    );
    rows.row(
        &S::auto().r(&["ask read C:/other/**", "u-ro=allow read C:/other/**"]),
        r"read:O\a.txt",
        "ASK[userAsk]; ev[u-ro]; offer:none",
    );
    rows.row(
        &S::auto().r(&["ask read docs/**"]),
        r"read:W\docs\a.md",
        "ASK[userAsk]",
    );
    rows.row(
        &S::auto().r(&["ask write *.lock"]),
        "cp x Cargo.lock",
        "ASK[userAsk]",
    );
    rows.row(
        &S::auto().r(&["ask shell npm test"]),
        "npm test",
        "ASK[userAsk]; offer:none",
    );
    rows.row(
        &S::auto().r(&["ask shell ./build.sh"]).p(P::F),
        "./build.sh",
        "ASK-HS[userAsk, unpinnedRun]",
    );
    rows.row(
        &S::auto().r(&["ask read /.env"]),
        "cat .env",
        "DENY[secretFile]",
    );
    rows.row(
        &S::auto().r(&["ask shell git push", "deny shell git push"]),
        "git push",
        "DENY[userDeny]",
    );
    rows.done();
}

/// T-A1-16: a user ask rule and an O3 stop on the same unit list both reasons, a hard stop (O2, H2).
#[test]
fn t_a1_16_user_ask_and_o3_on_one_unit() {
    let mut rows = Rows::new();
    rows.row(
        &S::auto().r(&["ask write C:/other/**"]),
        r"write:O\x.txt",
        "ASK-HS[userAsk, outsideWorkspace/wo]",
    );
    rows.row(
        &S::auto().r(&["ask write C:/**/*.lock"]),
        "cp x /c/other/Cargo.lock",
        "ASK-HS[userAsk, outsideWorkspace/opa]",
    );
    rows.done();
}

/// T-A1-73: reasons add up after O1 (A1-A16, O1, O2, S2, H2).
#[test]
fn t_a1_73_reasons_add_up() {
    let mut rows = Rows::new();
    rows.row(
        &S::auto().r(&["u-env=allow write C:/other/.env"]),
        r"write:O\.env",
        r"ASK-HS[secretFile/sf^ask, outsideWorkspace/wo@O\.env]; offer:none; ev[u-env]",
    );
    rows.row(
        &S::auto().r(&["ask write C:/other/**"]),
        r"write:O\x.txt",
        r"ASK-HS[exactly[userAsk, outsideWorkspace/wo@O\x.txt]]; offer:none",
    );
    rows.row(
        &S::auto().r(&["ask shell ./build.sh"]).p(P::F),
        "./build.sh",
        r"ASK-HS[exactly[userAsk, unpinnedRun@W\build.sh]]; offer:none; calls{W\build.sh}",
    );
    rows.row(
        &S::auto().r(&["ask shell ./build.sh"]).p(P::T),
        "./build.sh",
        "ASK[exactly[userAsk]]; offer:none",
    );
    rows.row(
        &S::auto().r(&["deny shell ./build.sh"]).p(P::F),
        "./build.sh",
        r"DENY[userDeny, unpinnedRun@W\build.sh]",
    );
    rows.done();
}
