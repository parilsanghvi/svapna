//! P2.1-A15 and V3: JSON wire form, rule JSON, no reading from the process, determinism across processes (T-P2.1-056 to 058, 079).

use std::collections::BTreeSet;
use std::process::Command;

use serde_json::Value;
use svapna_policy::{
    Decision, Mode, ReasonKind, Rule, RulePattern, RuleSet, RuleSource, ShellKind, ToolClass,
    Verdict,
};

use crate::support::{T, allow_sh, ask_sh, deny_read, deny_sh, new_id, w};

/// The rows every process evaluates for T-P2.1-056 and 079: one per acceptance area.
fn probe_rows() -> Vec<(String, Verdict)> {
    let npm = Rule {
        id: "0190a000-0000-7000-8000-00000000abcd".into(),
        ..allow_sh("npm test")
    };
    let push = Rule {
        id: "0190a000-0000-7000-8000-00000000abce".into(),
        ..deny_sh("git push")
    };
    let rules = vec![npm, push];
    let t = T::new().rules(rules);
    let mut out = Vec::new();
    for cmd in [
        "npm test && rm -rf x",
        "cat .env",
        "bash -c 'ls'",
        "git --no-pager push",
        "ls ~/.svapna",
        "./npm test",
        "cat /c/Users/me/notes.txt",
        "cd src && cat main.rs",
        "make",
        "echo $HOME ${HOME} ~ %USERPROFILE%",
        "cat <<EOF > f\nhello\nEOF",
    ] {
        out.push((cmd.to_owned(), t.bash(cmd)));
    }
    out.push(("ps ls".into(), t.ps("ls")));
    out.push(("read .env".into(), t.read(&w(".env"))));
    out.push(("read notes".into(), t.read(r"C:\Users\me\notes.txt")));
    out.push(("write src".into(), t.write(&w(r"src\a.rs"))));
    out.push(("write H".into(), t.write(r"C:\Users\me\.svapna\x")));
    out
}

fn probe_json() -> String {
    probe_rows()
        .iter()
        .map(|(label, v)| format!("{label:?} {}\n", serde_json::to_string(v).expect("json")))
        .collect()
}

/// Run by T-P2.1-056 and 079 in a child process: prints the probe rows' verdicts.
#[test]
fn probe_print() {
    if std::env::var_os("SVAPNA_P21_PROBE").is_some() {
        print!("PROBE-BEGIN\n{}PROBE-END\n", probe_json());
    }
}

