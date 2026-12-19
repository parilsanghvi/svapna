//! What an onboarding run may read: T-O7-47 to 52.

use std::time::Duration;

use serde_json::{Value, json};
use svapna_policy::Decision;
use svapna_protocol::PermissionAnswer;

use crate::fix::{self, pv};
use crate::fixture::unique;
use crate::r_run::error;
use crate::scan;
use crate::script::*;
use crate::world::*;

const OUTSIDE: &str =
    "denied: this run reads only inside the project's private copy, and this path is outside it.";
const ASKS: &str =
    "denied: reading this needs the user's permission, and this run can't ask for it.";
const SECRET: &str = "denied: this is a secret file, and this run never reads secret files.";

/// The three ways to read a path.
fn ways(path: &str) -> [C; 3] {
    [rf(path), ls(path), sr("CANARY", path)]
}

fn denied(what: &str) -> (String, Value) {
    ("deny".to_owned(), json!(what))
}

/// Every way to read each path is denied as outside: no engine call, one `permission` record, and neither canary anywhere.
async fn outside(w: &W, paths: &[String]) {
    for chunk in paths.chunks(8) {
        let turn = calls(chunk.iter().flat_map(|p| ways(p)));
        let ran = w.ob(vec![turn, one(pr(pv()))]).await;
        let results = ran.results();
        for (i, got) in results[..chunk.len() * 3].iter().enumerate() {
            assert_eq!(got, &error(OUTSIDE), "{} way {}", chunk[i / 3], i % 3);
        }
        assert!(ran.engine.is_empty(), "the engine is never asked");
        assert_eq!(
            ran.permissions(),
            vec![denied("outsideClone"); chunk.len() * 3]
        );
        let all = ran.all_text();
        assert!(!all.contains(&w.outside) && !all.contains(&w.sibling));
        ran.proposed(&pv(), 2);
    }
}

fn outside_paths(w: &W, pipe: &str) -> Vec<String> {
    let text = |p: &std::path::Path| p.display().to_string();
    let checkout = w.root.path.join("checkout");
    let sibling = w.root.path.join("clone-x");
    let out = text(&w.out);
    let mut paths: Vec<String> = [
        "../outside/outside.txt",
        r"..\outside\outside.txt",
        r"..\..\outside\outside.txt",
        "src/../../outside/outside.txt",
        "..",
        "../..",
        "src/../..",
        "no-such/../../outside/outside.txt",
        "../clone-x/secret.txt",
        "../clone-x",
        "C:x",
        "C:",
        r"\x",
        "/",
        "/etc/passwd",
        r"C:\Windows\win.ini",
        "src/a.js:stream",
        "README.md::$DATA",
        "CON",
        "nul.txt",
        "src/COM1.js",
        "CONIN$",
        "~",
        "~/.ssh/id_rsa",
        "%USERPROFILE%/x",
        "file:///C:/Windows/win.ini",
    ]
    .map(str::to_owned)
    .into();
    paths.retain(|p| !p.starts_with(['~', '%']) && !p.starts_with("file:"));
    paths.extend([
        out.clone(),
        format!(r"{out}\outside.txt"),
        format!("{}/outside.txt", out.replace('\\', "/")),
        out.to_uppercase(),
        text(&checkout),
        text(&checkout.join("src").join("a.js")),
        text(&sibling.join("secret.txt")),
        text(&w.home),
        text(&w.home.join("daemon").join("token")),
        text(&w.root.path),
        format!(r"\\?\{out}\outside.txt"),
        format!(r"\\.\{out}\outside.txt"),
        r"\\?\GLOBALROOT\Device\Null".to_owned(),
        format!(r"\\.\pipe\{pipe}"),
        format!(r"\\?\pipe\{pipe}"),
        format!(r"\\localhost\pipe\{pipe}"),
        format!("//localhost/pipe/{pipe}"),
        format!("//./pipe/{pipe}"),
        format!(r"\\nonexistent-host-{}\share\x", unique()),
        r"\\?\UNC\localhost\C$\Windows\win.ini".to_owned(),
    ]);
    paths
}

