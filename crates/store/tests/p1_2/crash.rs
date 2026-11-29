//! Crashes: a helper process killed at random points while it appends,
//! rewrites whole files or records calls (T-P1.2-07 (b), 10, 24 (b), 40, 41,
//! 43, 94, 101, 105; A6, A13, R2, R3, R5, R8, S4, S21, S38).
//!
//! The helper is this test binary re-run with a role ([`run_role`]); the
//! parent kills it with `TerminateProcess` and then checks the files.

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::{Duration, SystemTime};

use serde_json::json;
use svapna_store::layout::{messages_path, meta_path, usage_totals_path};
use svapna_store::{ChatId, ChatState, Provider, torn_path};

use super::jsonl::{call, project};
use super::support::{
    Home, Rng, TempDir, helper, json_file, obj, read, read_str, sweep_iterations, write,
};

/// Runs a helper role inside the child process. The loop roles never
/// return; the parent kills the process.
pub fn run_role(role: &str, root: &Path, arg: &str) {
    let store = svapna_store::Store::open(root);
    let out = std::io::stdout();
    let say = |line: &str| {
        let mut o = out.lock();
        let _ = writeln!(o, "{line}");
        let _ = o.flush();
    };
    match role {
        "append-loop" => {
            let id = ChatId::parse(arg).expect("chat id");
            store.load_chat(&id).expect("load");
            say("READY");
            let pad = "x".repeat(64 * 1024);
            let mut n = 0_u64;
            loop {
                store
                    .append_message(&id, &obj(json!({ "n": n, "pad": pad })))
                    .expect("append");
                n += 1;
            }
        }
        "append-ack" => {
            let id = ChatId::parse(arg).expect("chat id");
            store.load_chat(&id).expect("load");
            let mut n = 0_u64;
            loop {
                let seq = store
                    .append_message(&id, &obj(json!({ "n": n })))
                    .expect("append");
                say(&format!("ACK {seq}"));
                n += 1;
            }
        }
        "rewrite-loop" => {
            let id = ChatId::parse(arg).expect("chat id");
            store.load_chat(&id).expect("load");
            say("READY");
            loop {
                for s in [ChatState::Running, ChatState::Stopped] {
                    store.set_chat_state(&id, s).expect("rewrite");
                    store
                        .record_model_call(&call(Provider::Fake, "wake", Some(1), Some(1)))
                        .expect("record");
                }
            }
        }
        "record-calls" => {
            let n: u64 = arg.parse().expect("count");
            for _ in 0..n {
                store
                    .record_model_call(&call(Provider::Gemini, "wake", Some(3), Some(2)))
                    .expect("record");
            }
            say("DONE");
        }
        "clean" => {
            let n = store.clean_stale_temp_files();
            say(&format!("CLEANED {n}"));
        }
        other => panic!("unknown helper role {other}"),
    }
}

/// A helper process, killed when dropped so a failing test never leaves a
/// looping helper behind.
struct Helper(Child);

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

type Out = BufReader<std::process::ChildStdout>;

fn spawn(role: &str, root: &Path, arg: &str) -> (Helper, Out) {
    spawn_cmd(helper(role, root, arg))
}

fn spawn_cmd(mut cmd: std::process::Command) -> (Helper, Out) {
    let mut child = cmd.stdout(Stdio::piped()).spawn().expect("spawn helper");
    let stdout = BufReader::new(child.stdout.take().expect("stdout"));
    (Helper(child), stdout)
}

/// Reads stdout until a line holds `prefix` (libtest may print it after its
/// own "test ... " text on the same line) and returns it from `prefix` on.
fn wait_line(r: &mut Out, prefix: &str) -> String {
    let mut line = String::new();
    loop {
        line.clear();
        let n = r.read_line(&mut line).expect("read helper");
        assert!(n > 0, "helper exited before {prefix}");
        if let Some(at) = line.find(prefix) {
            return line[at..].trim().to_owned();
        }
    }
}

fn wait(mut helper: Helper) -> std::process::ExitStatus {
    helper.0.wait().expect("wait helper")
}

