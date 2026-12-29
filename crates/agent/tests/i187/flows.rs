//! The workspace flows on every fixture repo (T-I187-27 to 32, 43 to 47): none starts a configured program, whatever it stops with.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use svapna_agent::workspace::{self, BringOutcome};
use svapna_protocol::WorkspaceState;

use crate::fx::{self, ALL, MORE, Plant};
use crate::k::{CONTENT, Call, HIDDEN, Kit};

fn hidden_names() -> BTreeSet<String> {
    HIDDEN.iter().map(|(n, _)| (*n).to_owned()).collect()
}

fn content_reads(calls: &[Call]) -> Vec<&Call> {
    calls
        .iter()
        .filter(|c| c.checkout().is_some() && CONTENT.contains(&c.sub.as_str()))
        .collect()
}

/// T-I187-03: the flow repo's plants are live: plain git in it starts each hidden driver and the diff programs (A2 for the agent's fixture).
#[test]
fn t03_flow_repo_programs_run_with_the_guard_off() {
    let k = Kit::new("t03");
    let b = k.flow("flow");
    for (name, ext) in HIDDEN {
        let file = format!("x/{name}.{ext}");
        let _ =
            k.fx.out(&b.path, &["hash-object", &format!("--path={file}"), &file]);
    }
    let _ = k.fx.out(&b.path, &["diff", "--", "src/lib.rs"]);
    let hits = k.fx.hits();
    for want in [
        "clean",
        "process",
        "clean-req",
        "clean-mixed",
        "clean-dot",
        "clean-eq",
        "extdiff",
    ] {
        assert!(hits.iter().any(|h| h == want), "{want} never ran: {hits:?}");
    }
    k.fx.clear();
    let mut cmd =
        k.fx.cmd(&b.path, &["checkout-index", "-f", "--", "x/sm.sm"]);
    let _ = cmd.output();
    assert!(
        k.fx.hits().iter().any(|h| h == "smudge"),
        "{:?}",
        k.fx.hits()
    );
}

/// T-I187-27 to 30: `check_folder`, prepare, a task, bring-back, the delete scan and crash repair start no configured program on any fixture repo (A5).
#[test]
fn t28_flows_start_no_configured_program() {
    let k = Kit::new("t28");
    let flow = k.flow("flow");
    let seen = k.every_flow(&k.lab.env, &flow.path);
    println!("T-I187-28 flow: {seen:?}");
    k.fx.assert_none(&format!("the flows on the flow repo: {seen:?}"));
    assert!(
        seen[0].contains("Ready"),
        "the flow repo is prepared: {seen:?}"
    );
    assert!(
        seen.iter()
            .any(|s| s.contains("Brought") && s.contains("x/keep.hc")),
        "the content reads met a filtered file: {seen:?}"
    );
    let mut more = ALL.to_vec();
    more.extend(MORE);
    let mut repos = vec![
        ("all", k.fx.build("all", &ALL)),
        ("allx", k.fx.build("allx", &more)),
        ("include", k.fx.build("include", &[Plant::Include])),
    ];
    for (i, p) in ALL.iter().enumerate() {
        repos.push(("one", k.fx.build(&format!("one{i}"), &[*p])));
    }
    for (name, b) in &repos {
        k.identity(&b.path);
        k.fx.clear();
        let seen = k.every_flow(&k.lab.env, &b.path);
        println!("T-I187-28 {name} {}: {seen:?}", b.path.display());
        k.fx.assert_none(&format!("the flows on {}: {seen:?}", b.path.display()));
    }
}

/// T-I187-43: every checkout content read blanks exactly the drivers the operation's own config read found (H6 names, exact names).
#[test]
fn t43_content_reads_blank_every_driver_exactly() {
    let k = Kit::new("t43");
    let b = k.flow("flow");
    let spy = k.spy(&json!({}));
    let env = k.env(Some(&spy));
    let seen = k.every_flow(&env, &b.path);
    k.fx.assert_none(&format!("{seen:?}"));
    let calls = Call::all(&spy);
    let reads = content_reads(&calls);
    for sub in ["status", "apply", "hash-object"] {
        assert!(
            reads.iter().any(|c| c.sub == sub),
            "no checkout {sub} ran: {seen:?}"
        );
    }
    for c in &reads {
        assert_eq!(c.blanked(), hidden_names(), "{}", c.line());
        let count: usize = c
            .env("GIT_CONFIG_COUNT")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        assert_eq!(count, 4 * HIDDEN.len(), "{}", c.line());
        assert!(
            c.c_values()
                .iter()
                .all(|v| !v.to_lowercase().starts_with("filter.")),
            "no -c names a filter key: {}",
            c.line()
        );
    }
}

