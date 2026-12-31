//! What `JobCommand` gives a child: its environment, streams, arguments and folder, and the programs it refuses (PS-T11 to PS-T17).

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use svapna_winsys::command::{JobCommand, Stdio};
use svapna_winsys::job::spawn_in_job;

use super::h::{self, LONG, Lab, Report};

/// Changes to a child's environment, as calls on `Command` and `JobCommand` alike.
#[derive(Clone, Copy)]
enum Change {
    Set(&'static str, &'static str),
    Remove(&'static str),
    SetAll(&'static [(&'static str, &'static str)]),
}

use Change::{Remove, Set, SetAll};

/// Two spellings of a name in one form, letter by letter as Windows compares them.
fn folded(name: &OsStr) -> String {
    name.to_string_lossy()
        .chars()
        .map(|c| {
            let mut upper = c.to_uppercase();
            match (upper.next(), upper.next()) {
                (Some(one), None) => one,
                _ => c,
            }
        })
        .collect()
}

fn variables(r: &Report) -> Vec<(String, OsString)> {
    let mut all: Vec<_> = r
        .env
        .iter()
        .filter(|(k, _)| k != h::OUT)
        .map(|(k, v)| (folded(k), v.clone()))
        .collect();
    all.sort();
    all
}

/// The names whose values differ between the two, and never the values: a CI log is public.
fn differing(got: &Report, want: &Report) -> Vec<String> {
    let (got, want) = (variables(got), variables(want));
    let mut names: Vec<String> = got
        .iter()
        .filter(|v| !want.contains(v))
        .chain(want.iter().filter(|v| !got.contains(v)))
        .map(|(name, _)| name.clone())
        .collect();
    if names.is_empty() && got.len() != want.len() {
        names.push(format!("{} variables for {}", got.len(), want.len()));
    }
    names
}

/// A child's variables equal those of the same child started by Rust's `Command` with the same changes.
fn same_environment(lab: &Lab, row: &str, changes: &[Change]) {
    let (mut cmd, out) = lab.reporter("");
    for change in changes {
        match *change {
            Set(k, v) => cmd.env(k, v),
            Remove(k) => cmd.env_remove(k),
            SetAll(all) => cmd.envs(all.iter().copied()),
        };
    }
    let got = h::run(&cmd, &out);
    let want = h::reference(lab, |cmd: &mut Command| {
        for change in changes {
            match *change {
                Set(k, v) => cmd.env(k, v),
                Remove(k) => cmd.env_remove(k),
                SetAll(all) => cmd.envs(all.iter().copied()),
            };
        }
    });
    assert!(want.env.len() > 5, "row {row}: the reference has too few");
    assert_eq!(differing(&got, &want), Vec::<String>::new(), "row {row}");
}

/// PS-T11: a child's variables are this process's own with the changes, as Rust's `Command` gives them (PS7).
#[test]
fn ps_t11_environment() {
    let lab = Lab::new("t11");
    let rows: [(&str, &[Change]); 11] = [
        ("a no change", &[]),
        ("b a new name", &[Set("SVI_NEW", "one")]),
        ("c another case", &[Set("path", "C:\\only")]),
        ("d remove in another case", &[Remove("pAtH")]),
        (
            "e remove then set",
            &[Remove("SystemDrive"), Set("SYSTEMDRIVE", "Q:")],
        ),
        (
            "f set then remove",
            &[Set("SVI_GONE", "x"), Remove("svi_gone")],
        ),
        (
            "g three, two of one name",
            &[SetAll(&[("SVI_A", "1"), ("svi_a", "2"), ("SVI_B", "3")])],
        ),
        ("h an empty value", &[Set("SVI_EMPTY", "")]),
        (
            "i a value with =, spaces and quotes",
            &[Set("SVI_V", "a=b \"c d\" =")],
        ),
        (
            "j non-ASCII",
            &[Set("SVI_ÉTÉ", "日本 \u{1F980}"), Set("svi_été", "x")],
        ),
        ("k remove an unset name", &[Remove("SVI_NEVER_SET")]),
    ];
    for (row, changes) in rows {
        same_environment(&lab, row, changes);
    }
    let (mut cmd, out) = lab.reporter("");
    cmd.env("path", "C:\\only");
    let got = h::run(&cmd, &out);
    let paths: Vec<_> = got
        .env
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("path"))
        .map(|(_, v)| v.clone())
        .collect();
    assert_eq!(paths, ["C:\\only"]);
}

/// PS-T11 l: `ß` and `SS` are different letters in a name, so setting one variable leaves the other (PS7).
#[test]
fn ps_t11_l_different_names_stay_apart() {
    let changes = [Set("SVI_STRASSE", "1"), Set("SVI_STRAßE", "2")];
    same_environment(&Lab::new("t11l"), "l", &changes);
}

fn read(file: Option<File>) -> std::thread::JoinHandle<Vec<u8>> {
    let mut file = file.expect("a piped stream");
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).expect("read");
        bytes
    })
}

