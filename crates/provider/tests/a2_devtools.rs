//! T-A2-22: `svapna-record-fixture --decide` takes its flag as P1.3 F2's options and stops before the key or the network.
#![cfg(feature = "devtools")]
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

use std::os::windows::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const DETACHED_PROCESS: u32 = 0x0000_0008;

fn work() -> PathBuf {
    let p = std::env::temp_dir().join(format!("svapna-a2-recorder-{}", std::process::id()));
    std::fs::create_dir_all(&p).expect("work dir");
    p
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_svapna-record-fixture"))
        .args(args)
        .env("SVAPNA_HOME", work())
        .creation_flags(DETACHED_PROCESS)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run svapna-record-fixture")
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// T-A2-22: a non-JSON request file stops `--decide` before the key is read; flag misuse is a usage error.
#[test]
fn t22_decide_flag_parsing() {
    let dir = work();
    let request = dir.join("not-json.txt");
    std::fs::write(&request, "not json").expect("write");
    let out = dir.join("out.json");
    let req = request.to_string_lossy().into_owned();
    let out_s = out.to_string_lossy().into_owned();

    let o = run(&[&req, &out_s, "--decide"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert_eq!(text(&o).trim(), "failed: the request file is not JSON");
    assert!(!out.exists());

    for args in [
        vec![req.as_str(), out_s.as_str(), "--decide", "--count-tokens"],
        vec![req.as_str(), out_s.as_str(), "--count-tokens", "--decide"],
        vec![req.as_str(), out_s.as_str(), "--decide", "--decision"],
        vec![req.as_str(), "--decide"],
    ] {
        let o = run(&args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", text(&o));
        assert!(
            text(&o).trim().starts_with("usage: svapna-record-fixture"),
            "{args:?}"
        );
        assert!(!out.exists());
    }
}
