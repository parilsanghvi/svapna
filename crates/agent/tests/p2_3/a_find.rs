//! Finding the shell (B1 to B3; A6): T-P2.3-01 to 11.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use svapna_agent::shell::{Shell, ShellLocatorInputs, git_bash_install, parse_fstab, read_mounts};
use svapna_policy::{
    Action, Context, Decision, Engine, EnvVars, Input, Mode, MountTable, PathFacts, ResolveError,
    Resolver, RuleSet, ShellKind,
};

use crate::h::{self, Lab};

fn fake_install(root: &Path, name: &str, with_bash: bool) -> PathBuf {
    let install = root.join(name);
    let usr_bin = install.join("usr").join("bin");
    std::fs::create_dir_all(&usr_bin).expect("fake install");
    std::fs::create_dir_all(install.join("mingw64").join("bin")).expect("mingw64");
    if with_bash {
        std::fs::write(usr_bin.join("env.exe"), "MZ").expect("fake env");
        std::fs::write(usr_bin.join("bash.exe"), "MZ").expect("fake bash");
    }
    install
}

/// Which of the builds' folders an install has, and the `MSYSTEM` it gets (E1).
pub const LAYOUTS: [(&[&str], &str); 8] = [
    (&["ucrt64"], "UCRT64"),
    (&["ucrt64", "mingw64"], "UCRT64"),
    (&["ucrt64", "clangarm64"], "UCRT64"),
    (&["ucrt64", "mingw64", "clangarm64"], "UCRT64"),
    (&["mingw64"], "MINGW64"),
    (&["mingw64", "clangarm64"], "MINGW64"),
    (&["clangarm64"], "CLANGARM64"),
    (&[], "MINGW64"),
];

/// A fake install that has only these of the builds' folders.
pub fn install_of(root: &Path, name: &str, folders: &[&str]) -> PathBuf {
    let install = fake_install(root, name, true);
    std::fs::remove_dir_all(install.join("mingw64")).expect("no mingw64");
    for folder in folders {
        std::fs::create_dir_all(install.join(folder).join("bin")).expect("a build's folder");
    }
    install
}

pub fn usr_bin(install: &Path, exe: &str) -> PathBuf {
    install.join("usr").join("bin").join(exe)
}

pub fn inputs(hklm: Option<&Path>, hkcu: Option<&Path>, exec: Option<&str>) -> ShellLocatorInputs {
    ShellLocatorInputs {
        machine_install_path: hklm.map(|p| p.as_os_str().to_owned()),
        user_install_path: hkcu.map(|p| p.as_os_str().to_owned()),
        git_exec_path: exec.map(OsString::from),
        system_root: svapna_winsys::folders::system_windows_dir().ok(),
        environment: Vec::new(),
    }
}

fn exec_of(install: &Path, arch: &str) -> String {
    format!(
        "{}/{arch}/libexec/git-core\n",
        install.to_string_lossy().replace('\\', "/")
    )
}

/// T-P2.3-01: the registry keys first (machine, then user), then `git --exec-path`; bad values are skipped (B1).
#[test]
fn t01_locator_order() {
    let lab = Lab::new("t01");
    let a = fake_install(&lab.root, "gA", true);
    let b = fake_install(&lab.root, "gB", true);
    let c = fake_install(&lab.root, "gC", true);
    let a_empty = fake_install(&lab.root, "gA0", false);
    let ec = exec_of(&c, "mingw64");
    let file = lab.root.join("afile");
    std::fs::write(&file, "x").expect("file");
    let rows: Vec<(ShellLocatorInputs, Option<&Path>)> = vec![
        (inputs(Some(&a), Some(&b), Some(&ec)), Some(&a)),
        (inputs(Some(&a_empty), Some(&b), Some(&ec)), Some(&b)),
        (inputs(None, Some(&b), Some(&ec)), Some(&b)),
        (inputs(None, None, Some(&ec)), Some(&c)),
        (inputs(None, None, None), None),
        (inputs(Some(&a_empty), None, Some(&ec)), Some(&c)),
        (inputs(Some(Path::new("Git")), None, Some(&ec)), Some(&c)),
        (inputs(Some(Path::new("")), None, Some(&ec)), Some(&c)),
        (inputs(Some(&file), None, Some(&ec)), Some(&c)),
    ];
    for (i, (inp, want)) in rows.iter().enumerate() {
        let got = git_bash_install(inp);
        assert_eq!(got.as_deref(), *want, "row {i}");
        let shell = Shell::locate(inp);
        match want {
            Some(w) => {
                assert_eq!(shell.kind, ShellKind::Bash, "row {i}");
                assert_eq!(shell.path, usr_bin(w, "env.exe"), "row {i}");
                let gb = shell.git_bash.as_ref().expect("git_bash");
                assert_eq!(gb.install, *w, "row {i}");
                assert_eq!(gb.msystem, "MINGW64", "row {i}");
            }
            None => assert_eq!(shell.kind, ShellKind::Powershell, "row {i}"),
        }
    }
    let trailing = OsString::from(format!("{}\\", a.display()));
    let mut inp = inputs(None, None, None);
    inp.machine_install_path = Some(trailing);
    let shell = Shell::locate(&inp);
    assert_eq!(shell.kind, ShellKind::Bash);
    assert!(!shell.path.to_string_lossy().contains(r"\\usr"));
    assert!(shell.path.ends_with(r"usr\bin\env.exe"));
    let mut inp = inputs(None, None, None);
    inp.machine_install_path = Some(OsString::from(a.to_string_lossy().replace('\\', "/")));
    assert_eq!(Shell::locate(&inp).kind, ShellKind::Bash, "forward slashes");
    for (name, file) in [("onlyEnv", "env.exe"), ("onlyBash", "bash.exe")] {
        let g = fake_install(&lab.root, name, false);
        std::fs::write(usr_bin(&g, file), "MZ").expect("one exe");
        assert!(
            git_bash_install(&inputs(Some(&g), None, None)).is_none(),
            "{name}"
        );
    }
    let old = lab.root.join("oldLayout");
    std::fs::create_dir_all(old.join("bin")).expect("bin");
    std::fs::write(old.join("bin").join("bash.exe"), "MZ").expect("launcher only");
    assert!(
        git_bash_install(&inputs(Some(&old), None, None)).is_none(),
        "the launcher alone is not enough"
    );
}