/// PS-T12: the streams are the null device, new pipes or given files (PS8, X6).
#[test]
fn ps_t12_streams() {
    const CHARACTER_DEVICE: u32 = 2;
    let lab = Lab::new("t12");
    let (cmd, out) = lab.reporter("eof;say");
    let (mut child, _job) = h::start(&cmd);
    assert!(child.stdin.is_none() && child.stdout.is_none() && child.stderr.is_none());
    assert!(child.wait().expect("wait").success());
    assert_eq!(Report::read(&out).std, [CHARACTER_DEVICE; 3]);

    let (mut cmd, _) = lab.reporter("say;echo");
    cmd.stdin(Stdio::Piped)
        .stdout(Stdio::Piped)
        .stderr(Stdio::Piped);
    let (mut child, _job) = h::start(&cmd);
    let (stdout, stderr) = (read(child.stdout.take()), read(child.stderr.take()));
    let sent: Vec<u8> = (0..1u32 << 20).map(|i| (i % 251) as u8).collect();
    child
        .stdin
        .take()
        .expect("input")
        .write_all(&sent)
        .expect("write");
    assert!(child.wait().expect("wait").success());
    let got = stdout.join().expect("stdout");
    let echoed = got.strip_prefix(b"out-text\n").expect("the output");
    assert!(echoed == sent, "{} of {} bytes", echoed.len(), sent.len());
    assert_eq!(stderr.join().expect("stderr"), b"err-text\n");

    let (a, b, both) = (
        lab.root.join("a.txt"),
        lab.root.join("b.txt"),
        lab.root.join("both.txt"),
    );
    let (mut cmd, _) = lab.reporter("say;echo");
    std::fs::write(lab.root.join("in.txt"), "from a file").expect("input file");
    cmd.stdin(Stdio::File(
        File::open(lab.root.join("in.txt")).expect("in"),
    ))
    .stdout(Stdio::File(File::create(&a).expect("a")))
    .stderr(Stdio::File(File::create(&b).expect("b")));
    let (mut child, _job) = h::start(&cmd);
    assert!(child.wait().expect("wait").success());
    let text = |p: &Path| std::fs::read_to_string(p).expect("text");
    assert_eq!(text(&a), "out-text\nfrom a file");
    assert_eq!(text(&b), "err-text\n");

    let one = File::create(&both).expect("both");
    let (mut cmd, _) = lab.reporter("say");
    cmd.stdout(Stdio::File(one.try_clone().expect("clone")))
        .stderr(Stdio::File(one));
    let (mut child, _job) = h::start(&cmd);
    assert!(child.wait().expect("wait").success());
    assert_eq!(text(&both), "out-text\nerr-text\n");
}

/// The start is refused as `InvalidInput`, and nothing ran.
fn refused(what: &str, cmd: &JobCommand, ran: &[PathBuf]) -> Result<(), String> {
    let error = match spawn_in_job(cmd) {
        Ok((mut child, _job)) => {
            let _ = child.wait();
            Some("started".to_owned())
        }
        Err(e) if e.kind() == ErrorKind::InvalidInput => None,
        Err(e) => Some(format!("{:?}: {e}", e.kind())),
    };
    let marks: Vec<_> = ran.iter().filter(|p| p.exists()).collect();
    if error.is_none() && marks.is_empty() {
        return Ok(());
    }
    for mark in &marks {
        let _ = std::fs::remove_file(mark);
    }
    Err(format!(
        "{what}: {}, {} marks",
        error.unwrap_or_else(|| "refused".into()),
        marks.len()
    ))
}

