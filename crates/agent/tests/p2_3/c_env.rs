//! The child's environment and the redaction list (E1 to E4; A2, A5, A11): T-P2.3-35 to 44. The base environment is this process's own, so each case runs its body in a child copy of the test binary with the variables it needs.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt as _;

use svapna_agent::shell::{KEYS_UNREADABLE, Shell, ShellRun};
use svapna_policy::ShellKind;
use svapna_protocol::Secret;

use crate::a_find::{LAYOUTS, inputs, install_of};
use crate::h::{self, GH, HK, HK2, Lab, Opts};

fn spy_run(label: &str, command: &str, held: &[Secret]) -> (ShellRun, serde_json::Value) {
    let lab = Lab::new(label);
    let dir = lab.root.join("spy");
    let spy = h::spy(&dir, "powershell.exe", ShellKind::Powershell);
    let r = h::run_opts(
        &spy,
        &lab.ws,
        command,
        &Opts {
            held: Some(held),
            ..Opts::default()
        },
    );
    let reports = h::spy_reports(&dir);
    assert_eq!(reports.len(), 1, "{}", r.model_text);
    (r, reports[0].clone())
}

const REMOVED: &[&str] = &[
    "SVAPNA_HOME",
    "svapna_home",
    "BASH_ENV",
    "ENV",
    "SHELLOPTS",
    "BASHOPTS",
    "PS4",
    "BASH_XTRACEFD",
    "BASH_COMPAT",
    "POSIXLY_CORRECT",
    "GLOBIGNORE",
    "CDPATH",
    "BASH_FUNC_echo%%",
    "BASH_FUNC_ls()",
    "bash_func_x%%",
    "BASH_FUNC_",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_KEY_0",
    "GIT_CONFIG_VALUE_0",
    "GIT_CONFIG_KEY_17",
    "git_config_value_3",
    "GIT_CONFIG_KEY_007",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_SHALLOW_FILE",
    "GIT_PREFIX",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_QUARANTINE_PATH",
];

const KEPT: &[&str] = &[
    "SVAPNA_HOME_OLD",
    "MY_SVAPNA_HOME",
    "ENVIRONMENT",
    "BASH_ENVX",
    "GIT_DIRS",
    "MY_GIT_DIR",
    "GIT_CONFIG_NOSYSTEM",
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_SYSTEM",
    "MY_SHELLOPTS",
    "PS4X",
    "CDPATHS",
    "BASH_VERSION_PIN",
    "XBASH_FUNC_y",
    "GIT_PREFIXES",
    "GIT_SSH_COMMAND",
    "GIT_EXEC_PATH",
    "GIT_CONFIG_KEY_",
    "GIT_CONFIG_KEY_x",
    "GIT_CONFIG_VALUE_-1",
    "MY_VAR",
    "MSYS_NO_PATHCONV",
    "NODE_OPTIONS",
    "EMPTY",
];

/// T-P2.3-35, 36: the child's environment is the base minus E2's names (case-insensitively) plus E4's four variables, with no name twice (E1, E2, E4, F2; the coder's reading of `GIT_CONFIG_KEY_<n>`: digits only).
#[test]
fn t35_t36_child_environment() {
    if h::is_child() {
        let base: Vec<(String, String)> = std::env::vars_os()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.to_string_lossy().into_owned(),
                )
            })
            .collect();
        let (r, rep) = spy_run("t35c", "out=6f6b", &[]);
        assert!(r.ok);
        let child = h::spy_env(&rep);
        let mut names: Vec<String> = child.iter().map(|(k, _)| k.to_ascii_uppercase()).collect();
        let total = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), total, "a name appears twice");
        for name in REMOVED {
            assert!(h::spy_var(&rep, name).is_none(), "{name} reached the child");
        }
        assert!(
            h::spy_var(&rep, "git_prefix2").is_some(),
            "git_prefix2 is not GIT_PREFIX and stays"
        );
        for name in KEPT {
            let want = base.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
            assert_eq!(h::spy_var(&rep, name), want, "{name}");
        }
        for (name, value) in E4 {
            assert_eq!(h::spy_var(&rep, name).as_deref(), Some(value), "{name}");
        }
        assert_eq!(
            h::spy_var(&rep, "GREETING").as_deref(),
            Some("héllo 日本 😀")
        );
        assert_eq!(h::spy_var(&rep, "BIG").map(|v| v.len()), Some(32_000));
        for (k, v) in &base {
            let upper = k.to_ascii_uppercase();
            if REMOVED.iter().any(|r| r.eq_ignore_ascii_case(k))
                || E4.iter().any(|(n, _)| *n == upper)
                || k == h::CHILD
            {
                continue;
            }
            assert_eq!(
                h::spy_var(&rep, k).as_deref(),
                Some(v.as_str()),
                "{k} changed or dropped"
            );
        }
        return;
    }
    let mut set: Vec<(OsString, OsString)> = REMOVED
        .iter()
        .map(|n| (OsString::from(n), OsString::from("v")))
        .collect();
    set.extend(h::vars(&[("git_prefix2", "kept")]));
    set.extend(KEPT.iter().map(|n| {
        (
            OsString::from(n),
            OsString::from(if *n == "EMPTY" { "" } else { "kept value" }),
        )
    }));
    set.extend(h::vars(&[
        ("GREETING", "héllo 日本 😀"),
        ("BIG", &"x".repeat(32_000)),
        ("git_terminal_prompt", "1"),
    ]));
    h::in_child("c_env::t35_t36_child_environment", &set, &[]);
}