/// T-P2.3-01: an install's `MSYSTEM` is the first of `ucrt64`, `mingw64` and `clangarm64` it has a folder for, else `MINGW64` (E1).
#[test]
fn t01_the_msystem_of_each_layout() {
    let lab = Lab::new("t01m");
    for (n, (folders, want)) in LAYOUTS.into_iter().enumerate() {
        let install = install_of(&lab.root, &format!("g{n}"), folders);
        let shell = Shell::locate(&inputs(Some(&install), None, None));
        assert_eq!(shell.path, usr_bin(&install, "env.exe"), "{folders:?}");
        let git_bash = shell.git_bash.expect("git_bash");
        assert_eq!(git_bash.install, install, "{folders:?}");
        assert_eq!(git_bash.msystem, want, "{folders:?}");
        let bin = install.join(want.to_ascii_lowercase()).join("bin");
        assert_eq!(git_bash.native_bin(), bin, "{folders:?}");
    }
    let file = install_of(&lab.root, "gFile", &["mingw64"]);
    std::fs::write(file.join("ucrt64"), "x").expect("a file");
    let shell = Shell::locate(&inputs(Some(&file), None, None));
    let msystem = shell.git_bash.expect("git_bash").msystem;
    assert_eq!(msystem, "MINGW64", "a file named ucrt64 is no folder");
}

/// T-P2.3-02: reading `git --exec-path` (B1). The coder's reading: only `ucrt64`, `mingw64` and `clangarm64` layouts count.
#[test]
fn t02_exec_path_forms() {
    let lab = Lab::new("t02");
    let g = fake_install(&lab.root, "Git", true);
    let odd = fake_install(&lab.root, "Gït & co! %x%", true);
    let msys = lab.root.join("msys64");
    std::fs::create_dir_all(msys.join("usr").join("bin")).expect("msys");
    std::fs::write(msys.join("usr").join("bin").join("bash.exe"), "MZ").expect("msys bash");
    let mingit = fake_install(&lab.root, "MinGit", false);
    let gs = g.to_string_lossy().replace('\\', "/");
    let rows: Vec<(String, Option<&Path>)> = vec![
        (format!("{gs}/ucrt64/libexec/git-core\n"), Some(&g)),
        (format!("{gs}/ucrt64/libexec/git-core\r\n"), Some(&g)),
        (format!("{gs}/ucrt64/libexec/git-core"), Some(&g)),
        (format!("{gs}/UCRT64/LIBEXEC/GIT-CORE"), Some(&g)),
        (exec_of(&odd, "ucrt64"), Some(&odd)),
        (exec_of(&mingit, "ucrt64"), None),
        ("ucrt64/libexec/git-core".to_owned(), None),
        (format!("{gs}/mingw64/libexec/git-core\n"), Some(&g)),
        (format!("{gs}/mingw64/libexec/git-core\r\n"), Some(&g)),
        (format!("{gs}/mingw64/libexec/git-core"), Some(&g)),
        (format!("{gs}/clangarm64/libexec/git-core"), Some(&g)),
        (format!("{gs}/MINGW64/LIBEXEC/GIT-CORE"), Some(&g)),
        (format!("{gs}/mingw32/libexec/git-core"), None),
        (exec_of(&odd, "mingw64"), Some(&odd)),
        (
            format!(
                "{}/usr/lib/git-core",
                msys.to_string_lossy().replace('\\', "/")
            ),
            None,
        ),
        (exec_of(&mingit, "mingw64"), None),
        ("C:/git-core".to_owned(), None),
        ("git-core".to_owned(), None),
        (String::new(), None),
        ("mingw64/libexec/git-core".to_owned(), None),
        ("x".repeat(100_000), None),
    ];
    for (i, (exec, want)) in rows.iter().enumerate() {
        let got = git_bash_install(&inputs(None, None, Some(exec)));
        assert_eq!(got.as_deref(), *want, "row {i}: {}", exec.escape_debug());
    }
}

/// T-P2.3-02 row 5: a Scoop-style install reached through a junction is found.
#[test]
fn t02_exec_path_through_junction() {
    let lab = Lab::new("t02j");
    let real = fake_install(&lab.root, "2.45.2", true);
    let link = lab.root.join("current");
    let ok = h::output(
        Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(&real),
    )
    .is_ok_and(|o| o.status.success());
    assert!(ok, "junction");
    for arch in ["ucrt64", "mingw64"] {
        let got = git_bash_install(&inputs(None, None, Some(&exec_of(&link, arch))));
        assert_eq!(got.as_deref(), Some(link.as_path()), "{arch}");
    }
    std::fs::remove_dir(&link).expect("remove junction");
}

