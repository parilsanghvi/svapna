//! The result, launch failures and static checks (R1, R2, N6; X2, E2): T-P2.3-72 to 74, 80.

use std::path::Path;

use svapna_agent::shell::{LEFTOVERS_NOTE, LOSSY_NOTE, Timeout, cut_timeout_note};
use svapna_policy::ShellKind;

use crate::h::{self, Lab, Opts};

fn footer_ok(text: &str) -> bool {
    text.lines().any(|l| {
        l.strip_prefix("[exit code ")
            .and_then(|r| r.strip_suffix(" s]"))
            .and_then(|r| r.split_once(", "))
            .is_some_and(|(code, secs)| {
                code.parse::<i32>().is_ok()
                    && secs
                        .split_once('.')
                        .is_some_and(|(a, b)| a.parse::<u64>().is_ok() && b.len() == 1)
            })
    })
}

/// T-P2.3-72: outcome, status line and notes (R1, P1.4 K2).
#[test]
fn t72_outcome_and_model_text() {
    let lab = Lab::new("t72");
    let dir = lab.root.join("spy");
    let spy = h::spy(&dir, "bash.exe", ShellKind::Bash);
    let r = h::run_in(&spy, &lab, "out=6f6b0a");
    assert!(r.ok && r.exit_code == Some(0));
    assert!(
        r.model_text.starts_with("ok\n[exit code 0, ") && footer_ok(&r.model_text),
        "{}",
        r.model_text
    );
    let r = h::run_in(&spy, &lab, "exit=1");
    assert!(!r.ok && r.exit_code == Some(1) && footer_ok(&r.model_text));
    assert!(
        r.model_text.starts_with("(no output)\n[exit code 1, "),
        "{}",
        r.model_text
    );
    let o = Opts {
        timeout: Timeout {
            requested_seconds: Some(5),
            default_seconds: 120,
            max_seconds: 1,
        },
        ..Opts::default()
    };
    let r = h::run_opts(&spy, &lab.ws, "out=ff;sleep=200", &o);
    let lines: Vec<&str> = r.model_text.lines().collect();
    let status = lines
        .iter()
        .position(|l| l.starts_with("[exit code "))
        .expect("status");
    assert_eq!(
        &lines[status + 1..],
        [LOSSY_NOTE, cut_timeout_note(5, 1).as_str()],
        "{}",
        r.model_text
    );
    let started = std::time::Instant::now();
    let r = h::run_in(&spy, &lab, "sleep=1500");
    let measured = started.elapsed().as_secs_f64();
    let secs: f64 = r
        .model_text
        .rsplit(", ")
        .next()
        .and_then(|s| s.strip_suffix(" s]"))
        .and_then(|s| s.parse().ok())
        .expect("seconds");
    assert!((secs - measured).abs() < 0.8, "{secs} vs {measured}");
    if let Some(b) = h::bash() {
        let r = h::run_in(b, &lab, "sleep 1000 &");
        assert!(r.model_text.ends_with(LEFTOVERS_NOTE), "{}", r.model_text);
        assert_eq!(r.model_text.matches(LEFTOVERS_NOTE).count(), 1);
    }
}

/// T-P2.3-73: the display line (R1; the coder's reading of Q30: 60 characters, then `…`).
#[test]
fn t73_display_line() {
    let lab = Lab::new("t73");
    let spy = h::spy(&lab.root.join("spy"), "bash.exe", ShellKind::Bash);
    let r = h::run_in(&spy, &lab, "exit=1;npm test");
    assert!(
        r.display.starts_with("ran exit=1;npm test (exit 1, ") && r.display.ends_with(" s)"),
        "{}",
        r.display
    );
    let r = h::run_in(&spy, &lab, "npm test");
    assert!(
        r.display.starts_with("ran npm test (exit 0, "),
        "{}",
        r.display
    );
    let long = "x".repeat(100);
    let r = h::run_in(&spy, &lab, &long);
    assert!(
        r.display
            .starts_with(&format!("ran {}… (exit 0", "x".repeat(60))),
        "{}",
        r.display
    );
    let r = h::run_in(&spy, &lab, "echo a\nrm -rf x");
    assert!(
        r.display.starts_with("ran echo a rm -rf x (exit 0"),
        "{}",
        r.display
    );
    let weird = "a\tb\rc\x1bd\x7fe\u{85}f\u{202E}g\u{2066}h\u{200F}i\u{61C}j";
    let r = h::run_in(&spy, &lab, weird);
    assert!(
        r.display.starts_with("ran a b c d e f g h i j (exit"),
        "{}",
        r.display.escape_debug()
    );
    for c in ['日', '😀'] {
        let r = h::run_in(&spy, &lab, &c.to_string().repeat(70));
        assert!(
            r.display
                .starts_with(&format!("ran {}… (", c.to_string().repeat(60))),
            "{}",
            r.display
        );
    }
    let r = h::run_opts(
        &spy,
        &lab.ws,
        "sleep=3000",
        &Opts {
            timeout: h::secs(1),
            ..Opts::default()
        },
    );
    assert_eq!(r.display, "ran sleep=3000 (timed out)");
    let gone = h::spy(&lab.root.join("gone"), "bash.exe", ShellKind::Bash);
    std::fs::remove_file(&gone.path).expect("remove");
    let r = h::run_in(&gone, &lab, "npm test");
    assert_eq!(r.display, "could not run: npm test");
}