/// `tool.exe`, `tool.bat` and `tool.cmd` in one folder; the batch files write `ran.txt` beside themselves.
fn programs(lab: &Lab) -> PathBuf {
    let dir = lab.root.join("programs");
    std::fs::create_dir_all(dir.join("sub")).expect("folders");
    std::fs::copy(&lab.exe, dir.join("tool.exe")).expect("tool.exe");
    for name in ["tool.bat", "tool.cmd"] {
        std::fs::write(dir.join(name), "@echo ran>\"%~dp0ran.txt\"\r\n").expect("batch file");
    }
    dir
}

/// Every one of `programs` is refused, with `dir` as the working folder and first in `PATH`.
fn all_refused(lab: &Lab, dir: &Path, programs: &[String]) {
    let marker = dir.join("ran.txt");
    let inherited = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(
        std::iter::once(dir.to_owned()).chain(std::env::split_paths(&inherited)),
    )
    .expect("PATH");
    let mut wrong = Vec::new();
    for program in programs {
        let (mut cmd, out) = lab.reporter_at(program, "");
        cmd.current_dir(dir).env("PATH", &path);
        wrong.extend(refused(&format!("{program:?}"), &cmd, &[out, marker.clone()]).err());
    }
    std::thread::sleep(Duration::from_millis(500));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(!marker.exists(), "a batch file ran after its refusal");
}

/// PS-T13: only an absolute path to an executable starts (PS9).
#[test]
fn ps_t13_programs_refused() {
    let lab = Lab::new("t13");
    let dir = programs(&lab);
    let full = dir.display().to_string();
    let (drive, rootless) = full.split_at(2);
    let mut names: Vec<String> = ["tool.exe", "tool", r".\tool.exe", r"sub\..\tool.exe", ""]
        .map(str::to_owned)
        .to_vec();
    names.push(format!("{drive}tool.exe"));
    names.push(format!(r"{rootless}\tool.exe"));
    for name in ["tool.bat", "tool.cmd", "TOOL.BAT", "tool.Cmd"] {
        names.push(format!(r"{full}\{name}"));
        names.push(format!(r"\\?\{full}\{name}"));
    }
    all_refused(&lab, &dir, &names);

    let odd = lab.root.join("a folder é 日本 & (1)");
    std::fs::create_dir_all(&odd).expect("folder");
    std::fs::copy(&lab.exe, odd.join("tool.exe")).expect("tool.exe");
    for exe in [dir.join("tool.exe"), odd.join("tool.exe")] {
        let (cmd, out) = lab.reporter_at(&exe, "");
        assert_eq!(h::run(&cmd, &out).args, [exe.as_os_str()]);
    }
}

/// PS-T13, a trailing dot or space: Windows opens the same batch file, so it is refused too (PS9).
#[test]
fn ps_t13_batch_file_with_a_trailing_dot_or_space() {
    let lab = Lab::new("t13b");
    let dir = programs(&lab);
    let names = [
        "tool.bat.",
        "tool.cmd.",
        "tool.bat ",
        "tool.cmd ",
        "tool.cmd. .",
    ]
    .map(|name| dir.join(name).display().to_string());
    all_refused(&lab, &dir, &names);
}

/// PS-T14: a missing file and a file that isn't a program are errors, and the next start works (PS4, PS9).
#[test]
fn ps_t14_not_a_program() {
    let lab = Lab::new("t14");
    let missing = JobCommand::new(lab.root.join("missing.exe"));
    let error = spawn_in_job(&missing).expect_err("a missing program started");
    assert_eq!(error.kind(), ErrorKind::NotFound, "{error}");
    let text = lab.root.join("text.exe");
    std::fs::write(&text, "not a program").expect("text");
    assert!(spawn_in_job(&JobCommand::new(&text)).is_err());
    let (cmd, out) = lab.reporter("");
    h::run(&cmd, &out);
}

fn arguments() -> Vec<String> {
    let mut all: Vec<String> = [
        "",
        "a b",
        "\t",
        "a\tb",
        "a\"b",
        "\"",
        "\"\"",
        "\"a b\"",
        "a\\\"b",
        "a\\\\\"b",
        "a \\\"b",
        "C:\\x y\\",
        "C:\\x\\",
        "\\",
        "\\\\",
        "\\\\\"",
        "a\\\\b",
        "a b\\\\",
        "\\\\server\\share name\\",
        "héllo",
        "日本語",
        "\u{1F980}",
        "%PATH%",
        "%%",
        "!x!",
        "^",
        "&",
        "|",
        "<",
        ">",
        "a&b c",
        "*",
        "?.txt",
        "@file",
        "--flag=a b",
        "--x=\"a b\"",
        "'a b'",
        "a\nb",
        "\r\n",
        "\u{b}",
        " lead",
        "trail ",
        " ",
        "\u{a0}",
    ]
    .map(str::to_owned)
    .to_vec();
    all.push("x".repeat(20_000));
    all
}