fn chat_for(home: &mut Home, folder: &str) -> ChatId {
    let id = home
        .store
        .create_chat(&project(), folder)
        .expect("chat")
        .chat_id;
    home.reopen();
    id
}

/// Stored seqs in order, ignoring a torn last line.
fn stored_seqs(root: &Path, id: &ChatId) -> Vec<u64> {
    let store = svapna_store::Store::open(root);
    store
        .load_chat(id)
        .expect("load after a kill must work")
        .messages
        .iter()
        .map(|m| m["seq"].as_u64().expect("seq"))
        .collect()
}

/// T-P1.2-94 and T-P1.2-10: killed at random while appending (with a torn
/// tail planted before every other run), the file never holds two
/// half-lines, seqs stay 1..n, the next append gets n+1, and torn bytes are
/// kept (A13, R2, R3, R3-1, R8, S4).
#[test]
fn t94_t10_kill_sweep_appends() {
    let mut home = Home::new("t94");
    let id = chat_for(&mut home, "C:\\x");
    let file = messages_path(home.root(), &id);
    let mut rng = Rng::new(94);
    for i in 0..sweep_iterations() {
        let plant_torn = i % 2 == 1;
        if plant_torn {
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(&file)
                .expect("open");
            f.write_all(format!("{{\"v\":1,\"seq\":TORN-{i}").as_bytes())
                .expect("plant");
        }
        let (child, mut out) = spawn("append-loop", home.root(), id.as_str());
        wait_line(&mut out, "READY");
        std::thread::sleep(Duration::from_millis(rng.below(50)));
        drop(child);
        let seqs = stored_seqs(home.root(), &id);
        let n = u64::try_from(seqs.len()).expect("len");
        assert_eq!(
            seqs,
            (1..=n).collect::<Vec<_>>(),
            "iteration {i}: gap or duplicate"
        );
        if plant_torn {
            let marker = format!("TORN-{i}");
            let in_main = String::from_utf8_lossy(&read(&file)).contains(&marker);
            let in_torn =
                torn_path(&file).exists() && read_str(&torn_path(&file)).contains(&marker);
            assert!(in_main || in_torn, "iteration {i}: torn bytes lost");
        }
    }
    let store = svapna_store::Store::open(home.root());
    let n = u64::try_from(store.load_chat(&id).expect("load").messages.len()).expect("len");
    assert_eq!(
        store
            .append_message(&id, &obj(json!({ "last": true })))
            .expect("append"),
        n + 1
    );
    for l in read_str(&file).lines().filter(|l| !l.trim().is_empty()) {
        assert!(
            serde_json::from_str::<serde_json::Value>(l).is_ok(),
            "bad line: {l:.80}"
        );
    }
}

/// T-P1.2-101: an append is with the operating system when it returns: a
/// helper killed right after acknowledging a record always left it complete
/// (R2).
#[test]
fn t101_acknowledged_append_survives_kill() {
    let mut home = Home::new("t101");
    let id = chat_for(&mut home, "C:\\x");
    for i in 0..sweep_iterations() {
        let (child, mut out) = spawn("append-ack", home.root(), id.as_str());
        let ack = wait_line(&mut out, "ACK ");
        drop(child);
        let seq: u64 = ack["ACK ".len()..].parse().expect("seq");
        let seqs = stored_seqs(home.root(), &id);
        assert!(
            seqs.contains(&seq),
            "iteration {i}: acknowledged seq {seq} lost"
        );
        let text = read(&messages_path(home.root(), &id));
        let needle = format!("\"seq\":{seq},");
        let at = String::from_utf8_lossy(&text)
            .find(&needle)
            .expect("record present");
        assert!(
            text[at..].contains(&b'\n'),
            "iteration {i}: record {seq} has no newline"
        );
    }
}