/// T-P2.3-74: launch failures are plain errors, with nothing left running and no panic (R2, B3).
#[test]
fn t74_launch_failures() {
    let lab = Lab::new("t74");
    let mk = |name: &str, bytes: &[u8]| {
        let dir = lab.root.join(name);
        let shell = h::spy(&dir, "bash.exe", ShellKind::Bash);
        std::fs::write(&shell.path, bytes).expect("replace exe");
        shell
    };
    for (shell, what) in [
        (mk("text", b"echo not a program\n"), "text file"),
        (mk("zero", b""), "zero-byte file"),
    ] {
        let r = h::run_in(&shell, &lab, "out=6f6b");
        assert!(!r.ok && r.exit_code.is_none(), "{what}");
        assert!(r.display.starts_with("could not run: "), "{what}");
        assert!(
            !r.model_text.contains("Os {") && !r.model_text.contains("kind:"),
            "{what}: {}",
            r.model_text
        );
        assert!(!r.model_text.trim().is_empty());
    }
    let dir = lab.root.join("missing");
    let shell = h::spy(&dir, "bash.exe", ShellKind::Bash);
    std::fs::remove_file(&shell.path).expect("remove");
    let r = h::run_in(&shell, &lab, "x");
    assert!(!r.ok && !r.model_text.contains("Os {"));
    let r = h::run_opts(
        &h::powershell(),
        &lab.ws,
        "Write-Output ran",
        &Opts {
            start: "nope",
            ..Opts::default()
        },
    );
    assert!(
        !r.ok && !r.model_text.contains("Os {") && r.display.starts_with("could not run: "),
        "{}",
        r.model_text
    );
}

fn shell_sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    for dir in [
        root.join("src").join("shell"),
        root.join("..").join("winsys").join("src"),
    ] {
        for e in std::fs::read_dir(&dir)
            .expect("source dir")
            .filter_map(Result::ok)
        {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "rs") {
                let name = p.file_name().expect("name").to_string_lossy().into_owned();
                if dir.ends_with("shell")
                    || ["launch.rs", "create.rs", "command.rs"].contains(&name.as_str())
                {
                    out.push((name, std::fs::read_to_string(&p).expect("read")));
                }
            }
        }
    }
    out
}

/// T-P2.3-80: static checks: no shell by bare name, no `-EncodedCommand`, no `cmd /c` wrapper, no environment changes in the daemon, no model tool (B1, B2, X2, N4, N6).
#[test]
fn t80_static_checks() {
    let sources = shell_sources();
    assert!(sources.len() >= 7, "{}", sources.len());
    for (name, text) in &sources {
        for bad in [
            "Command::new(\"bash",
            "Command::new(\"sh\"",
            "Command::new(\"powershell",
            "Command::new(\"pwsh",
            "Command::new(\"cmd",
            "set_var(",
            "remove_var(",
            "run_shell",
        ] {
            assert!(!text.contains(bad), "{name} holds {bad}");
        }
        let code: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !code.contains("EncodedCommand"),
            "{name} uses -EncodedCommand"
        );
        assert!(!code.contains("\"/c\""), "{name} wraps something in cmd /c");
    }
}