/// T-P2.3-03: only regular files count as `usr\bin\env.exe` and `usr\bin\bash.exe` (B1). The coder's reading: a symbolic link is not a regular file.
#[test]
fn t03_regular_file_only() {
    let lab = Lab::new("t03");
    std::fs::write(lab.root.join("orig.exe"), "MZ").expect("orig");
    std::fs::create_dir_all(lab.root.join("target")).expect("target");
    let make = |name: &str, which: &str, how: &str| -> Option<PathBuf> {
        let g = fake_install(&lab.root, name, true);
        let p = usr_bin(&g, which);
        std::fs::remove_file(&p).expect("remove");
        let ok = match how {
            "folder" => std::fs::create_dir_all(&p).is_ok(),
            "junction" => h::output(
                Command::new("cmd")
                    .args(["/c", "mklink", "/J"])
                    .arg(&p)
                    .arg(lab.root.join("target")),
            )
            .is_ok_and(|o| o.status.success()),
            "zero" => std::fs::write(&p, b"").is_ok(),
            "hard" => std::fs::hard_link(lab.root.join("orig.exe"), &p).is_ok(),
            _ => std::os::windows::fs::symlink_file(lab.root.join("orig.exe"), &p).is_ok(),
        };
        ok.then_some(g)
    };
    for which in ["bash.exe", "env.exe"] {
        for (how, want) in [
            ("folder", false),
            ("junction", false),
            ("zero", true),
            ("hard", true),
            ("symlink", false),
        ] {
            let Some(g) = make(&format!("g-{which}-{how}"), which, how) else {
                assert_eq!(how, "symlink", "{how}");
                println!("SKIPPED (symbolic-link row): needs Developer Mode or admin");
                continue;
            };
            let got = git_bash_install(&inputs(Some(&g), None, None));
            assert_eq!(got.is_some(), want, "{which} as {how}");
            if how == "junction" {
                std::fs::remove_dir(usr_bin(&g, which)).expect("remove junction");
            }
        }
    }
}

/// T-P2.3-04: with a fake `bash.exe` first on PATH, the shell found and launched is still Git for Windows' launcher (B1, N4, A6).
#[test]
fn t04_never_bash_on_path() {
    if h::is_child() {
        let fakebin = PathBuf::from(std::env::var_os("P23_FAKEBIN").expect("fakebin"));
        let shell = Shell::detect();
        if shell.kind == ShellKind::Bash {
            assert!(
                !shell.path.starts_with(&fakebin),
                "{}",
                shell.path.display()
            );
            assert!(shell.path.ends_with(r"usr\bin\env.exe"));
            assert!(
                !shell
                    .path
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("system32")
            );
        }
        let lab = Lab::new("t04c");
        let r = h::run_in(
            &shell,
            &lab,
            if shell.kind == ShellKind::Bash {
                "echo hi"
            } else {
                "Write-Output hi"
            },
        );
        assert!(r.ok, "{}", r.model_text);
        assert!(h::spy_reports(&fakebin).is_empty(), "the fake on PATH ran");
        let mut none = ShellLocatorInputs::from_system();
        none.machine_install_path = None;
        none.user_install_path = None;
        none.git_exec_path = None;
        let ps = Shell::locate(&none);
        assert_eq!(ps.kind, ShellKind::Powershell);
        assert!(!ps.path.starts_with(&fakebin));
        return;
    }
    let lab = Lab::new("t04");
    let fakebin = lab.root.join("fakebin");
    h::spy(&fakebin, "bash.exe", ShellKind::Bash);
    std::fs::copy(fakebin.join("bash.exe"), fakebin.join("sh.exe")).expect("sh");
    std::fs::copy(fakebin.join("bash.exe"), fakebin.join("wsl.exe")).expect("wsl");
    std::fs::copy(fakebin.join("bash.exe"), fakebin.join("powershell.exe")).expect("ps");
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut new_path = fakebin.clone().into_os_string();
    new_path.push(";");
    new_path.push(path);
    h::in_child(
        "a_find::t04_never_bash_on_path",
        &[
            (OsString::from("PATH"), new_path),
            (OsString::from("P23_FAKEBIN"), fakebin.into_os_string()),
        ],
        &[],
    );
}

/// T-P2.3-05: with no Git Bash, Windows PowerShell from the system folder, reported as `powershell` (B2, A6, R1).
#[test]
fn t05_powershell_fallback() {
    let ps = h::powershell();
    assert_eq!(ps.kind, ShellKind::Powershell);
    let sys = svapna_winsys::folders::system_windows_dir().expect("system folder");
    assert_eq!(
        ps.path,
        sys.join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe")
    );
    assert!(ps.mounts.is_none());
    let lab = Lab::new("t05");
    let r = h::run_in(&ps, &lab, "Write-Output ok");
    assert!(r.ok, "{}", r.model_text);
    assert!(
        r.model_text.starts_with("ok\n[exit code 0, "),
        "{}",
        r.model_text
    );
    assert_eq!(r.log_fields()["shell"], "powershell");
    if let Some(b) = h::bash() {
        let r = h::run_in(b, &lab, "echo ok");
        assert_eq!(r.log_fields()["shell"], "bash");
    }
}

/// T-P2.3-06: the PowerShell path comes from the system folder input, never from `SystemRoot` or `windir` in the environment (B2).
#[test]
fn t06_powershell_path_not_from_environment() {
    let lab = Lab::new("t06");
    let fake = lab.root.join("fakeroot");
    let inp = ShellLocatorInputs {
        system_root: svapna_winsys::folders::system_windows_dir().ok(),
        environment: h::vars(&[
            ("SystemRoot", &fake.to_string_lossy()),
            ("windir", &fake.to_string_lossy()),
        ]),
        ..ShellLocatorInputs::default()
    };
    let ps = Shell::locate(&inp);
    assert!(!ps.path.starts_with(&fake));
    assert!(ps.path.is_file(), "{}", ps.path.display());
}