/// T-P2.3-36 (real git): git-pointing and config-injecting variables don't reach git in the shell (E2).
#[test]
fn t36_git_variables_ignored() {
    if h::is_child() {
        let Some(b) = h::bash() else { return };
        let ws = std::path::PathBuf::from(std::env::var_os("P23_WS").expect("ws"));
        let markers = std::path::PathBuf::from(std::env::var_os("P23_MARKERS").expect("markers"));
        let o = Opts {
            start: "",
            ..Opts::default()
        };
        let r = h::run_opts(b, &ws, "git rev-parse --absolute-git-dir", &o);
        assert_eq!(
            h::long(std::path::Path::new(r.log_text.trim())),
            ws.join(".git"),
            "{}",
            r.model_text
        );
        let r = h::run_opts(b, &ws, "git st", &o);
        assert!(!r.ok, "{}", r.model_text);
        let r = h::run_opts(b, &ws, "git status --short", &o);
        assert!(r.ok, "{}", r.model_text);
        assert!(!markers.exists(), "injected git config ran");
        return;
    }
    if h::bash().is_none() {
        return;
    }
    let lab = Lab::new("t36");
    let other = lab.root.join("other");
    std::fs::create_dir_all(&other).expect("other");
    for d in [&lab.ws, &other] {
        let ok = h::output(
            std::process::Command::new(
                svapna_store::locate_git(&svapna_store::GitLocatorInputs::from_system())
                    .expect("git"),
            )
            .args(["init", "-q"])
            .current_dir(d),
        )
        .is_ok_and(|o| o.status.success());
        assert!(ok, "git init");
    }
    let markers = lab.root.join("markers.log");
    let m = markers.to_string_lossy().replace('\\', "/");
    h::in_child(
        "c_env::t36_git_variables_ignored",
        &h::vars(&[
            ("P23_WS", &lab.ws.to_string_lossy()),
            ("P23_MARKERS", &markers.to_string_lossy()),
            ("GIT_DIR", &other.join(".git").to_string_lossy()),
            ("GIT_CONFIG_COUNT", "1"),
            ("GIT_CONFIG_KEY_0", "alias.st"),
            ("GIT_CONFIG_VALUE_0", &format!("!touch '{m}'")),
            (
                "GIT_CONFIG_PARAMETERS",
                &format!("'core.fsmonitor'='touch {m}'"),
            ),
        ]),
        &[],
    );
}

/// T-P2.3-37: held keys are removed wherever they appear, in the shell and its children (E2, N1, A2).
#[test]
fn t37_held_keys_removed() {
    let names_removed = [
        "GEMINI_API_KEY",
        "PROXY_URL",
        "PADDED",
        "LEADING",
        "LIST",
        "QUOTED",
        "K2",
    ];
    let names_kept = ["OTHER_KEY", "GEMINI_API_KEY_2", "HALF", "UPPER"];
    if h::is_child() {
        let held = vec![Secret::new(HK.to_owned()), Secret::new(HK2.to_owned())];
        let (_, rep) = spy_run("t37c", "out=6f6b", &held);
        for n in names_removed {
            assert!(h::spy_var(&rep, n).is_none(), "{n} reached the child");
        }
        for n in names_kept {
            assert!(h::spy_var(&rep, n).is_some(), "{n} was removed");
        }
        for (_, v) in h::spy_env(&rep) {
            assert!(
                !v.contains(HK) && !v.contains(HK2),
                "a held key reached the child"
            );
        }
        let lab = Lab::new("t37r");
        let list = names_removed.join(" ");
        let o = Opts {
            held: Some(&held),
            ..Opts::default()
        };
        if let Some(b) = h::bash() {
            let r = h::run_opts(
                b,
                &lab.ws,
                &format!(
                    "for n in {list}; do printenv $n >/dev/null && echo has-$n; done; cmd //c set | grep -c -e {HK} -e {HK2}; powershell -NoProfile -Command \"(gci env: | ? {{ \\$_.Value -clike '*{HK}*' -or \\$_.Value -clike '*{HK2}*' }}).Count\""
                ),
                &o,
            );
            assert!(!r.log_text.contains("has-"), "{}", r.log_text);
            assert_eq!(h::numbers(&r.log_text), [0, 0], "{}", r.log_text);
        }
        let ps = h::powershell();
        let r = h::run_opts(
            &ps,
            &lab.ws,
            &format!(
                "(gci env: | ? {{ $_.Value -clike '*{HK}*' -or $_.Value -clike '*{HK2}*' }}).Count"
            ),
            &o,
        );
        assert_eq!(r.log_text.trim(), "0", "{}", r.model_text);
        return;
    }
    let upper = HK.to_uppercase();
    h::in_child(
        "c_env::t37_held_keys_removed",
        &h::vars(&[
            ("GEMINI_API_KEY", HK),
            ("PROXY_URL", &format!("https://u:{HK}@proxy.test:8080")),
            ("PADDED", &format!("{HK} ")),
            ("LEADING", &format!("  {HK}")),
            ("LIST", &format!("a;{HK};b")),
            ("QUOTED", &format!("\"{HK}\"")),
            ("K2", HK2),
            (
                "OTHER_KEY",
                concat!("AI", "za", "OTHER-0123456789abcdefghijklmnopqrs"),
            ),
            ("GEMINI_API_KEY_2", "a-different-value-for-another-project"),
            ("HALF", &HK[..20]),
            ("UPPER", &upper),
        ]),
        &[],
    );
}