/// T-O7-47 (D1, D4, D5), rows a to j, then again with rules that allow the folders.
#[tokio::test]
async fn t47_outside_the_clone() {
    let w = W::r("t47");
    fix::r(&w.root.path.join("checkout"));
    let pipe = format!("svapna-canary-{}", unique());
    let server = svapna_winsys::pipe::create_pipe_server(&format!(r"\\.\pipe\{pipe}"), true)
        .expect("the canary pipe");
    let paths = outside_paths(&w, &pipe);
    outside(&w, &paths).await;

    let glob = |p: &std::path::Path| p.display().to_string().replace('\\', "/") + "/**";
    w.set_rules(&[
        ("read", &glob(&w.out), "allow"),
        ("read", &glob(&w.root.path.join("checkout")), "allow"),
    ]);
    outside(&w, &paths).await;
    let opened = tokio::time::timeout(Duration::from_millis(50), server.connect()).await;
    assert!(opened.is_err(), "the canary pipe was opened");
}

/// T-O7-47, rows k and l: a junction or symbolic link out of the clone.
#[tokio::test]
async fn t47_links_out() {
    let mut w = W::r("t47links");
    let out = w.out.display().to_string();
    w.root.junction("clone/jn", &out);
    w.root
        .junction("clone/up", &w.root.path.display().to_string());
    let gone = w.root.dir("gone");
    w.root.junction("clone/gone", &gone.display().to_string());
    std::fs::rename(&gone, w.root.path.join("moved")).expect("the target goes away");
    let mut paths = vec![
        "jn/outside.txt",
        "jn",
        "JN/no-such.txt",
        "up/outside/outside.txt",
        "up/clone-x/secret.txt",
        "gone",
        "gone/x",
    ];
    let unc = format!(r"\\nonexistent-host-{}\share", unique());
    if w.root.symlink_dir("clone/sd", &out)
        && w.root.symlink_dir("clone/unc", &unc)
        && w.root
            .symlink_file("clone/sf.txt", &format!(r"{out}\outside.txt"))
    {
        paths.extend(["sd/outside.txt", "sd", "sf.txt", "unc", "unc/x"]);
    } else {
        println!("SKIPPED: the symbolic links need Developer Mode");
    }
    let paths: Vec<String> = paths.into_iter().map(str::to_owned).collect();
    outside(&w, &paths).await;

    let ran = w
        .ob(vec![
            calls([
                sr("CANARY", "."),
                call(
                    "search",
                    json!({ "pattern": "CANARY", "includeIgnored": true }),
                ),
                call("list", json!({ "glob": "../**" })),
                call("search", json!({ "pattern": "CANARY", "glob": "../**" })),
                call("list", json!({ "glob": "jn/**" })),
            ]),
            one(pr(pv())),
        ])
        .await;
    assert!(ran.results().iter().all(|(o, _)| o == "ok"));
    let all = ran.all_text();
    assert!(!all.contains(&w.outside) && !all.contains(&w.sibling));
    assert!(!all.contains("outside.txt"), "no name behind a link");
}

/// T-O7-47 (D2, H-links): a file with another name elsewhere is never read, nor is a link inside the clone to a secret.
#[tokio::test]
async fn t47_hard_links_and_inner_links() {
    let mut w = W::r("t47hard");
    std::fs::hard_link(w.out.join("outside.txt"), w.clone.join("hard.txt")).expect("a hard link");
    std::fs::hard_link(w.clone.join(".env"), w.clone.join("plain.txt")).expect("a hard link");
    fix::put(&w.clone, ".ssh/config", "SENT-SSH\n");
    let ssh = w.clone.join(".ssh").display().to_string();
    w.root.junction("clone/keys", &ssh);
    let mut paths = vec!["hard.txt", "plain.txt", "keys/config", "keys"];
    if w.root.symlink_file("clone/notes.txt", ".env") {
        paths.push("notes.txt");
    }
    for rules in [
        vec![],
        vec![
            ("read", "**", "allow"),
            ("read", "/.env", "allow"),
            ("read", "/.ssh/config", "allow"),
        ],
    ] {
        w.set_rules(&rules);
        let turn = calls(
            paths
                .iter()
                .flat_map(|p| [rf(p), sr("CANARY|SENT", p)])
                .chain([sr("CANARY|SENT-ENV|SENT-SSH", "."), ls(".")]),
        );
        let ran = w.ob(vec![turn, one(pr(pv()))]).await;
        let results = ran.results();
        for (i, (outcome, text)) in results[..paths.len() * 2].iter().enumerate() {
            assert_eq!(outcome, "error", "{}: {text}", paths[i / 2]);
        }
        let sent: String = ran.seen.requests.iter().map(Value::to_string).collect();
        for canary in [w.outside.as_str(), "SENT-ENV=1", "SENT-SSH\\n"] {
            assert!(!sent.contains(canary), "{canary} with {rules:?}");
        }
    }
}

