//! The agent runner's calls, read back from the spy git (T-I187-19 to 26, 35 to 42): each checkout call's guard, its order and its flags, then every captured checkout call replayed against the planted repos.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::json;
use svapna_store::git::checkout_guard::filter_blanks;

use crate::fx::{self, ALL, MORE, Plant};
use crate::k::{BASE_C, CONTENT, Call, GUARD_C, Kit};

/// One flow run on the flow repo through the spy; the calls and the repo.
fn captured(label: &str) -> (Kit, fx::Built, Vec<Call>) {
    let k = Kit::new(label);
    let b = k.flow("flow");
    let spy = k.spy(&json!({}));
    let seen = k.every_flow(&k.env(Some(&spy)), &b.path);
    assert!(seen.iter().any(|s| s.contains("Brought")), "{seen:?}");
    k.fx.assert_none(&format!("{seen:?}"));
    let calls = Call::all(&spy);
    (k, b, calls)
}

/// T-I187-35: every checkout call carries the guard's environment and `--no-pager`; every one but a config read ends its `-c` list with exactly the guard's overrides, before `-C` (H2, H3, H8, H10).
#[test]
fn t35_checkout_calls_carry_the_guard_last() {
    let (_k, _b, calls) = captured("t35");
    let checkout: Vec<&Call> = calls.iter().filter(|c| c.checkout().is_some()).collect();
    assert!(checkout.len() > 10, "{} checkout calls", checkout.len());
    for c in &checkout {
        for (k, v) in [
            ("GIT_NO_LAZY_FETCH", "1"),
            ("GIT_NO_REPLACE_OBJECTS", "1"),
            ("GIT_ALLOW_PROTOCOL", "none"),
        ] {
            assert_eq!(c.env(k), Some(v), "{k}: {}", c.line());
        }
        assert!(c.args.iter().any(|a| a == "--no-pager"), "{}", c.line());
        let values = c.c_values();
        if c.sub == "config" {
            continue;
        }
        assert!(
            values.ends_with(&GUARD_C),
            "the guard's overrides close the -c list: {}",
            c.line()
        );
        let last_c = c.args.iter().rposition(|a| a == "-c").unwrap_or(0);
        let dash_c = c.args.iter().position(|a| a == "-C").unwrap_or(0);
        assert!(last_c < dash_c, "{}", c.line());
        let own = &values[..values.len() - GUARD_C.len()];
        for v in own {
            let key = v.split('=').next().unwrap_or("").to_lowercase();
            let guarded = GUARD_C
                .iter()
                .any(|g| g.split('=').next().unwrap_or("").to_lowercase() == key);
            assert!(
                !guarded || BASE_C.contains(v) || key == "core.hookspath",
                "a call's own -c names a guard key: {v} in {}",
                c.line()
            );
            assert!(!key.starts_with("filter."), "{}", c.line());
        }
    }
}

/// T-I187-36: a checkout config read carries the guard's environment and none of its overrides, so it sees the user's values (H5).
#[test]
fn t36_config_reads_see_the_users_values() {
    let (_k, _b, calls) = captured("t36");
    let reads: Vec<&Call> = calls
        .iter()
        .filter(|c| c.checkout().is_some() && c.sub == "config")
        .collect();
    assert!(!reads.is_empty());
    for c in reads {
        assert_eq!(c.env("GIT_ALLOW_PROTOCOL"), Some("none"), "{}", c.line());
        for v in c.c_values() {
            assert!(
                !GUARD_C.contains(&v) || BASE_C.contains(&v),
                "a config read carries a guard override: {}",
                c.line()
            );
        }
        assert!(c.env("GIT_CONFIG_COUNT").is_none(), "{}", c.line());
    }
}

/// T-I187-39: calls outside the checkout, the clone's fetch among them, carry no protocol block (H10 never on the clone's fetch).
#[test]
fn t39_clone_calls_carry_no_protocol_block() {
    let (_k, _b, calls) = captured("t39");
    let outside: Vec<&Call> = calls.iter().filter(|c| c.checkout().is_none()).collect();
    assert!(
        outside.iter().any(|c| c.sub == "fetch" || c.sub == "clone"),
        "the clone's fetch was captured"
    );
    for c in outside {
        assert!(c.env("GIT_ALLOW_PROTOCOL").is_none(), "{}", c.line());
        assert!(
            c.c_values().iter().all(|v| !v.starts_with("protocol.")),
            "{}",
            c.line()
        );
    }
}

/// T-I187-41: checkout calls keep H7's flags: diffs without external programs or text conversion, no signatures, no three-way apply, status ignoring submodules (H7).
#[test]
fn t41_checkout_calls_keep_the_call_flags() {
    let (_k, _b, calls) = captured("t41");
    for c in calls.iter().filter(|c| c.checkout().is_some()) {
        let has = |f: &str| c.args.iter().any(|a| a == f);
        assert!(!has("--show-signature") && !has("--3way"), "{}", c.line());
        assert!(c.args.iter().all(|a| !a.contains("%G")), "{}", c.line());
        assert!(!c.sub.starts_with("verify-"), "{}", c.line());
        if c.sub == "status" {
            assert!(has("--ignore-submodules=all"), "{}", c.line());
        }
        let prints_diff = matches!(c.sub.as_str(), "diff" | "show" | "format-patch")
            || (c.sub == "log" && (has("-p") || has("--patch")))
            || (c.sub == "diff-tree" && (has("-p") || has("--patch")));
        if prints_diff {
            assert!(has("--no-ext-diff") && has("--no-textconv"), "{}", c.line());
        }
    }
}

