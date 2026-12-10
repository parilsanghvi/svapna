//! A1-A12, A1-A13, A1-A15 and the other cases (T-A1-52 to T-A1-54, T-A1-58 to T-A1-68).

use std::fmt::Write as _;
use std::process::Command;
use std::time::{Duration, Instant};

use svapna_policy::{Engine, Input, KnownRun, Mode, ReasonKind, RuleSet};

use crate::fixtures::parse_rule;
use crate::fuzz::DOC;
use crate::harness::{Fsv, Kp, P, Rows, S, action, build_fs, shipped, switches};

/// T-A1-52: when `hardStop` is true.
#[test]
fn t_a1_52_when_hard_stop_is_true() {
    let mut rows = Rows::new();
    let rb = S::auto();
    let cp = S::auto().r(&["u-cp=ask shell cargo publish"]);
    rows.rows(
        &rb,
        &[
            "cat .env",
            "cat .env > /c/other/f",
            "bash -c 'cat .env'",
            r"read:W\hl.sh",
            r"write:W\.git\config",
        ],
        "DENY",
    );
    rows.row(&cp, "cargo publish", "ASK[userAsk]");
    rows.rows(&rb, &[r"read:O\a.txt", "cat < /c/other/a.txt"], "ASK");
    rows.row(
        &S::auto().r(&["u-el=allow read /.env.local"]),
        r"read:W\.env.local",
        "ASK; ev[u-el]",
    );
    rows.row(&rb, "npm test", "JUDGE");
    rows.row(&rb, r"write:W\src\new.rs", "ALLOW");
    rows.row(&rb, "cat < /c/other/a.txt; rm -rf /c/other", "ASK-HS");
    rows.row(&cp, "cargo publish && cp x .git/x", "ASK-HS");
    rows.row(&rb, "cat hl.sh", "ASK-HS[hardLink/hl^ask]");
    rows.row(&rb, "", "ASK-HS");
    for m in [Mode::Ask, Mode::AcceptEdits] {
        rows.rows(
            &rb.clone().mode(m),
            &[
                "",
                "cat hl.sh",
                "rm -rf /c/other",
                "cargo publish && cp x .git/x",
            ],
            "",
        );
    }
    rows.done();
}

/// T-A1-53: empty and comment-only commands (Q11 as written).
#[test]
fn t_a1_53_empty_and_comment_only() {
    let mut rows = Rows::new();
    let empty = ["", "   ", "\n\n", "# hi", "# only a comment"];
    rows.rows(
        &S::auto(),
        &empty,
        "ASK-HS; total=0; offer:none; no:autoJudge",
    );
    rows.row(&S::auto(), ":", "JUDGE; AJ(1); offer:allow! shell :");
    rows.row(&S::auto(), ";", "ASK-HS[notFullyParsed]");
    rows.row(&S::auto(), "ps:", "ASK-HS[powershell]");
    for m in [Mode::Ask, Mode::AcceptEdits] {
        rows.rows(&S::auto().mode(m), &empty, "ask; fp; offer:none");
        rows.rows(&S::auto().mode(m), &[":", ";", "ps:"], "");
    }
    rows.done();
}