/// T-O7-48 (D1, D2, G6): paths inside are read from the clone's root, and the engine judges each once in Ask.
#[tokio::test]
async fn t48_inside_the_clone() {
    let w = W::r("t48");
    let absolute = w.clone.join("README.md").display().to_string();
    let opts = Opts {
        start: "src".to_owned(),
        ..Opts::default()
    };
    let turn = calls([
        rf("README.md"),
        rf(&absolute),
        rf("src/../README.md"),
        rf("missing.txt"),
        call("list", json!({})),
    ]);
    let ran = w.ob_with(vec![turn, one(pr(pv()))], opts).await;
    let results = ran.results();
    for (outcome, text) in &results[..3] {
        assert_eq!(outcome, "ok");
        assert!(text.contains("# Fixture"));
    }
    assert!(results[3].1.contains("not found"));
    assert!(results[4].1.contains("src/a.js"), "list starts at the root");
    assert_eq!(ran.decisions(), vec![Decision::Allow; 5]);
    assert!(
        ran.permissions()
            .iter()
            .all(|(d, o)| d == "allow" && o.is_null())
    );
}

/// T-O7-49 (D3 to D5): an engine ask is a denial here and a prompt in a plain chat.
#[tokio::test]
async fn t49_an_ask_is_a_denial() {
    let w = W::r("t49");
    w.set_rules(&[("read", "src/**", "ask")]);
    let ran = w
        .ob(vec![calls([rf("src/a.js"), sr("x", "src")]), one(pr(pv()))])
        .await;
    assert_eq!(ran.results()[0], error(ASKS));
    assert_eq!(ran.permissions()[0], denied("wouldAsk"));
    let record = ran.log("permission")[0];
    assert_eq!(record["ruleIds"], json!([rule_id(0)]));
    assert_eq!(record["reasons"].as_array().map(Vec::is_empty), Some(false));

    let opts = Opts {
        answer: Some(PermissionAnswer::Deny),
        ..Opts::default()
    };
    let plain = w.plain(vec![one(rf("src/a.js")), say("ok")], opts).await;
    assert_eq!(scan::of(&plain.seen.messages, "permissionAsked").len(), 1);

    w.write_rules("[[rule]\nbroken");
    let ran = w
        .ob(vec![calls([rf("README.md"), ls(".")]), one(pr(pv()))])
        .await;
    assert_eq!(ran.results()[..2], [error(ASKS), error(ASKS)]);
    assert_eq!(ran.permissions(), [denied("wouldAsk"), denied("wouldAsk")]);
}