/// Whether an argument names an absolute path that is gone.
fn names_missing_path(arg: &str) -> bool {
    let p = arg
        .split_once('=')
        .map_or(arg, |(k, v)| if k.starts_with("--") { v } else { arg });
    let b = p.as_bytes();
    b.len() > 2 && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') && !Path::new(p).exists()
}

/// `p` with every short name and link resolved, without the `\\?\` prefix.
fn long(p: &Path) -> PathBuf {
    let full = std::fs::canonicalize(p).expect("an existing path");
    let text = full.display().to_string();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

/// `text` with `from` replaced by `to`, whether it names `from` as the lab was given it or by its long path.
fn swap(text: &str, from: &Path, to: &Path) -> String {
    let to = to.display().to_string();
    [from.to_path_buf(), long(from)]
        .iter()
        .fold(text.to_owned(), |t, f| {
            t.replace(&f.display().to_string(), &to)
        })
}

/// Whether any `=`-separated part of `text` names an existing path in `dir`, however it is spelled.
fn names_path_in(text: &str, dir: &Path) -> bool {
    let dir = long(dir);
    text.split('=')
        .map(Path::new)
        .any(|p| p.is_absolute() && p.exists() && long(p).starts_with(&dir))
}

/// Replays a captured checkout call against `to`; `guard` false strips the guard's pairs and variables. None when the call names a temp path that is gone.
fn replay(k: &Kit, c: &Call, from: &Path, to: &Path, guard: bool) -> Option<()> {
    let args: Vec<String> = c.args.iter().map(|a| swap(a, from, to)).collect();
    if args.iter().any(|a| names_missing_path(a)) {
        return None;
    }
    for a in &args {
        assert!(
            !names_path_in(a, from),
            "the replay still points at the captured repo: {a} in {}",
            c.line()
        );
    }
    assert!(
        args.iter().any(|a| names_path_in(a, to)),
        "the replay doesn't point at {}: {args:?}",
        to.display()
    );
    let mut kept: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if !guard
            && args[i] == "-c"
            && args
                .get(i + 1)
                .is_some_and(|v| GUARD_C.contains(&v.as_str()) && !BASE_C.contains(&v.as_str()))
        {
            i += 2;
            continue;
        }
        kept.push(args[i].clone());
        i += 1;
    }
    let mut cmd = Command::new(&k.fx.git);
    fx::clear_git_env(&mut cmd);
    for (name, value) in c.env.as_object().into_iter().flatten() {
        if name.starts_with("GIT_CONFIG_")
            && name != "GIT_CONFIG_NOSYSTEM"
            && name != "GIT_CONFIG_GLOBAL"
        {
            continue;
        }
        if !guard && matches!(name.as_str(), "GIT_ALLOW_PROTOCOL" | "GIT_NO_LAZY_FETCH") {
            continue;
        }
        cmd.env(name, swap(value.as_str().unwrap_or(""), from, to));
    }
    if c.env("GIT_CONFIG_GLOBAL").is_none() {
        cmd.env("GIT_CONFIG_GLOBAL", &k.fx.global);
    }
    cmd.env("GIT_CONFIG_NOSYSTEM", "1");
    if guard && CONTENT.contains(&c.sub.as_str()) {
        for (name, value) in filter_blanks(&k.fx.driver_names(to)) {
            cmd.env(name, value);
        }
    }
    let _ = cmd
        .args(&kept)
        .current_dir(&k.fx.base)
        .stdin(Stdio::null())
        .output();
    Some(())
}

/// T-I187-19 and 20: every checkout call the flows make, replayed with its exact arguments against each planted repo, starts no configured program; with the guard stripped, the same calls do (A4, A2).
#[test]
fn t20_captured_checkout_calls_start_nothing_on_any_fixture() {
    let (k, b, calls) = captured("t20");
    let checkout: Vec<&Call> = calls.iter().filter(|c| c.checkout().is_some()).collect();
    let mut more = ALL.to_vec();
    more.extend(MORE);
    let mut repos = vec![
        k.fx.build("all", &ALL),
        k.fx.build("allx", &more),
        k.fx.build("include", &[Plant::Include]),
    ];
    for (i, p) in [Plant::Ssh, Plant::Ext, Plant::File].iter().enumerate() {
        repos.push(k.fx.build(&format!("t{i}"), &[*p]));
    }
    let mut ran = 0;
    for r in &repos {
        for c in &checkout {
            if replay(&k, c, &b.path, &r.path, true).is_some() {
                ran += 1;
            }
            let hits = k.fx.hits();
            assert!(
                hits.is_empty(),
                "{} on {}: a configured program ran: {hits:?}",
                c.line(),
                r.path.display()
            );
        }
    }
    println!("T-I187-20 replayed {ran} calls over {} repos", repos.len());
    assert!(ran > repos.len() * 5);
    let all = &repos[0];
    for c in &checkout {
        let _ = replay(&k, c, &b.path, &all.path, false);
    }
    let hits = k.fx.hits();
    println!("T-I187-20 guard stripped on all: {hits:?}");
    assert!(!hits.is_empty(), "the replayed calls exercise the plants");
    k.fx.clear();
}