/// T-P2.3-38: held-key edge values (E2, N1, pending Q18 defaults).
#[test]
fn t38_held_key_edges() {
    if h::is_child() {
        let (r, rep) = spy_run("t38a", "out=6f6b", &[Secret::new(String::new())]);
        assert!(r.ok);
        assert!(
            h::spy_var(&rep, "PATH").is_some(),
            "an empty held key removed everything"
        );
        assert_eq!(h::spy_var(&rep, "EDGE_EQ").as_deref(), Some("x=y;z%w"));
        let (r, rep) = spy_run("t38b", "out=6f6b", &[Secret::new("x=y;z%".to_owned())]);
        assert!(r.ok);
        assert!(h::spy_var(&rep, "EDGE_EQ").is_none());
        let (r, rep) = spy_run("t38c", "out=6f6b", &[Secret::new("ключ-日本".to_owned())]);
        assert!(r.ok);
        assert!(h::spy_var(&rep, "EDGE_UNI").is_none());
        let (r, rep) = spy_run("t38d", "out=6f6b", &[Secret::new(" padded ".to_owned())]);
        assert!(r.ok);
        assert!(h::spy_var(&rep, "EDGE_PAD").is_none());
        assert!(h::spy_var(&rep, "EDGE_NOPAD").is_some());
        let (r, rep) = spy_run("t38e", "out=6f6b", &[Secret::new("a".to_owned())]);
        assert!(r.ok, "{}", r.model_text);
        for (_, v) in h::spy_env(&rep) {
            assert!(
                !v.contains('a'),
                "a one-character held key left a value holding it"
            );
        }
        return;
    }
    h::in_child(
        "c_env::t38_held_key_edges",
        &h::vars(&[
            ("EDGE_EQ", "x=y;z%w"),
            ("EDGE_UNI", "pre ключ-日本 post"),
            ("EDGE_PAD", "q padded q"),
            ("EDGE_NOPAD", "qpaddedq"),
        ]),
        &[],
    );
}

/// T-P2.3-39: held keys that can't be read: nothing runs; an empty list runs normally (E2, A2, R1).
#[test]
fn t39_keys_unreadable() {
    let lab = Lab::new("t39");
    let dir = lab.root.join("spy");
    let spy = h::spy(&dir, "bash.exe", ShellKind::Bash);
    let r = h::run_opts(
        &spy,
        &lab.ws,
        "out=6f6b",
        &Opts {
            held: None,
            ..Opts::default()
        },
    );
    assert!(!r.ok && r.exit_code.is_none());
    assert!(r.model_text.contains(KEYS_UNREADABLE), "{}", r.model_text);
    assert!(r.display.starts_with("could not run: "));
    assert!(h::spy_reports(&dir).is_empty());
    let r = h::run_opts(&spy, &lab.ws, "out=6f6b", &Opts::default());
    assert!(r.ok);
    assert_eq!(h::spy_reports(&dir).len(), 1);
}

