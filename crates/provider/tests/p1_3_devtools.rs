//! T-P1.3-90 and 91: `svapna-set-key` refuses args, stdin and env; started detached so it stores nothing (D2).
#![cfg(feature = "devtools")]
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

use std::io::Write as _;
use std::os::windows::process::CommandExt as _;
use std::process::{Command, Output, Stdio};

const DETACHED_PROCESS: u32 = 0x0000_0008;

fn canary() -> String {
    let n = format!(
        "{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    );
    format!("{}{}{n}", "set-key-", "canary-")
}

fn home() -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("svapna-p13-setkey-{}", std::process::id()));
    std::fs::create_dir_all(&p).expect("home");
    p
}

fn run(args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_svapna-set-key"));
    cmd.args(args)
        .env("SVAPNA_HOME", home())
        .creation_flags(DETACHED_PROCESS)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    let mut child = cmd.spawn().expect("spawn svapna-set-key");
    if let Some(text) = stdin {
        let mut pipe = child.stdin.take().expect("stdin");
        let _ = pipe.write_all(text.as_bytes());
    }
    child.wait_with_output().expect("wait")
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// T-P1.3-90: any argument is refused before anything else.
#[test]
fn t90_refuses_arguments() {
    let key = canary();
    for args in [vec!["foo"], vec!["--help"], vec![key.as_str()]] {
        let o = run(&args, None, &[]);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", text(&o));
        let out = text(&o);
        assert_eq!(out.trim(), "failed: svapna-set-key takes no arguments");
        assert!(!out.contains(&key));
    }
}

/// T-P1.3-91: redirected stdin and the environment are never read (K5, D1).
#[test]
fn t91_refuses_stdin_and_env() {
    let key = format!("\u{1}{}", canary());
    for (stdin, env) in [
        (Some(format!("{key}\r\n")), vec![]),
        (
            None,
            vec![
                ("GEMINI_API_KEY", key.as_str()),
                ("GOOGLE_API_KEY", key.as_str()),
                ("SVAPNA_GEMINI_KEY", key.as_str()),
            ],
        ),
    ] {
        let o = run(&[], stdin.as_deref(), &env);
        let out = text(&o);
        assert_eq!(o.status.code(), Some(1), "{out}");
        assert_eq!(
            out.trim(),
            "failed: the key could not be read from the console",
            "it read a key from somewhere other than the console"
        );
        assert!(!out.contains(&key[1..]));
    }
}