/// T-P1.2-41: killed at random while rewriting `meta.json` (about 1 MiB) and
/// the usage totals, every target is always a complete old or new version
/// (A6, R5).
#[test]
fn t41_kill_sweep_whole_files() {
    let mut home = Home::new("t41");
    let folder = format!("C:\\{}", "f".repeat(1024 * 1024));
    let id = chat_for(&mut home, &folder);
    let meta = meta_path(home.root(), &id);
    let totals = usage_totals_path(home.root(), Provider::Fake);
    let mut rng = Rng::new(41);
    for i in 0..sweep_iterations() {
        let (child, mut out) = spawn("rewrite-loop", home.root(), id.as_str());
        wait_line(&mut out, "READY");
        std::thread::sleep(Duration::from_millis(rng.below(60)));
        drop(child);
        let m = json_file(&meta);
        assert_eq!(
            m["folder"].as_str().map(str::len),
            Some(folder.len()),
            "iteration {i}"
        );
        assert!(
            ["idle", "running", "stopped"].contains(&m["state"].as_str().unwrap_or_default()),
            "iteration {i}: {}",
            m["state"]
        );
        if totals.exists() {
            assert_eq!(json_file(&totals)["v"], json!(1), "iteration {i}");
        }
        let store = svapna_store::Store::open(home.root());
        store.usage_totals(Provider::Fake).expect("totals readable");
    }
}

/// T-P1.2-24 (b): totals survive a process restart, also when the second
/// process is killed right after its last call returned (A4, U2).
#[test]
fn t24b_totals_across_processes() {
    let home = Home::new("t24b");
    let (child, mut out) = spawn("record-calls", home.root(), "5");
    wait_line(&mut out, "DONE");
    wait(child);
    let (child, mut out) = spawn("record-calls", home.root(), "3");
    wait_line(&mut out, "DONE");
    drop(child);
    let store = svapna_store::Store::open(home.root());
    let t = store.usage_totals(Provider::Gemini).expect("totals");
    let calls: u64 = t
        .days
        .values()
        .flat_map(std::collections::BTreeMap::values)
        .map(|r| r.calls)
        .sum();
    assert_eq!(calls, 8);
    assert_eq!(store.meter_rows().expect("rows").len(), 8);
}

/// T-P1.2-07 (b): a meter file a killed helper may have left torn is
/// repaired, and the totals agree with the meter (R3 for the meter, U3).
#[test]
fn t07b_killed_meter_writer() {
    let home = Home::new("t07b");
    let mut rng = Rng::new(7);
    for _ in 0..3 {
        let (child, out) = spawn("record-calls", home.root(), "1000000");
        std::thread::sleep(Duration::from_millis(200 + rng.below(100)));
        drop(child);
        drop(out);
    }
    let store = svapna_store::Store::open(home.root());
    let rows = store.meter_rows().expect("rows readable after kills");
    let t = store.usage_totals(Provider::Gemini).expect("totals");
    let calls: u64 = t
        .days
        .values()
        .flat_map(std::collections::BTreeMap::values)
        .map(|r| r.calls)
        .sum();
    assert_eq!(
        calls,
        u64::try_from(rows.len()).expect("len"),
        "totals disagree with the meter"
    );
    store
        .record_model_call(&call(Provider::Gemini, "wake", Some(1), Some(1)))
        .expect("record after kills");
}

/// T-P1.2-40: a write interrupted before its rename leaves the old file; the
/// stale temp file is ignored by loads (A6, R5, S21).
#[test]
fn t40_interrupted_write_leaves_old_file() {
    let mut home = Home::new("t40");
    let id = chat_for(&mut home, "C:\\x");
    let meta = meta_path(home.root(), &id);
    let old = read(&meta);
    let stale = meta.with_file_name("meta.json.tmp.4242.00112233aabbccdd");
    write(&stale, &old[..old.len() / 2]);
    let loaded = home.store.load_chat(&id).expect("load");
    assert_eq!(loaded.meta.state, ChatState::Idle);
    assert_eq!(read(&meta), old);
    assert!(stale.exists(), "a load deleted the stale temp file");
    home.store
        .set_chat_state(&id, ChatState::Running)
        .expect("update");
    assert_eq!(json_file(&meta)["state"], json!("running"));
}