/// T-P2.3-40: variables that aren't valid Unicode pass through, and held-key removal still applies to them (E1, E2, R2).
#[test]
fn t40_non_unicode_environment() {
    if h::is_child() {
        let (r, rep) = spy_run("t40c", "out=6f6b", &h::held_hk());
        assert!(r.ok, "{}", r.model_text);
        assert!(h::spy_var(&rep, "BAD_VAL").is_some(), "BAD_VAL dropped");
        assert!(h::spy_var(&rep, "BAD_TOKEN").is_some(), "BAD_TOKEN dropped");
        assert!(
            h::spy_var(&rep, "WITH_KEY").is_none(),
            "a held key in a non-Unicode value reached the child"
        );
        return;
    }
    let w = |parts: &[&[u16]]| OsString::from_wide(&parts.concat());
    let hk: Vec<u16> = HK.encode_utf16().collect();
    let ten: Vec<u16> = "0123456789".encode_utf16().collect();
    h::in_child(
        "c_env::t40_non_unicode_environment",
        &[
            (OsString::from("BAD_VAL"), w(&[&[0x61, 0xD800, 0x62]])),
            (OsString::from("BAD_TOKEN"), w(&[&[0xD800], &ten])),
            (OsString::from("WITH_KEY"), w(&[&[0xD800], &hk])),
        ],
        &[],
    );
}

const REDACTED_NAMES: &[&str] = &[
    "GITHUB_TOKEN",
    "my_lower_token",
    "NPM_TOKEN",
    "HF_TOKEN",
    "GITHUBTOKEN",
    "TOKEN",
    "MY_API_KEY",
    "API_KEY",
    "OPENAI_APIKEY",
    "APIKEY",
    "CLIENT_SECRET",
    "SECRET",
    "DB_PASSWORD",
    "PASSWORD",
    "MYPASSWORD",
    "PASSWD",
    "DB_PASSWD",
    "AWS_SECRET_ACCESS_KEY",
    "AWS_SESSION_TOKEN",
    "ACCESS_KEY",
    "MY_SECRET_KEY",
    "SSH_PRIVATE_KEY",
    "GOOGLE_APPLICATION_CREDENTIALS",
    "CREDENTIALS",
];

const PLAIN_NAMES: &[&str] = &[
    "AWS_ACCESS_KEY_ID",
    "OLDPWD",
    "GITHUB_TOKEN_FILE",
    "NPM_TOKEN_PATH",
    "TOKEN_GITHUB",
    "GITHUB_TOKENS",
    "SECRETS",
    "PASSWORDS",
    "MY_KEY",
    "PUBLIC_KEY",
    "CREDENTIAL",
];

fn value_for(name: &str) -> String {
    let mut v = format!("v{}-", name.to_ascii_lowercase());
    while v.len() < 40 {
        v.push('z');
    }
    v
}

/// T-P2.3-41: which values go on the redaction list (E3, A5, F3; the coder's case-sensitive order among equal values).
#[test]
fn t41_redaction_names() {
    if h::is_child() {
        let ps = h::powershell();
        let lab = Lab::new("t41c");
        let mut cmd = String::new();
        for n in REDACTED_NAMES.iter().chain(PLAIN_NAMES).chain(
            [
                "X8_TOKEN",
                "X7_TOKEN",
                "FOO_TOKEN",
                "CJK_TOKEN",
                "SP_PASSWORD",
                "LF_TOKEN",
            ]
            .iter(),
        ) {
            cmd.push_str(&format!("Write-Output ('{n}=' + $env:{n}); "));
        }
        cmd.push_str("Write-Output $env:PATH; ");
        cmd.push_str(&format!("Write-Output 'held={HK}'"));
        let r = h::run_opts(
            &ps,
            &lab.ws,
            &cmd,
            &Opts {
                held: Some(&h::held_hk()),
                ..Opts::default()
            },
        );
        assert!(r.ok, "{}", r.model_text);
        for text in [&r.model_text, &r.log_text] {
            for n in REDACTED_NAMES {
                assert!(
                    text.contains(&format!("{n}=[redacted:{n}]")),
                    "{n} not redacted: {text}"
                );
                assert!(!text.contains(&value_for(n)));
            }
            for n in PLAIN_NAMES {
                assert!(
                    text.contains(&format!("{n}={}", value_for(n))),
                    "{n} redacted"
                );
            }
            assert!(
                text.contains("X8_TOKEN=[redacted:X8_TOKEN]"),
                "8 characters"
            );
            assert!(text.contains("X7_TOKEN=abcdefg"), "7 characters");
            assert!(text.contains("FOO_TOKEN=abc123"));
            assert!(text.contains("CJK_TOKEN=日本語漢"));
            assert!(
                text.contains("SP_PASSWORD=[redacted:SP_PASSWORD]"),
                "8 spaces"
            );
            assert!(
                text.contains("LF_TOKEN=[redacted:LF_TOKEN]") || !text.contains("line-one"),
                "embedded LF"
            );
            assert!(text.contains("held=[redacted:svapna key]"));
            assert!(
                text.contains(&std::env::var("PATH").expect("PATH")[..20]),
                "PATH is printed in full"
            );
        }
        return;
    }
    let mut set: Vec<(OsString, OsString)> = REDACTED_NAMES
        .iter()
        .chain(PLAIN_NAMES)
        .map(|n| (OsString::from(n), OsString::from(value_for(n))))
        .collect();
    set.extend(h::vars(&[
        ("X8_TOKEN", "abcdefgh"),
        ("X7_TOKEN", "abcdefg"),
        ("FOO_TOKEN", "abc123"),
        ("CJK_TOKEN", "日本語漢"),
        ("SP_PASSWORD", "        "),
        ("LF_TOKEN", "line-one\nline-two"),
    ]));
    h::in_child("c_env::t41_redaction_names", &set, &[]);
}

