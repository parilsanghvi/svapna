//! T-D6-49 and 52: the facts, the power request, the thread's priority and the Run value on real Windows; nothing here sleeps, wakes or changes a power plan.
#![expect(
    unsafe_code,
    reason = "a thread's priority is read back from Windows (winsys tests may use unsafe, P1.0 M2)"
)]
#![expect(
    clippy::disallowed_methods,
    reason = "tests start their own processes, here Windows' reg, powercfg and PowerShell"
)]

use std::ffi::{OsStr, OsString};
use std::process::{Command, Output};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use svapna_winsys::input::since_last_input;
use svapna_winsys::power::{AwakeRequest, PowerNotice, PowerNotices, on_mains, time_asleep};
use svapna_winsys::priority::work_behind;
use svapna_winsys::registry::{RegistryHive, delete_user_value, read_string, write_user_string};
use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadPriority};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const MARKS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const LAB: &str = "svapna-lab-";

fn unique() -> String {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let nanos = since.expect("after 1970").as_nanos();
    format!("{LAB}{}-{nanos}", std::process::id())
}

fn reg(args: &[&str]) -> Output {
    Command::new("reg").args(args).output().expect("reg.exe")
}

fn full(key: &str) -> String {
    format!(r"HKCU\{key}")
}

/// Every value of a key as Windows' own tool prints it, sorted.
fn values(key: &str) -> Vec<String> {
    let out = reg(&["query", &full(key)]).stdout;
    let text = String::from_utf8_lossy(&out).into_owned();
    let lines = text.lines().filter(|line| line.starts_with("    "));
    let mut lines: Vec<String> = lines.map(str::to_owned).collect();
    lines.sort();
    lines
}

/// One value's line, as `REG_SZ    text`.
fn value(key: &str, name: &str) -> Option<String> {
    let lines = values(key);
    let line = lines.iter().find_map(|line| line.trim().strip_prefix(name));
    line.map(|rest| rest.trim().to_owned())
}

fn sweep() {
    for key in [RUN, MARKS] {
        for line in values(key) {
            let name = line.split_whitespace().next().unwrap_or_default();
            if name.starts_with(LAB) {
                reg(&["delete", &full(key), "/v", name, "/f"]);
            }
        }
    }
}

/// Takes the lab's values out again, also when the case fails.
struct Sweep;

impl Drop for Sweep {
    fn drop(&mut self) {
        sweep();
    }
}

fn read(name: &str) -> Option<OsString> {
    read_string(RegistryHive::CurrentUser, RUN, name).expect("a string or nothing")
}

#[test]
fn t49_the_run_value() {
    sweep();
    let _sweep = Sweep;
    let before = (values(RUN), values(MARKS));
    let name = unique();
    let others = || {
        let mut rest = values(RUN);
        rest.retain(|line| !line.trim().starts_with(LAB));
        rest
    };
    assert_eq!(read(&name), None);
    delete_user_value(RUN, &name).expect("nothing there is no error");

    let first = r#""E:\svapna lab\no such program.exe""#;
    write_user_string(RUN, &name, OsStr::new(first)).expect("write");
    assert_eq!(read(&name).as_deref(), Some(OsStr::new(first)));
    let line = format!("REG_SZ    {first}");
    assert_eq!(value(RUN, &name), Some(line.clone()), "a plain string");
    let second = r#""E:\svapna lab\Öffnen 日本\no such program.exe""#;
    write_user_string(RUN, &name, OsStr::new(second)).expect("write another");
    assert_eq!(read(&name).as_deref(), Some(OsStr::new(second)));
    let long = format!(r"E:\{}\no such program.exe", "a".repeat(2_000));
    write_user_string(RUN, &name, OsStr::new(&long)).expect("write a long one");
    assert_eq!(read(&name).as_deref(), Some(OsStr::new(&long)));
    assert_eq!(others(), before.0, "all other values are as before");

    delete_user_value(RUN, &name).expect("remove");
    assert_eq!((read(&name), value(RUN, &name)), (None, None));
    delete_user_value(RUN, &name).expect("remove again");

    let mark = "030000000102030405060708";
    let marks = full(MARKS);
    let made = reg(&[
        "add",
        &marks,
        "/v",
        &name,
        "/t",
        "REG_BINARY",
        "/d",
        mark,
        "/f",
    ]);
    assert!(made.status.success(), "the mark: {made:?}");
    let marked = Some(format!("REG_BINARY    {mark}"));
    for round in 0..2 {
        write_user_string(RUN, &name, OsStr::new(first)).expect("write");
        assert_eq!(value(MARKS, &name), marked, "{round}: written");
        delete_user_value(RUN, &name).expect("remove");
        assert_eq!(value(MARKS, &name), marked, "{round}: removed");
    }

    let run = full(RUN);
    let made = reg(&["add", &run, "/v", &name, "/t", "REG_DWORD", "/d", "7", "/f"]);
    assert!(made.status.success(), "a number: {made:?}");
    read_string(RegistryHive::CurrentUser, RUN, &name).expect_err("not a string");
    write_user_string(RUN, &name, OsStr::new(first)).expect("write over it");
    assert_eq!(value(RUN, &name), Some(line));

    sweep();
    assert_eq!((values(RUN), values(MARKS)), before, "nothing is left");
}