fn set_age(p: &Path, age: Duration) {
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(p)
        .expect("open for times");
    f.set_modified(SystemTime::now() - age).expect("set mtime");
}

/// T-P1.2-105: start-up deletes `<file>.tmp.<pid>.<random>` files older than
/// a day anywhere under svapna home, and nothing else (S21, S38).
#[test]
fn t105_stale_temp_cleanup() {
    let home = TempDir::new("t105");
    let root = &home.path;
    let folders = [
        "chats\\019ad000-0000-7000-8000-000000000001",
        "projects",
        "usage",
        "usage\\meter",
        "",
        "daemon",
        "logs",
    ];
    let mut old = Vec::new();
    let mut keep = Vec::new();
    for (i, f) in folders.iter().enumerate() {
        let dir = root.join(f);
        std::fs::create_dir_all(&dir).expect("dir");
        let o = dir.join(format!("x{i}.json.tmp.{}.00aa11bb22cc33dd", 1000 + i));
        let n = dir.join(format!("y{i}.json.tmp.{}.00aa11bb22cc33dd", 2000 + i));
        write(&o, "old");
        write(&n, "new");
        set_age(&o, Duration::from_hours(25));
        set_age(&n, Duration::from_hours(1));
        old.push(o);
        keep.push(n);
    }
    for look_alike in [
        "notes.tmp",
        "meta.json.tmp",
        "meta.json.tmp.abc",
        "config.toml.bak",
        "meta.json.tmp.12.",
    ] {
        let p = root.join("chats").join(look_alike);
        write(&p, "keep");
        set_age(&p, Duration::from_hours(48));
        keep.push(p);
    }
    let (child, mut out) = spawn("clean", root, "");
    let line = wait_line(&mut out, "CLEANED ");
    wait(child);
    for o in &old {
        assert!(!o.exists(), "not cleaned: {}", o.display());
    }
    for k in &keep {
        assert!(k.exists(), "wrongly cleaned: {}", k.display());
    }
    assert_eq!(line, format!("CLEANED {}", old.len()));
}

/// T-P1.2-43: whole-file writes need no `%TEMP%`, and the temp file is
/// `<file>.tmp.<pid>.<random>` in the target's folder (R5, S21).
#[test]
fn t43_temp_file_in_same_folder() {
    let mut home = Home::new("t43");
    let id = chat_for(&mut home, "C:\\x");
    let meta = meta_path(home.root(), &id);
    // (b) hold the target so the rename waits, and look at the folder.
    let h = super::support::hold(
        &meta,
        super::support::SHARE_READ | super::support::SHARE_WRITE,
        Duration::from_millis(800),
    );
    let store = std::sync::Arc::clone(&home.store);
    let id2 = id.clone();
    let writer = std::thread::spawn(move || store.set_chat_state(&id2, ChatState::Running));
    std::thread::sleep(Duration::from_millis(300));
    let dir = meta.parent().expect("dir");
    let names = super::support::names(dir);
    h.join().expect("lock");
    writer.join().expect("writer").expect("write");
    let tmp: Vec<_> = names
        .iter()
        .filter(|n| n.starts_with("meta.json.tmp."))
        .collect();
    assert_eq!(tmp.len(), 1, "{names:?}");
    let rest = &tmp[0]["meta.json.tmp.".len()..];
    let (p, random) = rest.split_once('.').expect("pid.random");
    assert_eq!(p, std::process::id().to_string());
    assert!(
        !random.is_empty() && random.chars().all(|c| c.is_ascii_hexdigit()),
        "{random}"
    );
    assert!(
        !super::support::names(dir)
            .iter()
            .any(|n| n.contains(".tmp."))
    );
    // (a) the helper process with TMP and TEMP pointing nowhere.
    let missing = home.root().join("no-such-temp");
    let mut cmd = helper("record-calls", home.root(), "2");
    cmd.env("TMP", &missing).env("TEMP", &missing);
    let (child, mut out) = spawn_cmd(cmd);
    wait_line(&mut out, "DONE");
    let status = wait(child);
    assert!(status.success());
    assert!(!missing.exists());
}