/// T-P2.3-07: no shell at all is a plain error, never a panic (B2, R2).
#[test]
fn t07_no_shell() {
    let shell = Shell::locate(&ShellLocatorInputs::default());
    let lab = Lab::new("t07");
    let r = h::run_in(&shell, &lab, "Write-Output ok");
    assert!(!r.ok);
    assert!(r.exit_code.is_none());
    assert!(r.display.starts_with("could not run: "), "{}", r.display);
    assert!(!r.model_text.contains("Os {"), "{}", r.model_text);
}

/// T-P2.3-08: a shell that disappears after it was found is a plain error, and nothing runs in another shell instead (B3, R2).
#[test]
fn t08_shell_disappears() {
    let lab = Lab::new("t08");
    let dir = lab.root.join("gone");
    let shell = h::spy(&dir, "bash.exe", ShellKind::Bash);
    std::fs::remove_file(&shell.path).expect("delete shell");
    let r = h::run_in(&shell, &lab, "out=6869");
    assert!(!r.ok);
    assert!(r.display.starts_with("could not run: "), "{}", r.display);
    assert!(r.model_text.contains("no longer there"), "{}", r.model_text);
    assert!(h::spy_reports(&dir).is_empty());
}

fn norm(p: &str) -> String {
    p.trim()
        .trim_end_matches(['\\', '/'])
        .replace('/', "\\")
        .to_ascii_lowercase()
}

/// T-P2.3-09: the reported mount table agrees with Git Bash's own `cygpath` and carries no `/tmp` (B3, P2.1 I3, Q7 answered 7 Dec).
#[test]
fn t09_mounts_match_cygpath() {
    let Some(bash) = h::bash() else { return };
    let mounts = bash.mounts.as_ref().expect("bash has mounts");
    let lab = Lab::new("t09");
    let r = h::run_in(
        bash,
        &lab,
        "cygpath -w /; cygpath -w /bin; cygpath -w /usr/bin; cygpath -w /tmp; cygpath -w /c/Windows; cygpath -w /etc; cygpath -w /mingw64; cygpath -w /e/x",
    );
    assert!(r.ok, "{}", r.model_text);
    let lines: Vec<&str> = r.log_text.lines().collect();
    assert_eq!(lines.len(), 8, "{}", r.log_text);
    let root = mounts.root.to_string_lossy().into_owned();
    assert_eq!(norm(lines[0]), norm(&root));
    assert_eq!(norm(lines[1]), norm(&mounts.bin.to_string_lossy()));
    assert_eq!(norm(lines[2]), norm(&mounts.bin.to_string_lossy()));
    assert_eq!(norm(lines[4]), r"c:\windows");
    assert_eq!(norm(lines[5]), norm(&format!(r"{root}\etc")));
    assert_eq!(norm(lines[6]), norm(&format!(r"{root}\mingw64")));
    assert_eq!(norm(lines[7]), r"e:\x");
    assert_eq!(
        mounts.cygdrive, "/",
        "Git for Windows' fstab maps drives at /"
    );
    let bash_tmp = norm(&h::long(Path::new(lines[3].trim())).to_string_lossy());
    let own_tmp = norm(&h::long(&std::env::temp_dir()).to_string_lossy());
    for m in &mounts.extra {
        let posix = m.posix.to_ascii_lowercase();
        assert!(
            posix != "/tmp" && !posix.starts_with("/tmp/"),
            "Q7: a /tmp mount is reported: {m:?}"
        );
        let windows = norm(&h::long(&m.windows).to_string_lossy());
        assert!(
            windows != bash_tmp && windows != own_tmp,
            "Q7: a mount onto the temp folder is reported: {m:?}"
        );
    }
    let mut value = serde_json::to_value(mounts).expect("mounts serialise");
    let points = value
        .as_object_mut()
        .and_then(|o| o.remove("points"))
        .unwrap_or_default();
    let json = value.to_string().to_ascii_lowercase();
    assert!(
        !json.contains("\"temp\"") && !json.contains("/tmp"),
        "Q7: the reported table maps /tmp: {json}"
    );
    let policy = bash.policy_mounts().expect("policy mounts");
    for p in points.as_array().into_iter().flatten() {
        let p = p.as_str().unwrap_or_default();
        assert!(
            policy.unknown.iter().any(|u| u == p) || policy.unknown == ["/"],
            "10 Dec: the named mount point {p} is unknown to P2.1: {policy:?}"
        );
    }
    assert!(
        policy.drives_at_root,
        "10 Dec: drives sit at / in Git's own fstab"
    );
    assert_eq!(norm(&policy.git_root), norm(lines[0]));
    assert_ne!(norm(&policy.git_root), bash_tmp);
}

