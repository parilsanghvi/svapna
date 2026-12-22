//! The files the hook reads and the patches it builds (I8, I8a, I9, V6, N4): T-O5-39 to 42, 44 and 89 to 93.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::gate::CompletionAnswer;
use svapna_agent::seams::{ObjectReads, take_object_reads};
use svapna_protocol::CompletionCause;

use crate::h24::lines;
use crate::j::*;

const MIB_10: usize = 10 * 1024 * 1024;

fn blob(chat: &Chat, rev_path: &str) -> String {
    gout(&chat.clone, &["rev-parse", rev_path])
}

fn patch<'a>(input: &'a Value, path: &str) -> &'a str {
    let e = entry(input, path);
    e["patch"].as_str().unwrap_or_else(|| panic!("{path}: {e}"))
}

/// A names-only entry: I9's reason, and neither a patch nor a count.
#[track_caller]
fn names_only(input: &Value, path: &str, why: &str) {
    let e = entry(input, path);
    assert_eq!(e["content"], "notShown", "{path}: {e}");
    assert_eq!(e["why"], why, "{path}: {e}");
    for key in ["patch", "added", "removed"] {
        assert_eq!(e.get(key), None, "{path}: {e}");
    }
}

/// T-O5-39 (I7, I8, I11): hunks of three context lines with no header, counts from the same hunks, an empty file with none, and bytes as stored.
#[tokio::test]
async fn t39_patches() {
    let w = J::new("t39");
    w.commit(&[
        ("src/parser.rs", lines(100).as_bytes()),
        (".gitattributes", b"* text=auto eol=crlf\n"),
        ("crlf.bin.txt", b"one\r\ntwo\r\n"),
    ]);
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let edited = lines(100)
        .replace("line 20\n", "line twenty\nline more\n")
        .replace("line 60\n", "");
    put(
        &chat,
        &[
            ("src/parser.rs", edited.as_bytes()),
            ("empty.txt", b""),
            ("no-newline.txt", b"one\n-- two\n++ three"),
        ],
    );
    let input = w.input_of(&mut c, &chat).await;
    assert_eq!(
        patch(&input, "src/parser.rs"),
        "@@ -17,7 +17,8 @@ line 16\n line 17\n line 18\n line 19\n-line 20\n+line twenty\n+line more\n line 21\n line 22\n line 23\n@@ -57,7 +58,6 @@ line 56\n line 57\n line 58\n line 59\n-line 60\n line 61\n line 62\n line 63\n"
    );
    let e = entry(&input, "src/parser.rs");
    assert_eq!((&e["added"], &e["removed"]), (&json!(2), &json!(2)));
    assert_eq!(
        *entry(&input, "empty.txt"),
        json!({ "path": "empty.txt", "status": "added", "added": 0, "removed": 0,
            "content": "shown", "patch": "" })
    );
    assert_eq!(
        *entry(&input, "no-newline.txt"),
        json!({ "path": "no-newline.txt", "status": "added", "added": 3, "removed": 0,
            "content": "shown",
            "patch": "@@ -0,0 +1,3 @@\n+one\n+-- two\n+++ three\n\\ No newline at end of file\n" })
    );
}

/// T-O5-39 (I8, K1): a file stored with CRLF line ends is compared as stored, its CRs in the patch.
#[tokio::test]
async fn t39_line_ends_as_stored() {
    let w = J::new("t39c");
    w.commit(&[("crlf.txt", b"one\r\ntwo\r\n")]);
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    put(&chat, &[("crlf.txt", b"one\r\nTWO\r\n")]);
    let input = w.input_of(&mut c, &chat).await;
    assert_eq!(
        patch(&input, "crlf.txt"),
        "@@ -1,2 +1,2 @@\n one\r\n-two\r\n+TWO\r\n"
    );
}