fn http_401_server() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listen");
    let port = listener.local_addr().expect("addr").port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut s = stream;
            let mut buf = [0u8; 4096];
            let _ = std::io::Read::read(&mut s, &mut buf);
            let _ = std::io::Write::write_all(&mut s, b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"x\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    port
}

/// E4's variables and their fixed values (Paril's call A on Q31).
const E4: [(&str, &str); 4] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GCM_INTERACTIVE", "never"),
    ("GIT_ASKPASS", ""),
    ("SSH_ASKPASS_REQUIRE", "never"),
];

/// The global git settings of whoever runs the test, read only: each file git may use, with its bytes.
fn user_git_settings() -> Vec<(std::path::PathBuf, Option<Vec<u8>>)> {
    let var = |n: &str| std::env::var_os(n).map(std::path::PathBuf::from);
    let mut files: Vec<_> = var("GIT_CONFIG_GLOBAL").into_iter().collect();
    files.extend(var("XDG_CONFIG_HOME").map(|d| d.join("git").join("config")));
    for home in ["HOME", "USERPROFILE"].into_iter().filter_map(var) {
        files.push(home.join(".gitconfig"));
        files.push(home.join(".config").join("git").join("config"));
    }
    files
        .into_iter()
        .map(|f| {
            let bytes = std::fs::read(&f).ok();
            (f, bytes)
        })
        .collect()
}

/// T-P2.3-42 (a to f), T-SR-07, T-SR-08: E4's four variables are set exactly once with svapna's values whatever the user set, and git fails fast instead of prompting, with or without Git Credential Manager (E4, N5; Paril's call A on Q31).
#[test]
fn t42_prompts_fail_fast() {
    if h::is_child() {
        let (_, rep) = spy_run("t42c", "out=6f6b", &[]);
        for (name, value) in E4 {
            let all: Vec<(String, String)> = h::spy_env(&rep)
                .into_iter()
                .filter(|(k, _)| k.eq_ignore_ascii_case(name))
                .collect();
            assert_eq!(all, [(name.to_owned(), value.to_owned())], "{name}");
        }
        let own = std::env::var("GIT_CONFIG_GLOBAL").expect("this run's own git settings");
        let seen: Vec<String> = h::spy_env(&rep)
            .into_iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("GIT_CONFIG_GLOBAL"))
            .map(|(_, v)| v)
            .collect();
        assert_eq!(seen, [own], "GIT_CONFIG_GLOBAL");
        if let Some(b) = h::bash() {
            let port = http_401_server();
            let lab = Lab::new("t42g");
            for cmd in [
                format!("git -c credential.helper= ls-remote http://127.0.0.1:{port}/x.git"),
                format!("git ls-remote http://127.0.0.1:{port}/x.git"),
                format!(
                    "git -c core.askPass=false-askpass-p23 ls-remote http://127.0.0.1:{port}/x.git"
                ),
            ] {
                let started = std::time::Instant::now();
                let r = h::run_opts(
                    b,
                    &lab.ws,
                    &cmd,
                    &Opts {
                        timeout: h::secs(60),
                        ..Opts::default()
                    },
                );
                assert!(
                    started.elapsed() < std::time::Duration::from_secs(20),
                    "{cmd}: git waited {:?}",
                    started.elapsed()
                );
                assert!(!r.ok && !r.timed_out, "{cmd}: {}", r.log_text);
                assert!(
                    !r.log_text.contains("false-askpass-p23"),
                    "{cmd}: the askpass program ran"
                );
            }
        }
        return;
    }
    let lab = Lab::new("t42p");
    let own = |name: &str| {
        let file = lab.root.join(name);
        std::fs::write(&file, "").expect("an empty git settings file");
        (OsString::from("GIT_CONFIG_GLOBAL"), file.into_os_string())
    };
    let before = user_git_settings();
    h::in_child(
        "c_env::t42_prompts_fail_fast",
        &[own("first.gitconfig")],
        &[
            "GIT_TERMINAL_PROMPT",
            "GCM_INTERACTIVE",
            "GIT_ASKPASS",
            "SSH_ASKPASS_REQUIRE",
        ],
    );
    let mut set = h::vars(&[
        ("git_terminal_prompt", "1"),
        ("gcm_interactive", "always"),
        ("GIT_ASKPASS", "x.exe"),
        ("SSH_ASKPASS_REQUIRE", "force"),
    ]);
    set.push(own("second.gitconfig"));
    h::in_child("c_env::t42_prompts_fail_fast", &set, &[]);
    assert!(
        user_git_settings() == before,
        "the user's own git settings changed"
    );
}