/// Checks the arguments a child read, with the C runtime and with Rust, against `args`.
fn arrives(lab: &Lab, args: &[&str]) {
    let (mut cmd, out) = lab.reporter("");
    cmd.args(args);
    let r = h::run(&cmd, &out);
    let mut want = vec![lab.exe.clone().into_os_string()];
    want.extend(args.iter().map(OsString::from));
    assert!(r.crt == want, "C runtime: {:?} for {args:?}", r.crt);
    assert!(r.args == want, "Rust: {:?} for {args:?}", r.args);
}

/// PS-T15: the arguments arrive exactly, alone, between others and last (PS10).
#[test]
fn ps_t15_arguments() {
    let lab = Lab::new("t15");
    let all = arguments();
    for arg in &all {
        arrives(&lab, &[arg]);
        if arg.len() < 1000 {
            arrives(&lab, &["one", arg, "two", arg]);
        }
    }
    let every: Vec<&str> = all.iter().map(String::as_str).collect();
    arrives(&lab, &every);
    let (mut one_by_one, out) = lab.reporter("");
    one_by_one.arg("first").args(["a b", ""]).arg("last");
    let r = h::run(&one_by_one, &out);
    assert_eq!(r.crt[1..], ["first", "a b", "", "last"]);
}

type Edit = fn(&mut JobCommand);

/// The arguments that the first trial of the MCP library passed through a batch file.
const ODD: [&str; 13] = [
    "a b",
    "",
    "\"",
    "\\\"",
    "C:\\x\\",
    "%PATH%",
    "!x!",
    "^",
    "a&echo PWNED>pwned.txt",
    "a|b",
    "(x)",
    "é 日本",
    "a\"&b%c",
];

/// The spy behind a `tool.cmd` in a folder of this name, and the variables of a report.
fn batch(lab: &Lab, folder: &str) -> (PathBuf, PathBuf, Vec<(OsString, OsString)>) {
    let dir = lab.root.join(folder);
    std::fs::create_dir_all(&dir).expect("folder");
    let script = dir.join("tool.cmd");
    let line = format!("@\"%~dp0..\\{}\" %*\r\n", lab.name);
    std::fs::write(&script, line).expect("batch file");
    let out = lab.fresh("report");
    let windows = std::env::var_os("SystemRoot").expect("SystemRoot");
    let env = vec![
        ("SystemRoot".into(), windows),
        (h::MODE.into(), "report".into()),
        (h::OUT.into(), out.clone().into_os_string()),
        (h::STEPS.into(), OsString::new()),
    ];
    (script, out, env)
}

/// T-MCP2-04: a batch file that may start gets every odd argument exactly, alone and together, and nothing in them runs.
#[test]
fn mcp2_t04_batch_arguments() {
    let lab = Lab::new("mcp2t04");
    let alone = ODD.iter().map(std::slice::from_ref);
    for args in alone.chain([&ODD[..]]) {
        let (script, out, env) = batch(&lab, "a folder é (1) & more");
        let mut cmd = JobCommand::new(&script);
        cmd.allow_batch()
            .args(args)
            .exact_env(env)
            .current_dir(&lab.root);
        let r = h::run(&cmd, &out);
        assert!(r.crt[1..] == *args, "C runtime: {:?} for {args:?}", r.crt);
        assert!(r.args[1..] == *args, "Rust: {:?} for {args:?}", r.args);
        assert!(!lab.root.join("pwned.txt").exists(), "{args:?}");
    }
}

/// T-MCP2-06: `exact_env` gives these variables and none of this process's own.
#[test]
fn mcp2_t06_exact_environment() {
    let lab = Lab::new("mcp2t06");
    let (_, out, mut env) = batch(&lab, "sub");
    env.push(("SVI_ONE".into(), "a=b é".into()));
    let mut cmd = JobCommand::new(&lab.exe);
    cmd.exact_env(env.clone());
    let r = h::run(&cmd, &out);
    let mut names: Vec<String> = r.env.iter().map(|(name, _)| folded(name)).collect();
    names.retain(|name| !name.starts_with('='));
    names.sort();
    let mut want: Vec<String> = env.iter().map(|(name, _)| folded(name)).collect();
    want.sort();
    assert_eq!(names, want);
    let one = r.env.iter().find(|(name, _)| name == "SVI_ONE");
    assert_eq!(one.map(|(_, value)| value), Some(&"a=b é".into()));
}