/// T-A1-54: switches and the predicate in each mode.
#[test]
fn t_a1_54_switches_and_the_predicate() {
    let mut rows = Rows::new();
    let kp = P::except(&[r"W\build.sh"]);
    let b = |o, m, p: &P| {
        S::auto()
            .r(&["u-b=allow shell ./build.sh"])
            .opts(o)
            .mode(m)
            .p(p.clone())
    };
    let ask_on = switches(true, false);
    let both = switches(true, true);
    let a = "./build.sh";
    rows.row(&b(shipped(), Mode::Ask, &kp), a, "allow[userAllow:u-b]");
    rows.row(
        &b(ask_on, Mode::Ask, &kp),
        a,
        r"ask[scriptChanged@W\build.sh]; offer:none",
    );
    rows.row(&b(ask_on, Mode::Ask, &P::T), a, "allow[userAllow]");
    rows.row(&b(both, Mode::Ask, &P::None), a, "allow");
    rows.row(&b(ask_on, Mode::AcceptEdits, &kp), a, "allow");
    rows.row(&b(both, Mode::AcceptEdits, &kp), a, "ask[scriptChanged]");
    rows.row(
        &b(shipped(), Mode::Auto, &kp),
        a,
        r"ASK-HS[unpinnedRun@W\build.sh]; ev[u-b]; no:scriptChanged",
    );
    rows.row(
        &b(both, Mode::Auto, &P::None),
        a,
        "ASK-HS[unpinnedRun]; ev[u-b]",
    );
    rows.row(&b(shipped(), Mode::Auto, &P::T), a, "JUDGE; ev[u-b]");
    let json = |s: &S| serde_json::to_string(&s.raw(a).v).expect("json");
    if json(&b(shipped(), Mode::Auto, &kp)) != json(&b(both, Mode::Auto, &kp)) {
        rows.fail("switch on for both, auto, KP: not byte-equal to shipped".to_owned());
    }
    if json(&b(shipped(), Mode::Auto, &P::T)) != json(&b(both, Mode::Auto, &P::T)) {
        rows.fail("auto, KP-T: shipped and both not byte-equal".to_owned());
    }
    rows.row(
        &S::ask()
            .opts(ask_on)
            .r(&["u-m=allow shell python missing.py"])
            .p(P::F),
        "python missing.py",
        "allow; calls{}",
    );
    rows.done();
}

/// T-A1-58: outside paths P2.1 A1 doesn't spot go to the judge.
#[test]
fn t_a1_58_best_effort_spotting() {
    let mut rows = Rows::new();
    let s = S::auto();
    rows.rows(
        &s,
        &[
            "dd if=a of=/c/other/x",
            "tar -C/c/other -xf a.tar",
            "curl -o/c/other/f https://example.com",
            "dd if=/c/other/a.txt of=x",
        ],
        "JUDGE; AJ(1); no:outsideWorkspace",
    );
    rows.rows(
        &s,
        &[
            "tar -C /c/other -xf a.tar",
            "curl -o /c/other/f https://example.com",
            "curl --output=/c/other/f https://example.com",
            "curl --output /c/other/f https://example.com",
            "cp --target-directory=/c/other a.tar",
        ],
        "ASK-HS[outsideWorkspace/opa]",
    );
    let a = "git -C/c/other status";
    let ask = S::ask().raw(a).v;
    let o3 = ask.reasons.iter().any(|r| {
        r.kind == ReasonKind::NotFullyParsed
            || r.rule_id.as_deref() == Some("builtin:outside-path-ask")
    });
    rows.row(&s, a, if o3 { "ASK-HS" } else { "JUDGE" });
    rows.done();
}

/// T-A1-59: combining compound commands.
#[test]
fn t_a1_59_combining_compounds() {
    let mut rows = Rows::new();
    let rb = S::auto();
    let cp = S::auto().r(&["u-cp=ask shell cargo publish"]);
    rows.row(&rb, "cargo build; cat .env", "DENY");
    rows.row(
        &rb,
        "cargo build && rm -rf /c/other",
        "ASK-HS[autoJudge/sd@cargo build]",
    );
    rows.row(
        &rb,
        "cargo build && cat < /c/other/a.txt",
        "ASK[outsideWorkspace/ro]; AJ(2)",
    );
    rows.row(
        &S::auto().r(&["u-ro=allow read C:/other/**"]),
        "cargo build && cat < /c/other/a.txt",
        "JUDGE; ev[u-ro]",
    );
    rows.row(&rb, "cat < /c/other/a.txt && ls ~/.svapna", "ASK-HS");
    rows.row(&cp, "cargo publish && npm test", "ASK[userAsk]");
    rows.row(&cp, "cargo publish && cat .env", "DENY");
    rows.row(&rb, "git status | python -c 1", "ASK-HS[notFullyParsed]");
    rows.row(&rb, "echo x > out.txt && cat src/main.rs", "JUDGE; AJ(2)");
    rows.row(
        &rb.clone().p(P::T),
        "./build.sh && cargo build",
        "JUDGE; AJ(2)",
    );
    rows.done();
}

/// The setups the probe evaluates every document string under.
fn probe_setups() -> Vec<S> {
    vec![
        S::auto(),
        S::auto().p(P::T),
        S::auto().p(P::F),
        S::auto().p(P::Rand(7)),
        S::auto().fs(Fsv::Fold).p(P::T).r(&[
            "u-npm=allow shell npm test",
            "u-ro=allow read C:/other/**",
            "u-cp=ask shell cargo publish",
        ]),
    ]
}

