//! The entry that starts svapna at login, and the program it names (T-D6-48 and 51).

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_daemon_lib::{AtLogin, at_login, is_installed};

use crate::c::C;
use crate::h::Lab;
use crate::w::*;

const PROGRAM: &str = r"C:\Users\A B\AppData\Local\svapna\svapna-daemon.exe";
const ENTRY: &str = "\"C:\\Users\\A B\\AppData\\Local\\svapna\\svapna-daemon.exe\"";

/// T-D6-48 a to f.
#[tokio::test(flavor = "multi_thread")]
async fn t48_the_entry_follows_the_yes() {
    let off = Off::new("t48", "22 12:00");
    off.pc.install(PROGRAM);
    off.pc.types("22 11:00", "22 23:00");
    let dd = off.start(&with("")).await;
    assert_eq!(dd.pc.writes(), [""; 0], "f: unanswered");
    dd.yes();
    assert_eq!(dd.pc.entry().as_deref(), Some(ENTRY), "a");
    dd.yes();
    assert_eq!(dd.pc.writes().len(), 1, "e: a second yes");
    dd.no();
    assert_eq!(dd.pc.entry(), None, "b");
    let writes = dd.pc.writes().len();
    let dd = dd.restart(&again()).await;
    assert_eq!(dd.pc.writes().len(), writes, "f: off");
    dd.yes();
    let mut off = dd.stop().await;
    for (entry, more) in [
        (None, 1),
        (Some("\"C:\\old\\svapna-daemon.exe\""), 1),
        (Some(ENTRY), 0),
    ] {
        off.pc.set_entry(entry);
        let before = off.pc.writes().len();
        let dd = off.start(&again()).await;
        assert_eq!(dd.pc.entry().as_deref(), Some(ENTRY), "c, d: {entry:?}");
        assert_eq!(dd.pc.writes().len(), before + more, "{entry:?}");
        off = dd.stop().await;
    }
}

/// T-D6-48 g to j: whatever isn't installed leaves the entry alone, a no included.
#[tokio::test(flavor = "multi_thread")]
async fn t48_not_installed() {
    let off = Off::new("t48g", "22 12:00");
    off.pc.types("22 11:00", "22 23:00");
    off.pc.set_entry(Some("\"C:\\other\\svapna-daemon.exe\""));
    let dd = off.start(&How::default()).await;
    dd.yes();
    dd.no();
    let dd = dd.restart(&again()).await;
    assert_eq!(dd.pc.writes(), [""; 0]);
    dd.stop().await;
}

/// T-D6-48's last line: Windows refuses, and dreams are on all the same.
#[tokio::test(flavor = "multi_thread")]
async fn t48_windows_refuses() {
    let off = Off::new("t48r", "22 22:00");
    off.pc.install(PROGRAM);
    off.pc.refuse(true);
    off.tf.allow(false);
    let dd = off.start(&with("")).await;
    dd.to("22 23:00").await;
    dd.yes();
    until("the run", || dd.tf.sent().len() == 1).await;
    dd.pc.set_entry(Some(ENTRY));
    dd.no();
    dd.to("23 01:00").await;
    assert_eq!(dd.tf.sent().len(), 1, "the no holds too");
    dd.stop().await;
}

/// T-D6-48 h and k, and the pure rules under a to f.
#[test]
fn t48_which_program_is_installed() {
    let program = Path::new(PROGRAM);
    for location in [
        r#""C:\Users\A B\AppData\Local\svapna""#,
        r"C:\Users\A B\AppData\Local\svapna",
        r#""C:\USERS\a b\AppData\Local\SVAPNA\""#,
        r"c:\users\a b\appdata\local\svapna\",
    ] {
        assert!(is_installed(program, OsStr::new(location)), "{location}");
    }
    for location in [
        "",
        "\"\"",
        r"C:\Users\A B\AppData\Local\svapna2",
        r"C:\Users\A B\AppData\Local",
        r"C:\Users\A B\AppData\Local\svapna\sub",
    ] {
        assert!(!is_installed(program, OsStr::new(location)), "{location}");
    }
    let near = Path::new(r"C:\Users\A B\AppData\Local\svapna2\svapna-daemon.exe");
    let folder = OsStr::new(r#""C:\Users\A B\AppData\Local\svapna""#);
    assert!(!is_installed(near, folder), "h");
    let entry = OsStr::new(ENTRY);
    let other = OsStr::new("\"C:\\old\\svapna-daemon.exe\"");
    let on = |current| at_login(Some(program), Some(true), current);
    let off = |current| at_login(Some(program), Some(false), current);
    assert_eq!(on(None), AtLogin::Write(entry.to_owned()));
    assert_eq!(on(Some(other)), AtLogin::Write(entry.to_owned()));
    assert_eq!(on(Some(entry)), AtLogin::Keep);
    assert_eq!(off(Some(entry)), AtLogin::Remove);
    assert_eq!(off(None), AtLogin::Keep);
    for current in [None, Some(entry), Some(other)] {
        assert_eq!(at_login(Some(program), None, current), AtLogin::Keep);
        for on in [None, Some(true), Some(false)] {
            assert_eq!(at_login(None, on, current), AtLogin::Keep);
        }
    }
}

pub fn powershell(script: &str) -> String {
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::null())
        .output()
        .expect("powershell");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Ends the program when the case fails.
pub struct Program(pub std::process::Child);

impl Program {
    /// Quits it as the user does, and waits for its end.
    pub async fn quit(&mut self, c: &mut C) {
        let version = json!({ "semver": env!("CARGO_PKG_VERSION"), "buildId": "x" });
        let quit = json!({ "reason": "userQuit", "clientVersion": version });
        let r = c.call("daemon.shutdown", quit).await;
        assert!(r.get("result").is_some(), "{r}");
        until("its end", || self.0.try_wait().expect("a state").is_some()).await;
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// T-D6-51: the command as Windows would run it, on a home of its own.
#[tokio::test(flavor = "multi_thread")]
async fn t51_no_window_and_it_stays_stopped() {
    let lab = Lab::empty("t51");
    let exe = Path::new(env!("CARGO_BIN_EXE_svapna-daemon"));
    let command = match at_login(Some(exe), Some(true), None) {
        AtLogin::Write(command) => command.into_string().expect("text"),
        other => panic!("{other:?}"),
    };
    let program = command
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'));
    let child = Command::new(program.expect("a path in quotes"))
        .env("SVAPNA_HOME", &lab.home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the daemon");
    let mut program = Program(child);
    let token = lab.home.join("daemon").join("token");
    until("the token", || token.exists()).await;
    let mut c = C::new(&lab.home).await;
    let pid = program.0.id();
    let look = format!(
        "$end = (Get-Date).AddSeconds(5); $seen = 0; do {{ $all = @(Get-Process -Id {pid}) + @(Get-CimInstance Win32_Process -Filter 'ParentProcessId={pid}' | ForEach-Object {{ Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }}); $seen += @($all | Where-Object {{ $_.MainWindowHandle -ne 0 -or $_.Name -eq 'conhost' }}).Count; Start-Sleep -Milliseconds 500 }} while ((Get-Date) -lt $end); \"seen $seen\""
    );
    assert_eq!(powershell(&look), "seen 0", "a window or a console");
    program.quit(&mut c).await;
    let pipe = svapna_ipc::home::pipe_name_for_home(&lab.home).expect("pipe");
    let watched = Instant::now();
    while watched.elapsed() < Duration::from_secs(10) {
        let open = tokio::net::windows::named_pipe::ClientOptions::new().open(&pipe);
        assert!(open.is_err(), "svapna came back");
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}
