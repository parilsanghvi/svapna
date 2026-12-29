//! The guard module itself (T-I187-06 to 10): its lists, its order and its blanks.

use std::sync::atomic::{AtomicU32, Ordering};

use svapna_store::git::checkout_guard::{
    ENV, FILTER_BLANKS, MAX_FILTER_DRIVERS, OVERRIDES, apply, filter_blanks,
};
use svapna_store::{GitLocatorInputs, locate_git};
use svapna_winsys::command::JobCommand;
use svapna_winsys::job::spawn_in_job;

use crate::fx::Fx;
use crate::recorder_exe;

const GUARD_C: [&str; 13] = [
    "core.fsmonitor=false",
    "core.pager=cat",
    "core.hooksPath=NUL",
    "submodule.recurse=false",
    "diff.submodule=short",
    "core.alternateRefsCommand=",
    "protocol.allow=never",
    "protocol.ext.allow=never",
    "protocol.file.allow=never",
    "protocol.ssh.allow=never",
    "protocol.git.allow=never",
    "protocol.http.allow=never",
    "protocol.https.allow=never",
];

/// What a git started with a command got.
struct Seen {
    args: Vec<String>,
    env: serde_json::Value,
}

/// Starts the spy git with `build`'s command and reads back what it logged.
fn seen(build: impl FnOnce(&mut JobCommand)) -> Seen {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let dir = crate::lab::base().join(format!("i187-guard-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("lab folder");
    let log = dir.join("calls.jsonl");
    let config = serde_json::json!({ "log": log });
    std::fs::write(dir.join("spy.json"), config.to_string()).expect("spy config");
    let mut cmd = JobCommand::new(recorder_exe::beside(&dir));
    build(&mut cmd);
    let (mut child, job) = spawn_in_job(&cmd).expect("the spy git");
    child.wait().expect("the spy git's end");
    drop(job);
    let line = std::fs::read_to_string(&log).expect("the spy git's log");
    let mut call: serde_json::Value = serde_json::from_str(line.trim()).expect("one call");
    let _ = std::fs::remove_dir_all(&dir);
    Seen {
        args: serde_json::from_value(call["args"].take()).expect("arguments"),
        env: call["env"].take(),
    }
}

fn c_values(a: &[String]) -> Vec<String> {
    a.windows(2)
        .filter(|w| w[0] == "-c")
        .map(|w| w[1].clone())
        .collect()
}

/// T-I187-06: checkout calls carry the guard's three environment variables with these exact values (H2).
#[test]
fn t06_checkout_calls_carry_the_guard_environment() {
    assert_eq!(
        ENV,
        [
            ("GIT_NO_LAZY_FETCH", "1"),
            ("GIT_NO_REPLACE_OBJECTS", "1"),
            ("GIT_ALLOW_PROTOCOL", "none"),
        ]
    );
    for config_read in [false, true] {
        let got = seen(|cmd| apply(cmd, config_read));
        for (k, v) in ENV {
            assert_eq!(
                got.env[k].as_str(),
                Some(v),
                "{k}, config read {config_read}"
            );
        }
    }
}

/// T-I187-07: checkout calls carry `--no-pager` and exactly the guard's overrides, none of them a setting that stays the user's (H3, G).
#[test]
fn t07_checkout_calls_carry_exactly_the_guard_overrides() {
    assert_eq!(OVERRIDES, GUARD_C);
    let a = seen(|cmd| apply(cmd, false)).args;
    assert_eq!(a.first().map(String::as_str), Some("--no-pager"));
    assert_eq!(c_values(&a), GUARD_C.map(str::to_owned).to_vec());
    assert_eq!(a.len(), 1 + 2 * GUARD_C.len(), "nothing else: {a:?}");
    for kept in [
        "safe.directory",
        "core.excludesfile",
        "core.attributesfile",
        "user.",
        "core.autocrlf",
        "core.eol",
        "core.quotepath",
        "status.",
    ] {
        assert!(
            GUARD_C.iter().all(|v| !v.to_lowercase().starts_with(kept)),
            "a guard value names {kept}"
        );
    }
}

/// T-I187-08: a `git config` read carries the guard's environment and `--no-pager`, and none of its overrides (H5).
#[test]
fn t08_config_reads_carry_no_override() {
    let a = seen(|cmd| apply(cmd, true)).args;
    assert_eq!(a, vec!["--no-pager".to_owned()]);
}

/// T-I187-09: the guard's overrides come after every earlier pair, and a later value wins in real git (H3).
#[test]
fn t09_guard_values_come_last_and_win() {
    let a = seen(|cmd| {
        cmd.args([
            "--no-pager",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "gc.auto=0",
        ])
        .args(["-c", "core.excludesFile=x", "-c", "core.quotePath=true"]);
        apply(cmd, false);
    })
    .args;
    let firsts = c_values(&a);
    let last_own = firsts
        .iter()
        .rposition(|v| v == "core.quotePath=true")
        .expect("own pair");
    let first_guard = firsts
        .iter()
        .position(|v| v == GUARD_C[1])
        .expect("guard pair");
    assert!(last_own < first_guard, "{a:?}");

    let git = locate_git(&GitLocatorInputs::from_system()).expect("git");
    let fx = Fx::new(crate::lab::base(), "t09", &git);
    let r = fx.clean("r").path;
    let mut pre = vec![
        "-c".to_owned(),
        "core.pager=less".to_owned(),
        "-c".to_owned(),
        "protocol.ext.allow=always".to_owned(),
    ];
    for v in GUARD_C {
        pre.push("-c".to_owned());
        pre.push(v.to_owned());
    }
    let with = |tail: &[&str]| {
        let mut all: Vec<&str> = pre.iter().map(String::as_str).collect();
        all.extend_from_slice(tail);
        fx.hg(&r, &all)
    };
    assert_eq!(with(&["var", "GIT_PAGER"]), "cat");
    assert_eq!(with(&["config", "--get", "protocol.ext.allow"]), "never");
}

/// T-I187-10: the blanks name each driver exactly, four keys per driver, with no variable for no driver; the read order against `-c` is recorded (H6, A9).
#[test]
fn t10_blanks_name_each_driver_exactly() {
    assert_eq!(MAX_FILTER_DRIVERS, 256);
    assert_eq!(
        FILTER_BLANKS,
        [
            ("clean", ""),
            ("smudge", ""),
            ("process", ""),
            ("required", "false")
        ]
    );
    let one = filter_blanks(&["hostile"]);
    let want: Vec<(String, String)> = [
        ("GIT_CONFIG_KEY_0", "filter.hostile.clean"),
        ("GIT_CONFIG_VALUE_0", ""),
        ("GIT_CONFIG_KEY_1", "filter.hostile.smudge"),
        ("GIT_CONFIG_VALUE_1", ""),
        ("GIT_CONFIG_KEY_2", "filter.hostile.process"),
        ("GIT_CONFIG_VALUE_2", ""),
        ("GIT_CONFIG_KEY_3", "filter.hostile.required"),
        ("GIT_CONFIG_VALUE_3", "false"),
        ("GIT_CONFIG_COUNT", "4"),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    assert_eq!(one, want);
    let names = ["MixedCase", "a.b", "a=b", "x y\"\\]#;", "ünï", ""];
    let env = filter_blanks(&names);
    let count = env
        .iter()
        .find(|(k, _)| k == "GIT_CONFIG_COUNT")
        .map(|(_, v)| v.clone());
    assert_eq!(count, Some((4 * names.len()).to_string()));
    for i in 0..4 * names.len() {
        assert_eq!(
            env.iter()
                .filter(|(k, _)| *k == format!("GIT_CONFIG_KEY_{i}"))
                .count(),
            1,
            "key {i}"
        );
    }
    for n in names {
        for field in ["clean", "smudge", "process", "required"] {
            let key = format!("filter.{n}.{field}");
            assert!(env.iter().any(|(_, v)| *v == key), "{key}");
        }
    }
    assert!(env.iter().all(|(k, _)| !k.starts_with('-')));
    let none: Vec<(String, String)> = filter_blanks::<&str>(&[]);
    assert!(none.is_empty(), "{none:?}");

    let git = locate_git(&GitLocatorInputs::from_system()).expect("git");
    let fx = Fx::new(crate::lab::base(), "t10", &git);
    let r = fx.clean("r").path;
    let mut cmd = fx.cmd(
        &r,
        &[
            "-c",
            "filter.x.clean=command-line",
            "config",
            "--get",
            "filter.x.clean",
        ],
    );
    for (k, v) in filter_blanks(&["x"]) {
        cmd.env(k, v);
    }
    let out = cmd.output().expect("git");
    eprintln!(
        "T-I187-10 read order: with a blank in GIT_CONFIG_COUNT and a -c value, git reads {:?}",
        String::from_utf8_lossy(&out.stdout).trim()
    );
}