/// T-P2.3-10: `etc\fstab` variants (B3, pending Q6; `/tmp` left out, 7 Dec).
#[test]
fn t10_fstab_variants() {
    let lab = Lab::new("t10");
    let install = lab.root.join("git");
    let shipped = "# comment\n# DO NOT REMOVE NEXT LINE. It remove cygdrive prefix from path\nnone / cygdrive binary,posix=0,noacl,user 0 0\nnone /tmp usertemp binary,posix=0,noacl 0 0\n";
    let m = parse_fstab(&install, shipped);
    assert_eq!(m.cygdrive, "/");
    assert_eq!(m.root, install);
    assert_eq!(m.bin, install.join("usr").join("bin"));
    assert!(m.extra.is_empty(), "the usertemp line adds nothing: {m:?}");
    let m = parse_fstab(&install, "none /mnt cygdrive binary 0 0\n");
    assert_eq!(m.cygdrive, "/mnt");
    let m = parse_fstab(
        &install,
        "C:/work /work ntfs binary 0 0\nC:/my\\040dir /my\\040dir ntfs binary 0 0\n",
    );
    assert_eq!(m.extra.len(), 2);
    assert_eq!(m.extra[0].posix, "/work");
    assert_eq!(m.extra[0].windows, PathBuf::from(r"C:\work"));
    assert_eq!(m.extra[1].posix, "/my dir");
    assert_eq!(m.extra[1].windows, PathBuf::from(r"C:\my dir"));
    let m = parse_fstab(&install, "\r\n  # c\r\n\tnone\t/\tcygdrive\tbinary 0 0\r\n");
    assert_eq!(m.cygdrive, "/");
    let m = parse_fstab(&install, "garbage\nnone /x\n");
    assert_eq!(m.cygdrive, "/cygdrive");
    assert!(m.extra.is_empty());
    for line in [
        "C:/t /tmp ntfs binary 0 0\n",
        "C:/t /TMP/ ntfs binary 0 0\n",
        "none /scratch usertemp binary,posix=0,noacl 0 0\n",
    ] {
        let m = parse_fstab(&install, &format!("{shipped}{line}"));
        assert!(m.extra.is_empty(), "{line:?} is left out: {m:?}");
        assert_eq!(m.root, install, "{line:?}");
        assert_eq!(m.bin, install.join("usr").join("bin"), "{line:?}");
        assert_eq!(m.cygdrive, "/", "{line:?}");
    }
    let m = parse_fstab(
        &install,
        "C:/work /work ntfs binary 0 0\nC:/t /tmp ntfs binary 0 0\n",
    );
    assert_eq!(m.extra.len(), 1, "only /work stays: {m:?}");
    assert_eq!(m.extra[0].posix, "/work");
    let big = "none /a b c\n".repeat(90_000);
    let m = parse_fstab(&install, &big);
    assert!(m.extra.is_empty());
    let none = read_mounts(&lab.root.join("nofstab"));
    assert_eq!(none.cygdrive, "/cygdrive");
    assert!(none.extra.is_empty());
    let locked_install = lab.root.join("locked");
    std::fs::create_dir_all(locked_install.join("etc")).expect("etc");
    std::fs::write(locked_install.join("etc").join("fstab"), shipped).expect("fstab");
    let hold = {
        use std::os::windows::fs::OpenOptionsExt as _;
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(locked_install.join("etc").join("fstab"))
            .expect("lock fstab")
    };
    let locked = read_mounts(&locked_install);
    assert_eq!(locked.cygdrive, "/cygdrive");
    assert!(locked.extra.is_empty());
    assert!(whole_unknown(&locked.policy()), "(h) 10 Dec: {locked:?}");
    drop(hold);
}

const SHIPPED: &str = "# comment\nnone / cygdrive binary,posix=0,noacl,user 0 0\nnone /tmp usertemp binary,posix=0,noacl 0 0\n";

/// The table B3 hands P2.1 for this `fstab` text.
fn table(text: &str) -> MountTable {
    parse_fstab(Path::new(r"C:\git"), text).policy()
}

fn has_unknown(t: &MountTable, point: &str) -> bool {
    t.unknown.iter().any(|u| u.eq_ignore_ascii_case(point))
}

/// Whether every unknown point is one of `allowed`.
fn unknown_within(t: &MountTable, allowed: &[&str]) -> bool {
    t.unknown
        .iter()
        .all(|u| allowed.iter().any(|a| u.eq_ignore_ascii_case(a)))
}

/// The table P2.1 reads as "every POSIX path unresolvable".
fn whole_unknown(t: &MountTable) -> bool {
    !t.drives_at_root && t.unknown == ["/"]
}

/// An install folder under `lab` with `etc\fstab` (when given) and these `etc\fstab.d` files.
fn install_with(lab: &Lab, name: &str, fstab: Option<&str>, fstab_d: &[(&str, &str)]) -> PathBuf {
    let install = lab.root.join(name);
    let etc = install.join("etc");
    std::fs::create_dir_all(&etc).expect("etc");
    if let Some(text) = fstab {
        std::fs::write(etc.join("fstab"), text).expect("fstab");
    }
    if !fstab_d.is_empty() {
        std::fs::create_dir_all(etc.join("fstab.d")).expect("fstab.d");
    }
    for (file, text) in fstab_d {
        std::fs::write(etc.join("fstab.d").join(file), text).expect("fstab.d file");
    }
    install
}

