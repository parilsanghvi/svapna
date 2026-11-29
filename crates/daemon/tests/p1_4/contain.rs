//! Containment that needs a named pipe as a canary (P1.4 A3, R3, G6,
//! H16): T-P1.4-36, 44 and 49, plus a refusal through the loop (A3 end to
//! end). A canary pipe accepts remote clients, so any open of it, by any
//! route, completes its connect.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::tools::{self, Sandbox, ToolContext, ToolRun};
use tokio::net::windows::named_pipe::ServerOptions;

use crate::support::{D, F0, Root, call, of_type, say, turn, unique};

/// A canary pipe: `opened()` turns true once anything connects.
struct Canary {
    name: String,
    hit: Arc<AtomicBool>,
}

impl Canary {
    fn new() -> Self {
        let name = format!("svapna-canary-{}", unique());
        let server = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(false)
            .create(format!(r"\\.\pipe\{name}"))
            .expect("canary pipe");
        let hit = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&hit);
        tokio::spawn(async move {
            if server.connect().await.is_ok() {
                flag.store(true, Ordering::SeqCst);
            }
        });
        Self { name, hit }
    }

    async fn opened(&self) -> bool {
        tokio::time::sleep(Duration::from_millis(200)).await;
        self.hit.load(Ordering::SeqCst)
    }
}

fn ctx(f: &F0, home: &Root) -> ToolContext {
    ToolContext {
        sandbox: Sandbox::new(&f.repo, &home.path),
        global_excludes: None,
    }
}

async fn run(ctx: &ToolContext, name: &str, args: Value) -> ToolRun {
    let ctx = ctx.clone();
    let name = name.to_owned();
    tokio::task::spawn_blocking(move || tools::run(&ctx, &name, args.as_object().expect("args")))
        .await
        .expect("tool")
}

/// T-P1.4-36: UNC paths in every separator mix are refused and never
/// opened; an unknown host is refused at once.
#[tokio::test]
async fn t36_unc_never_opened() {
    let f = F0::new("t36");
    let home = Root::new("t36-home");
    let cx = ctx(&f, &home);
    let canary = Canary::new();
    let n = &canary.name;
    let host = format!("nonexistent-host-{}", unique());
    let rows = [
        format!(r"\\localhost\pipe\{n}"),
        format!("//localhost/pipe/{n}"),
        format!(r"\/localhost/pipe/{n}"),
        format!(r"/\localhost\pipe\{n}"),
        format!(r"\\127.0.0.1\pipe\{n}"),
        format!(r"\\?\UNC\localhost\pipe\{n}"),
        format!(r"\\.\pipe\{n}"),
        format!("//./pipe/{n}"),
        format!(r"\\{host}\share\x"),
        format!("//{host}/share/x"),
        r"\\localhost\c$\Windows\win.ini".to_owned(),
    ];
    for p in &rows {
        for (tool, args) in [
            ("read_file", json!({ "path": p })),
            ("list", json!({ "path": p })),
            ("search", json!({ "pattern": "x", "path": p })),
        ] {
            let started = Instant::now();
            let r = run(&cx, tool, args).await;
            assert!(
                !r.ok && r.model_text.starts_with("refused"),
                "{tool} {p}: {}",
                r.model_text
            );
            assert!(
                started.elapsed() < Duration::from_millis(500),
                "{tool} {p}: {:?}",
                started.elapsed()
            );
        }
    }
    assert!(!canary.opened().await, "a UNC or device path was opened");
    // The canary works: an open by its device name is seen.
    let _ = std::fs::File::open(format!(r"\\.\pipe\{n}"));
    assert!(canary.opened().await, "the canary does not detect opens");
}

