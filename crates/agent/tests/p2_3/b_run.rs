//! Running a command (X1 to X11; A7 to A9, A14, A15): T-P2.3-12 to 33.

use std::ffi::OsString;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use svapna_agent::shell::{
    CommandRefusal, LEFTOVERS_NOTE, LOSSY_NOTE, MAX_COMMAND_LINE, Shell, check_command,
};
use svapna_policy::ShellKind;

use crate::h::{self, Lab, Opts};

/// The model copy without its status line and notes.
pub fn model_out(text: &str) -> &str {
    [
        "\n[exit code ",
        "\n[timed out after ",
        "\n[stopped by the user]",
    ]
    .iter()
    .filter_map(|m| text.rfind(m))
    .max()
    .map_or(text, |i| &text[..i])
}

/// T-P2.3-12: the exact launch of each kind (X1, X2, F1).
#[test]
fn t12_exact_launch() {
    let lab = Lab::new("t12");
    let dir = lab.root.join("spyb");
    let shell = h::spy(&dir, "bash.exe", ShellKind::Bash);
    for cmd in ["abc", "echo hi", "a b", "日本 é 😀"] {
        let r = h::run_in(&shell, &lab, cmd);
        assert!(r.ok, "{}", r.model_text);
    }
    let reports = h::spy_reports(&dir);
    assert_eq!(reports.len(), 4);
    for rep in &reports {
        let args: Vec<&str> = rep["args"]
            .as_array()
            .expect("args")
            .iter()
            .filter_map(|a| a.as_str())
            .collect();
        assert_eq!(
            &args[..7],
            [
                "MSYS=disable_pcon",
                "/usr/bin/bash",
                "--noprofile",
                "--norc",
                "-c",
                "--",
                args[6]
            ],
            "{args:?}"
        );
        assert_eq!(args.len(), 7, "{args:?}");
    }
    let mut cmds: Vec<String> = reports
        .iter()
        .map(|r| r["command"].as_str().unwrap_or_default().to_owned())
        .collect();
    cmds.sort();
    assert_eq!(cmds, ["a b", "abc", "echo hi", "日本 é 😀"]);
    let pdir = lab.root.join("spyp");
    let ps = h::spy(&pdir, "powershell.exe", ShellKind::Powershell);
    let tricky = "Write-Output 'a\"b''c' \\ $x `t %PATH% 日本";
    for cmd in ["Write-Output one", tricky] {
        let r = h::run_in(&ps, &lab, cmd);
        assert!(r.ok, "{}", r.model_text);
    }
    let reports = h::spy_reports(&pdir);
    assert_eq!(reports.len(), 2);
    let mut stubs = Vec::new();
    for rep in &reports {
        let args: Vec<&str> = rep["args"]
            .as_array()
            .expect("args")
            .iter()
            .filter_map(|a| a.as_str())
            .collect();
        assert_eq!(
            &args[..5],
            [
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                args[4]
            ],
            "{args:?}"
        );
        assert_eq!(args[3], "-Command");
        assert_eq!(args.len(), 5);
        assert!(
            !args
                .iter()
                .any(|a| a.eq_ignore_ascii_case("-EncodedCommand")
                    || a.eq_ignore_ascii_case("-File"))
        );
        let stub = args[4];
        let start = stub.find("FromBase64String('").expect("payload") + "FromBase64String('".len();
        let end = start + stub[start..].find('\'').expect("payload end");
        stubs.push(format!("{}<P>{}", &stub[..start], &stub[end..]));
        let cmd = rep["command"].as_str().expect("decoded");
        assert!(cmd == "Write-Output one" || cmd == tricky, "{cmd}");
    }
    assert_eq!(stubs[0], stubs[1], "the stub differs only in its payload");
}

/// T-P2.3-13: nothing carries over between commands (X2).
#[test]
fn t13_fresh_shell_each_time() {
    let lab = Lab::new("t13");
    if let Some(bash) = h::bash() {
        let r = h::run_in(
            bash,
            &lab,
            "echo made > made.txt; cd /; export X1=1; f(){ echo F; }; alias ll=ls; set -o xtrace; shopt -s extglob; umask 077",
        );
        assert!(r.ok, "{}", r.model_text);
        let r = h::run_in(
            bash,
            &lab,
            "pwd -W; echo \"${X1-unset}\"; type f 2>&1; alias; echo \"$-\"; shopt extglob; umask",
        );
        let out = r.log_text.clone();
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(h::long(std::path::Path::new(lines[0])), lab.src(), "{out}");
        assert_eq!(lines[1], "unset");
        assert!(lines[2].contains("not found"), "{out}");
        assert!(!lines[3].contains('x'), "{out}");
        assert!(
            out.contains("extglob\toff")
                || out.contains("extglob        \toff")
                || out.contains("off"),
            "{out}"
        );
        assert!(out.trim_end().ends_with("0022"), "{out}");
    }
    let ps = h::powershell();
    let r = h::run_in(
        &ps,
        &lab,
        "Set-Location C:\\; $global:x = 1; function f {}; Set-Alias zz Get-Date; $ErrorActionPreference = 'Stop'; $env:Y1 = 'y'",
    );
    assert!(r.ok, "{}", r.model_text);
    let r = h::run_in(
        &ps,
        &lab,
        "(Get-Location).Path; \"x=$x\"; [bool](Get-Command f -ErrorAction SilentlyContinue); [bool](Get-Alias zz -ErrorAction SilentlyContinue); $ErrorActionPreference; \"y=$env:Y1\"",
    );
    let lines: Vec<&str> = r.log_text.lines().collect();
    assert_eq!(
        h::long(std::path::Path::new(lines[0])),
        lab.src(),
        "{}",
        r.log_text
    );
    assert_eq!(
        &lines[1..],
        ["x=", "False", "False", "Continue", "y="],
        "{}",
        r.log_text
    );
}