/// T-P2.3-10 (a) to (l), 10 Dec: the policy table says whether drives sit at `/` and lists every other mount point a line names (B3, P2.1 I3).
#[test]
fn t10_policy_table() {
    let t = table(SHIPPED);
    assert!(t.drives_at_root, "(a) {t:?}");
    assert!(unknown_within(&t, &["/tmp"]), "(a) {t:?}");
    assert_eq!(t.git_root, r"C:\git", "(a)");
    let shipped = MountTable::shipped(r"C:\git");
    assert_eq!(
        (t.git_root.clone(), t.drives_at_root),
        (shipped.git_root, shipped.drives_at_root),
        "(a) as the shipped-table constructor apart from /tmp"
    );
    let t = table("\r\n  # c\r\n\tnone\t/\tcygdrive\tbinary 0 0\r\n");
    assert!(t.drives_at_root && t.unknown.is_empty(), "(e) {t:?}");
    let t = table("none /mnt cygdrive binary,posix=0,noacl,user 0 0\n");
    assert!(!t.drives_at_root && has_unknown(&t, "/mnt"), "(b) {t:?}");
    let t = table(&format!("{SHIPPED}C:/work /work ntfs binary 0 0\n"));
    assert!(t.drives_at_root && has_unknown(&t, "/work"), "(c) {t:?}");
    let t = table(&format!(
        "{SHIPPED}C:/my\\040dir /my\\040mnt ntfs binary 0 0\n"
    ));
    assert!(has_unknown(&t, "/my mnt"), "(d) {t:?}");
    let t = table(&format!(
        "{SHIPPED}garbage\nnone /x\nC:/work /work ntfs binary 0 0\n"
    ));
    assert!(t.drives_at_root, "(f) {t:?}");
    assert!(
        has_unknown(&t, "/work"),
        "(f) a line after a bad one counts: {t:?}"
    );
    assert!(unknown_within(&t, &["/tmp", "/work"]), "(f) {t:?}");
    for line in [
        "C:/t /tmp ntfs binary 0 0\n",
        "C:/t /TMP/ ntfs binary 0 0\n",
    ] {
        let t = table(&format!("{SHIPPED}{line}"));
        assert!(
            t.drives_at_root && unknown_within(&t, &["/tmp"]),
            "(i) {line:?} {t:?}"
        );
    }
    let t = table(&format!(
        "{SHIPPED}none /scratch usertemp binary,posix=0,noacl 0 0\n"
    ));
    assert!(has_unknown(&t, "/scratch"), "(k) {t:?}");
    let t = table(&format!("{SHIPPED}C:/t /tmp/sub ntfs binary 0 0\n"));
    assert!(has_unknown(&t, "/tmp/sub"), "(l) {t:?}");
    let start = std::time::Instant::now();
    let t = table(&format!("{SHIPPED}{}", "none /a b c\n".repeat(90_000)));
    assert!(
        t.drives_at_root && unknown_within(&t, &["/tmp", "/a"]),
        "(j)"
    );
    assert!(
        start.elapsed() < std::time::Duration::from_secs(30),
        "(j) bounded time"
    );
    let lab = Lab::new("t10-policy");
    let none = read_mounts(&lab.root.join("nofstab")).policy();
    assert!(!none.drives_at_root, "(g) {none:?}");
    assert!(unknown_within(&none, &["/cygdrive"]), "(g) {none:?}");
}

/// T-P2.3-10 (o), (p), 10 Dec: a line mounting `/`, a line whose folder is invalid, and a line of one word.
#[test]
fn t10_root_line_and_invalid_folders() {
    let t = table(&format!("{SHIPPED}D:/r / ntfs binary 0 0\n"));
    assert!(has_unknown(&t, "/"), "(o) {t:?}");
    let t = table(&format!(
        "{SHIPPED}Q:/no/such /opt/tools ntfs binary 0 0\nrelative /rel ntfs binary 0 0\nlonely\n"
    ));
    assert!(t.drives_at_root, "(p) {t:?}");
    assert!(
        has_unknown(&t, "/opt/tools") && has_unknown(&t, "/rel"),
        "(p) {t:?}"
    );
    assert!(
        unknown_within(&t, &["/tmp", "/opt/tools", "/rel"]),
        "(p) {t:?}"
    );
}

/// T-P2.3-10 (q), 10 Dec: a cygdrive line appended after the shipped one moves the drives off `/`.
#[test]
fn t10_second_cygdrive_line() {
    let t = table(&format!("{SHIPPED}none /mnt cygdrive binary 0 0\n"));
    assert!(!t.drives_at_root && has_unknown(&t, "/mnt"), "(q) {t:?}");
}

/// T-P2.3-10 (q), 10 Dec: every cygdrive prefix a line names is unknown, whatever line comes last, and a later file can't put the drives back at `/`.
#[test]
fn t10_every_cygdrive_prefix_unknown() {
    let mut fails = Vec::new();
    let t = table("none /mnt cygdrive binary 0 0\nnone / cygdrive binary 0 0\n");
    if !has_unknown(&t, "/mnt") {
        fails.push(format!(
            "a cygdrive line's mount point, whatever its kind: {t:?}"
        ));
    }
    let lab = Lab::new("t10-cyg");
    let install = install_with(
        &lab,
        "git",
        Some(SHIPPED),
        &[
            ("a", "none /mnt cygdrive binary 0 0\n"),
            ("b", "none / cygdrive binary 0 0\n"),
        ],
    );
    let t = read_mounts(&install).policy();
    if t.drives_at_root || !has_unknown(&t, "/mnt") {
        fails.push(format!("fstab.d a (/mnt) then b (/): {t:?}"));
    }
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}

/// T-P2.3-10 (s), PR 144: only `etc\fstab` can put the drives at `/`; an `fstab.d` prefix other than `/` still moves them off and is unknown.
#[test]
fn t10_only_fstab_puts_drives_at_root() {
    let lab = Lab::new("t10-s");
    let bob_root = [("bob", "none / cygdrive binary,posix=0,noacl,user 0 0\n")];
    let no_cygdrive = "C:/work /work ntfs binary 0 0\n";
    let mut fails = Vec::new();
    for (name, fstab, d, want_root) in [
        ("no-fstab", None, &bob_root[..], false),
        ("no-cyg-line", Some(no_cygdrive), &bob_root[..], false),
        ("shipped", Some(SHIPPED), &bob_root[..], true),
    ] {
        let t = read_mounts(&install_with(&lab, name, fstab, d)).policy();
        if t.drives_at_root != want_root {
            fails.push(format!("{name}: drives at / should be {want_root}: {t:?}"));
        }
    }
    let t = read_mounts(&install_with(
        &lab,
        "bob-mnt",
        Some(no_cygdrive),
        &[("bob", "none /mnt cygdrive binary 0 0\n")],
    ))
    .policy();
    if t.drives_at_root || !has_unknown(&t, "/mnt") {
        fails.push(format!("bob-mnt: drives off and /mnt unknown: {t:?}"));
    }
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}

