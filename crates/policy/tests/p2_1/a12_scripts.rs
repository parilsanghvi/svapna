//! P2.1-A12: the file a command runs, and the scripts rule (T-P2.1-040, 041).

use svapna_policy::{Engine, EngineOptions, Mode};

use crate::support::{Allow, Ask, Deny, K, Rows, T, allow_sh, deny_sh, has, runs_files, w};

/// T-P2.1-040 (P2.1-A12, A4, V1, W20, W21): A4 is reported.
#[test]
fn t040_runs_file_reported() {
    let rows: [(&str, &[&str]); 16] = [
        ("./build.sh", &["build.sh"]),
        ("bash build.sh", &["build.sh"]),
        ("python tools/x.py", &[r"tools\x.py"]),
        ("node scripts/a.js", &[r"scripts\a.js"]),
        ("sh ./build.sh arg", &["build.sh"]),
        ("/c/w/repo/BUILD.SH", &["build.sh"]),
        ("cd src && ../build.sh", &["build.sh"]),
        ("'C:/tools/x.exe'", &[]),
        ("time ./build.sh", &["build.sh"]),
        (
            "./build.sh | ./scripts/check.sh",
            &["build.sh", r"scripts\check.sh"],
        ),
        ("npm test", &[]),
        ("python -c x", &[]),
        ("ls", &[]),
        ("/usr/bin/bash build.sh", &["build.sh"]),
        ("bun test", &[]),
        ("python missing.py", &[]),
    ];
    let t = T::new().rules(vec![allow_sh("cd")]);
    let mut out = Rows::new();
    for (cmd, files) in rows {
        let v = t.bash(cmd);
        let want: Vec<String> = files.iter().map(|f| w(f).to_lowercase()).collect();
        let got = runs_files(&v);
        let ok = if cmd.starts_with("'C:/tools") {
            got == [r"c:\tools\x.exe".to_owned()]
        } else {
            got == want
        };
        out.check(ok, &format!("{cmd} -> {files:?}"), &v);
    }
    out.done();
}

/// T-P2.1-041 (P2.1-A12, S1, S2, S3, I5): the scripts rule switch.
#[test]
fn t041_scripts_rule_switch() {
    let build = w("build.sh");
    let rule = allow_sh("./build.sh");
    let on_ask = EngineOptions {
        scripts_rule_in_ask: true,
        scripts_rule_in_accept_edits: false,
    };
    let on_both = EngineOptions {
        scripts_rule_in_ask: true,
        scripts_rule_in_accept_edits: true,
    };
    let mut out = Rows::new();
    for mode in [Mode::Ask, Mode::AcceptEdits] {
        let v = T::new()
            .rules(vec![rule.clone()])
            .mode(mode)
            .changed(&[&build])
            .bash("./build.sh");
        out.expect(
            &format!("shipped options ({mode:?})"),
            &v,
            Allow,
            &[K::UserAllow],
        );
    }
    let v = T::new()
        .rules(vec![rule.clone()])
        .options(on_ask)
        .changed(&[&build])
        .raw_eval_shell("./build.sh", Mode::Ask);
    out.check(
        v.decision == Ask && has(&v, K::ScriptChanged) && v.offer.is_none(),
        "S2 on for ask, ask mode",
        &v,
    );
    let v = T::new()
        .rules(vec![rule.clone()])
        .options(on_ask)
        .changed(&[&build])
        .raw_eval_shell("./build.sh", Mode::AcceptEdits);
    out.expect(
        "S2 on for ask, acceptEdits mode",
        &v,
        Allow,
        &[K::UserAllow],
    );
    let v = T::new()
        .rules(vec![rule.clone()])
        .options(on_both)
        .changed(&[])
        .bash("./build.sh");
    out.expect("S2 on, P marks nothing", &v, Allow, &[]);
    let v = T::new()
        .rules(vec![rule.clone()])
        .options(on_both)
        .bash("./build.sh");
    out.expect("S2 on, no predicate", &v, Allow, &[]);
    let t = T::new()
        .rules(vec![rule.clone()])
        .options(on_both)
        .changed(&[&build]);
    let v = t.bash("/c/w/repo/BUILD.SH");
    out.expect("S2 on, other spelling", &v, Ask, &[K::ScriptChanged]);
    let asked = t
        .changed
        .as_ref()
        .map_or_default(|c| c.asked.borrow().clone());
    if !asked.iter().any(|a| a.eq_ignore_ascii_case(&build)) {
        out.fail(format!("P was asked {asked:?}, not {build}"));
    }
    let v = T::new()
        .rules(vec![allow_sh("bash build.sh")])
        .options(on_both)
        .changed(&[&build])
        .bash("bash build.sh");
    out.expect("S2 on, bash build.sh", &v, Ask, &[K::ScriptChanged]);
    let v = T::new()
        .rules(vec![allow_sh("python tools/x.py")])
        .options(on_both)
        .changed(&[&w(r"tools\x.py")])
        .bash("python tools/x.py");
    out.expect("S2 on, python tools/x.py", &v, Ask, &[K::ScriptChanged]);
    let v = T::new()
        .options(on_both)
        .changed(&[&build])
        .bash("./build.sh");
    out.check(
        v.decision == Ask && has(&v, K::DefaultAsk) && !has(&v, K::ScriptChanged),
        "S2 on, no allow rule",
        &v,
    );
    let v = T::new()
        .rules(vec![deny_sh("./build.sh")])
        .options(on_both)
        .changed(&[&build])
        .bash("./build.sh");
    out.expect("S2 on, deny rule", &v, Deny, &[K::UserDeny]);
    let shipped = Engine::new().options();
    if shipped.scripts_rule_in_ask || shipped.scripts_rule_in_accept_edits {
        out.fail(format!("shipped options have the switch on: {shipped:?}"));
    }
    out.done();
}

impl T {
    /// One shell evaluation in a given mode without MO (the scripts rule may differ by mode).
    fn raw_eval_shell(&self, command: &str, mode: Mode) -> svapna_policy::Verdict {
        let rules = svapna_policy::RuleSet::new(self.rules.clone());
        self.raw_eval(
            &svapna_policy::Action::Shell {
                command: command.to_owned(),
                shell_kind: svapna_policy::ShellKind::Bash,
            },
            mode,
            &rules,
        )
    }
}