/// T-I187-45: names are read fresh in each operation, so a driver added after prepare is blanked at bring-back (H6 fresh names).
#[test]
fn t45_driver_names_are_read_fresh_each_operation() {
    let k = Kit::new("t45");
    let b = k.flow("flow");
    let spy = k.spy(&json!({}));
    let env = k.env(Some(&spy));
    let (chat, rec) = k.prepare(&env, &b.path);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    k.task(&env, &chat, &rec);
    let before = Call::all(&spy).len();
    fx::append(&b.path.join("x/.gitattributes"), "*.lt filter=late\n");
    fx::write(&b.path.join("x/late.lt"), "late\n");
    k.fx.hg(
        &b.path,
        &["config", "filter.late.clean", &k.fx.pass("late")],
    );
    k.fx.clear();
    let out = k.bring(&env, &chat);
    k.fx.assert_none(&format!("bring-back after a new driver: {out:?}"));
    let calls = Call::all(&spy);
    let early = content_reads(&calls[..before]);
    let late = content_reads(&calls[before..]);
    assert!(!late.is_empty(), "bring-back ran a content read: {out:?}");
    assert!(early.iter().all(|c| !c.blanked().contains("late")));
    for c in late {
        assert!(c.blanked().contains("late"), "{}", c.line());
    }
}

/// T-I187-47: if the config read that supplies the names fails, no content read runs and the operation stops with that read's error (H6 failed read).
#[test]
fn t47_a_failed_name_read_stops_the_operation() {
    let k = Kit::new("t47");
    let b = k.flow("flow");
    let spy = k.spy(&json!({
        "hooks": [{ "sub": "config", "arg": r"^(filter|diff)\.", "real": false, "exit": 128 }]
    }));
    let env = k.env(Some(&spy));
    let (_, rec) = k.prepare(&env, &b.path);
    assert_ne!(rec.state, WorkspaceState::Ready, "{rec:?}");
    assert_eq!(
        rec.reason,
        Some(svapna_protocol::ReadOnlyReason::GitRefused),
        "{rec:?}"
    );
    let calls = Call::all(&spy);
    assert!(
        content_reads(&calls).is_empty(),
        "a content read ran after the failed read"
    );
    k.fx.assert_none("prepare after a failed config read");
}

/// T-I187-47: with the workspace ready and only bring-back's own config read failing, no content read runs, the bring-back is held as a checkout git refuses, and the checkout is unchanged (H6 failed read).
#[test]
fn t47_a_name_read_failing_at_bring_back_holds_it() {
    let k = Kit::new("t47b");
    let b = k.flow("flow");
    let spy = k.spy(&json!({}));
    let env = k.env(Some(&spy));
    let (chat, rec) = k.prepare(&env, &b.path);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    k.task(&env, &chat, &rec);
    let names = r"^(filter|diff)\.";
    let before = Call::all(&spy);
    let seen = before
        .iter()
        .filter(|c| c.sub == "config" && c.args.iter().any(|a| a.contains(names)))
        .count();
    assert!(seen > 0, "prepare read the names");
    let hooks: Vec<Value> = (seen + 1..=seen + 10)
        .map(|n| json!({ "sub": "config", "arg": names, "nth": n, "real": false, "exit": 128 }))
        .collect();
    spy.set(&json!({ "hooks": hooks }));
    let kept = std::fs::read(b.path.join("x/keep.hc")).expect("keep");
    let out = k.bring(&env, &chat);
    let BringOutcome::Held(held) = &out else {
        panic!("the bring-back stops: {out:?}");
    };
    assert_eq!(
        held.reason,
        svapna_protocol::BringBackHeldReason::CheckoutNotReady,
        "{held:?}"
    );
    let calls = Call::all(&spy);
    let after = &calls[before.len()..];
    assert!(
        after
            .iter()
            .any(|c| c.sub == "config" && c.args.iter().any(|a| a.contains(names))),
        "bring-back read the names itself"
    );
    assert!(
        content_reads(after).is_empty(),
        "a content read ran after the failed read"
    );
    assert!(!b.path.join("added/new.txt").exists());
    assert_eq!(
        std::fs::read(b.path.join("x/keep.hc")).expect("keep"),
        kept,
        "the checkout is unchanged"
    );
    k.fx.assert_none(&format!("{out:?}"));
}