/// T-P2.3-10 (t), PR 144: a mount point named again, in any case, is listed once.
#[test]
fn t10_repeated_points_listed_once() {
    let t = table(&format!(
        "{SHIPPED}C:/work /work ntfs binary 0 0\nC:/w2 /work ntfs binary 0 0\nC:/w3 /WORK/ ntfs binary 0 0\n"
    ));
    let works = t
        .unknown
        .iter()
        .filter(|u| u.eq_ignore_ascii_case("/work"))
        .count();
    assert_eq!(works, 1, "{t:?}");
    let t = table(&format!("{SHIPPED}{}", "none /a b c\n".repeat(90_000)));
    let a = t.unknown.iter().filter(|u| u.as_str() == "/a").count();
    assert_eq!(a, 1, "(j) lists /a once: {} entries", t.unknown.len());
}

/// T-P2.3-10 (m), (n), (r), 10 Dec: every file in `etc\fstab.d` counts, and a file that exists but can't be read makes the table unknown.
#[test]
fn t10_fstab_d() {
    let lab = Lab::new("t10-d");
    let install = install_with(
        &lab,
        "both",
        Some(SHIPPED),
        &[
            ("extra", "C:/work /work ntfs binary 0 0\n"),
            ("cyg", "none /mnt cygdrive binary 0 0\n"),
        ],
    );
    let t = read_mounts(&install).policy();
    assert!(!t.drives_at_root, "(m) {t:?}");
    assert!(
        has_unknown(&t, "/mnt") && has_unknown(&t, "/work"),
        "(m) {t:?}"
    );
    let install = install_with(
        &lab,
        "only-d",
        None,
        &[("extra", "C:/work /work ntfs binary 0 0\n")],
    );
    let t = read_mounts(&install).policy();
    assert!(has_unknown(&t, "/work"), "(m) fstab.d without fstab: {t:?}");

    let install = install_with(
        &lab,
        "locked-d",
        Some(SHIPPED),
        &[("x", "C:/work /work ntfs binary 0 0\n")],
    );
    let hold = {
        use std::os::windows::fs::OpenOptionsExt as _;
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(install.join("etc").join("fstab.d").join("x"))
            .expect("lock the fstab.d file")
    };
    let t = read_mounts(&install).policy();
    drop(hold);
    assert!(whole_unknown(&t), "(n) {t:?}");

    let install = lab.root.join("fstab-folder");
    std::fs::create_dir_all(install.join("etc").join("fstab")).expect("fstab folder");
    let t = read_mounts(&install).policy();
    assert!(whole_unknown(&t), "(r) fstab is a folder: {t:?}");

    let install = install_with(&lab, "empty-d", Some(SHIPPED), &[]);
    std::fs::create_dir_all(install.join("etc").join("fstab.d")).expect("empty fstab.d");
    let t = read_mounts(&install).policy();
    assert!(
        t.drives_at_root && unknown_within(&t, &["/tmp"]),
        "(r) empty fstab.d: {t:?}"
    );

    let install = install_with(&lab, "sub-d", Some(SHIPPED), &[]);
    std::fs::create_dir_all(install.join("etc").join("fstab.d").join("sub")).expect("subfolder");
    let t = read_mounts(&install).policy();
    assert!(
        whole_unknown(&t),
        "(r) [A] a subfolder in fstab.d makes the table unknown, as built: {t:?}"
    );
}

struct NoFiles;

impl Resolver for NoFiles {
    fn facts(&self, _path: &str) -> Result<PathFacts, ResolveError> {
        Ok(PathFacts::missing())
    }
}

/// T-P2.3-10 (b), 10 Dec, end to end: the engine fed (b)'s policy table asks, not fully parsed, for `/mnt/c/x` and `/c/x`.
#[test]
fn t10_policy_table_reaches_the_engine() {
    let ctx = Context {
        workspace: r"C:\w\repo".to_owned(),
        start_folder: None,
        svapna_home: r"C:\Users\me\.svapna".to_owned(),
        user_profile: r"C:\Users\me".to_owned(),
        mounts: table("none /mnt cygdrive binary,posix=0,noacl,user 0 0\n"),
        env: EnvVars::default(),
    };
    let rules = RuleSet::new(Vec::new());
    for cmd in ["cat /mnt/c/w/repo/x", "cat /c/w/repo/x"] {
        let action = Action::Shell {
            command: cmd.to_owned(),
            shell_kind: ShellKind::Bash,
        };
        let v = Engine::new().evaluate(&Input {
            action: &action,
            mode: Mode::Ask,
            rules: &rules,
            context: &ctx,
            resolver: &NoFiles,
            known_run: None,
        });
        let parsed = v.shell.as_ref().is_some_and(|s| s.fully_parsed);
        assert!(v.decision == Decision::Ask && !parsed, "{cmd}: {v:?}");
    }
}

