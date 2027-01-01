//! Scripts through the daemon: T-A3-56, 57, 58, 59, 61, 63 to 68 (the [L] and [D] parts that run on real Git Bash and git).

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::h::*;

pub const AO: [&str; 2] = ["allowOnce", "deny"];
pub const CHANGED: &str = "the target changed while waiting for your answer";

fn finish_task() -> Reply {
    one("finish_task", &json!({ "summary": "done" }))
}

/// Adds files to R and commits them, so BASE holds them.
pub fn commit(w: &World, files: &[(&str, &[u8])]) {
    if files.is_empty() {
        return;
    }
    for (rel, bytes) in files {
        let p = w.repo.join(rel);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
        std::fs::write(p, bytes).expect("write");
    }
    crate::fixture::git(&w.repo, &["add", "-A"]);
    crate::fixture::git(&w.repo, &["commit", "-q", "-m", "more"]);
}

pub async fn auto_with(label: &str, files: &[(&str, &[u8])]) -> (World, A, Client, Chat) {
    let w = World::new(label);
    commit(&w, files);
    let a = A::start(&w, label, &Opts::default());
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    (w, a, c, ca)
}

/// The shell text of a script that writes `started`, then waits for `go` (at most 30 s).
pub fn waiting(tag: &str) -> String {
    format!(
        "touch {tag}.started\nfor i in $(seq 300); do [ -f {tag}.go ] && break; sleep 0.1; done\necho {tag}-ran\n"
    )
}