fn probe_json() -> String {
    let mut out = String::new();
    for s in probe_setups() {
        for a in DOC {
            let _ = writeln!(
                out,
                "{a:?} {}",
                serde_json::to_string(&s.raw(a).v).expect("json")
            );
        }
        for f in [
            r"read:O\a.txt",
            r"read:W\.env.local",
            r"write:W\src\new.rs",
            r"write:O\x.txt",
        ] {
            let _ = writeln!(
                out,
                "{f:?} {}",
                serde_json::to_string(&s.raw(f).v).expect("json")
            );
        }
    }
    out
}

/// Run by T-A1-60 and T-A1-67 in a child process: prints the probe verdicts.
#[test]
fn a1_probe_print() {
    if std::env::var_os("SVAPNA_A1_PROBE").is_some() {
        print!("PROBE-BEGIN\n{}PROBE-END\n", probe_json());
    }
}

fn child_probe(vars: &[(&str, &str)], dir: Option<&std::path::Path>) -> String {
    let exe = std::env::current_exe().expect("test binary path");
    let mut cmd = Command::new(exe);
    cmd.args([
        "--exact",
        "other::a1_probe_print",
        "--nocapture",
        "--test-threads=1",
    ])
    .env("SVAPNA_A1_PROBE", "1");
    for (k, v) in vars {
        cmd.env(k, v);
    }
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    let out = cmd.output().expect("child test process runs");
    assert!(
        out.status.success(),
        "child failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let start = text.find("PROBE-BEGIN\n").expect("probe start") + "PROBE-BEGIN\n".len();
    let end = text.find("PROBE-END").expect("probe end");
    text[start..end].to_owned()
}

/// T-A1-60: 50 evaluations in one process and one in a second process give byte-equal JSON, each with fresh FR and KP.
#[test]
fn t_a1_60_determinism_with_predicate_answers() {
    let _heavy = crate::support::fuzz_guard();
    let first = probe_json();
    for _ in 0..50 {
        assert_eq!(probe_json(), first);
    }
    assert_eq!(child_probe(&[], None), first);
}

/// T-A1-67 [U]: T-P2.1-056's method in Auto: other environment values and folder give the same verdicts.
#[test]
fn t_a1_67_reads_nothing_from_the_process() {
    let _heavy = crate::support::fuzz_guard();
    let here = probe_json();
    let child = child_probe(
        &[
            ("HOME", r"D:\evil"),
            ("USERPROFILE", r"D:\evil"),
            ("SVAPNA_HOME", r"C:\w\c1"),
            ("PATH", "."),
            ("GIT_DIR", "x"),
        ],
        Some(&std::env::temp_dir()),
    );
    assert_eq!(here, child);
}

/// T-A1-61 [U]: reason shapes and rule ids.
#[test]
fn t_a1_61_reason_shapes() {
    let mut rows = Rows::new();
    let s = S::auto();
    for a in [
        "npm test",
        "time npm test",
        "git commit -m \"a b\"",
        "cd src && cargo build",
        "npm test | tee log.txt",
    ] {
        let v = s.raw(a).v;
        for (r, c) in v
            .reasons
            .iter()
            .filter(|r| r.kind == ReasonKind::AutoJudge)
            .zip(
                v.shell
                    .iter()
                    .flat_map(|x| &x.commands)
                    .filter(|c| !c.words.is_empty()),
            )
        {
            if r.rule_id.as_deref() != Some("builtin:shell-default")
                || r.path.as_deref() != Some(c.words.join(" ").as_str())
            {
                rows.fail(format!("{a}: O6 reason {r:?} for words {:?}", c.words));
            }
        }
    }
    rows.row(
        &S::auto().r(&["u-ro=allow read C:/other/**"]),
        r"read:W\link\a.txt",
        r"JUDGE[exactly[autoJudge/ro@O\a.txt]]; ev[u-ro]",
    );
    rows.row(
        &S::auto().p(P::F),
        "./python tools/x.py",
        r"ASK-HS[unpinnedRun@W\python, unpinnedRun@W\tools\x.py]",
    );
    for (a, r) in [
        ("ls ~/.svapna", "alwaysAsk/sha"),
        ("echo x > /c/other/f", "outsideWorkspace/wo"),
        ("cat /c/other/a.txt", "outsideWorkspace/opa"),
        ("cp x .git/hooks/pre-commit", "gitFolder/gpa"),
        ("cat hl.sh", "hardLink/hl"),
        (r"read:W\src\main.rs", "insideWorkspace/ri"),
        (r"write:W\src\new.rs", "insideWorkspace/wi"),
    ] {
        rows.row(&s, a, &format!("has:{r}"));
    }
    rows.row(
        &S::auto().r(&["u-el=allow read /.env.local"]),
        r"read:W\.env.local",
        "ASK[secretFile/sf]; ev[u-el]",
    );
    for v in [
        S::auto().p(P::F).raw("./build.sh").v,
        S::auto().raw("python missing.py").v,
    ] {
        for r in v
            .reasons
            .iter()
            .filter(|r| r.kind == ReasonKind::UnpinnedRun)
        {
            if r.rule_id.is_some() {
                rows.fail(format!("unpinnedRun with a rule id: {r:?}"));
            }
        }
    }
    rows.done();
}

/// T-A1-62's golden rows: label, rules, predicate, action and the pinned Auto verdict JSON.
fn t62() -> Vec<(
    &'static str,
    Vec<&'static str>,
    P,
    &'static str,
    &'static str,
)> {
    vec![
        (
            "a",
            vec!["u-npm=allow shell npm test"],
            P::None,
            "npm test",
            G_A,
        ),
        ("b", vec![], P::None, "npm test", G_B),
        ("c", vec![], P::F, "./build.sh", G_C),
        ("d", vec![], P::None, r"read:O\a.txt", G_D),
        ("e", vec![], P::None, "cat < /c/other/a.txt", G_E),
        ("f", vec![], P::None, "", G_F),
        ("g", vec![], P::None, "cat .env", G_G),
        ("h", vec![], P::None, r"write:W\src\new.rs", G_H),
        (
            "i",
            vec!["u-ro=allow read C:/other/**"],
            P::None,
            r"read:O\a.txt",
            G_I,
        ),
        ("j", vec![], P::F, "./python tools/x.py", G_J),
        ("k", vec![], P::T, "bun run x.ts", G_K),
    ]
}

const G_A: &str = r#"{"decision":"judge","reasons":[{"kind":"autoJudge","decision":"judge","ruleId":"builtin:shell-default","path":"npm test"}],"shell":{"fullyParsed":true,"issues":[],"commands":[{"words":["npm","test"],"pathArguments":["C:\\w\\c1\\test"],"writeTargets":[],"runsFile":null}]},"offer":null,"evidence":["0190a000-0000-7000-8000-945fab6db964"]}"#;
const G_B: &str = r#"{"decision":"judge","reasons":[{"kind":"autoJudge","decision":"judge","ruleId":"builtin:shell-default","path":"npm test"}],"shell":{"fullyParsed":true,"issues":[],"commands":[{"words":["npm","test"],"pathArguments":["C:\\w\\c1\\test"],"writeTargets":[],"runsFile":null}]},"offer":{"class":"shell","pattern":{"kind":"shell","command":"npm","args":["test"],"exact":true}}}"#;
const G_C: &str = r#"{"decision":"ask","reasons":[{"kind":"unpinnedRun","decision":"ask","ruleId":null,"path":"C:\\w\\c1\\build.sh"}],"shell":{"fullyParsed":true,"issues":[],"commands":[{"words":["./build.sh"],"pathArguments":[],"writeTargets":[],"runsFile":"C:\\w\\c1\\build.sh","runFiles":["C:\\w\\c1\\build.sh"]}]},"offer":null,"hardStop":true}"#;
const G_D: &str = r#"{"decision":"ask","reasons":[{"kind":"outsideWorkspace","decision":"ask","ruleId":"builtin:read-outside","path":"C:\\other\\a.txt"}],"shell":null,"offer":{"class":"read","pattern":{"kind":"path","glob":"C:/other/a.txt"}}}"#;
const G_E: &str = r#"{"decision":"ask","reasons":[{"kind":"outsideWorkspace","decision":"ask","ruleId":"builtin:read-outside","path":"C:\\other\\a.txt"},{"kind":"autoJudge","decision":"judge","ruleId":"builtin:shell-default","path":"cat"}],"shell":{"fullyParsed":true,"issues":[],"commands":[{"words":["cat"],"pathArguments":[],"writeTargets":[],"runsFile":null,"readTargets":["C:\\other\\a.txt"]}]},"offer":null}"#;
const G_F: &str = r#"{"decision":"ask","reasons":[],"shell":{"fullyParsed":true,"issues":[],"commands":[]},"offer":null,"hardStop":true}"#;
const G_G: &str = r#"{"decision":"deny","reasons":[{"kind":"secretFile","decision":"deny","ruleId":"builtin:secret-files","path":".env"},{"kind":"secretFile","decision":"deny","ruleId":"builtin:secret-files","path":"C:\\w\\c1\\.env"}],"shell":{"fullyParsed":true,"issues":[],"commands":[{"words":["cat",".env"],"pathArguments":["C:\\w\\c1\\.env"],"writeTargets":[],"runsFile":null}]},"offer":null}"#;
const G_H: &str = r#"{"decision":"allow","reasons":[{"kind":"insideWorkspace","decision":"allow","ruleId":"builtin:write-inside","path":"C:\\w\\c1\\src\\new.rs"}],"shell":null,"offer":null}"#;
const G_I: &str = r#"{"decision":"judge","reasons":[{"kind":"autoJudge","decision":"judge","ruleId":"builtin:read-outside","path":"C:\\other\\a.txt"}],"shell":null,"offer":null,"evidence":["0190a000-0000-7000-8000-dfe5bcda2560"]}"#;
const G_J: &str = r#"{"decision":"ask","reasons":[{"kind":"unpinnedRun","decision":"ask","ruleId":null,"path":"C:\\w\\c1\\python"},{"kind":"unpinnedRun","decision":"ask","ruleId":null,"path":"C:\\w\\c1\\tools\\x.py"}],"shell":{"fullyParsed":true,"issues":[],"commands":[{"words":["./python","tools/x.py"],"pathArguments":["C:\\w\\c1\\tools\\x.py"],"writeTargets":[],"runsFile":"C:\\w\\c1\\tools\\x.py","runFiles":["C:\\w\\c1\\python","C:\\w\\c1\\tools\\x.py"]}]},"offer":null,"hardStop":true}"#;
const G_K: &str = r#"{"decision":"judge","reasons":[{"kind":"autoJudge","decision":"judge","ruleId":"builtin:shell-default","path":"bun run x.ts"}],"shell":{"fullyParsed":true,"issues":[],"commands":[{"words":["bun","run","x.ts"],"pathArguments":["C:\\w\\c1\\run","C:\\w\\c1\\x.ts"],"writeTargets":[],"runsFile":"C:\\w\\c1\\x.ts","runFiles":["C:\\w\\c1\\x.ts"]}]},"offer":null}"#;

/// T-A1-62: Auto verdict goldens, pinned at automation and reviewed.
#[test]
fn t_a1_62_auto_verdict_goldens() {
    let mut fails = Vec::new();
    for (label, rules, p, a, golden) in t62() {
        let got = serde_json::to_string(&S::auto().r(&rules).p(p).raw(a).v).expect("json");
        if got != golden {
            fails.push(format!(
                "({label}) {a:?}:\n  got    {got}\n  golden {golden}"
            ));
        }
    }
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}

/// T-A1-63: a realistic clone location.
#[test]
fn t_a1_63_realistic_clone_location() {
    let mut rows = Rows::new();
    let s = S::auto().ctx("A-SVWT");
    rows.rows(
        &s,
        &[
            "cat src/main.rs",
            "cat ~/svwt/abcd1234/src/main.rs",
            "echo svwt",
        ],
        "JUDGE",
    );
    rows.row(
        &s,
        "rm -rf ..",
        r"ASK-HS[outsideWorkspace/opa@C:\Users\me\svwt]; no:alwaysAsk",
    );
    rows.rows(&s, &["rm -rf ../..", "ls ~"], "ASK-HS[alwaysAsk/sha]");
    rows.row(&s, "cat ../efgh5678/x", "ASK-HS[outsideWorkspace/opa]");
    rows.row(
        &s,
        r"write:C:\Users\me\svwt\efgh5678\x",
        "ASK-HS[outsideWorkspace/wo]",
    );
    rows.row(&s, r"write:W\src\new.rs", "ALLOW");
    rows.done();
}

/// T-A1-64: a non-default svapna home and start folder.
#[test]
fn t_a1_64_other_home_and_start_folder() {
    let mut rows = Rows::new();
    let h2 = S::auto().ctx("A-H2");
    rows.rows(
        &h2,
        &["ls D:/data/svhome", "echo svhome", "ls D:/data"],
        "ASK-HS[alwaysAsk/sha]",
    );
    rows.row(
        &h2,
        "ls ~/.svapna",
        "ASK-HS[outsideWorkspace/opa]; no:alwaysAsk",
    );
    rows.row(&h2, "echo .svapna", "JUDGE");
    rows.row(&h2, r"read:D:\data\svhome\config.toml", "DENY[svapnaHome]");
    let src = S::auto().ctx("A-SRC");
    rows.rows(&src, &["cat main.rs", "cat ../README.md"], "JUDGE");
    rows.row(
        &src,
        "cat ../../../other/a.txt",
        r"ASK-HS[outsideWorkspace/opa@O\a.txt]",
    );
    rows.row(
        &src.clone().p(P::T),
        "python ../tools/x.py",
        r"JUDGE; calls{W\tools\x.py}",
    );
    rows.row(&src, "python x.py", r"ASK-HS[unpinnedRun@W\src\x.py]");
    rows.row(
        &src,
        "read:main.rs",
        r"ALLOW[insideWorkspace/ri@W\src\main.rs]",
    );
    rows.done();
}

/// T-A1-65: a workspace under the temp folder.
#[test]
fn t_a1_65_workspace_under_temp() {
    let mut rows = Rows::new();
    let s = S::auto().ctx("A-TMPWS");
    rows.rows(
        &s,
        &["cat /tmp/ws/x", "echo x > /tmp/ws/x"],
        "ASK-HS[notFullyParsed]",
    );
    rows.row(
        &s.clone().p(P::T),
        "cd /tmp/ws && ./x.sh",
        "ASK-HS[notFullyParsed]; calls{}",
    );
    rows.row(&s, "cat x", "JUDGE");
    rows.row(
        &s,
        "echo x > /c/Users/me/AppData/Local/Temp/ws/x",
        "JUDGE; has:insideWorkspace/wi",
    );
    rows.row(&s, r"write:T\ws\x", "ALLOW[insideWorkspace/wi]");
    rows.done();
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The merge base with main, else the goldens' first commit (made on main before A1's code).
fn base() -> String {
    for r in ["origin/main", "main"] {
        if let Some(b) = git(&["merge-base", "HEAD", r]) {
            return b.trim().to_owned();
        }
    }
    let added = git(&[
        "log",
        "--diff-filter=A",
        "--format=%H",
        "--",
        "crates/policy/tests/fixtures/a1/manifest.txt",
    ])
    .expect("git log");
    added
        .lines()
        .last()
        .expect("the goldens' first commit")
        .to_owned()
}

fn tracked(ext: &str) -> Vec<String> {
    git(&["ls-files", &format!("*.{ext}")])
        .expect("git ls-files")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// T-A1-66 [S]: `Judge` can't reach the wire in A1; the agent edits are only `known_run: None`.
#[test]
fn t_a1_66_static_checks() {
    let mut fails = Vec::new();
    for f in tracked("rs") {
        let text = std::fs::read_to_string(root().join(&f)).unwrap_or_default();
        if !f.starts_with("crates/policy/") && text.contains("Mode::Auto") {
            fails.push(format!("{f} names Mode::Auto"));
        }
    }
    for f in tracked("rs")
        .into_iter()
        .chain(tracked("md"))
        .filter(|f| f.starts_with("crates/"))
    {
        let text = std::fs::read_to_string(root().join(&f)).unwrap_or_default();
        if text.contains(OLD_TRAIT) || text.contains(OLD_FIELD) {
            fails.push(format!("{f} names {OLD_TRAIT}"));
        }
    }
    let b = base();
    for f in AGENT_FILES {
        let text = std::fs::read_to_string(root().join(f)).expect("agent file");
        if !text.contains("known_run: None") {
            fails.push(format!("{f} does not build its input with known_run: None"));
        }
    }
    let protocol = git(&["diff", "--stat", &b, "--", "crates/protocol"]).expect("git diff");
    if !protocol.trim().is_empty() {
        fails.push(format!("crates/protocol changed: {protocol}"));
    }
    assert!(fails.is_empty(), "{fails:#?}");
}

const AGENT_FILES: [&str; 2] = [
    "crates/agent/src/permit.rs",
    "crates/agent/tests/p2_3/a_find.rs",
];

const OLD_TRAIT: &str = concat!("Changed", "ByAgent");
const OLD_FIELD: &str = concat!("changed", "_by_agent");

/// The agent crate's A1 placeholder lines, trimmed, with their diff sign: `known_run`, `Judge` as the ask path, the new reason kinds on the old wire names, and the verdict's new fields at their defaults.
const AGENT_PLACEHOLDERS: [&str; 15] = [
    concat!("-", "changed", "_by_agent: None,"),
    "+known_run: None,",
    "+hard_stop: false,",
    "+evidence: Vec::new(),",
    "-ReasonKind::DefaultAsk => PermissionReason::DefaultAsk,",
    "+ReasonKind::DefaultAsk | ReasonKind::AutoJudge => PermissionReason::DefaultAsk,",
    "-ReasonKind::ScriptChanged => PermissionReason::ScriptChanged,",
    "+ReasonKind::ScriptChanged | ReasonKind::UnpinnedRun => PermissionReason::ScriptChanged,",
    "-Decision::Ask => \"ask\",",
    "+Decision::Judge | Decision::Ask => \"ask\",",
    "-Decision::Ask => match self.ask(call, &action, verdict, &context).await? {",
    "-},",
    "+Decision::Judge | Decision::Ask => {",
    "+match self.ask(call, &action, verdict, &context).await? {",
    "+}",
];

/// T-A1-66 [S]: the agent crate's diff against the merge base holds only the placeholder lines (rustfmt's re-indented lines cancel out).
#[test]
fn t_a1_66_agent_diffs_only_placeholders() {
    let b = base();
    let diff = git(&["diff", "-U0", &b, "--", "crates/agent"]).expect("git diff");
    let changed: Vec<(char, String)> = diff
        .lines()
        .filter(|l| !l.starts_with("+++") && !l.starts_with("---"))
        .filter_map(|l| {
            let sign = l.chars().next()?;
            matches!(sign, '+' | '-').then(|| (sign, l[1..].trim().to_owned()))
        })
        .collect();
    let has = |sign: char, text: &str| changed.iter().any(|(s, t)| *s == sign && t == text);
    let fails: Vec<String> = changed
        .iter()
        .filter(|(sign, text)| {
            let moved = has(if *sign == '+' { '-' } else { '+' }, text);
            !moved && !AGENT_PLACEHOLDERS.contains(&format!("{sign}{text}").as_str())
        })
        .map(|(sign, text)| format!("{sign}{text}"))
        .collect();
    assert!(fails.is_empty(), "{fails:#?}");
}

/// T-A1-67 [S]: no hashing or file API in the crate's source; the policy crate allowlist in ci.ps1 unchanged.
#[test]
fn t_a1_67_no_io_no_new_dependency() {
    let mut fails = Vec::new();
    for f in tracked("rs")
        .into_iter()
        .filter(|f| f.starts_with("crates/policy/src/"))
    {
        let text = std::fs::read_to_string(root().join(&f)).expect("source");
        for word in [
            "sha2",
            "Sha256",
            "hash-object",
            "std::fs",
            "File::",
            "OpenOptions",
        ] {
            if text.contains(word) {
                fails.push(format!("{f} names {word}"));
            }
        }
    }
    let block = |text: &str| -> String {
        let start = text.find("$policyAllowedCrates = @(").expect("allowlist");
        let end = start + text[start..].find(')').expect("allowlist end");
        text[start..end].to_owned()
    };
    let now = std::fs::read_to_string(root().join("scripts/ci.ps1")).expect("ci.ps1");
    let then = git(&["show", &format!("{}:scripts/ci.ps1", base())]).expect("ci.ps1 at the base");
    if block(&now) != block(&then) {
        fails.push("the policy allowlist in ci.ps1 changed".to_owned());
    }
    assert!(fails.is_empty(), "{fails:#?}");
}

const RUNS: usize = 7;

fn p8_bound() -> Duration {
    if std::env::var_os("CI").is_some() {
        Duration::from_millis(500)
    } else {
        Duration::from_millis(100)
    }
}

/// Repeats `text` to `len` characters, never ending in a backslash or a space.
fn fit(text: &str, len: usize) -> String {
    let mut s: String = text.chars().cycle().take(len).collect();
    while s.ends_with(['\\', ' ']) {
        s.pop();
        s.push('a');
    }
    s
}

/// The 100 user allow rules of T-A1-68: 50 shell prefix rules matching `npm test`, 25 read and 25 write.
fn hundred_rules() -> RuleSet {
    let mut rules = Vec::new();
    for i in 0..50 {
        let spec = if i % 2 == 0 {
            "allow shell npm"
        } else {
            "allow shell npm test"
        };
        rules.push(parse_rule(&format!("u-s{i}={spec}"), i).expect("rule"));
    }
    for i in 0..25 {
        rules.push(parse_rule(&format!("u-r{i}=allow read src/d{i}/**"), i).expect("rule"));
        rules.push(parse_rule(&format!("u-w{i}=allow write out{i}/**"), i).expect("rule"));
    }
    RuleSet::new(rules)
}

fn time_once(cmd: &str, rules: &RuleSet) -> Duration {
    let s = S::auto().p(P::T);
    let ctx = s.context();
    let fs = build_fs(Fsv::A);
    let kp = Kp::new(&P::T, &ctx);
    let a = action(cmd, &ctx);
    let engine = Engine::with_options(shipped());
    let start = Instant::now();
    let v = engine.evaluate(&Input {
        action: &a,
        mode: Mode::Auto,
        rules,
        context: &ctx,
        resolver: &fs,
        known_run: Some(&kp as &dyn KnownRun),
    });
    let took = start.elapsed();
    std::hint::black_box(v);
    took
}

/// T-A1-68 [B]: T-P2.1-076's shapes and A1's in Auto with KP-T and 100 user allow rules: fastest of seven interleaved runs within P8's bound, and linear.
#[test]
fn t_a1_68_timing_in_auto() {
    let _heavy = crate::support::timing_guard();
    let rules = hundred_rules();
    let mut interleave = String::new();
    let mut i = 0;
    while interleave.len() < 100_000 {
        let _ = write!(
            interleave,
            "printf x > a{i}; cp x ./b{i}; python a{}; ",
            i + 1_000_000
        );
        i += 1;
    }
    let shapes: Vec<(&str, String)> = vec![
        ("one long word", format!("echo {}", "a".repeat(99_995))),
        ("simple commands", fit("a; ", 100_000)),
        ("pipeline", fit("a|", 100_000)),
        ("quoted words", fit("'a' ", 100_000)),
        (
            "path arguments",
            format!("cat {}", fit("src/main.rs ", 99_996)),
        ),
        ("(a) npm test", fit("npm test; ", 100_000)),
        ("(b) named elsewhere", fit(&interleave, 100_000)),
        ("(c) ./build.sh", fit("./build.sh; ", 100_000)),
        (
            "(d) 20,000 < targets",
            format!("cat {}", "< src/main.rs ".repeat(20_000)),
        ),
        (
            "(e) two run files",
            fit("./python tools/x.py; bun run x.ts; ", 100_000),
        ),
    ];
    let bound = p8_bound();
    let mut fails = Vec::new();
    for (name, cmd) in &shapes {
        let short: String = cmd.chars().take(10_000).collect();
        let (mut big, mut small) = (Duration::MAX, Duration::MAX);
        for _ in 0..RUNS {
            big = big.min(time_once(cmd, &rules));
            small = small.min(time_once(&short, &rules));
        }
        if big > bound {
            fails.push(format!("{name}: {big:?} over {bound:?}"));
        }
        let ratio = big.as_secs_f64() / small.as_secs_f64().max(1e-6);
        if ratio > 30.0 && big > Duration::from_millis(5) && *name != "(d) 20,000 < targets" {
            fails.push(format!(
                "{name}: 100k/10k ratio {ratio:.1} ({big:?} / {small:?})"
            ));
        }
    }
    assert!(fails.is_empty(), "{fails:#?}");
}