/// T-P2.3-10 (l): a mount under `/tmp` stays an extra mount; only `/tmp` itself is left out (B3, Q36, 7 Dec).
#[test]
fn t10_mount_under_tmp_kept() {
    let install = PathBuf::from(r"C:\git");
    let m = parse_fstab(&install, "C:/t /tmp/sub ntfs binary 0 0\n");
    assert_eq!(m.extra.len(), 1, "{m:?}");
    assert_eq!(m.extra[0].posix, "/tmp/sub");
    assert_eq!(m.extra[0].windows, PathBuf::from(r"C:\t"));
    assert_eq!(m.policy().git_root, r"C:\git");
}

/// T-P2.3-11 (rules): `HOME` as the launcher leaves it, else `HOMEDRIVE`+`HOMEPATH` when that folder exists, else `USERPROFILE` (B3, P2.1 I4; the coder's reading of the launcher).
#[test]
fn t11_home_rules() {
    let lab = Lab::new("t11");
    let hd = lab.root.join("hd");
    std::fs::create_dir_all(&hd).expect("homedrive folder");
    let hd_s = hd.to_string_lossy().into_owned();
    let (drive, path) = hd_s.split_at(2);
    let up = lab.root.join("up").to_string_lossy().into_owned();
    let bash_in = |env: &[(&str, &str)]| {
        let mut inp = inputs(None, None, None);
        let g = fake_install(&lab.root, "g", true);
        inp.machine_install_path = Some(g.into_os_string());
        inp.environment = h::vars(env);
        Shell::locate(&inp).env
    };
    let e = bash_in(&[("USERPROFILE", &up)]);
    assert_eq!(e.home.as_deref(), Some(up.as_str()));
    assert_eq!(e.user_profile.as_deref(), Some(up.as_str()));
    let e = bash_in(&[
        ("USERPROFILE", &up),
        ("HOMEDRIVE", drive),
        ("HOMEPATH", path),
    ]);
    assert_eq!(e.home.as_deref(), Some(hd_s.as_str()));
    let e = bash_in(&[
        ("USERPROFILE", &up),
        ("HOMEDRIVE", drive),
        ("HOMEPATH", r"\nope-missing"),
    ]);
    assert_eq!(e.home.as_deref(), Some(up.as_str()));
    let e = bash_in(&[("HOME", r"C:\h"), ("USERPROFILE", &up)]);
    assert_eq!(e.home.as_deref(), Some(r"C:\h"));
    let e = bash_in(&[("home", "/c/h"), ("USERPROFILE", &up)]);
    assert_eq!(e.home.as_deref(), Some("/c/h"));
    let e = bash_in(&[("HOME", ""), ("USERPROFILE", &up)]);
    assert_eq!(e.home.as_deref(), Some(up.as_str()));
    let e = bash_in(&[]);
    assert_eq!(e.home, None);
    assert_eq!(e.user_profile, None);
    let mut ps = inputs(None, None, None);
    ps.environment = h::vars(&[("USERPROFILE", &up)]);
    let e = Shell::locate(&ps).env;
    assert_eq!(e.home, None);
    assert_eq!(e.user_profile.as_deref(), Some(up.as_str()));
}

/// T-P2.3-11 (oracle): the reported `HOME` names the folder Git Bash's `$HOME` is, for the environment this process has.
#[test]
fn t11_home_matches_git_bash() {
    if h::is_child() {
        let Some(_) = h::bash() else { return };
        let shell = Shell::detect();
        let lab = Lab::new("t11c");
        let r = h::run_in(
            &shell,
            &lab,
            "cygpath -w \"$HOME\"; printf '%s\\n' \"$USERPROFILE\"",
        );
        assert!(r.ok, "{}", r.model_text);
        let lines: Vec<&str> = r.log_text.lines().collect();
        let home = shell.env.home.expect("home known");
        assert_eq!(norm(lines[0]), norm(&home), "HOME");
        assert_eq!(Some(lines[1].to_owned()), shell.env.user_profile);
        return;
    }
    if h::bash().is_none() {
        return;
    }
    let lab = Lab::new("t11o");
    let hd = lab.root.join("homedrive home");
    std::fs::create_dir_all(&hd).expect("folder");
    let hd_s = hd.to_string_lossy().into_owned();
    let (drive, path) = hd_s.split_at(2);
    h::in_child(
        "a_find::t11_home_matches_git_bash",
        &h::vars(&[("HOMEDRIVE", drive), ("HOMEPATH", path)]),
        &["HOME"],
    );
    let h2 = lab.root.join("h é");
    std::fs::create_dir_all(&h2).expect("folder");
    h::in_child(
        "a_find::t11_home_matches_git_bash",
        &h::vars(&[("HOME", &h2.to_string_lossy())]),
        &[],
    );
    h::in_child(
        "a_find::t11_home_matches_git_bash",
        &[],
        &["HOME", "HOMEDRIVE", "HOMEPATH"],
    );
}

/// T-P2.3-11 (g): with `HOME` set but empty, the reported `HOME` is the folder bash's `$HOME` names (B3, E1, P2.1 I4).
#[test]
fn t11_empty_home() {
    if h::is_child() {
        let Some(_) = h::bash() else { return };
        let shell = Shell::detect();
        let lab = Lab::new("t11e");
        let r = h::run_in(
            &shell,
            &lab,
            "printf '[%s]\n' \"${HOME-unset}\"; cygpath -w \"$HOME\"",
        );
        let lines: Vec<&str> = r.log_text.lines().collect();
        let home = shell.env.home.clone().expect("home known");
        assert_eq!(
            norm(lines[1]),
            norm(&home),
            "bash sees HOME as {}",
            lines[0]
        );
        return;
    }
    if h::bash().is_none() {
        return;
    }
    h::in_child("a_find::t11_empty_home", &h::vars(&[("HOME", "")]), &[]);
}