/// T-P2.3-43: svapna sets what Git's launcher would: `MSYSTEM`, `EXEPATH`, `PLINK_PROTOCOL`, `TERM` and `HOME` when unset, and the `PATH` prefix (E1; Paril's call D).
#[test]
fn t43_launcher_variables() {
    if h::is_child() {
        let Some(b) = h::bash() else { return };
        let gb = b.git_bash.as_ref().expect("git_bash");
        let lab = Lab::new("t43c");
        let r = h::run_in(
            b,
            &lab,
            "for n in MSYSTEM EXEPATH PLINK_PROTOCOL TERM; do printf '%s=%s\\n' $n \"${!n}\"; done; cygpath -w \"$HOME\"; echo \"$PATH\"",
        );
        let get = |n: &str| {
            r.log_text
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{n}=")))
                .unwrap_or_default()
                .to_owned()
        };
        assert_eq!(get("MSYSTEM"), gb.msystem);
        assert_eq!(get("EXEPATH"), gb.install.join("bin").to_string_lossy());
        let user_term = std::env::var("P23_TERM").ok();
        assert_eq!(
            get("PLINK_PROTOCOL"),
            if user_term.is_some() { "plink" } else { "ssh" }
        );
        assert_eq!(
            get("TERM"),
            user_term.as_deref().unwrap_or("xterm-256color")
        );
        let lines: Vec<&str> = r.log_text.lines().collect();
        let home = std::path::PathBuf::from(lines[4].trim());
        let want_home = std::env::var_os("HOME").map_or_else(
            || std::path::PathBuf::from(b.env.home.clone().expect("home known")),
            std::path::PathBuf::from,
        );
        assert_eq!(h::long(&home), h::long(&want_home), "HOME");
        let path = lines[5];
        let msys_lower = gb.msystem.to_ascii_lowercase();
        assert!(
            path.starts_with(&format!("/{msys_lower}/bin:/usr/bin:")),
            "{path}"
        );
        let marker = path
            .find("svapna-p23-path-marker")
            .expect("base PATH entry");
        let home_bin = path.find("/bin:").expect("bin");
        assert!(home_bin < marker, "{path}");
        return;
    }
    if h::bash().is_none() {
        return;
    }
    let lab = Lab::new("t43");
    let marker = lab.root.join("svapna-p23-path-marker");
    std::fs::create_dir_all(&marker).expect("marker dir");
    let mut path = std::env::var_os("PATH").unwrap_or_default();
    path.push(";");
    path.push(&marker);
    let p = (OsString::from("PATH"), path);
    h::in_child(
        "c_env::t43_launcher_variables",
        std::slice::from_ref(&p),
        &["HOME", "TERM", "PLINK_PROTOCOL"],
    );
    let home = lab.root.join("home é");
    std::fs::create_dir_all(&home).expect("home");
    let mut set = vec![p];
    set.extend(h::vars(&[
        ("HOME", &home.to_string_lossy()),
        ("TERM", "dumb"),
        ("P23_TERM", "dumb"),
        ("PLINK_PROTOCOL", "plink"),
    ]));
    h::in_child("c_env::t43_launcher_variables", &set, &[]);
}

/// T-P2.3-43: `MSYSTEM` and `PATH`'s first folder follow the folders the install has (E1).
#[test]
fn t43_launcher_variables_of_each_layout() {
    let lab = Lab::new("t43l");
    for (n, (folders, msystem)) in LAYOUTS.into_iter().enumerate() {
        let install = install_of(&lab.root, &format!("g{n}"), folders);
        let usr_bin = install.join("usr").join("bin");
        h::spy(&usr_bin, "env.exe", ShellKind::Bash);
        let shell = Shell::locate(&inputs(Some(&install), None, None));
        let r = h::run_in(&shell, &lab, "abc");
        let reports = h::spy_reports(&usr_bin);
        assert_eq!(reports.len(), 1, "{folders:?}: {}", r.model_text);
        let var = |name| h::spy_var(&reports[0], name).unwrap_or_default();
        assert_eq!(var("MSYSTEM"), msystem, "{folders:?}");
        let exepath = install.join("bin");
        assert_eq!(var("EXEPATH"), exepath.to_string_lossy(), "{folders:?}");
        let native = install.join(msystem.to_ascii_lowercase()).join("bin");
        let front = format!("{};{};", native.display(), usr_bin.display());
        assert!(var("PATH").starts_with(&front), "{folders:?}");
    }
}