/// T-O5-40 (I8, O5-A14): the clone's attributes hide nothing, and none of its drivers runs.
#[tokio::test]
async fn t40_attributes_decide_nothing() {
    let w = J::new("t40");
    let names = ["src/a.rs", "src/b.rs", "src/c.rs"];
    w.commit(&names.map(|n| (n, &b"one\n"[..])));
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let marker = format!("touch {}; cat", w.at("driver"));
    for key in ["diff.x.textconv", "diff.external", "diff.x.command"] {
        gout(&chat.clone, &["config", key, &marker]);
    }
    gout(&chat.clone, &["config", "diff.noprefix", "true"]);
    gout(&chat.clone, &["config", "diff.context", "0"]);
    put(&chat, &names.map(|n| (n, &b"two\n"[..])));
    let attributes = b"src/** -diff\nsrc/b.rs binary\nsrc/c.rs diff=x\n";
    put(&chat, &[(".gitattributes", attributes)]);
    let input = w.input_of(&mut c, &chat).await;
    for name in names {
        assert_eq!(patch(&input, name), "@@ -1 +1 @@\n-one\n+two\n", "{name}");
    }
    assert!(!w.marked("driver"), "no driver ran");
}

/// T-O5-41, 91 (I8, O5-A14): a path with pathspec magic's characters is only a path, each file has its own patch, and no diff runs for no text file.
#[tokio::test]
async fn t41_paths_are_literal() {
    let w = J::new("t41");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let names = [
        "-rf.txt",
        "a[b] c.txt",
        "ab c.txt",
        "a[b]",
        "@{1}",
        "caf\u{e9} \u{1f600}.txt",
        "'q' $x.txt",
    ];
    for name in names {
        put(&chat, &[(name, format!("held {name}\n").as_bytes())]);
    }
    let input = w.input_of(&mut c, &chat).await;
    for name in names {
        let want = format!("@@ -0,0 +1 @@\n+held {name}\n");
        assert_eq!(patch(&input, name), want, "{name}");
    }

    let chat = w.chat_with(&mut c, &only_criteria()).await;
    put(&chat, &[("x.pem", b"SENT-pem\n"), ("logo.png", b"\0\x01")]);
    let _ = take_object_reads(&chat.clone);
    let input = w.input_of(&mut c, &chat).await;
    names_only(&input, "x.pem", "secret");
    names_only(&input, "logo.png", "binary");
    assert_eq!(take_object_reads(&chat.clone).diffs, 0);
}

/// T-O5-42 (I9, N4, O5-A14): what is listed by name only, and why: secret first, then not a file, then binary.
#[tokio::test]
async fn t42_names_only() {
    let w = J::new("t42");
    w.commit(&[(".env.local", b"SENT-old\n"), ("src/swap.txt", b"text\n")]);
    let target = w.w.base.join("target");
    std::fs::write(&target, "src/a.txt").expect("target");
    let id = gout(
        &w.w.repo,
        &["hash-object", "-w", &target.display().to_string()],
    );
    for link in ["link-gone", "id_rsa"] {
        let info = format!("120000,{id},{link}");
        gout(&w.w.repo, &["update-index", "--add", "--cacheinfo", &info]);
    }
    git(&w.w.repo, &["commit", "-q", "-m", "links"]);
    git(&w.w.repo, &["config", "core.symlinks", "false"]);
    git(&w.w.repo, &["checkout", "-q", "--", "."]);
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let secret = [
        ".env.local",
        "keys/server.pem",
        "deploy/.ssh/config",
        "credentials-prod.json",
        ".git-credentials",
        "a/.AWS/x.txt",
        "x.pem/readme.md",
        "Config/.ENV",
    ];
    for name in secret {
        put(&chat, &[(name, b"SENT-secret\n")]);
    }
    put(&chat, &[("both.pem", b"SENT\0\n")]);
    let big = vec![b'a'; MIB_10 + 1];
    let mut late_nul = vec![b'a'; 9000];
    late_nul.push(0);
    let binary: [(&str, &[u8]); 5] = [
        ("logo.png", b"\x89PNG SENT-bin\0"),
        ("early.txt", b"SENT-bin\0\n"),
        ("latin1.txt", b"caf\xff SENT-bin\n"),
        ("big.txt", &big),
        ("src/swap.txt", b"now\0binary"),
    ];
    put(&chat, &binary);
    let full = format!("{}\n", "b".repeat(1023)).repeat(10 * 1024);
    assert_eq!(full.len(), MIB_10);
    let text: [(&str, &[u8]); 5] = [
        ("full.txt", full.as_bytes()),
        ("late.txt", &late_nul),
        ("src/env.rs", b"x\n"),
        ("docs/pem-format.md", b"x\n"),
        ("environment.txt", b"x\n"),
    ];
    put(&chat, &text);
    for link in ["link-gone", "id_rsa"] {
        std::fs::remove_file(chat.clone.join(link)).expect("remove the link");
    }
    let input = w.input_of(&mut c, &chat).await;
    for name in secret.into_iter().chain(["both.pem", "id_rsa"]) {
        names_only(&input, name, "secret");
    }
    for (name, _) in binary {
        names_only(&input, name, "binary");
    }
    names_only(&input, "link-gone", "notAFile");
    for (name, _) in text {
        let e = entry(&input, name);
        assert_ne!(e.get("added"), None, "{name}: {e}");
        for why in ["secret", "binary", "notAFile"] {
            assert_ne!(e["why"], why, "{name}");
        }
    }
    let raw = &w.asked()[0].raw;
    assert!(!String::from_utf8_lossy(raw).contains("SENT"));
    let log = std::fs::read_to_string(w.d.chat_dir(&chat.id).join("log.jsonl")).expect("log");
    assert!(!log.contains("SENT"));
}

