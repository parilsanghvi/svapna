//! The P2.3 spy shell: alone it does nothing; copied into a test folder and passed as the `shell` input, it records how it was started and acts on the command's steps.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use serde_json::{Value, json};

fn main() -> ExitCode {
    let Ok(exe) = std::env::current_exe() else {
        return ExitCode::SUCCESS;
    };
    let dir = exe.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    if !dir.join("spy.on").exists() {
        return ExitCode::SUCCESS;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = command_text(&args);
    let mut stdin = Vec::new();
    let stdin_read = std::io::stdin().read_to_end(&mut stdin).is_ok();
    let env: Vec<Value> = std::env::vars_os()
        .map(|(k, v)| json!([k.to_string_lossy(), v.to_string_lossy()]))
        .collect();
    let report = json!({
        "pid": std::process::id(),
        "args": args,
        "command": command,
        "env": env,
        "cwd": std::env::current_dir().map_or_else(|_| String::new(), |p| p.to_string_lossy().into_owned()),
        "stdinRead": stdin_read,
        "stdinBytes": stdin.len(),
    });
    let _ = std::fs::write(
        dir.join(format!("report-{}.json", std::process::id())),
        report.to_string(),
    );
    act(&exe, command.as_deref().unwrap_or_default())
}

/// The command: bash's last argument, or the base64 payload of the PowerShell stub.
fn command_text(args: &[String]) -> Option<String> {
    if args.iter().any(|a| a == "-Command") {
        let stub = args.last()?;
        let start = stub.find("FromBase64String('")? + "FromBase64String('".len();
        let end = start + stub[start..].find('\'')?;
        let bytes = decode64(&stub[start..end])?;
        return String::from_utf8(bytes).ok();
    }
    args.last().cloned()
}

fn decode64(s: &str) -> Option<Vec<u8>> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0u32;
    for b in s.bytes().filter(|&b| b != b'=') {
        let v = u32::try_from(ALPHABET.iter().position(|&a| a == b)?).ok()?;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((acc >> bits) & 0xff).ok()?);
        }
    }
    Some(out)
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok())
        .collect()
}

/// Steps separated by `;`: `sleep=<ms>`, `out=<hex>`, `err=<hex>`, `exit=<n>`, `child=<steps with + for ;>`.
fn act(exe: &Path, command: &str) -> ExitCode {
    let mut code = 0u8;
    for step in command.split(';').filter(|s| !s.is_empty()) {
        let (name, value) = step.split_once('=').unwrap_or((step, ""));
        match name {
            "sleep" => std::thread::sleep(Duration::from_millis(value.parse().unwrap_or(0))),
            "out" => {
                let mut o = std::io::stdout();
                let _ = o.write_all(&hex(value));
                let _ = o.flush();
            }
            "err" => {
                let mut e = std::io::stderr();
                let _ = e.write_all(&hex(value));
                let _ = e.flush();
            }
            "exit" => code = value.parse().unwrap_or(0),
            "child" => {
                let steps = value.replace('+', ";");
                let _ = std::process::Command::new(exe)
                    .args(["--noprofile", "--norc", "-c", "--", &steps])
                    .spawn();
            }
            _ => {}
        }
    }
    ExitCode::from(code)
}