/// Brings task T1 back, then cuts the `broughtBack` record, so the next start finds the bring-back cut off.
fn crash_image(k: &Kit, b: &fx::Built) -> svapna_store::ChatId {
    let (chat, rec) = k.prepare(&k.lab.env, &b.path);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    k.task(&k.lab.env, &chat, &rec);
    let out = k.bring(&k.lab.env, &chat);
    assert!(matches!(out, BringOutcome::Brought { .. }), "{out:?}");
    let path = svapna_store::layout::tasks_path(&k.lab.home, &chat);
    let text = std::fs::read_to_string(&path).expect("tasks");
    let mut lines: Vec<&str> = text.lines().collect();
    let last: Value = serde_json::from_str(lines.pop().expect("a line")).expect("json");
    assert_eq!(last["type"], json!("broughtBack"));
    let mut cut = lines.join("\n");
    cut.push('\n');
    std::fs::write(&path, cut).expect("cut");
    k.fx.clear();
    chat
}

/// T-I187-62: crash repair reads the driver names first: a failed read stops it before any content read, and a good one blanks every driver (H6 crash repair).
#[test]
fn t62_crash_repair_reads_the_names_first() {
    let k = Kit::new("t62");
    let b = k.flow("flow");
    let chat = crash_image(&k, &b);
    let failing = k.spy(&json!({
        "hooks": [{ "sub": "config", "arg": r"^(filter|diff)\.", "real": false, "exit": 128 }]
    }));
    let out =
        workspace::repair_bring_back(&k.env(Some(&failing)), &k.lab.store, &chat).expect("repair");
    assert_eq!(out, BringOutcome::Nothing, "repair stops");
    let calls = Call::all(&failing);
    assert!(
        content_reads(&calls).is_empty(),
        "no content read after the failed read"
    );
    let spy = k.spy(&json!({}));
    let out =
        workspace::repair_bring_back(&k.env(Some(&spy)), &k.lab.store, &chat).expect("repair");
    println!("T-I187-62 repair: {out:?}");
    k.fx.assert_none(&format!("repair: {out:?}"));
    let calls = Call::all(&spy);
    let reads = content_reads(&calls);
    assert!(!reads.is_empty(), "repair hashed the checkout's files");
    for c in reads {
        assert_eq!(c.blanked(), hidden_names(), "{}", c.line());
    }
}

/// T-I187-46: 256 drivers are all blanked with the calls running; 257 refuse the content read before any process starts, and the hold keeps its existing reason (H6 cap).
#[test]
fn t46_at_most_256_drivers() {
    let k = Kit::new("t46");
    let b = k.drivers("d256", 256);
    let spy = k.spy(&json!({}));
    let env = k.env(Some(&spy));
    let (chat, rec) = k.prepare(&env, &b.path);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    k.task(&env, &chat, &rec);
    let calls = Call::all(&spy);
    let reads = content_reads(&calls);
    assert!(!reads.is_empty());
    for c in &reads {
        assert_eq!(c.blanked().len(), 256, "{}", c.line());
        assert_eq!(c.env("GIT_CONFIG_COUNT"), Some("1024"));
    }
    let before = calls.len();
    k.fx.hg(
        &b.path,
        &["config", "filter.d256.clean", &k.fx.pass("d256")],
    );
    let out = k.bring(&env, &chat);
    println!("T-I187-46 bring with 257 drivers: {out:?}");
    k.fx.assert_none(&format!("{out:?}"));
    let calls = Call::all(&spy);
    assert!(
        content_reads(&calls[before..]).is_empty(),
        "no content read process started with 257 drivers"
    );
    assert!(
        !matches!(out, BringOutcome::Brought { .. }),
        "the bring-back stops: {out:?}"
    );
    assert!(!b.path.join("added/new.txt").exists());

    let c = k.drivers("d257", 257);
    let spy = k.spy(&json!({}));
    let (_, rec) = k.prepare(&k.env(Some(&spy)), &c.path);
    println!(
        "T-I187-46 prepare with 257 drivers: {:?} {:?}",
        rec.state, rec.reason
    );
    k.fx.assert_none("prepare with 257 drivers");
    assert!(content_reads(&Call::all(&spy)).is_empty());
    assert_ne!(rec.state, WorkspaceState::Ready);
}

/// T-I187-46: the 256-driver refusal writes a diagnostics line naming it (H6).
#[test]
fn t46_the_cap_refusal_is_named_in_diagnostics() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../store/src/git/run.rs"),
    )
    .expect("runner source");
    let at = src.find("GitFail::TooManyDrivers);").expect("the refusal");
    let before = &src[..at];
    let warn = before.rfind("tracing::warn!").expect("a diagnostics line");
    assert!(
        before[warn..].contains("256"),
        "the diagnostics line names the 256-driver refusal"
    );
}