/// T-O5-44 (I9, N4, O5-A14): a secret file's blobs are never read, one over 10 MiB only sized, and each side of the others read once.
#[tokio::test]
async fn t44_blob_reads() {
    let w = J::new("t44");
    w.commit(&[(".env.local", b"SENT-old\n")]);
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let big = vec![b'a'; MIB_10 + 1];
    let full = format!("{}\n", "b".repeat(1023)).repeat(10 * 1024);
    put(
        &chat,
        &[
            (".env.local", b"SENT-new\n"),
            ("big.txt", &big),
            ("full.txt", full.as_bytes()),
            ("src/a.txt", b"a1\nA2\na3\n"),
        ],
    );
    let _ = take_object_reads(&chat.clone);
    w.input_of(&mut c, &chat).await;
    let commit = word(&w.task_finished(&chat)["commit"]);
    let reads = take_object_reads(&chat.clone);
    let read = [
        blob(&chat, &format!("{commit}:full.txt")),
        blob(&chat, &format!("{commit}:src/a.txt")),
        blob(&chat, &format!("{commit}^:src/a.txt")),
    ];
    let big = blob(&chat, &format!("{commit}:big.txt"));
    let sized: BTreeSet<String> = read.iter().cloned().chain([big]).collect();
    let set = |ids: &[String]| ids.iter().cloned().collect::<BTreeSet<_>>();
    assert_eq!(set(&reads.read), set(&read));
    assert_eq!(set(&reads.sized), sized);
    assert_eq!((reads.read.len(), reads.sized.len()), (3, 4), "each once");
    assert_eq!(reads.diffs, 1);
}