/// T-P2.3-14: no startup file runs, for the shell or for bash and sh children (X2, E2, A11).
#[test]
fn t14_no_startup_files() {
    if h::is_child() {
        let Some(bash) = h::bash() else { return };
        let lab = Lab::new("t14c");
        for cmd in [
            "echo \"${BASH_ENV-unset} ${ENV-unset}\"",
            "bash -c true",
            "sh -c true",
            "bash -c 'exit 0'",
        ] {
            let r = h::run_in(bash, &lab, cmd);
            assert!(r.ok, "{cmd}: {}", r.model_text);
            if cmd.starts_with("echo") {
                assert_eq!(r.log_text, "unset unset\n");
            }
        }
        let markers = std::path::PathBuf::from(std::env::var_os("P23_MARKERS").expect("markers"));
        assert!(
            !markers.exists(),
            "a startup file ran: {}",
            std::fs::read_to_string(&markers).unwrap_or_default()
        );
        return;
    }
    if h::bash().is_none() {
        return;
    }
    let lab = Lab::new("t14");
    let home = lab.root.join("home");
    std::fs::create_dir_all(&home).expect("home");
    let markers = lab.root.join("markers.log");
    let m = markers.to_string_lossy().replace('\\', "/");
    for f in [
        ".bashrc",
        ".bash_profile",
        ".bash_login",
        ".profile",
        ".bash_logout",
    ] {
        std::fs::write(home.join(f), format!("echo {f} >> '{m}'\n")).expect("marker file");
    }
    let benv = lab.root.join("benv.sh");
    std::fs::write(&benv, format!("echo BASH_ENV >> '{m}'\n")).expect("benv");
    let env = lab.root.join("env.sh");
    std::fs::write(&env, format!("echo ENV >> '{m}'\n")).expect("env");
    h::in_child(
        "b_run::t14_no_startup_files",
        &[
            (OsString::from("HOME"), home.into_os_string()),
            (OsString::from("BASH_ENV"), benv.into_os_string()),
            (OsString::from("ENV"), env.into_os_string()),
            (OsString::from("P23_MARKERS"), markers.into_os_string()),
        ],
        &[],
    );
}

fn mixed_text() -> String {
    let pieces = [
        "\"",
        "'",
        "\\",
        "@",
        "*",
        "?",
        "[a]",
        "{a,b}",
        "~",
        "%PATH%",
        "!",
        "^",
        "&",
        "|",
        "<>",
        "()",
        ";",
        "$",
        "`",
        "\t",
        "é",
        "日本語",
        "😀",
        "\u{FEFF}",
        "\u{202E}",
        "\u{a0}",
        " ",
        "x",
        "-c",
        "--",
    ];
    let mut seed = 0x2545_f491_u32;
    let mut out = String::new();
    while out.chars().count() < 8_000 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        out.push_str(pieces[(seed as usize) % pieces.len()]);
    }
    out
}

/// T-P2.3-15: bash receives the command byte for byte (X3, N7, A7).
#[test]
fn t15_exact_text() {
    let Some(bash) = h::bash() else { return };
    let lab = Lab::new("t15");
    let many_q = "\"".repeat(1000);
    let many_bq = format!("{}\"", "\\".repeat(1000));
    let mixed: String = mixed_text().chars().take(4_000).collect();
    let payloads: Vec<&str> = vec![
        "\"",
        "\"\"",
        "\"\"\"",
        "'",
        "\\",
        "\\\\",
        "a\\\"b",
        "a\\\\\"b",
        "\\\\\\\"",
        "x\\",
        "x\\\\\\",
        "@cmds.txt",
        "@",
        "*",
        "?",
        "[ab]",
        "{a,b}",
        "~",
        "%PATH%",
        "%%",
        "!",
        "!!",
        "^",
        "^^",
        "&",
        "|",
        "<>",
        "()",
        ";",
        "$",
        "`",
        "a\tb",
        "a\rb",
        "é",
        "日本語",
        "😀",
        "\u{FEFF}",
        "\u{202E}x",
        "\u{a0}",
        "C:\\Program Files\\x",
        "//server/share",
        "/c/Windows",
        "-c",
        "--",
        &many_q,
        &many_bq,
        &mixed,
    ];
    for p in payloads {
        let cmd = format!("# {p}\nprintf '%s' \"$BASH_EXECUTION_STRING\"");
        let r = h::run_in(bash, &lab, &cmd);
        assert_eq!(r.exit_code, Some(0), "{}", p.escape_debug());
        assert_eq!(r.log_text, cmd, "payload {}", p.escape_debug());
    }
    let cmd = "# \"a\\\n# 'b\\\\\"\n# @x * %y%\nprintf '%s' \"$BASH_EXECUTION_STRING\"";
    let r = h::run_in(bash, &lab, cmd);
    assert_eq!(r.log_text, cmd);
}

fn oracle(bash: &Shell, lab: &Lab, text: &str) -> (String, Option<i32>) {
    std::fs::write(lab.ws.join("oracle.txt"), text).expect("oracle text");
    let r = h::run_in(
        bash,
        lab,
        "IFS= read -r -d '' t < ../oracle.txt; exec bash --noprofile --norc -c -- \"$t\"",
    );
    (normalise_errors(&r.log_text), r.exit_code)
}