/// Runs this test binary again on `probe_print` with extra environment and folder; returns its probe text.
fn child_probe(vars: &[(&str, &str)], dir: Option<&std::path::Path>) -> String {
    let exe = std::env::current_exe().expect("test binary path");
    let mut cmd = Command::new(exe);
    cmd.args([
        "--exact",
        "a15_wire::probe_print",
        "--nocapture",
        "--test-threads=1",
    ])
    .env("SVAPNA_P21_PROBE", "1");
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

/// T-P2.1-056 (I1): the engine reads nothing from the process: other environment values and folder give the same verdicts.
#[test]
fn t056_reads_nothing_from_the_process() {
    let _heavy = crate::support::fuzz_guard();
    let here = probe_json();
    let other_dir = std::env::temp_dir();
    let child = child_probe(
        &[
            ("HOME", r"D:\evil"),
            ("USERPROFILE", r"D:\evil"),
            ("SVAPNA_HOME", r"C:\w\repo"),
            ("PATH", "."),
            ("GIT_DIR", "x"),
        ],
        Some(&other_dir),
    );
    assert_eq!(here, child);
}

/// T-P2.1-079 (V3): 50 evaluations in one process and one in a second process give byte-equal JSON.
#[test]
fn t079_determinism_across_processes() {
    let _heavy = crate::support::fuzz_guard();
    let first = probe_json();
    for _ in 0..50 {
        assert_eq!(probe_json(), first);
    }
    assert_eq!(child_probe(&[], None), first);
}

fn keys(v: &Value) -> BTreeSet<String> {
    v.as_object()
        .map_or_default(|o| o.keys().cloned().collect())
}

/// T-P2.1-057 (P2.1-A15, V1, V2, W11, W21): verdict JSON field names and wire names.
#[test]
fn t057_verdict_json() {
    let t = T::new().rules(vec![Rule {
        id: "0190a000-0000-7000-8000-000000000001".into(),
        ..allow_sh("npm test")
    }]);
    let deny = serde_json::to_value(T::new().read(&w(".env"))).expect("json");
    let allow = serde_json::to_value(t.bash("npm test")).expect("json");
    let nfp = serde_json::to_value(T::new().bash("bash -c ls")).expect("json");
    let offer = serde_json::to_value(T::new().bash("npm test")).expect("json");
    let file_offer = serde_json::to_value(T::new().write(&w(r"src\a.rs"))).expect("json");
    let ps = serde_json::to_value(T::new().ps("ls")).expect("json");
    let top: BTreeSet<String> = ["decision", "reasons", "shell", "offer"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    for v in [&deny, &allow, &nfp, &offer, &file_offer, &ps] {
        assert!(keys(v).is_subset(&top), "{v}");
        assert!(
            keys(v).contains("decision") && keys(v).contains("reasons"),
            "{v}"
        );
        for r in v["reasons"].as_array().expect("reasons") {
            let rk: BTreeSet<String> = ["kind", "decision", "ruleId", "path"]
                .iter()
                .map(|s| (*s).to_owned())
                .collect();
            assert!(keys(r).is_subset(&rk), "{r}");
        }
    }
    assert_eq!(deny["decision"], "deny");
    assert_eq!(deny["reasons"][0]["kind"], "secretFile");
    assert_eq!(deny["reasons"][0]["ruleId"], "builtin:secret-files");
    assert_eq!(allow["decision"], "allow");
    assert_eq!(allow["shell"]["fullyParsed"], true);
    let cmd0 = &allow["shell"]["commands"][0];
    for k in ["words", "pathArguments", "writeTargets"] {
        assert!(cmd0.get(k).is_some(), "{cmd0}");
    }
    assert_eq!(nfp["shell"]["fullyParsed"], false);
    assert!(nfp["shell"]["issues"][0].get("cause").is_some());
    assert_eq!(offer["offer"]["class"], "shell");
    assert_eq!(offer["offer"]["pattern"]["kind"], "shell");
    assert_eq!(offer["offer"]["pattern"]["command"], "npm");
    assert!(
        offer["offer"].get("id").is_none(),
        "W11: the offer has no id"
    );
    assert_eq!(file_offer["offer"]["class"], "write");
    assert_eq!(file_offer["offer"]["pattern"]["glob"], "/src/a.rs");
    assert_eq!(ps["shell"]["issues"][0]["cause"], "powershell");
    let kinds = [
        (ReasonKind::UserDeny, "userDeny"),
        (ReasonKind::SecretFile, "secretFile"),
        (ReasonKind::SvapnaHome, "svapnaHome"),
        (ReasonKind::Token, "token"),
        (ReasonKind::GitFolder, "gitFolder"),
        (ReasonKind::HardLink, "hardLink"),
        (ReasonKind::RefusedPath, "refusedPath"),
        (ReasonKind::AlwaysAsk, "alwaysAsk"),
        (ReasonKind::UserAsk, "userAsk"),
        (ReasonKind::UserAllow, "userAllow"),
        (ReasonKind::InsideWorkspace, "insideWorkspace"),
        (ReasonKind::OutsideWorkspace, "outsideWorkspace"),
        (ReasonKind::DefaultAsk, "defaultAsk"),
        (ReasonKind::AcceptEdits, "acceptEdits"),
        (ReasonKind::NotFullyParsed, "notFullyParsed"),
        (ReasonKind::Powershell, "powershell"),
        (ReasonKind::ScriptChanged, "scriptChanged"),
    ];
    for (k, name) in kinds {
        assert_eq!(serde_json::to_value(k).expect("json"), name);
        assert_eq!(
            serde_json::from_value::<ReasonKind>(Value::from(name)).expect("reads"),
            k
        );
    }
    for (d, name) in [
        (Decision::Allow, "allow"),
        (Decision::Ask, "ask"),
        (Decision::Deny, "deny"),
    ] {
        assert_eq!(serde_json::to_value(d).expect("json"), name);
    }
    for (c, name) in [
        (ToolClass::Read, "read"),
        (ToolClass::Write, "write"),
        (ToolClass::Shell, "shell"),
    ] {
        assert_eq!(serde_json::to_value(c).expect("json"), name);
    }
    for (s, name) in [(RuleSource::Builtin, "builtin"), (RuleSource::User, "user")] {
        assert_eq!(serde_json::to_value(s).expect("json"), name);
    }
    for (s, name) in [
        (ShellKind::Bash, "bash"),
        (ShellKind::Powershell, "powershell"),
    ] {
        assert_eq!(serde_json::to_value(s).expect("json"), name);
    }
    for (m, name) in [(Mode::Ask, "ask"), (Mode::AcceptEdits, "acceptEdits")] {
        assert_eq!(serde_json::to_value(m).expect("json"), name);
    }
    assert!(serde_json::from_value::<ReasonKind>(Value::from("somethingElse")).is_err());
    assert!(serde_json::from_value::<Decision>(Value::from("maybe")).is_err());
    let mut bad = deny.clone();
    bad["reasons"][0]["kind"] = Value::from("nope");
    assert!(serde_json::from_value::<Verdict>(bad).is_err());
}

/// T-P2.1-058 (V2, R1): rule JSON round trips; an unknown class reads back as unknown and is reported.
#[test]
fn t058_rule_json() {
    let rules = vec![
        allow_sh("git commit"),
        crate::support::allow_sh_exact("make"),
        crate::support::allow_read("src/**"),
        crate::support::ask_write("/docs/a.md"),
        deny_read("*.lock"),
        ask_sh("rm"),
    ];
    for r in &rules {
        let text = serde_json::to_string(r).expect("json");
        let back: Rule = serde_json::from_str(&text).expect("reads");
        assert_eq!(&back, r);
    }
    let id = new_id();
    let text = format!(
        r#"{{"id":"{id}","class":"exec","pattern":{{"kind":"path","glob":"x"}},"verdict":"allow","source":"user","extra":1}}"#
    );
    let r: Rule = serde_json::from_str(&text).expect("an extra field is ignored");
    assert_eq!(r.class, ToolClass::Unknown("exec".into()));
    let set = RuleSet::new(vec![r]);
    assert_eq!(set.invalid().len(), 1);
    let shell = Rule {
        pattern: RulePattern::Shell {
            command: "git".into(),
            args: vec!["commit".into(), "-m".into(), "a b".into()],
            exact: true,
        },
        ..allow_sh("git")
    };
    let text = serde_json::to_string(&shell).expect("json");
    assert_eq!(serde_json::from_str::<Rule>(&text).expect("reads"), shell);
}