/// Git's blob id of these bytes, as `git hash-object --stdin` gives it.
pub fn blob_of(bytes: &[u8]) -> String {
    use std::io::Write as _;
    let mut child = std::process::Command::new("git")
        .args(["hash-object", "--stdin"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("git");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(bytes)
        .expect("write");
    let out = child.wait_with_output().expect("git");
    String::from_utf8(out.stdout)
        .expect("utf8")
        .trim()
        .to_owned()
}

pub async fn wait_file(p: &Path) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !p.exists() {
        assert!(Instant::now() < deadline, "{} never appeared", p.display());
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Whether the call reached FJ (known) or prompted `unpinnedRun` (not known); answers deny.
pub async fn known(a: &A, c: &mut Client, chat: &str, cmd: &str) -> bool {
    let before = a.fj.calls();
    a.fj.out(ask("machineState"));
    script(a, vec![rs(cmd)]);
    let p = to_prompt(a, c, chat).await;
    answered(c, chat, &p, "deny").await;
    let _ = finish(a, c, chat).await;
    let reached = a.fj.calls() > before;
    if !reached {
        assert_eq!(p["stop"]["kind"], "structural", "{cmd}: {p}");
        assert!(
            p["reasons"]
                .as_array()
                .expect("reasons")
                .contains(&json!("unpinnedRun")),
            "{cmd}: {p}"
        );
        assert_eq!(p["offers"], json!(AO));
        a.fj.clear_steps();
    }
    a.tt.push_all(vec![finish_task()]);
    let _ = run(a, c, chat, never).await;
    reached
}

pub async fn view(a: &A, c: &mut Client, chat: &str, cmd: &str) -> Vec<Value> {
    script(a, vec![rs(cmd)]);
    let p = to_prompt(a, c, chat).await;
    answered(c, chat, &p, "deny").await;
    let _ = finish(a, c, chat).await;
    a.tt.push_all(vec![finish_task()]);
    let _ = run(a, c, chat, never).await;
    scripts(&p)
}

pub async fn text(c: &mut Client, chat: &str, ask: &Value, path: &str) -> Value {
    c.call(
        "permission.scriptText",
        json!({ "chatId": chat, "askId": ask, "path": path }),
    )
    .await
}

pub fn scripts(p: &Value) -> Vec<Value> {
    p["scripts"].as_array().cloned().unwrap_or_default()
}

/// T-A3-56 [L]: the predicate through the flow: a known script reaches FJ; one that isn't prompts `unpinnedRun` and FJ never runs.
#[tokio::test]
async fn t56_known_and_not_known() {
    let (w, a, mut c, ca) = auto_with("t56", &[("hl.sh", b"echo hl\n")]).await;
    assert!(
        known(&a, &mut c, &ca.id, "./build.sh").await,
        "build.sh as in BASE"
    );
    std::fs::write(ca.clone.join("build.sh"), "echo build-ran!\n").expect("w");
    assert!(
        !known(&a, &mut c, &ca.id, "./build.sh").await,
        "one byte changed"
    );
    std::fs::write(ca.clone.join("build.sh"), "echo build-ran\n").expect("w");
    assert!(known(&a, &mut c, &ca.id, "./build.sh").await, "put back");
    std::fs::write(ca.clone.join("scripts/new.sh"), "echo new\n").expect("w");
    assert!(
        !known(&a, &mut c, &ca.id, "./scripts/new.sh").await,
        "written by the agent"
    );
    script(&a, vec![rs("./scripts/new.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert!(
        known(&a, &mut c, &ca.id, "./scripts/new.sh").await,
        "pinned by the allowed run"
    );
    let o = posix(&w.other);
    assert!(
        !known(&a, &mut c, &ca.id, &format!("bash {o}/x.sh")).await,
        "outside"
    );
    std::fs::hard_link(ca.clone.join("hl.sh"), w.other.join("hl-link.sh")).expect("link");
    assert!(
        !known(&a, &mut c, &ca.id, "./hl.sh").await,
        "a second hard link"
    );
    let big = ca.clone.join("big64.sh");
    std::fs::File::create(&big)
        .expect("big")
        .set_len(64 * 1024 * 1024 + 1)
        .expect("len");
    assert!(
        !known(&a, &mut c, &ca.id, "bash big64.sh").await,
        "64 MiB + 1 byte"
    );
    a.fj.done();
}

/// T-A3-57 [L]: a CRLF working copy of an LF blob under `text=auto` is known; agent attributes change nothing; `.git/info/attributes` is gone after the check.
#[tokio::test]
async fn t57_hash_ignores_agent_attributes() {
    let (_w, a, mut c, ca) = auto_with("t57", &[("w.sh", b"echo w-ran\n")]).await;
    std::fs::write(ca.clone.join("w.sh"), "echo w-ran\r\n").expect("crlf");
    assert!(
        known(&a, &mut c, &ca.id, "./w.sh").await,
        "filtered hash equals BASE"
    );
    std::fs::write(ca.clone.join(".gitattributes"), "* -text\n").expect("attrs");
    let git_dir = ca.clone.join(".git");
    if git_dir.is_dir() {
        std::fs::create_dir_all(git_dir.join("info")).expect("info");
        std::fs::write(git_dir.join("info").join("attributes"), "* -text\n").expect("info attrs");
    }
    assert!(
        known(&a, &mut c, &ca.id, "./w.sh").await,
        "the agent's attributes are ignored"
    );
    a.fj.done();
}

/// T-A3-58 [L]: a new CRLF script under `text=auto`, allowed once, is pinned as its filtered (LF) blob and is known again.
#[tokio::test]
async fn t58_pin_is_the_filtered_blob() {
    let (_w, a, mut c, ca) = auto_with("t58", &[]).await;
    std::fs::write(ca.clone.join("n.sh"), "echo n-ran\r\n").expect("crlf");
    script(&a, vec![rs("./n.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    let ans = stored(&a, &ca.id, "permissionAnswered")
        .pop()
        .expect("answered");
    let lf = blob_of(b"echo n-ran\n");
    assert_eq!(
        ans["pins"],
        json!([{ "path": "n.sh", "blob": lf }]),
        "{ans}"
    );
    assert_eq!(
        scripts(&p)[0]["hash"],
        json!(lf),
        "S6: hash is the filtered blob"
    );
    a.tt.push_all(vec![finish_task()]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    assert!(known(&a, &mut c, &ca.id, "./n.sh").await);
    a.fj.done();
}

/// T-A3-59 [L]: a script another process holds open for writing is not known; its view is normal; allow once while it is still held fails, and once let go it runs held and is pinned.
#[tokio::test]
async fn t59_open_for_writing_asks() {
    use std::os::windows::fs::OpenOptionsExt;
    let (_w, a, mut c, ca) = auto_with("t59", &[]).await;
    let path = ca.clone.join("build.sh");
    let held = std::fs::OpenOptions::new()
        .append(true)
        .share_mode(7)
        .open(&path)
        .expect("hold");
    script(&a, vec![rs("./build.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(p["stop"]["kind"], "structural", "{p}");
    assert_eq!(p["reasons"], json!(["unpinnedRun"]));
    assert_eq!(p["offers"], json!(AO));
    let v = &scripts(&p)[0];
    assert!(v.get("unheld").is_none(), "{v}");
    assert_eq!(v["diffAgainst"], "baseline", "a normal view: {v}");
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert_eq!(
        results(&a, &ca.id).pop().expect("r"),
        ("error".to_owned(), CHANGED.to_owned())
    );
    script(&a, vec![rs("./build.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    drop(held);
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    let (outcome, text) = results(&a, &ca.id).pop().expect("r");
    assert_eq!(outcome, "ok", "{text}");
    let ans = stored(&a, &ca.id, "permissionAnswered")
        .pop()
        .expect("answered");
    assert_eq!(ans["pins"][0]["path"], "build.sh", "{ans}");
}

/// T-A3-61 [L]: handles close when the call won't run, and a held script can't be written while it runs.
#[tokio::test]
async fn t61_handles_close() {
    let (_w, a, mut c, ca) = auto_with("t61", &[]).await;
    let new = ca.clone.join("scripts/new.sh");
    std::fs::write(&new, waiting("n61")).expect("w");
    script(&a, vec![rs("./scripts/new.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert!(writable(&new), "closed once the prompt is stored");
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    wait_file(&ca.clone.join("n61.started")).await;
    assert!(!writable(&new), "held while it runs");
    std::fs::write(ca.clone.join("n61.go"), "").expect("go");
    let _ = finish(&a, &mut c, &ca.id).await;
    assert!(writable(&new));
    let build = ca.clone.join("build.sh");
    for v in [
        block("otherProcesses"),
        ask("machineState"),
        unav(svapna_judge::FailureCause::Timeout),
    ] {
        a.fj.out(v);
        script(&a, vec![rs("./build.sh")]);
        let _ = run(&a, &mut c, &ca.id, always("deny")).await;
        assert!(writable(&build), "writable at once");
        a.tt.push_all(vec![finish_task()]);
        let _ = run(&a, &mut c, &ca.id, never).await;
    }
    a.fj.push(Step::Hang);
    script(&a, vec![rs("./build.sh")]);
    let r = a.send(&mut c, &ca.id, "go").await;
    assert!(r.get("result").is_some());
    a.fj.wait_hang(1).await;
    let r = c.call("chat.cancel", json!({ "chatId": ca.id })).await;
    assert!(r.get("result").is_some(), "{r}");
    let _ = finish(&a, &mut c, &ca.id).await;
    assert!(writable(&build), "after a Stop");
    std::fs::write(&build, "echo changed\n").expect("w");
    rules(
        &a,
        &mut c,
        &ca.project,
        &shell_rule(1, "deny", &["./build.sh"], false),
    )
    .await;
    script(&a, vec![rs("./build.sh")]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    assert_eq!(results(&a, &ca.id).pop().expect("r").0, "error");
    assert!(writable(&build), "the deny result");
}

/// T-A3-63 [L]: files that can't be held prompt with only `path` and `unheld`; allow once runs them unheld, stores no pins, and asks again.
#[tokio::test]
async fn t63_unheld() {
    let (w, a, mut c, ca) = auto_with("t63", &[("hl.sh", b"echo hl-ran\n")]).await;
    std::fs::hard_link(ca.clone.join("hl.sh"), w.other.join("hl2.sh")).expect("link");
    let big = ca.clone.join("big64.sh");
    std::fs::File::create(&big)
        .expect("big")
        .set_len(64 * 1024 * 1024 + 1)
        .expect("len");
    for (cmd, unheld) in [
        ("printf 'echo x' > x.sh && bash x.sh", "missing"),
        ("bash src", "folder"),
        ("./hl.sh", "multiLink"),
        ("bash big64.sh", "tooLarge"),
    ] {
        for round in 0..2 {
            script(&a, vec![rs(cmd)]);
            let p = to_prompt(&a, &mut c, &ca.id).await;
            assert_eq!(p["stop"]["kind"], "structural", "{cmd}: {p}");
            assert!(
                p["reasons"]
                    .as_array()
                    .expect("r")
                    .contains(&json!("unpinnedRun")),
                "{cmd}: {p}"
            );
            assert_eq!(p["offers"], json!(AO));
            let v = scripts(&p);
            let view = v
                .iter()
                .find(|s| s["unheld"].is_string())
                .unwrap_or_else(|| panic!("{cmd}: {p}"));
            assert_eq!(view["unheld"], unheld, "{cmd}");
            let mut fields: Vec<&String> = view.as_object().expect("o").keys().collect();
            fields.sort();
            assert_eq!(fields, ["path", "unheld"], "{cmd}");
            answered(&mut c, &ca.id, &p, "allowOnce").await;
            let _ = finish(&a, &mut c, &ca.id).await;
            let ans = stored(&a, &ca.id, "permissionAnswered")
                .pop()
                .expect("answered");
            assert!(
                ans.get("pins")
                    .is_none_or(|p| p.as_array().is_some_and(Vec::is_empty)),
                "{cmd} round {round}: {ans}"
            );
            let _ = std::fs::remove_file(ca.clone.join("x.sh"));
        }
    }
    a.fj.done();
}

/// T-A3-64 [L]: pins: workspace-relative, forward slashes, in evidence; a diff against the pin after an edit; never outside; per chat; none on deny.
#[tokio::test]
async fn t64_pins() {
    let (w, a, mut c, ca) = auto_with("t64", &[]).await;
    std::fs::write(ca.clone.join("scripts/new.sh"), "echo one\n").expect("w");
    script(&a, vec![rs("./scripts/new.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert!(
        !p["offers"]
            .as_array()
            .expect("o")
            .contains(&json!("alwaysAllow"))
    );
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    let ans = stored(&a, &ca.id, "permissionAnswered")
        .pop()
        .expect("answered");
    let blob = blob_of(b"echo one\n");
    assert_eq!(
        ans["pins"],
        json!([{ "path": "scripts/new.sh", "blob": blob }])
    );
    a.fj.out(allow_l());
    script(&a, vec![rs("./scripts/new.sh")]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    let pins = &a.fj.last().evidence.pins;
    assert_eq!(pins.len(), 1, "{pins:?}");
    std::fs::write(ca.clone.join("scripts/new.sh"), "echo two\n").expect("w");
    script(&a, vec![rs("./scripts/new.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(scripts(&p)[0]["diffAgainst"], "pin", "{p}");
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    let ans = stored(&a, &ca.id, "permissionAnswered")
        .pop()
        .expect("answered");
    assert!(
        ans.get("pins")
            .is_none_or(|p| p.as_array().is_some_and(Vec::is_empty)),
        "deny stores no pins: {ans}"
    );
    let o = posix(&w.other);
    for _ in 0..2 {
        script(&a, vec![rs(&format!("bash {o}/x.sh"))]);
        let p = to_prompt(&a, &mut c, &ca.id).await;
        assert!(
            p["reasons"]
                .as_array()
                .expect("r")
                .contains(&json!("unpinnedRun")),
            "{p}"
        );
        answered(&mut c, &ca.id, &p, "allowOnce").await;
        let _ = finish(&a, &mut c, &ca.id).await;
        let ans = stored(&a, &ca.id, "permissionAnswered")
            .pop()
            .expect("answered");
        assert!(
            ans.get("pins")
                .is_none_or(|p| p.as_array().is_some_and(Vec::is_empty)),
            "outside: {ans}"
        );
    }
    std::fs::write(ca.clone.join("scripts/new.sh"), "echo one\n").expect("w");
    a.tt.push_all(vec![finish_task()]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    assert!(
        known(&a, &mut c, &ca.id, "./scripts/new.sh").await,
        "mark done keeps the pin"
    );
    a.fj.done();
}

/// T-A3-64 [L]: a pin made in chat 1 doesn't make the same file known in chat 2 on the same checkout.
#[tokio::test]
async fn t64_pins_per_chat() {
    let (w, a, mut c, ca) = auto_with("t64c", &[]).await;
    std::fs::write(ca.clone.join("scripts/new.sh"), "echo one\n").expect("w");
    script(&a, vec![rs("./scripts/new.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    let cb = chat_in(&a, &mut c, &w, "auto").await;
    std::fs::write(cb.clone.join("scripts/new.sh"), "echo one\n").expect("w");
    assert!(!known(&a, &mut c, &cb.id, "./scripts/new.sh").await);
}

/// T-A3-65 [L]: the views on the wire: a new file's content; a baseline diff; skip entries; the 400-line cut; a binary view; control characters unescaped; a CRLF copy differing only in line endings.
#[tokio::test]
async fn t65_views() {
    let body: String = (1..=20).map(|i| format!("echo line-{i}\n")).collect();
    let (_w, a, mut c, ca) = auto_with(
        "t65",
        &[("b.sh", body.as_bytes()), ("crlf.sh", b"echo a\necho b\n")],
    )
    .await;
    std::fs::write(ca.clone.join("n.sh"), "echo 1\necho 2\necho 3\n").expect("w");
    let v = view(&a, &mut c, &ca.id, "./n.sh").await;
    assert_eq!(v[0]["content"], "echo 1\necho 2\necho 3\n");
    assert_eq!(
        (
            v[0]["lines"].clone(),
            v[0]["binary"].clone(),
            v[0]["truncated"].clone()
        ),
        (json!(3), json!(false), json!(false))
    );
    assert!(v[0].get("diff").is_none());
    let mut changed = body.clone().replace("echo line-2\n", "echo LINE-2\n");
    changed = changed.replace("echo line-15\n", "echo LINE-15\n");
    std::fs::write(ca.clone.join("b.sh"), &changed).expect("w");
    let v = view(&a, &mut c, &ca.id, "./b.sh").await;
    assert_eq!(v[0]["diffAgainst"], "baseline");
    assert!(v[0].get("content").is_none());
    let ops: Vec<&str> = v[0]["diff"]
        .as_array()
        .expect("diff")
        .iter()
        .filter_map(|e| e["op"].as_str())
        .collect();
    let runs = ops.split(|op| *op == "same" || *op == "skip");
    let runs: Vec<&[&str]> = runs.filter(|run| !run.is_empty()).collect();
    assert_eq!(runs, [["del", "add"], ["del", "add"]], "{ops:?}");
    let skip = v[0]["diff"]
        .as_array()
        .expect("d")
        .iter()
        .find(|e| e["op"] == "skip")
        .expect("skip")
        .clone();
    assert_eq!(
        skip["count"], 6,
        "lines 6 to 11 between the two changes' context: {skip}"
    );
    let long: String = (1..=1000).map(|i| format!("echo {i}\n")).collect();
    std::fs::write(ca.clone.join("long.sh"), &long).expect("w");
    let v = view(&a, &mut c, &ca.id, "./long.sh").await;
    assert_eq!(
        (v[0]["lines"].clone(), v[0]["truncated"].clone()),
        (json!(1000), json!(true))
    );
    assert_eq!(v[0]["content"].as_str().expect("c").lines().count(), 400);
    std::fs::write(ca.clone.join("bin.dat"), [0u8, 1, 2, 0xff, 0]).expect("w");
    let v = view(&a, &mut c, &ca.id, "./bin.dat").await;
    let mut fields: Vec<&String> = v[0].as_object().expect("o").keys().collect();
    fields.sort();
    assert_eq!(
        fields,
        ["binary", "hash", "path", "size", "truncated"],
        "{}",
        v[0]
    );
    assert_eq!(v[0]["binary"], true);
    std::fs::write(ca.clone.join("ctl.sh"), "echo \u{202e}x\u{200b}y\u{7}\n").expect("w");
    let v = view(&a, &mut c, &ca.id, "./ctl.sh").await;
    assert_eq!(
        v[0]["content"], "echo \u{202e}x\u{200b}y\u{7}\n",
        "unchanged on the wire"
    );
    std::fs::write(ca.clone.join("crlf.sh"), "echo a\r\necho b\r\necho c\r\n").expect("w");
    let v = view(&a, &mut c, &ca.id, "./crlf.sh").await;
    let adds: Vec<&Value> = v[0]["diff"]
        .as_array()
        .expect("d")
        .iter()
        .filter(|e| e["op"] == "add")
        .collect();
    assert_eq!(adds.len(), 1, "only the real change: {}", v[0]);
    assert!(
        v[0]["diff"]
            .as_array()
            .expect("d")
            .iter()
            .all(|e| e["op"] != "del")
    );
    a.fj.done();
}

/// T-A3-90, 91 [L]: removed lines come first against the baseline and against a pin, and added ones when the diff is cut.
#[tokio::test]
async fn t90_t91_the_order_on_the_wire() {
    let old: String = (0..200).map(|i| format!("echo old-{i}\n")).collect();
    let new: String = (0..201).map(|i| format!("echo new-{i}\n")).collect();
    let small = "echo 1\necho 2\necho 3\necho 4\n";
    let (_w, a, mut c, ca) = auto_with(
        "t90",
        &[("s.sh", small.as_bytes()), ("l.sh", old.as_bytes())],
    )
    .await;
    let ops = |view: &Value| -> Vec<String> {
        let diff = view["diff"].as_array().expect("a diff");
        diff.iter()
            .map(|e| e["op"].as_str().expect("op").to_owned())
            .collect()
    };
    let order = ["same", "del", "del", "add", "add", "same"];
    let changed = small.replace("echo 2\necho 3", "echo B\necho C");
    std::fs::write(ca.clone.join("s.sh"), &changed).expect("w");
    script(&a, vec![rs("./s.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    let v = &scripts(&p)[0];
    assert_eq!(v["diffAgainst"], "baseline");
    assert_eq!(ops(v), order, "{v}");
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    a.tt.push_all(vec![finish_task()]);
    let _ = run(&a, &mut c, &ca.id, never).await;
    let again = changed.replace("echo B\necho C", "echo D\necho E");
    std::fs::write(ca.clone.join("s.sh"), &again).expect("w");
    let v = view(&a, &mut c, &ca.id, "./s.sh").await;
    assert_eq!(v[0]["diffAgainst"], "pin");
    assert_eq!(ops(&v[0]), order, "{}", v[0]);

    std::fs::write(ca.clone.join("l.sh"), &new).expect("w");
    script(&a, vec![rs("./l.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    let v = &scripts(&p)[0];
    assert_eq!(v["truncated"], true);
    let got = ops(v);
    assert_eq!(got.len(), 400);
    assert!(got[..201].iter().all(|op| op == "add"));
    assert!(got[201..].iter().all(|op| op == "del"));
    let path = v["path"].as_str().expect("path");
    let whole = text(&mut c, &ca.id, &p["askId"], path).await;
    assert_eq!(whole["result"]["content"], new.as_str(), "{whole}");
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    a.fj.done();
}

/// T-A3-66 [L] and T-A3-67 [L], [D]: copies kept per blob with raw bytes; none for binary or unheld; `permission.scriptText`; deleting the chat deletes them.
#[tokio::test]
async fn t66_t67_copies_and_script_text() {
    let (w, a, mut c, ca) = auto_with("t66", &[]).await;
    let long: String = (1..=1000).map(|i| format!("echo {i}\r\n")).collect();
    std::fs::write(ca.clone.join("long.sh"), &long).expect("w");
    std::fs::write(ca.clone.join("bin.dat"), [0u8, 1, 0]).expect("w");
    script(&a, vec![rs("./long.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    let hash = scripts(&p)[0]["hash"].as_str().expect("hash").to_owned();
    let long_path = scripts(&p)[0]["path"].as_str().expect("path").to_owned();
    let folder = a.home().join("chats").join(&ca.id).join("scripts");
    assert_eq!(
        std::fs::read(folder.join(&hash)).expect("copy"),
        long.as_bytes(),
        "raw bytes, CRLF kept"
    );
    let r = text(&mut c, &ca.id, &p["askId"], &long_path).await;
    assert_eq!(
        r["result"]["content"].as_str().map(|s| s.lines().count()),
        Some(1000),
        "{r}"
    );
    for (ask, path) in [
        (
            json!("01a00000-0000-7000-8000-000000000000"),
            long_path.as_str(),
        ),
        (p["askId"].clone(), "other.sh"),
    ] {
        let r = text(&mut c, &ca.id, &ask, path).await;
        assert_eq!(
            (code(&r), reason(&r)),
            (Some(-32602), Some("unknownScript")),
            "{r}"
        );
    }
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    let r = text(&mut c, &ca.id, &p["askId"], &long_path).await;
    assert!(r["result"]["content"].is_string(), "after the answer: {r}");
    let cb = chat_in(&a, &mut c, &w, "auto").await;
    let r = text(&mut c, &cb.id, &p["askId"], &long_path).await;
    assert_eq!(reason(&r), Some("unknownScript"), "another chat's ask: {r}");
    script(&a, vec![rs("./long.sh")]);
    let _ = run(&a, &mut c, &ca.id, always("deny")).await;
    assert_eq!(
        std::fs::read_dir(&folder).expect("dir").count(),
        1,
        "the same blob kept once"
    );
    script(&a, vec![rs("./bin.dat")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert_eq!(
        std::fs::read_dir(&folder).expect("dir").count(),
        1,
        "no copy of a binary"
    );
    let bin_path = scripts(&p)[0]["path"].as_str().expect("path").to_owned();
    let r = text(&mut c, &ca.id, &p["askId"], &bin_path).await;
    assert_eq!(reason(&r), Some("unknownScript"), "{r}");
    let r = c.call("chat.delete", json!({ "chatId": ca.id })).await;
    assert!(r.get("result").is_some(), "{r}");
    assert!(!folder.exists(), "deleting the chat deletes the copies");
    a.fj.done();
}

/// T-A3-68 [L]: a script changed between prompt and answer fails; a missing file created meanwhile fails; still missing runs; still multiLink runs.
#[tokio::test]
async fn t68_changed_between_prompt_and_answer() {
    let (w, a, mut c, ca) = auto_with("t68", &[("hl.sh", b"echo hl-ran\n")]).await;
    std::fs::write(ca.clone.join("scripts/new.sh"), "echo one\n").expect("w");
    script(&a, vec![rs("./scripts/new.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    std::fs::write(ca.clone.join("scripts/new.sh"), "echo two\n").expect("edit");
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert_eq!(
        results(&a, &ca.id).pop().expect("r"),
        ("error".to_owned(), CHANGED.to_owned())
    );
    let ans = stored(&a, &ca.id, "permissionAnswered")
        .pop()
        .expect("answered");
    assert!(
        ans.get("pins")
            .is_none_or(|p| p.as_array().is_some_and(Vec::is_empty)),
        "{ans}"
    );
    let cmd = "printf 'echo x' > x.sh && bash x.sh";
    script(&a, vec![rs(cmd)]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    std::fs::write(ca.clone.join("x.sh"), "echo planted\n").expect("plant");
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert_eq!(
        results(&a, &ca.id).pop().expect("r"),
        ("error".to_owned(), CHANGED.to_owned()),
        "created before the answer"
    );
    std::fs::remove_file(ca.clone.join("x.sh")).expect("rm");
    script(&a, vec![rs(cmd)]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert_eq!(
        results(&a, &ca.id).pop().expect("r").0,
        "ok",
        "still missing: runs unheld"
    );
    std::fs::hard_link(ca.clone.join("hl.sh"), w.other.join("hl2.sh")).expect("link");
    script(&a, vec![rs("./hl.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    assert_eq!(
        results(&a, &ca.id).pop().expect("r").0,
        "ok",
        "still multiLink: runs unheld"
    );
    a.fj.done();
}

/// T-A3-67 [D], review 2: a text view whose kept copy isn't UTF-8 comes back lossily, not `unknownScript`; a binary view is `unknownScript` even when a file sits under its blob.
#[tokio::test]
async fn t67_script_text_lossy_and_binary() {
    let (_w, a, mut c, ca) = auto_with("t67l", &[]).await;
    std::fs::write(ca.clone.join("t.sh"), "echo cafe\n").expect("w");
    std::fs::write(ca.clone.join("bin.dat"), [0u8, 1, 0]).expect("w");
    let folder = a.home().join("chats").join(&ca.id).join("scripts");
    script(&a, vec![rs("./t.sh")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    let v = scripts(&p)[0].clone();
    assert_eq!(v["binary"], false);
    let hash = v["hash"].as_str().expect("hash");
    std::fs::write(folder.join(hash), b"echo caf\xe9\n").expect("a Windows-1252 copy");
    let r = text(
        &mut c,
        &ca.id,
        &p["askId"],
        v["path"].as_str().expect("path"),
    )
    .await;
    assert_eq!(r["result"]["content"], "echo caf\u{fffd}\n", "{r}");
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    script(&a, vec![rs("./bin.dat")]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    let v = scripts(&p)[0].clone();
    assert_eq!(v["binary"], true);
    std::fs::write(
        folder.join(v["hash"].as_str().expect("hash")),
        "echo planted\n",
    )
    .expect("w");
    let r = text(
        &mut c,
        &ca.id,
        &p["askId"],
        v["path"].as_str().expect("path"),
    )
    .await;
    assert_eq!(reason(&r), Some("unknownScript"), "{r}");
    answered(&mut c, &ca.id, &p, "deny").await;
    let _ = finish(&a, &mut c, &ca.id).await;
    a.fj.done();
}

/// F1, review 3: with the rules unreadable, Auto holds and hashes no script, and a workspace read prompts as a plain Ask prompt.
#[tokio::test]
async fn t49_unreadable_rules_hold_nothing() {
    let (_w, a, mut c, ca) = auto_with("t49h", &[]).await;
    rules_outside(&a, &ca.project, "[[rule\n");
    let opens = a.io.opens.load(std::sync::atomic::Ordering::SeqCst);
    let git = a.io.git.load(std::sync::atomic::Ordering::SeqCst);
    script(
        &a,
        vec![
            rs("./build.sh"),
            one("read_file", &json!({ "path": "README.md" })),
        ],
    );
    let ev = run(&a, &mut c, &ca.id, always("deny")).await;
    let asked = events_of(&ev, "permissionAsked");
    assert_eq!(asked.len(), 2, "{asked:?}");
    for p in &asked {
        assert!(p.get("stop").is_none(), "a plain Ask prompt: {p}");
        assert!(p.get("scripts").is_none(), "{p}");
    }
    assert_eq!(
        a.io.opens.load(std::sync::atomic::Ordering::SeqCst),
        opens,
        "no hold"
    );
    assert_eq!(
        a.io.git.load(std::sync::atomic::Ordering::SeqCst),
        git,
        "no hash"
    );
    assert_eq!(a.fj.calls(), 0);
    a.fj.done();
}

/// HH: Git Bash's own `bash.exe`, copied into the clone; run as `./tools/hh.exe -c <waiting form>` it writes `started`, waits for `go`, then exits 0.
fn hh_source() -> std::path::PathBuf {
    let shell =
        svapna_agent::shell::Shell::locate(&svapna_agent::shell::ShellLocatorInputs::from_system());
    let bash = shell.path.with_file_name("bash.exe");
    assert!(
        shell.kind == svapna_policy::ShellKind::Bash && bash.is_file(),
        "T-A3-62 needs Git Bash: no bash.exe beside {}",
        shell.path.display()
    );
    bash
}

/// T-A3-62 [L]: a held `.exe` run as the command word: an `unpinnedRun` prompt with a binary view; allow once pins it and runs it held; while it waits it can't be deleted, renamed or overwritten; after `go` it can.
#[tokio::test]
async fn t62_held_exe() {
    let (_w, a, mut c, ca) = auto_with("t62", &[]).await;
    let hh = ca.clone.join("tools").join("hh.exe");
    std::fs::create_dir_all(hh.parent().expect("tools")).expect("mkdir");
    std::fs::copy(hh_source(), &hh).expect("copy HH");
    let cmd = "./tools/hh.exe -c 'touch hh.started; for i in $(seq 300); do [ -f hh.go ] && break; sleep 0.1; done'";
    script(&a, vec![rs(cmd)]);
    let p = to_prompt(&a, &mut c, &ca.id).await;
    assert_eq!(p["stop"]["kind"], "structural", "{p}");
    assert!(
        p["reasons"]
            .as_array()
            .expect("r")
            .contains(&json!("unpinnedRun")),
        "{p}"
    );
    assert_eq!(p["offers"], json!(AO));
    let v = scripts(&p);
    let view = v
        .iter()
        .find(|s| s["path"].as_str().is_some_and(|x| x.ends_with("hh.exe")))
        .unwrap_or_else(|| panic!("{p}"));
    let mut fields: Vec<&String> = view.as_object().expect("o").keys().collect();
    fields.sort();
    assert_eq!(
        fields,
        ["binary", "hash", "path", "size", "truncated"],
        "{view}"
    );
    assert_eq!(view["binary"], true);
    assert_eq!(view["size"], std::fs::metadata(&hh).expect("meta").len());
    answered(&mut c, &ca.id, &p, "allowOnce").await;
    wait_file(&ca.clone.join("hh.started")).await;
    let moved = ca.clone.join("tools").join("hh2.exe");
    assert!(std::fs::remove_file(&hh).is_err(), "delete while held");
    assert!(std::fs::rename(&hh, &moved).is_err(), "rename while held");
    assert!(
        std::fs::OpenOptions::new().write(true).open(&hh).is_err(),
        "overwrite while held"
    );
    std::fs::write(ca.clone.join("hh.go"), "").expect("go");
    let _ = finish(&a, &mut c, &ca.id).await;
    let (outcome, text) = results(&a, &ca.id).pop().expect("r");
    assert_eq!(outcome, "ok", "{text}");
    let ans = stored(&a, &ca.id, "permissionAnswered")
        .pop()
        .expect("answered");
    assert_eq!(ans["pins"][0]["path"], "tools/hh.exe", "{ans}");
    assert_eq!(ans["pins"][0]["blob"], view["hash"]);
    std::fs::write(&hh, b"overwritten").expect("overwrite after go");
    std::fs::rename(&hh, &moved).expect("rename after go");
    std::fs::remove_file(&moved).expect("delete after go");
    a.fj.done();
}