#[test]
fn t52_the_time_since_the_last_input() {
    let begun = Instant::now();
    let first = since_last_input().expect("the first");
    std::thread::sleep(Duration::from_secs(2));
    let second = since_last_input().expect("the second");
    let passed = begun.elapsed();
    let slack = Duration::from_millis(100);
    let on = second + slack >= first + Duration::from_secs(2) && second <= first + passed + slack;
    let new = second <= passed + slack;
    assert!(on || new, "{first:?}, then {second:?} after {passed:?}");
}

#[test]
fn t52_mains_as_windows_tells_another_program() {
    let script = "Add-Type -AssemblyName System.Windows.Forms; \
        $p = [System.Windows.Forms.SystemInformation]::PowerStatus; \
        \"$([int]$p.PowerLineStatus) $([int]$p.BatteryChargeStatus)\"";
    let ask = || {
        let shell = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .expect("PowerShell");
        String::from_utf8_lossy(&shell.stdout).trim().to_owned()
    };
    let told = ask();
    let (line, battery) = told.split_once(' ').unwrap_or_else(|| panic!("{told:?}"));
    let battery: u32 = battery.parse().expect("a number");
    let none = battery != 255 && battery & 128 != 0;
    let mains = on_mains().expect("mains");
    if ask() == told {
        assert_eq!(mains, line == "1" || none, "{told}");
    }
}

#[test]
fn t52_a_pc_that_is_awake_doesnt_count_as_asleep() {
    let first = time_asleep();
    std::thread::sleep(Duration::from_secs(1));
    let grown = time_asleep().abs_diff(first);
    assert!(grown < Duration::from_millis(500), "{grown:?}");
}

fn priority() -> i32 {
    // SAFETY: the pseudo handle of the calling thread is always valid.
    unsafe { GetThreadPriority(GetCurrentThread()) }
}

#[test]
fn t52_only_the_dreams_thread_works_behind() {
    let dream = std::thread::spawn(|| {
        let mut seen = vec![priority()];
        for behind in [true, true, false, true, false, false] {
            work_behind(behind).expect("a priority");
            seen.push(priority());
        }
        work_behind(true).expect("a priority");
        seen
    });
    assert_eq!(dream.join().expect("the thread"), [0, -1, -1, 0, -1, 0, 0]);
    assert_eq!(priority(), 0, "no other thread");
}

/// The sections of `powercfg /requests` that name this request; `None` without admin rights.
fn requests(reason: &str) -> Option<Vec<String>> {
    let out = Command::new("powercfg")
        .arg("/requests")
        .output()
        .expect("powercfg");
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut section = String::new();
    let mut found = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_suffix(':') {
            name.clone_into(&mut section);
        } else if line.contains(reason) {
            found.push(section.clone());
        }
    }
    Some(found)
}

#[test]
fn t52_a_power_request_begins_and_ends() {
    let reason = unique();
    let first = AwakeRequest::new(&reason).expect("a request");
    if requests(&reason).is_none() {
        eprintln!("skipped: `powercfg /requests` needs an elevated prompt (T-D6-52, H5)");
    }
    let shows = |what: &str, want: &[&str]| {
        if let Some(found) = requests(&reason) {
            assert_eq!(found, want, "{what}");
        }
    };
    shows("one", &["SYSTEM"]);
    let second = AwakeRequest::new(&reason).expect("another");
    drop(first);
    shows("the other one stays", &["SYSTEM"]);
    drop(second);
    shows("none", &[]);
    let dream = reason.clone();
    let failed = std::thread::spawn(move || {
        let _held = AwakeRequest::new(&dream).expect("a request");
        panic!("the dream's thread fails on purpose");
    });
    assert!(failed.join().is_err());
    shows("after a panic", &[]);
    drop(AwakeRequest::new("Öffnen 日本").expect("in any language"));
}

#[test]
fn t52_power_notices_come_until_they_are_dropped() {
    let (send, notices) = channel();
    let listen = || {
        let send = send.clone();
        PowerNotices::listen(move |notice| {
            let _ = send.send(notice);
        })
        .expect("listen")
    };
    let first = listen();
    let wait = Duration::from_secs(30);
    assert_eq!(
        notices.recv_timeout(wait),
        Ok(PowerNotice::Source),
        "at the start"
    );
    drop(first);
    while notices.recv_timeout(Duration::from_millis(300)).is_ok() {}
    let second = listen();
    assert_eq!(
        notices.recv_timeout(wait),
        Ok(PowerNotice::Source),
        "listening again"
    );
    drop(second);
    while notices.recv_timeout(Duration::from_millis(300)).is_ok() {}
    let quiet = notices.recv_timeout(Duration::from_secs(1));
    assert_eq!(quiet, Err(RecvTimeoutError::Timeout), "nobody listens");
}