/// T-MCP2-04: what `cmd.exe` can't be given exactly is refused, and nothing ran.
#[test]
fn mcp2_t04_batch_refused() {
    let lab = Lab::new("mcp2t04r");
    let mut wrong = Vec::new();
    for arg in ["a\nb", "a\rb", "a\r\n", "a\0b"] {
        let (script, out, env) = batch(&lab, "plain");
        let mut cmd = JobCommand::new(&script);
        cmd.allow_batch().args(["first", arg]).exact_env(env);
        wrong.extend(refused(&format!("{arg:?}"), &cmd, &[out]).err());
    }
    let (script, out, env) = batch(&lab, "100%PATH%");
    let mut cmd = JobCommand::new(&script);
    cmd.allow_batch().exact_env(env);
    wrong.extend(refused("a % in the path", &cmd, &[out]).err());
    let (script, out, env) = batch(&lab, "plain");
    let mut cmd = JobCommand::new(&script);
    cmd.exact_env(env);
    wrong.extend(refused("a batch file nobody allowed", &cmd, &[out]).err());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// PS-T16: a NUL anywhere is refused (PS10).
#[test]
fn ps_t16_nul_refused() {
    let lab = Lab::new("t16");
    let mut wrong = Vec::new();
    for end in ["\0", "\0.exe"] {
        let mut program = lab.exe.clone().into_os_string();
        program.push(end);
        let (cmd, out) = lab.reporter_at(program, "");
        wrong.extend(refused("program", &cmd, &[out]).err());
    }
    let changes: [(&str, Edit); 5] = [
        ("argument", |c| {
            c.arg("a\0b");
        }),
        ("name", |c| {
            c.env("SVI\0N", "v");
        }),
        ("removed name", |c| {
            c.env_remove("SVI\0N");
        }),
        ("value", |c| {
            c.env("SVI_N", "a\0b");
        }),
        ("folder", |c| {
            c.current_dir("C:\\\0x");
        }),
    ];
    for (what, change) in changes {
        let (mut cmd, out) = lab.reporter("");
        change(&mut cmd);
        wrong.extend(refused(what, &cmd, &[out]).err());
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn verbatim(path: &Path) -> PathBuf {
    let mut text = OsString::from(r"\\?\");
    text.push(path);
    text.into()
}

/// PS-T17: the working folder, with and without `\\?\` (PS11).
#[test]
fn ps_t17_working_folder() {
    let lab = Lab::new("t17");
    let odd = lab.root.join("a folder é 日本");
    std::fs::create_dir_all(&odd).expect("folder");
    for dir in [&lab.root, &odd] {
        for given in [dir.clone(), verbatim(dir)] {
            let (mut cmd, out) = lab.reporter("");
            cmd.current_dir(&given);
            assert_eq!(h::run(&cmd, &out).cwd, dir.as_os_str(), "{given:?}");
        }
    }
    let (cmd, out) = lab.reporter("");
    let own = std::env::current_dir().expect("own folder");
    assert_eq!(h::run(&cmd, &out).cwd, own.as_os_str());

    let (mut cmd, out) = lab.reporter("");
    cmd.current_dir(lab.root.join("missing"));
    assert!(spawn_in_job(&cmd).is_err(), "started in a missing folder");
    assert!(!out.exists());

    // Windows itself drops the dot; what counts is that svapna's child lands where Rust's own `Command` puts it.
    let dotted = verbatim(&lab.root.join("dotted."));
    std::fs::create_dir(lab.root.join("dotted")).expect("the plain folder");
    std::fs::create_dir(&dotted).expect("the folder with a dot");
    let (mut cmd, out) = lab.reporter("");
    cmd.current_dir(&dotted);
    let want = h::reference(&lab, |cmd| {
        cmd.current_dir(&dotted);
    });
    assert_eq!(h::run(&cmd, &out).cwd, want.cwd);
    std::fs::remove_dir(&dotted).expect("remove the folder with a dot");
    assert!(h::wait_for(LONG, || lab.running() == 0));
}
