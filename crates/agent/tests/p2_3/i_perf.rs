//! Perf PR 1 (T-PERF-17, 18, 20 of perf-speed-tests.md): `--exec-path` only without an accepted registry install, live detection, and commands with no leftovers.

use std::cell::Cell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use svapna_agent::shell::{Shell, ShellLocatorInputs, git_bash_install};
use svapna_policy::ShellKind;

use crate::h::{self, Lab};

fn fake_install(root: &Path, name: &str, env: bool, bash: bool) -> PathBuf {
    let install = root.join(name);
    let usr_bin = install.join("usr").join("bin");
    std::fs::create_dir_all(&usr_bin).expect("fake install");
    std::fs::create_dir_all(install.join("mingw64").join("bin")).expect("mingw64");
    if env {
        std::fs::write(usr_bin.join("env.exe"), "MZ").expect("fake env");
    }
    if bash {
        std::fs::write(usr_bin.join("bash.exe"), "MZ").expect("fake bash");
    }
    install
}

fn os(p: &Path) -> OsString {
    p.as_os_str().to_owned()
}

/// A row: name, machine value, user value, the install that should be found.
type Row<'a> = (
    &'a str,
    Option<OsString>,
    Option<OsString>,
    Option<&'a Path>,
);

/// T-PERF-17: `find_git` (and so `--exec-path`) runs only when neither registry value is an accepted install; the shell found is B1's.
#[test]
fn perf17_exec_path_only_without_registry_install() {
    let lab = Lab::new("perf17");
    let a = fake_install(&lab.root, "gA", true, true);
    let b = fake_install(&lab.root, "gB", true, true);
    let empty = fake_install(&lab.root, "gEmpty", false, false);
    let env_only = fake_install(&lab.root, "gEnvOnly", true, false);
    let bash_only = fake_install(&lab.root, "gBashOnly", false, true);
    let file = lab.root.join("afile");
    std::fs::write(&file, "x").expect("file");
    let rows: Vec<Row<'_>> = vec![
        ("machine", Some(os(&a)), Some(os(&b)), Some(&a)),
        ("user", None, Some(os(&b)), Some(&b)),
        (
            "machine empty, user",
            Some(os(&empty)),
            Some(os(&b)),
            Some(&b),
        ),
        ("none", None, None, None),
        ("empty install", Some(os(&empty)), None, None),
        ("bare name", Some(OsString::from("Git")), None, None),
        ("empty value", Some(OsString::new()), None, None),
        ("a file", Some(os(&file)), None, None),
        ("env.exe only", Some(os(&env_only)), None, None),
        ("bash.exe only", None, Some(os(&bash_only)), None),
    ];
    for (name, machine, user, want) in rows {
        let calls = Cell::new(0);
        let inputs = ShellLocatorInputs::detect(machine, user, || {
            calls.set(calls.get() + 1);
            None
        });
        assert_eq!(git_bash_install(&inputs).as_deref(), want, "{name}");
        assert_eq!(
            calls.get(),
            usize::from(want.is_none()),
            "{name}: find_git calls"
        );
        assert!(inputs.git_exec_path.is_none(), "{name}");
        let shell = Shell::locate(&inputs);
        match want {
            Some(w) => {
                assert_eq!(shell.kind, ShellKind::Bash, "{name}");
                assert_eq!(
                    shell.path,
                    w.join("usr").join("bin").join("env.exe"),
                    "{name}"
                );
            }
            None => assert_eq!(shell.kind, ShellKind::Powershell, "{name}"),
        }
    }
}

/// T-PERF-18: on a machine whose registry holds an accepted Git for Windows, live detection (daemon start and workspace ready both call it) runs no `--exec-path`; the shell is still found.
#[test]
fn perf18_live_detection_skips_exec_path() {
    let live = ShellLocatorInputs::from_system();
    let registry = ShellLocatorInputs::detect(
        live.machine_install_path.clone(),
        live.user_install_path.clone(),
        || None,
    );
    if git_bash_install(&registry).is_none() {
        println!("perf18 skipped: no accepted Git for Windows in the registry");
        return;
    }
    assert!(
        live.git_exec_path.is_none(),
        "--exec-path ran despite a registry install: {:?}",
        live.git_exec_path
    );
    let shell = Shell::detect();
    assert_eq!(shell.kind, ShellKind::Bash);
    assert_eq!(
        shell.git_bash.map(|g| g.install),
        git_bash_install(&registry),
        "the registry install is the one found"
    );
}

/// T-PERF-20: commands that leave nothing running end normally, quickly and without a leftovers note; one that leaves a sleeper still has it stopped.
#[test]
fn perf20_no_leftovers_ends_normally() {
    let lab = Lab::new("perf20");
    let ps = h::powershell();
    let mut rows: Vec<(&Shell, &str, bool, Option<i32>)> =
        vec![(&ps, "Write-Output hi", true, Some(0))];
    let bash = h::bash();
    if let Some(b) = bash {
        rows.push((b, "echo hi", true, Some(0)));
        rows.push((b, "exit 3", false, Some(3)));
    }
    for (shell, cmd, ok, code) in rows {
        let mut times = Vec::new();
        for _ in 0..10 {
            let t = Instant::now();
            let r = h::run_in(shell, &lab, cmd);
            times.push(t.elapsed());
            assert_eq!(r.ok, ok, "{cmd}: {}", r.model_text);
            assert_eq!(r.exit_code, code, "{cmd}");
            assert!(!r.leftovers_stopped && !r.timed_out && !r.stopped, "{cmd}");
            assert!(
                !r.model_text.to_lowercase().contains("leftover"),
                "{cmd}: {}",
                r.model_text
            );
        }
        times.sort();
        let median = times[times.len() / 2];
        println!("perf20: {cmd}: median {median:?}");
        assert!(median < Duration::from_secs(2), "{cmd}: median {median:?}");
    }
    if let Some(b) = bash {
        let r = h::run_in(b, &lab, "sleep 1000 &");
        assert!(r.ok && r.leftovers_stopped, "{}", r.model_text);
    }
}