/// T-O5-91 (I8): the diff holds only the vetted files: a folder or a secret beside one adds nothing, and a file and a folder that swap names keep a patch each.
#[tokio::test]
async fn t91_only_the_vetted_files() {
    let w = J::new("t91");
    w.commit(&[
        ("a", b"one\n"),
        ("a.d/x.pem", b"SENT-old\n"),
        ("conf/app.txt", b"one\n"),
        ("conf/.env", b"SENT-old\n"),
        ("swap", b"was a file\n"),
        ("back/in.txt", b"was a folder\n"),
    ]);
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    std::fs::remove_file(chat.clone.join("swap")).expect("remove");
    std::fs::remove_dir_all(chat.clone.join("back")).expect("remove");
    put(
        &chat,
        &[
            ("a", b"two\n"),
            ("a.d/x.pem", b"SENT-new\n"),
            ("a.d/logo.bin", b"SENT\0"),
            ("conf/app.txt", b"two\n"),
            ("conf/.env", b"SENT-new\n"),
            ("swap/in.txt", b"is a folder\n"),
            ("back", b"is a file\n"),
        ],
    );
    let input = w.input_of(&mut c, &chat).await;
    for (path, want) in [
        ("a", "@@ -1 +1 @@\n-one\n+two\n"),
        ("conf/app.txt", "@@ -1 +1 @@\n-one\n+two\n"),
        ("swap", "@@ -1 +0,0 @@\n-was a file\n"),
        ("swap/in.txt", "@@ -0,0 +1 @@\n+is a folder\n"),
        ("back", "@@ -0,0 +1 @@\n+is a file\n"),
        ("back/in.txt", "@@ -1 +0,0 @@\n-was a folder\n"),
    ] {
        assert_eq!(patch(&input, path), want, "{path}");
    }
    names_only(&input, "a.d/x.pem", "secret");
    names_only(&input, "a.d/logo.bin", "binary");
    names_only(&input, "conf/.env", "secret");
    assert!(!input.to_string().contains("SENT"), "{input:#}");

    let chat = w.chat_with(&mut c, &only_criteria()).await;
    put(&chat, &[("deep/er/new.txt", b"new\n")]);
    let input = w.input_of(&mut c, &chat).await;
    assert_eq!(paths(&input, "otherChanges"), ["deep/er/new.txt"]);
    assert_eq!(
        patch(&input, "deep/er/new.txt"),
        "@@ -0,0 +1 @@\n+new\n",
        "an added file only"
    );
    let status = gout(&chat.clone, &["status", "--porcelain"]);
    assert_eq!(status, "", "the clone is left as the commit has it");
}

/// T-O5-89 (I8a, N4, P2.3 O4): a held key in a patch goes as its marker, whole, and in no part across I10's cut; the counts stay.
#[tokio::test]
async fn t89_held_keys_are_hidden() {
    let w = J::new("t89");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let key = w.d.key.clone();
    let half = key.len() / 2;
    let header = "@@ -0,0 +1,2 @@\n+".len();
    let across = format!("{}{key}\nafter\n", "z".repeat(6000 - header - half));
    let plain = format!("before\nlet k = \"{key}\";\nafter\n");
    put(
        &chat,
        &[
            ("src/k.rs", plain.as_bytes()),
            ("src/long.rs", across.as_bytes()),
        ],
    );
    let input = w.input_of(&mut c, &chat).await;
    let shown = patch(&input, "src/k.rs");
    let marker = shown
        .strip_prefix("@@ -0,0 +1,3 @@\n+before\n+let k = \"")
        .and_then(|rest| rest.strip_suffix("\";\n+after\n"))
        .unwrap_or_else(|| panic!("{shown}"));
    assert_eq!(marker, REDACTED);
    let e = entry(&input, "src/k.rs");
    assert_eq!((&e["added"], &e["removed"]), (&json!(3), &json!(0)));
    let cut = patch(&input, "src/long.rs");
    let e = entry(&input, "src/long.rs");
    assert_eq!(e["added"], 2, "{e}");
    let whole = format!(
        "@@ -0,0 +1,2 @@\n+{}{REDACTED}\n+after\n",
        "z".repeat(6000 - header - half)
    );
    let kept: String = whole.chars().take(6000).collect();
    let left = whole.chars().count().saturating_sub(6000);
    let want = if left == 0 {
        kept
    } else {
        format!("{kept}[cut {left}]")
    };
    assert_eq!(cut, want, "I10 counts the redacted text");
    let raw = String::from_utf8_lossy(&w.asked()[0].raw).into_owned();
    for part in [&key[..], &key[..half], &key[half..]] {
        assert!(!raw.contains(part), "no part of the key");
    }
    let commit = word(&w.task_finished(&chat)["commit"]);
    let stored = gout(&chat.clone, &["show", &format!("{commit}:src/k.rs")]);
    assert!(stored.contains(&key), "only the judge's copy is changed");
}

