//! A1-A2: types and serialisation (T-A1-07, T-A1-08, T-A1-10).

use serde_json::{Value, json};
use svapna_policy::{
    BUILTIN_RULES, CommandReport, Decision, Mode, ReasonKind, ShellReport, Verdict,
};

use crate::harness::{P, Rows, S};

fn needs_ord<T: Ord>(items: &mut [T]) {
    items.sort();
}

/// T-A1-07: `Allow < Judge < Ask < Deny`, and `Decision` is `Ord`.
#[test]
fn t_a1_07_decision_order() {
    use Decision::{Allow, Ask, Deny, Judge};
    assert!(Allow < Judge && Judge < Ask && Ask < Deny);
    let mut v = [Deny, Allow, Ask, Judge];
    needs_ord(&mut v);
    assert_eq!(v, [Allow, Judge, Ask, Deny]);
    assert_eq!(Allow.max(Judge), Judge);
    assert_eq!(Judge.max(Ask), Ask);
    assert_eq!(Ask.max(Deny), Deny);
}

fn verdict() -> Verdict {
    Verdict {
        decision: Decision::Judge,
        reasons: Vec::new(),
        shell: Some(ShellReport {
            fully_parsed: true,
            issues: Vec::new(),
            commands: vec![CommandReport {
                words: vec!["x".to_owned()],
                path_arguments: Vec::new(),
                write_targets: Vec::new(),
                runs_file: None,
                read_targets: Vec::new(),
                run_files: Vec::new(),
            }],
        }),
        offer: None,
        hard_stop: false,
        evidence: Vec::new(),
    }
}