/// T-P1.4-44 (G6, H16): junctions whose targets are remote are refused by
/// their target, read without following them, in every separator form; a
/// junction to one of them is refused too. (A junction cannot be made to a
/// pipe that does not exist yet, so these target an existing share; the
/// refusal text shows the target check fired before any final-path open.)
#[tokio::test]
async fn t44_remote_link_targets() {
    let mut f = F0::new("t44");
    let home = Root::new("t44-home");
    let targets = [
        r"\\localhost\c$\Windows",
        r"\\127.0.0.1\c$\Windows",
        r"\\?\UNC\localhost\c$\Windows",
        "//localhost/c$/Windows",
    ];
    let mut made: Vec<String> = Vec::new();
    for (i, t) in targets.iter().enumerate() {
        let script = format!(
            "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null",
            f.at(&format!("j{i}")).display(),
            t
        );
        if crate::fixture::powershell(&script).status.success() {
            made.push(format!("j{i}"));
        }
    }
    if made.is_empty() {
        eprintln!("T-P1.4-44 skipped: no junction to a network target could be made (G10)");
        return;
    }
    let first = f.at(&made[0]).display().to_string();
    f.root.junction("repo/hop", &first);
    let cx = ctx(&f, &home);
    for j in &made {
        for path in [j.clone(), format!(r"{j}\win.ini")] {
            for (tool, args) in [
                ("read_file", json!({ "path": path })),
                ("list", json!({ "path": path })),
                ("search", json!({ "pattern": "x", "path": path })),
            ] {
                let started = Instant::now();
                let r = run(&cx, tool, args).await;
                // Refused by the target read first: as remote, or (for the
                // `\??\` + UNC form PowerShell writes) as a device path.
                assert!(
                    [
                        "refused: network (UNC) paths are not allowed",
                        "refused: device and verbatim paths are not allowed"
                    ]
                    .contains(&r.model_text.as_str()),
                    "{tool} {path}: {}",
                    r.model_text
                );
                assert!(
                    started.elapsed() < Duration::from_millis(500),
                    "{tool} {path}"
                );
            }
        }
    }
    for path in ["hop", r"hop\win.ini"] {
        let r = run(&cx, "read_file", json!({ "path": path })).await;
        // H39: the second hop is read and refused unopened.
        assert!(
            r.model_text.starts_with("refused") && !r.model_text.contains("[fonts]"),
            "{path}: {}",
            r.model_text
        );
    }
    let listing = run(&cx, "list", json!({ "includeIgnored": true })).await;
    for j in made.iter().map(String::as_str).chain(["hop"]) {
        assert!(
            listing
                .model_text
                .contains(&format!("{j} (link, not followed)")),
            "{}",
            listing.model_text
        );
    }
    let s = run(
        &cx,
        "search",
        json!({ "pattern": "fonts", "includeIgnored": true }),
    )
    .await;
    assert!(s.model_text.starts_with("(no matches)"), "{}", s.model_text);
    for j in made {
        let _ = std::fs::remove_dir(f.at(&j));
    }
}

/// T-P1.4-44 (G10, symbolic links): a link to a local link whose target is
/// remote must not open the remote target (G6: every reparse point is read
/// first). Skips without Developer Mode.
#[tokio::test]
async fn t44_symlink_chain_to_remote() {
    let f = F0::new("t44s");
    let home = Root::new("t44s-home");
    let canary = Canary::new();
    let remote = format!(r"\\localhost\pipe\{}", canary.name);
    if !f.root.symlink_file("repo/remote", &remote) {
        eprintln!("T-P1.4-44 symlink rows skipped: symbolic links need Developer Mode (G10)");
        return;
    }
    let local = f.at("remote").display().to_string();
    assert!(f.root.symlink_file("repo/hop", &local));
    let cx = ctx(&f, &home);
    for p in ["remote", "hop"] {
        let r = run(&cx, "read_file", json!({ "path": p })).await;
        assert!(!r.ok, "{p}: {}", r.model_text);
    }
    assert!(
        !canary.opened().await,
        "a remote target behind a local link was opened (G6)"
    );
}

/// T-P1.4-49: every file `search` opens passes the check; a junction to
/// outside is never searched.
#[tokio::test]
async fn t49_search_opens_only_inside() {
    let mut f = F0::new("t49");
    let root: PathBuf = f.root.path.clone();
    f.root.junction("repo/out", &root.display().to_string());
    let home = Root::new("t49-home");
    let cx = ctx(&f, &home);
    let s = run(
        &cx,
        "search",
        json!({ "pattern": "CANARY", "includeIgnored": true }),
    )
    .await;
    assert!(
        s.ok && !s.model_text.contains(&f.outside_canary)
            && !s.model_text.contains(&f.sibling_canary),
        "{}",
        s.model_text
    );
    for p in ["out", r"..\repo-x"] {
        let r = run(&cx, "search", json!({ "pattern": "x", "path": p })).await;
        assert!(r.model_text.starts_with("refused"), "{p}: {}", r.model_text);
    }
}

/// A3 end to end: a refused read through the loop is an error result and
/// no outside text reaches Gemini.
#[tokio::test]
async fn a3_refusal_through_the_loop() {
    let f = F0::new("a3");
    let d = D::start("a3");
    d.tt.push_all([
        turn(
            &[call("read_file", &json!({ "path": r"..\outside.txt" }))],
            "STOP",
        ),
        say("ok"),
    ]);
    let mut c = d.ready().await;
    let chat = d.create(&mut c, &f.repo).await;
    let ev = d.run(&mut c, &chat, "go").await;
    let r = of_type(&ev, "toolResult");
    assert_eq!(r[0]["outcome"], "error");
    assert!(
        r[0]["display"]
            .as_str()
            .unwrap_or_default()
            .contains("refused")
    );
    for req in d.tt.requests() {
        assert!(!String::from_utf8_lossy(&req.raw).contains(&f.outside_canary));
    }
    d.check_all(&chat, &ev);
}