fn normalise_errors(s: &str) -> String {
    s.lines()
        .map(|l| match l.find(": line ") {
            Some(i) if l[..i].ends_with("bash") || l[..i].ends_with("bash.exe") => {
                format!("bash{}", &l[i..])
            }
            _ => l.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// T-P2.3-16 (bash): what a command does equals what bash does with the same text handed over inside MSYS (X3, N7, A7).
#[test]
fn t16_matches_oracle_bash() {
    let Some(bash) = h::bash() else { return };
    let lab = Lab::new("t16");
    let rows: Vec<(&str, Option<&str>, Option<i32>)> = vec![
        ("echo \"a b\" 'c d'", Some("a b c d\n"), Some(0)),
        ("echo'$SHELLOPTS'", None, Some(127)),
        ("@cmds.txt", None, Some(127)),
        ("echo @cmds.txt", Some("@cmds.txt\n"), Some(0)),
        ("echo *", Some("a.txt b.txt cmds.txt\n"), Some(0)),
        ("*", None, None),
        ("echo \\*", Some("*\n"), Some(0)),
        ("echo \"C:\\Users\\x\"", Some("C:\\Users\\x\n"), Some(0)),
        ("echo %PATH%", Some("%PATH%\n"), Some(0)),
        ("echo hi!there", Some("hi!there\n"), Some(0)),
        ("echo a^b", Some("a^b\n"), Some(0)),
        ("echo a&&echo b", Some("a\nb\n"), Some(0)),
        ("printf '%s|' a\tb", Some("a|b|"), Some(0)),
        ("echo a\necho b", Some("a\nb\n"), Some(0)),
        ("echo a\r\necho b", None, None),
        ("echo 日本語 é 😀", Some("日本語 é 😀\n"), Some(0)),
        ("echo \"\"a\"\"", Some("a\n"), Some(0)),
        ("echo \\\"", Some("\"\n"), Some(0)),
        ("echo a\\", None, None),
    ];
    for (cmd, want, code) in rows {
        let r = h::run_in(bash, &lab, cmd);
        let got = normalise_errors(&r.log_text);
        let (o_out, o_code) = oracle(bash, &lab, cmd);
        assert_eq!(
            (got.as_str(), r.exit_code),
            (o_out.as_str(), o_code),
            "oracle: {}",
            cmd.escape_debug()
        );
        if let Some(w) = want {
            assert_eq!(r.log_text, w, "{}", cmd.escape_debug());
        }
        if let Some(c) = code {
            assert_eq!(r.exit_code, Some(c), "{}", cmd.escape_debug());
        }
        assert!(!r.log_text.contains("PWNED"));
    }
    let r = h::run_in(bash, &lab, "echo'$SHELLOPTS'");
    assert!(
        r.log_text.contains("echo$SHELLOPTS: command not found"),
        "{}",
        r.log_text
    );
}

/// T-P2.3-16 (PowerShell): the decoded command runs exactly as written (X2, X3, N7).
#[test]
fn t16_powershell_text() {
    let ps = h::powershell();
    let lab = Lab::new("t16p");
    let rows = [
        ("Write-Output 'a\"b''c'", "a\"b'c\n"),
        ("Write-Output \"x`ty\"", "x\ty\n"),
        ("Write-Output '%PATH%!^&|<>'", "%PATH%!^&|<>\n"),
        ("Write-Output '日本語 é 😀'", "日本語 é 😀\n"),
        ("@'\n\"q\" 'q' $x\n'@", "\"q\" 'q' $x\n"),
        ("Write-Output 'back\\slash\\\\'", "back\\slash\\\\\n"),
    ];
    for (cmd, want) in rows {
        let r = h::run_in(&ps, &lab, cmd);
        assert!(r.ok, "{cmd}: {}", r.model_text);
        assert_eq!(
            r.log_text.replace("\r\n", "\n"),
            want,
            "{}",
            cmd.escape_debug()
        );
    }
    let r = h::run_in(&ps, &lab, "-Version");
    assert_eq!(r.exit_code, Some(1), "{}", r.model_text);
    assert!(r.log_text.contains("-Version"), "{}", r.log_text);
    assert!(!r.log_text.contains("Copyright"), "{}", r.log_text);
}

/// T-P2.3-17: a command that looks like a bash option runs as typed (X2, X3, N7, F1).
#[test]
fn t17_option_like_commands() {
    let Some(bash) = h::bash() else { return };
    let lab = Lab::new("t17");
    for cmd in [
        "-i",
        "-s",
        "-x",
        "--version",
        "--login",
        "--rcfile=x",
        "+o errexit",
        "-",
        "--",
    ] {
        let started = Instant::now();
        let r = h::run_opts(
            bash,
            &lab.ws,
            cmd,
            &Opts {
                timeout: h::secs(20),
                ..Opts::default()
            },
        );
        assert!(started.elapsed() < Duration::from_secs(10), "{cmd} hung");
        assert_eq!(r.exit_code, Some(127), "{cmd}: {}", r.log_text);
        assert!(
            r.log_text.contains("command not found"),
            "{cmd}: {}",
            r.log_text
        );
        assert!(!r.log_text.contains("GNU bash"), "{cmd}");
        let (o, c) = oracle(bash, &lab, cmd);
        assert_eq!(
            (normalise_errors(&r.log_text), r.exit_code),
            (o, c),
            "{cmd}"
        );
    }
    let r = h::run_in(bash, &lab, "-o xtrace; echo hi");
    assert!(
        r.log_text.contains("command not found") && r.log_text.ends_with("hi\n"),
        "{}",
        r.log_text
    );
    assert!(!r.log_text.contains("+ echo"), "{}", r.log_text);
}

/// The longest `prefix` + `unit` * n command `check_command` accepts.
fn boundary(shell: &Shell, prefix: &str, unit: &str) -> usize {
    let (mut lo, mut hi) = (0usize, 40_000usize);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if check_command(shell, &format!("{prefix}{}", unit.repeat(mid))).is_ok() {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// `n` characters of `payload`, repeated as needed.
fn take_chars(payload: &str, n: usize) -> String {
    payload.chars().cycle().take(n).collect()
}

/// The largest `n` for which `make(n)` passes `check_command` in `shell`.
fn largest(shell: &Shell, make: &dyn Fn(usize) -> String) -> usize {
    let (mut lo, mut hi) = (0usize, 40_000usize);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if check_command(shell, &make(mid)).is_ok() {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// The UTF-16 length, NUL included, of the Git Bash command line for `command` (X2, X3, X4, E1: `env.exe`, `"MSYS=disable_pcon[ <user value>]"`, each `"` written as five characters).
fn bash_line_len(shell: &Shell, command: &str) -> usize {
    use std::os::windows::ffi::OsStrExt as _;
    let quoted = |s: &str| s.encode_utf16().count() + 4 * s.matches('"').count() + 2;
    let msys = 1 + quoted(&format!(
        "MSYS=disable_pcon{}",
        std::env::var_os("MSYS").map_or_else(String::new, |v| format!(" {}", v.to_string_lossy()))
    ));
    shell.path.as_os_str().encode_wide().count()
        + 2
        + msys
        + " /usr/bin/bash --noprofile --norc -c -- ".len()
        + quoted(command)
        + 1
}

/// T-P2.3-18: the limit is the final command line's, 32,767 units, for both shells; at the limit a command is launched, one over is refused unrun (X4, A7; Paril's call D).
#[test]
fn t18_length_limit() {
    let lab = Lab::new("t18");
    let spy_dir = lab.root.join("spy");
    let spy = h::spy(&spy_dir, "bash.exe", ShellKind::Bash);
    let mixed = mixed_text();
    let mut launched = 0;
    for (name, unit) in [
        ("a", "a"),
        ("quote", "\""),
        ("backslash", "\\"),
        ("emoji", "😀"),
        ("mixed", mixed.as_str()),
    ] {
        let make = |n: usize| format!(": {}", take_chars(unit, n));
        let n = largest(&spy, &make);
        let (at, over) = (make(n), make(n + 1));
        assert!(
            bash_line_len(&spy, &at) <= MAX_COMMAND_LINE,
            "{name}: {}",
            bash_line_len(&spy, &at)
        );
        assert!(
            bash_line_len(&spy, &over) > MAX_COMMAND_LINE,
            "{name}: one more still fits"
        );
        assert!(
            matches!(
                check_command(&spy, &over),
                Err(CommandRefusal::TooLong { .. })
            ),
            "{name}"
        );
        let r = h::run_in(&spy, &lab, &over);
        assert!(!r.ok && r.exit_code.is_none());
        assert!(
            r.model_text.contains("too long") && r.model_text.contains("script file"),
            "{}",
            r.model_text
        );
        assert!(r.display.starts_with("could not run: "));
        assert_eq!(
            h::spy_reports(&spy_dir).len(),
            launched,
            "{name}: a refused command was launched"
        );
        let r = h::run_in(&spy, &lab, &at);
        assert!(r.ok, "{name} at the limit: {}", r.model_text);
        launched += 1;
        assert_eq!(
            h::spy_reports(&spy_dir).len(),
            launched,
            "{name}: the command at the limit was not launched"
        );
        if name == "a" {
            assert!(n > 32_000, "{n}");
        }
        if name == "quote" {
            assert!(n > 6_000 && n < 7_000, "{n}");
        }
    }
    let ps = h::powershell();
    for unit in ["a", "日"] {
        let n = boundary(&ps, "#", unit);
        assert!(n > 1000, "{n}");
        let r = h::run_in(&ps, &lab, &format!("#{}", unit.repeat(n)));
        assert_eq!(
            r.exit_code,
            Some(0),
            "PowerShell {unit} at the limit: {}",
            r.model_text
        );
        assert!(matches!(
            check_command(&ps, &format!("#{}", unit.repeat(n + 1))),
            Err(CommandRefusal::TooLong { .. })
        ));
        let r = h::run_in(&ps, &lab, &format!("#{}", unit.repeat(n + 1)));
        assert!(
            !r.ok && r.model_text.contains("too long"),
            "{}",
            r.model_text
        );
    }
}

/// T-P2.3-19: empty and NUL commands are refused unrun; blank ones run (X4; the coder's reading, as Q11's default).
#[test]
fn t19_empty_blank_nul() {
    let lab = Lab::new("t19");
    let dir = lab.root.join("spy");
    let spy = h::spy(&dir, "bash.exe", ShellKind::Bash);
    assert_eq!(check_command(&spy, ""), Err(CommandRefusal::Empty));
    for c in ["a\0b", "\0", "a\0", "\0a"] {
        assert_eq!(check_command(&spy, c), Err(CommandRefusal::Nul), "{c:?}");
        let r = h::run_in(&spy, &lab, c);
        assert!(!r.ok && r.model_text.contains("NUL"), "{}", r.model_text);
        assert!(r.display.starts_with("could not run: "));
    }
    let r = h::run_in(&spy, &lab, "");
    assert!(!r.ok && r.model_text.contains("empty"), "{}", r.model_text);
    assert!(h::spy_reports(&dir).is_empty());
    for c in [" ", "\t", "\n"] {
        assert!(check_command(&spy, c).is_ok());
    }
    if let Some(bash) = h::bash() {
        for c in [" ", "\t", "\n"] {
            let r = h::run_in(bash, &lab, c);
            assert_eq!(r.exit_code, Some(0), "{c:?}");
            assert!(
                r.model_text.starts_with("(no output)\n[exit code 0"),
                "{}",
                r.model_text
            );
        }
    }
    let ps = h::powershell();
    let r = h::run_in(&ps, &lab, " ");
    assert_eq!(r.exit_code, Some(0), "{}", r.model_text);
}

/// T-P2.3-20: the working folder is the start folder (X5, A15, P2.2 T3).
#[test]
fn t20_working_folder() {
    let lab = Lab::new("t20");
    let ps = h::powershell();
    let bash = h::bash();
    for start in ["", "src", "src/deep er", "日本 é", "a&b!c%PATH%^#(x)'q"] {
        let folder = if start.is_empty() {
            lab.ws.clone()
        } else {
            lab.ws.join(start)
        };
        std::fs::create_dir_all(&folder).expect("start folder");
        let o = Opts {
            start,
            ..Opts::default()
        };
        if let Some(b) = bash {
            let r = h::run_opts(b, &lab.ws, "pwd -W; cmd //c cd", &o);
            assert!(r.ok, "{start}: {}", r.model_text);
            let lines: Vec<&str> = r.log_text.lines().collect();
            assert_eq!(
                h::long(std::path::Path::new(lines[0])),
                folder,
                "{start}: {}",
                r.log_text
            );
            if start.is_ascii() {
                assert_eq!(
                    h::long(std::path::Path::new(lines[1].trim())),
                    folder,
                    "{start}"
                );
            }
        }
        let r = h::run_opts(&ps, &lab.ws, "(Get-Location).Path", &o);
        assert_eq!(
            std::path::PathBuf::from(r.log_text.trim()),
            folder,
            "{start}: {}",
            r.log_text
        );
    }
    let gone = Opts {
        start: "missing",
        ..Opts::default()
    };
    let r = h::run_opts(&ps, &lab.ws, "Write-Output ran", &gone);
    assert!(
        !r.ok && r.exit_code.is_none() && !r.log_text.contains("ran"),
        "{}",
        r.model_text
    );
    assert!(r.display.starts_with("could not run: "));
    assert!(!r.model_text.contains("Os {"), "{}", r.model_text);
    std::fs::write(lab.ws.join("afile"), "x").expect("file");
    let r = h::run_opts(
        &ps,
        &lab.ws,
        "Write-Output ran",
        &Opts {
            start: "afile",
            ..Opts::default()
        },
    );
    assert!(!r.ok && !r.log_text.contains("ran"), "{}", r.model_text);
    let r = h::run_opts(
        &ps,
        &lab.ws,
        "Write-Output ran",
        &Opts {
            start: "../..",
            ..Opts::default()
        },
    );
    assert!(!r.ok && !r.log_text.contains("ran"), "{}", r.model_text);
    let deep = lab
        .ws
        .join("l".repeat(120))
        .join("m".repeat(120))
        .join("n".repeat(40));
    std::fs::create_dir_all(format!(r"\\?\{}", deep.display())).expect("long folder");
    let rel = deep
        .strip_prefix(&lab.ws)
        .expect("rel")
        .to_string_lossy()
        .replace('\\', "/");
    let r = h::run_opts(
        &ps,
        &lab.ws,
        "(Get-Location).Path",
        &Opts {
            start: &rel,
            ..Opts::default()
        },
    );
    if r.ok {
        assert_eq!(std::path::PathBuf::from(r.log_text.trim()), deep);
    } else {
        assert!(
            r.exit_code.is_none() && r.display.starts_with("could not run: "),
            "{}",
            r.model_text
        );
    }
    let target = lab.root.join("elsewhere");
    std::fs::create_dir_all(&target).expect("elsewhere");
    let ok = h::output(
        std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(lab.ws.join("jct"))
            .arg(&target),
    )
    .is_ok_and(|o| o.status.success());
    assert!(ok);
    let r = h::run_opts(
        &ps,
        &lab.ws,
        "(Get-Location).Path",
        &Opts {
            start: "jct",
            ..Opts::default()
        },
    );
    assert_eq!(
        std::path::PathBuf::from(r.log_text.trim()),
        lab.ws.join("jct")
    );
    std::fs::remove_dir(lab.ws.join("jct")).expect("remove junction");
}

/// T-P2.3-21: standard input is the null device (X6, N5, A8).
#[test]
fn t21_stdin_null() {
    let lab = Lab::new("t21");
    let dir = lab.root.join("spy");
    let spy = h::spy(&dir, "bash.exe", ShellKind::Bash);
    let r = h::run_in(&spy, &lab, "out=6f6b");
    assert!(r.ok);
    let rep = &h::spy_reports(&dir)[0];
    assert_eq!(rep["stdinRead"], true);
    assert_eq!(rep["stdinBytes"], 0);
    let quick = |shell: &Shell, cmd: &str, want: Option<&str>| {
        let started = Instant::now();
        let r = h::run_opts(
            shell,
            &lab.ws,
            cmd,
            &Opts {
                timeout: h::secs(30),
                ..Opts::default()
            },
        );
        assert!(started.elapsed() < Duration::from_secs(10), "{cmd} waited");
        assert!(!r.timed_out, "{cmd}");
        if let Some(w) = want {
            assert_eq!(r.log_text.replace("\r\n", "\n").trim(), w, "{cmd}");
        }
    };
    if let Some(b) = h::bash() {
        quick(b, "cat", Some(""));
        quick(b, "read x; echo \"rc=$?\"", Some("rc=1"));
        quick(b, "head -c 10", Some(""));
        quick(b, "cat -", Some(""));
        quick(b, "wc -c", Some("0"));
        quick(b, "cmd //c \"set /p x=\"", None);
        quick(b, "findstr x", None);
        quick(b, "git credential fill", None);
    }
    let ps = h::powershell();
    quick(&ps, "[Console]::In.ReadToEnd().Length", Some("0"));
    quick(&ps, "Read-Host", None);
    quick(&ps, "$input | Measure-Object | % Count", Some("0"));
    quick(&ps, "cmd /c \"set /p x=\"", None);
}

/// T-P2.3-21 ([P] row): the daemon's own standard input, a pipe held open with data, never reaches a command.
#[test]
fn t21_daemon_stdin_not_passed() {
    if h::is_child() {
        let Some(b) = h::bash() else { return };
        let lab = Lab::new("t21c");
        let r = h::run_in(b, &lab, "cat");
        assert_eq!(r.log_text, "");
        return;
    }
    if h::bash().is_none() {
        return;
    }
    let exe = std::env::current_exe().expect("exe");
    let mut child = svapna_winsys::spawn::spawn(
        std::process::Command::new(exe)
            .args([
                "b_run::t21_daemon_stdin_not_passed",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(h::CHILD, "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped()),
    )
    .expect("child");
    let mut stdin = child.stdin.take().expect("stdin");
    std::io::Write::write_all(&mut stdin, b"PWNED\n").expect("write");
    let out = child.wait_with_output().expect("child output");
    drop(stdin);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("1 passed"), "{text}");
}

/// T-P2.3-22: a program reading the hidden console waits until the timeout (X6, T2, A8).
#[test]
fn t22_console_reader_times_out() {
    let lab = Lab::new("t22");
    let ps = h::powershell();
    let mut shells: Vec<(&Shell, &str)> = vec![(&ps, "cmd /c \"set /p x=<CON\"")];
    if let Some(b) = h::bash() {
        shells.push((b, "cmd //c \"set /p x=<CON\""));
    }
    for (shell, cmd) in shells {
        let started = Instant::now();
        let r = h::run_opts(
            shell,
            &lab.ws,
            cmd,
            &Opts {
                timeout: h::secs(2),
                ..Opts::default()
            },
        );
        let took = started.elapsed();
        assert!(r.timed_out, "{cmd}: {}", r.model_text);
        assert!(took >= Duration::from_millis(1900), "{took:?}");
        if h::full() {
            assert!(took < Duration::from_secs(4), "{took:?}");
        }
        assert!(
            r.model_text
                .contains("If it was waiting for input, it can't get any here.")
        );
    }
}

/// T-P2.3-23: one pipe keeps the order of writes (X7).
#[test]
fn t23_output_order() {
    let lab = Lab::new("t23");
    if let Some(b) = h::bash() {
        let r = h::run_in(b, &lab, "echo a; echo b >&2; echo c; echo d >&2");
        assert_eq!(r.log_text, "a\nb\nc\nd\n");
        let r = h::run_in(
            b,
            &lab,
            "for i in $(seq 2000); do echo o$i; echo e$i >&2; done",
        );
        let want: String = (1..=2000).map(|i| format!("o{i}\ne{i}\n")).collect();
        assert_eq!(r.log_text, want);
    }
    let ps = h::powershell();
    let r = h::run_in(&ps, &lab, "Write-Output a; Write-Error b; Write-Output c");
    let t = r.log_text;
    let (a, b, c) = (
        t.find("a\r\n").expect("a"),
        t.find('b').expect("b"),
        t.rfind("c\r\n").expect("c"),
    );
    assert!(a < b && b < c, "{t}");
}

/// T-P2.3-24: exit codes under bash, as bash itself gives them (X8, R1).
#[test]
fn t24_bash_exit_codes() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t24");
    for (cmd, code) in [
        ("true", 0),
        ("false", 1),
        ("exit 3", 3),
        ("exit 255", 255),
        ("exit 256", 0),
        ("exit -1", 255),
        ("cmd //c exit 300", 44),
        ("cmd //c exit 3", 3),
        ("nonexistent-cmd-p23", 127),
    ] {
        let r = h::run_in(b, &lab, cmd);
        assert_eq!(r.exit_code, Some(code), "{cmd}");
        assert_eq!(r.ok, code == 0, "{cmd}");
        let (_, oc) = oracle(b, &lab, cmd);
        assert_eq!(oc, Some(code), "oracle {cmd}");
    }
    let r = h::run_in(b, &lab, "kill -9 $$");
    assert!(
        !r.ok && !r.timed_out && !r.stopped && r.exit_code.is_some(),
        "{}",
        r.model_text
    );
}

/// T-P2.3-25: exit codes under PowerShell (X8, A14; Fable's X8 ruling: any recorded error gives 1).
#[test]
fn t25_powershell_exit_codes() {
    let ps = h::powershell();
    let lab = Lab::new("t25");
    let rows: [(&str, i32); 17] = [
        ("Write-Output ok", 0),
        ("cmd /c exit 3", 3),
        ("cmd /c exit 3; Write-Output hi", 3),
        ("cmd /c exit 0", 0),
        ("cmd /c exit 300", 300),
        ("cmd /c exit -1", -1),
        ("throw 'x'", 1),
        ("Write-Error x", 1),
        ("Get-Item C:\\nope-xyz-p23", 1),
        ("exit 7", 7),
        ("[Environment]::Exit(9)", 9),
        ("if (", 1),
        ("$global:LASTEXITCODE = 5", 5),
        (
            "$ErrorActionPreference = 'Stop'; Write-Error x; Write-Output after",
            1,
        ),
        (
            "try { Get-Item C:\\nope-xyz-p23 -ErrorAction Stop } catch { 'handled' }",
            1,
        ),
        (
            "Remove-Variable * -Scope Global -ErrorAction SilentlyContinue; cmd /c exit 4",
            4,
        ),
        (
            "function Get-Variable {}; function Write-Output {}; cmd /c exit 6",
            6,
        ),
    ];
    for (cmd, code) in rows {
        let r = h::run_in(&ps, &lab, cmd);
        assert_eq!(r.exit_code, Some(code), "{cmd}: {}", r.model_text);
        assert_eq!(r.ok, code == 0, "{cmd}");
        if cmd.contains("after") {
            assert!(
                !r.log_text.lines().any(|l| l.trim() == "after"),
                "{}",
                r.log_text
            );
        }
    }
}

/// T-P2.3-26: PowerShell writes plain UTF-8 text, never CLIXML or a byte-order mark; native output follows the console's code page, 65001 under PowerShell (X2, A14, O1, Fable's O1 ruling).
#[test]
fn t26_powershell_plain_text() {
    let ps = h::powershell();
    let lab = Lab::new("t26");
    let rows = [
        ("Write-Error x", "x"),
        ("Write-Warning y", "WARNING: y"),
        ("Write-Verbose v -Verbose", "VERBOSE: v"),
        ("Write-Information i -InformationAction Continue", "i"),
        (
            "Write-Progress -Activity a -Status s; Start-Sleep -Milliseconds 300; Write-Output done",
            "done",
        ),
        ("$host.UI.WriteErrorLine('e')", "e"),
        ("Write-Output 'é 日本 😀'", "é 日本 😀"),
        ("cmd /c echo é", "é"),
    ];
    for (cmd, want) in rows {
        let r = h::run_in(&ps, &lab, cmd);
        let t = &r.log_text;
        assert!(
            !t.contains("CLIXML") && !t.contains("<Objs") && !t.contains("<S S="),
            "{cmd}: {t}"
        );
        assert!(!t.starts_with('\u{FEFF}'), "{cmd}: BOM");
        assert!(t.contains(want), "{cmd}: {t}");
        assert!(
            !r.model_text.contains(LOSSY_NOTE),
            "{cmd}: {}",
            r.model_text
        );
    }
    if let Some(b) = h::bash() {
        let r = h::run_in(b, &lab, "cmd //c echo é");
        assert!(
            r.log_text.contains('é')
                || (r.log_text.contains('\u{FFFD}') && r.model_text.contains(LOSSY_NOTE)),
            "{}",
            r.model_text
        );
    }
}

/// T-P2.3-27: PowerShell under restrictive settings runs or fails plainly, never another command, CLIXML or a hang (X2, X8, R2).
#[test]
fn t27_powershell_restricted() {
    if h::is_child() {
        let ps = h::powershell();
        let lab = Lab::new("t27c");
        let mode = std::env::var("P23_MODE").unwrap_or_default();
        let started = Instant::now();
        let r = h::run_opts(
            &ps,
            &lab.ws,
            "Write-Output ok",
            &Opts {
                timeout: h::secs(30),
                ..Opts::default()
            },
        );
        assert!(started.elapsed() < Duration::from_secs(25), "hang");
        assert!(!r.log_text.contains("CLIXML"));
        if mode == "lockdown" {
            assert!(
                r.ok && r.log_text.trim() == "ok" || !r.ok && r.exit_code.is_some(),
                "{}",
                r.model_text
            );
        } else {
            assert!(r.ok && r.log_text.trim() == "ok", "{}", r.model_text);
            let r = h::run_in(&ps, &lab, "cmd /c exit 3");
            assert_eq!(r.exit_code, Some(3));
        }
        return;
    }
    let lab = Lab::new("t27");
    let empty = lab.root.join("modules");
    std::fs::create_dir_all(&empty).expect("modules");
    for (k, v, mode) in [
        (
            "PSExecutionPolicyPreference",
            "Restricted".to_owned(),
            "policy",
        ),
        ("__PSLockdownPolicy", "4".to_owned(), "lockdown"),
        (
            "PSModulePath",
            empty.to_string_lossy().into_owned(),
            "modules",
        ),
    ] {
        h::in_child(
            "b_run::t27_powershell_restricted",
            &h::vars(&[(k, &v), ("P23_MODE", mode)]),
            &[],
        );
    }
}

/// T-P2.3-30: concurrent commands don't hold each other open or mix output (X10, X7, J1).
#[test]
fn t30_concurrent_runs() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t30");
    for i in 0..15 {
        let stop = AtomicBool::new(false);
        std::thread::scope(|s| {
            let slow = s.spawn(|| {
                h::run_opts(
                    b,
                    &lab.ws,
                    "sleep 30",
                    &Opts {
                        stop: Some(&stop),
                        ..Opts::default()
                    },
                )
            });
            let started = Instant::now();
            let r = h::run_in(b, &lab, "echo a");
            let took = started.elapsed();
            stop.store(true, std::sync::atomic::Ordering::SeqCst);
            assert_eq!(r.log_text, "a\n", "iteration {i}");
            if h::full() {
                assert!(took < Duration::from_secs(4), "iteration {i}: {took:?}");
            }
            assert!(slow.join().expect("slow").stopped);
        });
    }
    let results: Vec<(usize, String)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..10)
            .map(|k| {
                let lab = &lab;
                s.spawn(move || {
                    (
                        k,
                        h::run_in(
                            b,
                            lab,
                            &format!("for i in $(seq 10000); do echo {k}:$i; done"),
                        )
                        .log_text,
                    )
                })
            })
            .collect();
        hs.into_iter().map(|j| j.join().expect("run")).collect()
    });
    for (k, text) in results {
        let want: String = (1..=10_000).map(|i| format!("{k}:{i}\n")).collect();
        assert!(text == want, "run {k} mixed or lost output");
    }
}

/// T-P2.3-30 (X10, Fable's ruling): a process svapna starts elsewhere at the same moment never inherits a run's pipe, so the run still ends at once.
#[test]
fn t30_concurrent_spawn_does_not_inherit() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t30s");
    let done = AtomicBool::new(false);
    let git =
        svapna_store::locate_git(&svapna_store::GitLocatorInputs::from_system()).expect("git");
    std::thread::scope(|s| {
        s.spawn(|| {
            while !done.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = svapna_winsys::job::spawn_in_job(
                    std::process::Command::new(&git)
                        .args(["hash-object", "--stdin"])
                        .stdin(std::process::Stdio::piped())
                        .stdout(std::process::Stdio::null()),
                )
                .map(|(mut child, job)| {
                    std::thread::sleep(Duration::from_millis(3000));
                    drop(child.stdin.take());
                    let _ = child.wait();
                    drop(job);
                });
            }
        });
        let mut slow = 0;
        for _ in 0..30 {
            let started = Instant::now();
            let r = h::run_in(b, &lab, "echo a");
            assert_eq!(r.log_text, "a\n");
            if started.elapsed() > Duration::from_secs(2) {
                slow += 1;
            }
        }
        done.store(true, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(slow, 0, "runs held open by a concurrently started process");
    });
}

/// T-P2.3-31: leftovers are stopped when the shell exits, and the result says so (X11, A9, J3).
#[test]
fn t31_leftovers_stopped() {
    let lab = Lab::new("t31");
    let job = svapna_agent::shell::AgentJob::new().expect("job");
    let o = Opts {
        job: Some(&job),
        ..Opts::default()
    };
    let mut rows: Vec<(Shell, &str, bool)> = Vec::new();
    if let Some(b) = h::bash() {
        for cmd in [
            "sleep 1000 & cat /proc/$!/winpid",
            "(sleep 1000 &)",
            "nohup sleep 1000 >/dev/null 2>&1 &",
            "sleep 1000 & disown",
            "cmd //c \"start /b ping -n 1000 127.0.0.1\" >/dev/null",
            "powershell -NoProfile -Command \"Start-Process ping -ArgumentList '-n','1000','127.0.0.1' -WindowStyle Hidden\"",
        ] {
            rows.push((b.clone(), cmd, cmd.contains("winpid")));
        }
    }
    rows.push((h::powershell(), "(Start-Process ping -ArgumentList '-n','1000','127.0.0.1' -WindowStyle Hidden -PassThru).Id", true));
    for (shell, cmd, prints_pid) in rows {
        let started = Instant::now();
        let r = h::run_opts(&shell, &lab.ws, cmd, &o);
        let took = started.elapsed();
        assert!(took < Duration::from_secs(20), "{cmd}: {took:?}");
        assert_eq!(r.exit_code, Some(0), "{cmd}: {}", r.model_text);
        assert!(r.ok);
        assert!(r.leftovers_stopped, "{cmd}: {}", r.model_text);
        assert!(r.model_text.contains(LEFTOVERS_NOTE), "{cmd}");
        assert!(r.duration < Duration::from_secs(15));
        if prints_pid {
            let pid = h::numbers(&r.log_text)[0];
            let exe = if cmd.contains("ping") {
                "PING.EXE"
            } else {
                "sleep.exe"
            };
            assert!(
                !h::alive_named(pid, exe),
                "{cmd}: leftover {pid} still running"
            );
        }
        let names = svapna_winsys::launch::process_exe_names().expect("snapshot");
        let left: Vec<String> = h::agent_pids(&job)
            .iter()
            .map(|p| {
                names
                    .iter()
                    .find(|(q, _)| q == p)
                    .map_or_else(String::new, |(_, n)| format!("{p} {}", n.to_string_lossy()))
            })
            .filter(|l| !l.to_ascii_lowercase().ends_with(" conhost.exe"))
            .collect();
        assert!(
            left.is_empty(),
            "{cmd}: processes left in the agent job: {left:?}"
        );
        assert!(
            h::wait_for(Duration::from_secs(3), || h::agent_pids(&job).is_empty()),
            "{cmd}: a console host outlived the run by 3 s"
        );
    }
}

/// T-P2.3-32: a clean command says nothing about leftovers (X11, A9).
#[test]
fn t32_clean_commands_no_leftovers() {
    let lab = Lab::new("t32");
    let mut rows: Vec<(Shell, &str)> = Vec::new();
    if let Some(b) = h::bash() {
        for cmd in [
            "echo hi",
            "cmd //c echo hi",
            "git --version",
            "powershell -NoProfile -Command \"Write-Output hi\"",
        ] {
            rows.push((b.clone(), cmd));
        }
    }
    let ps = h::powershell();
    rows.push((ps.clone(), "Write-Output hi"));
    rows.push((ps, "cmd /c echo hi"));
    for (shell, cmd) in rows {
        for i in 0..10 {
            let r = h::run_in(&shell, &lab, cmd);
            assert!(r.ok, "{cmd}: {}", r.model_text);
            assert!(
                !r.leftovers_stopped && !r.model_text.contains(LEFTOVERS_NOTE),
                "{cmd} run {i}: {}",
                r.model_text
            );
        }
    }
}

/// T-P2.3-33: output and leftovers around the shell's exit (X11, O5).
#[test]
fn t33_output_around_exit() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t33");
    let r = h::run_in(b, &lab, "(sleep 0.5; echo late) & echo early");
    assert_eq!(r.log_text, "early\n");
    assert!(r.leftovers_stopped);
    let r = h::run_in(b, &lab, "{ echo bg; sleep 1000; } & sleep 0.3; echo fg");
    assert!(
        r.log_text.contains("bg\n") && r.log_text.contains("fg\n"),
        "{}",
        r.log_text
    );
    assert!(r.leftovers_stopped);
    let started = Instant::now();
    let r = h::run_in(
        b,
        &lab,
        "(head -c 10000000 /dev/zero | tr '\\0' x) & sleep 0.2",
    );
    assert!(started.elapsed() < Duration::from_secs(20));
    assert!(r.ok);
    let odd = r
        .log_text
        .lines()
        .filter(|l| !(l.starts_with("[… ") && l.contains("bytes left out")))
        .find(|l| !l.bytes().all(|c| c == b'x'));
    assert!(odd.is_none(), "unexpected output: {odd:?}");
    let r = h::run_in(b, &lab, "exec 1>&- 2>&-; sleep 1");
    assert!(r.ok, "{}", r.model_text);
    assert!(
        r.model_text.starts_with("(no output)\n"),
        "{}",
        r.model_text
    );
}

/// T-P2.3-15 (long rows): the largest command that fits arrives exact through `$BASH_EXECUTION_STRING`, and one character more is refused unrun; bare long texts and the comment-plus-`printf` regression for bug 1 included (X3, X4, N7; Paril's call D).
#[test]
fn t15_long_text() {
    let Some(bash) = h::bash() else { return };
    let lab = Lab::new("t15l");
    let frame = "\nprintf '%s' \"$BASH_EXECUTION_STRING\"";
    let mixed = mixed_text();
    for (name, payload) in [
        ("a", "a"),
        ("backslashes", "\\"),
        ("quotes", "\""),
        ("emoji", "😀"),
        ("mixed", mixed.as_str()),
    ] {
        let make = |n: usize| format!("# {}{frame}", take_chars(payload, n));
        let n = largest(bash, &make);
        assert!(n > 6_000, "{name}: only {n} characters fit");
        let at = make(n);
        let r = h::run_in(bash, &lab, &at);
        assert_eq!(r.exit_code, Some(0), "{name} at the limit");
        assert!(
            r.log_text == at,
            "{name}: a {}-unit command arrived changed",
            at.encode_utf16().count()
        );
        let over = make(n + 1);
        assert!(
            matches!(
                check_command(bash, &over),
                Err(CommandRefusal::TooLong { .. })
            ),
            "{name}"
        );
        let r = h::run_in(bash, &lab, &over);
        assert!(
            !r.ok && r.exit_code.is_none() && r.log_text.contains("too long"),
            "{name} one over: {}",
            r.model_text
        );
    }
    for units in [8_186usize, 8_187, 8_200, 20_000] {
        let cmd = format!("# {}{frame}", "a".repeat(units - 2 - frame.len()));
        assert_eq!(cmd.encode_utf16().count(), units);
        let r = h::run_in(bash, &lab, &cmd);
        assert!(r.log_text == cmd, "a {units}-unit command was cut (bug 1)");
    }
}

/// T-P2.3-20 (g): a workspace given in verbatim form (as `std::fs::canonicalize` returns it) reaches the shell as is, so `cmd` falls back to the Windows folder (X5).
#[test]
fn t20_verbatim_workspace() {
    let Some(b) = h::bash() else { return };
    let lab = Lab::new("t20v");
    let verbatim = std::path::PathBuf::from(format!(r"\\?\{}", lab.ws.display()));
    let r = h::run_opts(b, &verbatim, "pwd -W; cmd //c cd", &Opts::default());
    let lines: Vec<&str> = r.log_text.lines().collect();
    assert_eq!(
        h::long(std::path::Path::new(lines[0])),
        lab.src(),
        "{}",
        r.log_text
    );
    let last = lines.last().expect("cd").trim();
    assert_eq!(
        h::long(std::path::Path::new(last)),
        lab.src(),
        "{}",
        r.log_text
    );
}

/// T-P2.3-25 (strict mode row): a command that turns on strict mode breaks the stub's exit-code logic, so a successful command reports exit 1 and an error (X8, X2).
#[test]
fn t25_strict_mode_command() {
    let ps = h::powershell();
    let lab = Lab::new("t25s");
    let r = h::run_in(&ps, &lab, "Set-StrictMode -Version Latest; Write-Output ok");
    assert_eq!(r.exit_code, Some(0), "{}", r.model_text);
    assert_eq!(r.log_text.trim(), "ok");
}