/// T-P2.3-43 (MSYS): `MSYS=noglob` is svapna's for `env.exe` alone; inside bash and its children `MSYS` is what Git's launcher gives: `disable_pcon`, then a space and the user's own value when they have one (E1, X2).
#[test]
fn t43_msys_not_passed_on() {
    if h::is_child() {
        let Some(b) = h::bash() else { return };
        let lab = Lab::new("t43m");
        let r = h::run_in(
            b,
            &lab,
            "printf '%s\\n' \"${MSYS-unset}\"; cmd //c \"if defined MSYS (echo cmd=%MSYS%) else (echo cmd=unset)\"; bash -c 'printf \"%s\\n\" \"${MSYS-unset}\"'",
        );
        let want = std::env::var("MSYS").map_or_else(
            |_| "disable_pcon".to_owned(),
            |v| format!("disable_pcon {v}").trim_end().to_owned(),
        );
        let lines: Vec<&str> = r.log_text.lines().map(str::trim).collect();
        assert_eq!(
            lines,
            [want.as_str(), &format!("cmd={want}"), want.as_str()],
            "{}",
            r.log_text
        );
        assert!(!r.log_text.contains("noglob"));
        return;
    }
    if h::bash().is_none() {
        return;
    }
    h::in_child("c_env::t43_msys_not_passed_on", &[], &["MSYS"]);
    h::in_child(
        "c_env::t43_msys_not_passed_on",
        &h::vars(&[("MSYS", "")]),
        &[],
    );
    h::in_child(
        "c_env::t43_msys_not_passed_on",
        &h::vars(&[("MSYS", "winsymlinks:nativestrict \"x\"")]),
        &[],
    );
}

/// T-P2.3-44: bash variables that run or change code before the command are removed for both shells (E2, N7, F2).
#[test]
fn t44_bash_code_variables_removed() {
    let names = [
        "SHELLOPTS",
        "BASHOPTS",
        "PS4",
        "BASH_XTRACEFD",
        "BASH_COMPAT",
        "POSIXLY_CORRECT",
        "GLOBIGNORE",
        "CDPATH",
        "BASH_FUNC_echo%%",
        "BASH_FUNC_ls()",
    ];
    if h::is_child() {
        let (_, rep) = spy_run("t44s", "out=6f6b", &[]);
        for n in names {
            assert!(h::spy_var(&rep, n).is_none(), "{n} reached the child");
        }
        let markers = std::path::PathBuf::from(std::env::var_os("P23_MARKERS").expect("markers"));
        if let Some(b) = h::bash() {
            let lab = Lab::new("t44c");
            let r = h::run_in(
                b,
                &lab,
                "echo hi; ls a.txt; echo *; echo \"${PS4}|${CDPATH-unset}|${GLOBIGNORE-unset}|${POSIXLY_CORRECT-unset}\"; case :$SHELLOPTS: in *:xtrace:*) echo TRACED;; esac; case :$BASHOPTS: in *:failglob:*|*:extglob:*) echo OPTS;; esac; bash -c 'echo inner'",
            );
            let t = &r.log_text;
            assert!(t.starts_with("hi\na.txt\na.txt b.txt cmds.txt\n"), "{t}");
            assert!(
                t.contains("\n+ |unset|unset|unset\n")
                    && !t.contains("OPTS")
                    && !t.contains("TRACED")
                    && !t.contains("+ echo"),
                "{t}"
            );
            assert!(t.ends_with("inner\n"), "{t}");
            assert!(!markers.exists(), "an exported function ran");
        }
        let ps = h::powershell();
        let lab = Lab::new("t44p");
        let r = h::run_in(&ps, &lab, "(gci env: | % Name) -join ','");
        for n in names {
            assert!(
                !r.log_text
                    .split(',')
                    .any(|x| x.trim().eq_ignore_ascii_case(n)),
                "{n} under PowerShell"
            );
        }
        return;
    }
    let lab = Lab::new("t44");
    let m = lab.root.join("markers.log");
    let ms = m.to_string_lossy().replace('\\', "/");
    h::in_child(
        "c_env::t44_bash_code_variables_removed",
        &h::vars(&[
            ("SHELLOPTS", "xtrace"),
            ("BASHOPTS", "extglob:failglob"),
            ("PS4", &format!("$(touch '{ms}')")),
            ("BASH_XTRACEFD", "1"),
            ("BASH_COMPAT", "31"),
            ("POSIXLY_CORRECT", "1"),
            ("GLOBIGNORE", "*"),
            ("CDPATH", "/"),
            ("BASH_FUNC_echo%%", &format!("() {{ touch '{ms}'; }}")),
            ("BASH_FUNC_ls()", &format!("() {{ touch '{ms}'; }}")),
            ("P23_MARKERS", &m.to_string_lossy()),
        ]),
        &[],
    );
}