/// The run's end when the hook could not gather its input: no request, row or record, one diagnostics line, and a commit.
#[track_caller]
fn not_asked(w: &J, chat: &Chat, diagnosed_before: usize) {
    assert_eq!(w.completion(chat), [could_not_run("transient")]);
    assert_eq!((w.asked().len(), w.rows(chat).len()), (0, 0));
    assert_eq!(w.calls_logged(chat).len(), 0);
    let cause = CompletionCause::Transient;
    assert_eq!(w.floor(chat), [CompletionAnswer::CouldNotRun { cause }]);
    let said: Vec<String> = diagnosed(chat)
        .split_off(diagnosed_before)
        .into_iter()
        .filter(|l| l.contains("completion judge"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    w.closes(chat);
}

/// T-O5-90 (I8a, N4): with the held keys unreadable nothing is asked, and the task commits.
#[tokio::test]
async fn t90_the_held_keys_cannot_be_read() {
    let w = J::new("t90");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let keys = w.keys.clone();
    w.seams.after_t1(Some(Box::new(move || keys.fail_next(1))));
    let _ = take_object_reads(&chat.clone);
    let ev = w.task(&mut c, &chat, []).await;
    not_asked(&w, &chat, 0);
    assert_eq!(take_object_reads(&chat.clone), ObjectReads::default());
    w.audit(&chat, &ev);
}

/// T-O5-92 (V6, I8, I9): with the object of a changed file's old side unreadable nothing is asked, and the task commits.
#[tokio::test]
async fn t92_an_object_cannot_be_read() {
    let w = J::new("t92");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let id = blob(&chat, "HEAD:src/a.txt");
    let object = chat
        .clone
        .join(".git/objects")
        .join(&id[..2])
        .join(&id[2..]);
    let hidden = w.w.base.join("hidden");
    let records = w.d.chat_dir(&chat.id).join("messages.jsonl");
    w.seams.after_t1(Some(Box::new(move || {
        std::fs::rename(&object, &hidden).expect("hide the object");
        let (object, hidden, records) = (object.clone(), hidden.clone(), records.clone());
        std::thread::spawn(move || back_after_the_run(&object, &hidden, &records));
    })));
    let ev = w.task(&mut c, &chat, []).await;
    not_asked(&w, &chat, 0);
    w.audit(&chat, &ev);
}

/// Puts the object back once the run has ended, before the commit's own diff needs it.
fn back_after_the_run(object: &Path, hidden: &Path, records: &Path) {
    let ended = || {
        std::fs::read_to_string(records).is_ok_and(|text| text.contains(r#""type":"gateFinished""#))
    };
    let deadline = Instant::now() + Duration::from_mins(1);
    while !ended() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    std::fs::rename(hidden, object).expect("bring it back");
}

/// T-O5-93 (V6, I2): with the task's records unreadable nothing is asked, and the task commits.
#[tokio::test]
async fn t93_the_records_cannot_be_read() {
    let w = J::new("t93");
    let mut c = w.d.client().await;
    let chat = w.chat_with(&mut c, &only_criteria()).await;
    let file = w.d.chat_dir(&chat.id).join("messages.jsonl");
    let at = file.clone();
    w.seams
        .after_t1(Some(Box::new(move || first_byte(&at, b"x"))));
    w.begin(&mut c, &chat, vec![edit(), fin("x")]).await;
    let closed = || !trecs(&w.d, &chat.id, "finished").is_empty();
    let mut ev = w.until(&mut c, &chat, closed).await;
    first_byte(&file, b"{");
    ev.extend(w.rest(&mut c, &chat).await);
    not_asked(&w, &chat, 0);
    w.audit(&chat, &ev);
}

/// Writes over the file's first byte, which makes its first record one or none.
fn first_byte(file: &Path, byte: &[u8]) {
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .open(file)
        .expect("records");
    f.write_all(byte).expect("write");
}