/// T-A1-08: the new names round-trip, empty and false fields are omitted, explicit defaults read back, and wrong forms are rejected.
#[test]
fn t_a1_08_new_names_round_trip() {
    assert_eq!(serde_json::to_value(Mode::Auto).ok(), Some(json!("auto")));
    assert_eq!(
        serde_json::to_value(Decision::Judge).ok(),
        Some(json!("judge"))
    );
    assert_eq!(
        serde_json::to_value(ReasonKind::AutoJudge).ok(),
        Some(json!("autoJudge"))
    );
    assert_eq!(
        serde_json::to_value(ReasonKind::UnpinnedRun).ok(),
        Some(json!("unpinnedRun"))
    );
    assert_eq!(
        serde_json::from_value::<Mode>(json!("auto")).ok(),
        Some(Mode::Auto)
    );
    assert_eq!(
        serde_json::from_value::<Decision>(json!("judge")).ok(),
        Some(Decision::Judge)
    );
    assert_eq!(
        serde_json::from_value::<ReasonKind>(json!("autoJudge")).ok(),
        Some(ReasonKind::AutoJudge)
    );
    assert_eq!(
        serde_json::from_value::<ReasonKind>(json!("unpinnedRun")).ok(),
        Some(ReasonKind::UnpinnedRun)
    );

    let mut v = verdict();
    v.hard_stop = true;
    v.evidence = vec!["u1".to_owned()];
    let c = &mut v.shell.as_mut().expect("shell").commands[0];
    c.read_targets = vec![r"C:\w\c1\src\main.rs".to_owned()];
    c.run_files = vec![
        r"C:\w\c1\python".to_owned(),
        r"C:\w\c1\tools\x.py".to_owned(),
    ];
    let text = serde_json::to_string(&v).expect("json");
    assert!(text.contains(r#""hardStop":true"#), "{text}");
    assert!(text.contains(r#""evidence":["u1"]"#), "{text}");
    assert!(
        text.contains(r#""readTargets":["C:\\w\\c1\\src\\main.rs"]"#),
        "{text}"
    );
    assert!(
        text.contains(r#""runFiles":["C:\\w\\c1\\python","C:\\w\\c1\\tools\\x.py"]"#),
        "{text}"
    );
    assert_eq!(serde_json::from_str::<Verdict>(&text).ok(), Some(v));

    let plain = serde_json::to_string(&verdict()).expect("json");
    for key in ["hardStop", "evidence", "readTargets", "runFiles"] {
        assert!(!plain.contains(key), "{key} in {plain}");
    }
    let mut rows = Rows::new();
    if let Some(run) = rows.row(&S::auto(), "npm test", "JUDGE") {
        let text = run.json.to_string();
        if text.contains("runFiles") || text.contains("readTargets") {
            rows.fail(format!("npm test in Auto: {text}"));
        }
    }
    rows.done();

    let mut explicit: Value = serde_json::to_value(verdict()).expect("json");
    explicit["hardStop"] = json!(false);
    explicit["evidence"] = json!([]);
    explicit["shell"]["commands"][0]["readTargets"] = json!([]);
    explicit["shell"]["commands"][0]["runFiles"] = json!([]);
    let back: Verdict = serde_json::from_value(explicit).expect("explicit defaults read");
    assert_eq!(back, verdict());
    assert_eq!(serde_json::to_string(&back).ok(), Some(plain));

    for bad in ["\"Judge\"", "\"AUTO\""] {
        assert!(serde_json::from_str::<Decision>(bad).is_err(), "{bad}");
        assert!(serde_json::from_str::<Mode>(bad).is_err(), "{bad}");
    }
    for bad in ["\"auto_judge\"", "\"unpinned_run\""] {
        assert!(serde_json::from_str::<ReasonKind>(bad).is_err(), "{bad}");
    }
    let base: Value = serde_json::to_value(verdict()).expect("json");
    for (field, bad) in [
        ("hardStop", json!("true")),
        ("evidence", Value::Null),
        ("evidence", json!("u1")),
    ] {
        let mut x = base.clone();
        x[field] = bad.clone();
        assert!(
            serde_json::from_value::<Verdict>(x).is_err(),
            "{field}: {bad}"
        );
    }
    for bad in [Value::Null, json!("C:/w/c1/x")] {
        let mut x = base.clone();
        x["shell"]["commands"][0]["runFiles"] = bad.clone();
        assert!(
            serde_json::from_value::<Verdict>(x).is_err(),
            "runFiles: {bad}"
        );
    }
}

/// Every reason kind; the match below fails to compile when one is added.
const KINDS: [ReasonKind; 19] = [
    ReasonKind::UserDeny,
    ReasonKind::SecretFile,
    ReasonKind::SvapnaHome,
    ReasonKind::Token,
    ReasonKind::GitFolder,
    ReasonKind::HardLink,
    ReasonKind::RefusedPath,
    ReasonKind::AlwaysAsk,
    ReasonKind::UserAsk,
    ReasonKind::UserAllow,
    ReasonKind::InsideWorkspace,
    ReasonKind::OutsideWorkspace,
    ReasonKind::DefaultAsk,
    ReasonKind::AcceptEdits,
    ReasonKind::NotFullyParsed,
    ReasonKind::Powershell,
    ReasonKind::ScriptChanged,
    ReasonKind::AutoJudge,
    ReasonKind::UnpinnedRun,
];

fn kind_is_listed(k: ReasonKind) -> bool {
    match k {
        ReasonKind::UserDeny
        | ReasonKind::SecretFile
        | ReasonKind::SvapnaHome
        | ReasonKind::Token
        | ReasonKind::GitFolder
        | ReasonKind::HardLink
        | ReasonKind::RefusedPath
        | ReasonKind::AlwaysAsk
        | ReasonKind::UserAsk
        | ReasonKind::UserAllow
        | ReasonKind::InsideWorkspace
        | ReasonKind::OutsideWorkspace
        | ReasonKind::DefaultAsk
        | ReasonKind::AcceptEdits
        | ReasonKind::NotFullyParsed
        | ReasonKind::Powershell
        | ReasonKind::ScriptChanged
        | ReasonKind::AutoJudge
        | ReasonKind::UnpinnedRun => KINDS.contains(&k),
    }
}

fn decision_is_listed(d: Decision) -> bool {
    match d {
        Decision::Allow | Decision::Judge | Decision::Ask | Decision::Deny => true,
    }
}

fn mode_is_listed(m: Mode) -> bool {
    match m {
        Mode::Ask | Mode::AcceptEdits | Mode::Auto => true,
    }
}

fn names<T: serde::Serialize>(items: &[T]) -> Vec<String> {
    items
        .iter()
        .map(|i| {
            serde_json::to_value(i)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default()
        })
        .collect()
}

/// The text of one item of a Rust source, from its first line to the line that closes it.
fn block(source: &str, start: &str, end: &str) -> String {
    let from = source
        .find(start)
        .unwrap_or_else(|| panic!("{start} not found"));
    let rest = &source[from..];
    let to = rest
        .find(end)
        .unwrap_or_else(|| panic!("end of {start} not found"));
    rest[..to + end.len()].replace("\r\n", "\n")
}

/// T-A1-10: the reason kinds, decisions and modes are exactly these; `BUILTIN_RULES` and the built-in ids are main's.
#[test]
fn t_a1_10_lists_that_grow_and_lists_that_must_not() {
    assert!(KINDS.iter().all(|k| kind_is_listed(*k)));
    assert!(decision_is_listed(Decision::Judge) && mode_is_listed(Mode::Auto));
    let kinds = names(&KINDS);
    assert_eq!(
        kinds,
        [
            "userDeny",
            "secretFile",
            "svapnaHome",
            "token",
            "gitFolder",
            "hardLink",
            "refusedPath",
            "alwaysAsk",
            "userAsk",
            "userAllow",
            "insideWorkspace",
            "outsideWorkspace",
            "defaultAsk",
            "acceptEdits",
            "notFullyParsed",
            "powershell",
            "scriptChanged",
            "autoJudge",
            "unpinnedRun",
        ]
    );
    assert_eq!(
        names(&[
            Decision::Allow,
            Decision::Judge,
            Decision::Ask,
            Decision::Deny
        ]),
        ["allow", "judge", "ask", "deny"]
    );
    assert_eq!(
        names(&[Mode::Ask, Mode::AcceptEdits, Mode::Auto]),
        ["ask", "acceptEdits", "auto"]
    );
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .expect("git runs");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };
    let (ok, added) = git(&[
        "log",
        "--diff-filter=A",
        "--format=%H",
        "--",
        "crates/policy/tests/fixtures/a1/manifest.txt",
    ]);
    assert!(ok);
    let first = added
        .lines()
        .last()
        .expect("the goldens' first commit")
        .to_owned();
    let (ok, main_src) = git(&["show", &format!("{first}:crates/policy/src/rules.rs")]);
    assert!(ok, "git show");
    let now = std::fs::read_to_string(root.join("crates/policy/src/rules.rs")).expect("rules.rs");
    for (start, end) in [
        ("pub mod builtin {", "\n}\n"),
        ("pub const BUILTIN_RULES", "\n];\n"),
    ] {
        assert_eq!(
            block(&now, start, end),
            block(&main_src, start, end),
            "{start}"
        );
    }
    assert_eq!(BUILTIN_RULES.len(), 14);
}

/// T-A1-10 (M1): in Auto no options value changes a verdict, so `scripts_rule(Auto)` is false for every one (checked through behaviour; the method is crate-private).
#[test]
fn t_a1_10_scripts_rule_is_off_in_auto() {
    let mut rows = Rows::new();
    for (a, b) in [(false, false), (true, false), (false, true), (true, true)] {
        let s = S::auto()
            .opts(crate::harness::switches(a, b))
            .r(&["u-b=allow shell ./build.sh"])
            .p(P::except(&[r"W\build.sh"]));
        rows.row(
            &s,
            "./build.sh",
            r"ASK-HS[unpinnedRun@W\build.sh]; no:scriptChanged; ev[u-b]",
        );
    }
    rows.done();
}