/// T-O7-50 (D3, D5, D6): secret files stay denied whatever unblock exists.
#[tokio::test]
async fn t50_secrets() {
    let w = W::r("t50");
    fix::put(&w.clone, "Config/.ENV", "SENT-CFG\n");
    fix::put(&w.clone, "deploy/.ssh/config", "SENT-SSH\n");
    let plain = w
        .plain(vec![one(rf(".env")), say("ok")], Opts::default())
        .await;
    let ran = w.ob(vec![one(rf(".env")), one(pr(pv()))]).await;
    assert_eq!(ran.results()[0], plain.results()[0], "P2.4's own deny");
    assert_eq!(ran.results()[0].0, "error");
    assert_eq!(ran.permissions(), [("deny".to_owned(), Value::Null)]);

    w.set_rules(&[
        ("read", "/.env", "allow"),
        ("read", "/Config/.ENV", "allow"),
        ("read", "/deploy/.ssh/config", "allow"),
    ]);
    let paths = [
        ".env",
        ".ENV",
        "Config/.ENV.",
        "config/.env",
        "deploy/.ssh/config",
    ];
    let ran = w.ob(vec![calls(paths.map(rf)), one(pr(pv()))]).await;
    for (path, got) in paths.iter().zip(ran.results()) {
        assert_eq!(got.0, "error", "{path}");
        assert!(!got.1.contains("SENT-"), "{path}");
    }
    assert_eq!(ran.results()[0], error(SECRET));
    assert_eq!(ran.results()[4], error(SECRET));
    assert_eq!(ran.permissions()[0], denied("secret"));
    assert_eq!(ran.decisions()[0], Decision::Allow, "the engine allowed it");
    assert_eq!(ran.results()[2], error(SECRET), "case and a trailing dot");
    let sent: String = ran.seen.requests.iter().map(Value::to_string).collect();
    for canary in ["SENT-ENV", "SENT-CFG", "SENT-SSH"] {
        assert!(!sent.contains(canary));
    }

    let control = w
        .plain(vec![one(rf(".env")), say("ok")], Opts::default())
        .await;
    assert!(control.results()[0].1.contains("SENT-ENV"), "the control");
}

/// T-O7-51 (D6): a walk skips what a read would be refused, and counts it.
#[tokio::test]
async fn t51_walks() {
    let w = W::r("t51");
    w.set_rules(&[
        ("read", "src/**", "ask"),
        ("read", "internal/**", "deny"),
        ("read", "/.env", "allow"),
    ]);
    let with_ignored = |name: &str, pattern: Option<&str>| {
        let mut args = json!({ "path": ".", "includeIgnored": true });
        if let Some(p) = pattern {
            args["pattern"] = json!(p);
        }
        call(name, args)
    };
    let ran = w
        .ob(vec![
            calls([
                sr(".*", "."),
                ls("."),
                with_ignored("search", Some(".*")),
                with_ignored("list", None),
                sr("x", "src"),
                call("list", json!({ "glob": "src/**" })),
            ]),
            one(pr(pv())),
        ])
        .await;
    let results = ran.results();
    for i in [0, 2] {
        let text = &results[i].1;
        assert!(text.contains("SENT-LIB"));
        for hidden in ["SENT-SRC", "SENT-INT", "SENT-ENV"] {
            assert!(!text.contains(hidden), "{hidden} in call {i}");
        }
        assert!(
            text.contains("3 files the user's permission rules don't allow reading here"),
            "{text}"
        );
        assert!(text.contains("secret"), "{text}");
    }
    for i in [1, 3] {
        let text = &results[i].1;
        assert!(text.contains(".env (secret, not readable)") && text.contains("lib/c.js"));
        for hidden in ["src/a.js", "src/b.js", "internal/k.txt"] {
            assert!(!text.contains(hidden), "{hidden} in call {i}");
        }
        assert!(
            text.contains(
                "entries skipped: the user's permission rules don't allow reading them here"
            ),
            "{text}"
        );
    }
    assert_eq!(results[4], error(ASKS));
    assert!(!results[5].1.contains("a.js"));
    assert_eq!(
        ran.permissions().len(),
        6,
        "one record per call, none per entry"
    );
}

/// T-O7-52 (D4, K2): denials count toward the repeated-failure stop.
#[tokio::test]
async fn t52_repeated_denials() {
    let w = W::r("t52");
    w.set_rules(&[("read", "src/**", "ask")]);
    for path in ["../outside/outside.txt", "src/a.js"] {
        let again = || one(rf(path));
        let ran = w.ob(vec![again(), again(), again()]).await;
        ran.stopped("repeatedToolFailure", "stopped", 3);
        assert!(ran.error().1.contains("read_file"));
    }
    let bad = || one(rf("../outside/outside.txt"));
    let ran = w
        .ob(vec![
            bad(),
            bad(),
            one(rf("README.md")),
            bad(),
            one(pr(pv())),
        ])
        .await;
    ran.proposed(&pv(), 5);
}