/// T-P2.3-65 (named row): `$GITHUB_TOKEN` is redacted by name and `$PATH` is printed in full (O4, A5).
#[test]
fn t65_named_token() {
    if h::is_child() {
        let Some(b) = h::bash() else { return };
        let lab = Lab::new("t65c");
        let r = h::run_in(
            b,
            &lab,
            "echo $GITHUB_TOKEN; printf %s \"${GITHUB_TOKEN:0:20}\"; sleep 0.3; printf '%s\\n' \"${GITHUB_TOKEN:20}\"; echo \"$FOO_TOKEN\"",
        );
        for t in [&r.model_text, &r.log_text] {
            assert_eq!(t.matches("[redacted:GITHUB_TOKEN]").count(), 2, "{t}");
            assert!(!t.contains(&GH[..8]) && !t.contains(&GH[20..28]), "{t}");
            assert!(t.contains("abc123"));
        }
        return;
    }
    h::in_child(
        "c_env::t65_named_token",
        &h::vars(&[("GITHUB_TOKEN", GH), ("FOO_TOKEN", "abc123")]),
        &[],
    );
}

/// T-P2.3-67: overlapping, repeated and odd values (O4, E3, N3; the coder's reading of Q20: the first name in plain sort order).
#[test]
fn t67_overlaps_and_odd_values() {
    if h::is_child() {
        let Some(b) = h::bash() else { return };
        let lab = Lab::new("t67c");
        let o = Opts {
            held: Some(&h::held_hk()),
            ..Opts::default()
        };
        let r = h::run_opts(
            b,
            &lab.ws,
            &format!(
                "echo abcdefgh12345678 abcdefgh; echo same-value-123; echo 'a.b*c+d?(x)[y]\\1' axb; echo {HK}; echo $GITHUB_TOKEN; printf 'a        b\\n'; echo $GITHUB_TOKEN | base64; echo session-value-abcdef; echo xxxxxxxABCDEFGHIJyy; echo qrstuvwxyzQRSTUV"
            ),
            &o,
        );
        let t = &r.model_text;
        assert!(t.contains("[redacted:A_TOKEN] [redacted:B_TOKEN]"), "{t}");
        assert!(
            t.contains("[redacted:X_TOKEN]") && !t.contains("Y_TOKEN"),
            "{t}"
        );
        assert!(t.contains("[redacted:REGEX_TOKEN] axb"), "{t}");
        assert!(t.contains("[redacted:svapna key]"), "{t}");
        assert!(t.contains("a[redacted:SP_PASSWORD]b"), "{t}");
        assert!(t.contains("[redacted:AWS_SESSION_TOKEN]"), "{t}");
        for t in [&r.model_text, &r.log_text] {
            assert!(
                t.contains("\n[redacted:OV2_TOKEN]yy\n"),
                "overlapping values unite: {t}"
            );
            assert!(!t.contains("xxxxxxx") && !t.contains("BCDEFGHIJ"), "{t}");
            assert!(
                t.contains("\n[redacted:TA_TOKEN][redacted:TB_TOKEN]\n"),
                "touching values keep a marker each: {t}"
            );
        }
        for v in ["abcdefgh", "same-value-123", "a.b*c+d?(x)[y]", HK, GH] {
            assert!(
                !r.model_text.contains(v) && !r.log_text.contains(v),
                "{v} leaked"
            );
        }
        let b64 = r.log_text.lines().rev().nth(3).unwrap_or_default();
        assert!(
            b64.len() > 40,
            "the base64 copy is not caught (O4 limit): {}",
            r.log_text
        );
        return;
    }
    h::in_child(
        "c_env::t67_overlaps_and_odd_values",
        &h::vars(&[
            ("A_TOKEN", "abcdefgh12345678"),
            ("B_TOKEN", "abcdefgh"),
            ("X_TOKEN", "same-value-123"),
            ("Y_TOKEN", "same-value-123"),
            ("REGEX_TOKEN", "a.b*c+d?(x)[y]\\1"),
            ("NAME_TOKEN", "GITHUB_TOKEN"),
            ("GITHUB_TOKEN", GH),
            ("SP_PASSWORD", "        "),
            ("TOKEN", "session-"),
            ("AWS_SESSION_TOKEN", "session-value-abcdef"),
            ("OV1_TOKEN", "xxxxxxxA"),
            ("OV2_TOKEN", "ABCDEFGHIJ"),
            ("TA_TOKEN", "qrstuvwx"),
            ("TB_TOKEN", "yzQRSTUV"),
            ("GITHUB_TOKEN_FILE", "C:\\tok.txt"),
        ]),
        &[],
    );
}
