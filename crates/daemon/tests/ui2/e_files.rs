//! A finished task's files (FL1): U2-36 to 39.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;

use serde_json::{Value, json};
use svapna_protocol::ProjectConfig;

use crate::w::*;

/// FL1's cap.
const MOST: usize = 100;

fn files(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("many/f{i:04}.txt")).collect()
}

fn put(top: &Path, rel: &str, text: &str) {
    let path = top.join(rel);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, text).expect("write");
}

/// The (path, status) pairs of a record's `files`, in their own order.
fn listed(record: &Value) -> Vec<(String, String)> {
    let rows = record["files"].as_array().cloned().unwrap_or_default();
    rows.iter()
        .map(|f| (word(&f["path"]), word(&f["status"])))
        .collect()
}

/// The last closed task's count, list and mirror agree with each other and with its commit; answers the event's list.
#[track_caller]
fn agrees(g: &G, chat: &Chat, at: &str) -> Vec<(String, String)> {
    let done = g.task_finished(chat);
    let shown = listed(&done);
    let more = done.get("filesMore").map(|n| n.as_u64().expect("a count"));
    assert_ne!(more, Some(0), "{at}: {done}");
    assert_ne!(done.get("files"), Some(&json!([])), "{at}: {done}");
    let mirror = trecs(&g.d, &chat.id, "finished").pop().expect("finished");
    let all = listed(&mirror);
    assert_eq!(done["filesChanged"], all.len(), "{at}: the count");
    let rest = usize::try_from(more.unwrap_or(0)).expect("small");
    assert_eq!(shown.len() + rest, all.len(), "{at}: the count");
    assert_eq!(
        shown[..],
        all[..all.len().min(MOST)],
        "{at}: the first ones"
    );
    assert!(
        all.is_sorted_by(|a, b| a.0.as_bytes() < b.0.as_bytes()),
        "{at}: O3 T3's order: {all:?}"
    );
    if let Some(commit) = done["commit"].as_str() {
        let git = changed(&chat.clone, commit);
        let ours: std::collections::BTreeSet<_> = all.iter().cloned().collect();
        assert_eq!(ours, git, "{at}: the commit's own list");
    } else {
        assert_eq!(all, [], "{at}: a list with no commit");
    }
    assert!(mirror.get("filesMore").is_none(), "{at}: {mirror}");
    shown
}

/// U2-36: none, one, 100, 101 and 1,200 changed files.
#[tokio::test]
async fn u36_the_count_and_the_list() {
    let g = G::new("u36");
    let mut c = g.d.client().await;
    for n in [0, 1, 100, 101, 1_200] {
        let at = format!("{n} files");
        let chat = g.chat(&mut c).await;
        for rel in files(n) {
            put(&chat.clone, &rel, "new\n");
        }
        let ev = g.calls_finish(&mut c, &chat, &["x"], None).await;
        assert_eq!(end_state(&ev)["state"], "finished", "{at}");
        let shown = agrees(&g, &chat, &at);
        let want: Vec<_> = files(n.min(MOST))
            .into_iter()
            .map(|path| (path, "added".to_owned()))
            .collect();
        assert_eq!(shown, want, "{at}");
        let done = g.task_finished(&chat);
        let more = (n > MOST).then(|| json!(n - MOST));
        assert_eq!(done.get("filesMore"), more.as_ref(), "{at}");
        assert_eq!(done["filesChanged"], n, "{at}");
        g.audit(&chat, &ev);
        still(&g, &[&chat]).await;
    }
}

const RTL: &str = "rtl\u{202e}txt.md";

/// Every kind of change of U2-37, made by hand in the clone; answers the ones the commit should have.
fn change_all(g: &G, clone: &Path) -> Vec<(&'static str, &'static str)> {
    let mut want = vec![
        (".gitignore", "modified"),
        ("B.txt", "added"),
        ("a.txt", "added"),
        ("it's.txt", "added"),
        ("src/a.txt", "modified"),
        ("src/gone.txt", "deleted"),
        ("src/moved.txt", "added"),
        ("src/old name.txt", "deleted"),
        ("with space.txt", "added"),
        (RTL, "added"),
        ("é.txt", "added"),
    ];
    for rel in ["B.txt", "a.txt", "it's.txt", "with space.txt", RTL, "é.txt"] {
        put(clone, rel, "new\n");
    }
    put(clone, "src/a.txt", "a1\nA2\na3\n");
    put(clone, "src/b.txt", "b1\nb2\n");
    put(clone, ".gitignore", "build/\n");
    let src = clone.join("src");
    std::fs::remove_file(src.join("gone.txt")).expect("gone");
    std::fs::rename(src.join("old name.txt"), src.join("moved.txt")).expect("moved");

    let nested = clone.join("nested");
    put(&nested, "in.txt", "nested\n");
    gout(&nested, &["init", "-q"]);
    gout(&nested, &["add", "-A"]);
    gout(&nested, &["commit", "-q", "-m", "n"]);
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(clone.join("joined"))
        .arg(&g.w.victim)
        .output()
        .expect("mklink");
    assert!(made.status.success(), "{made:?}");
    want.sort_by_key(|(path, _)| path.as_bytes().to_vec());
    want
}

const TURNED: &str = "src/turned.txt";

/// Turns a file into a link, where this machine lets a test make one.
fn turn(clone: &Path) -> bool {
    let link = clone.join(TURNED);
    std::fs::remove_file(&link).expect("the file");
    if std::os::windows::fs::symlink_file("a.txt", &link).is_ok() {
        return true;
    }
    println!("SKIPPED the link row: this machine can't make one");
    put(clone, TURNED, "turned\n");
    false
}

/// U2-37: the list is the commit's own, with exact names in byte order: a rename is two rows, and a no-op edit, a nested repository, a junction and a copied ignored file aren't in it.
#[tokio::test]
async fn u37_what_it_lists() {
    let g = G::new("u37");
    for rel in ["src/gone.txt", "src/old name.txt", TURNED] {
        let text = if rel == TURNED {
            "turned\n".to_owned()
        } else {
            format!("{rel} has its own words\n").repeat(5)
        };
        put(&g.w.repo, rel, &text);
    }
    git(&g.w.repo, &["add", "-A"]);
    git(&g.w.repo, &["commit", "-q", "-m", "more"]);
    put(&g.w.repo, "local.log", "ignored\n");
    let mut c = g.d.client().await;
    let first = g.chat(&mut c).await;
    let config = ProjectConfig {
        copy_ignored: vec!["*.log".to_owned()],
        ..cfg(vec![], vec![])
    };
    g.set(&mut c, &first, &config).await;
    let chat = g.chat(&mut c).await;
    let copied = chat.clone.join("local.log");
    assert!(copied.exists(), "the ignored file was copied in");
    let want: Vec<_> = change_all(&g, &chat.clone)
        .into_iter()
        .map(|(path, status)| (path.to_owned(), status.to_owned()))
        .collect();
    let turned = turn(&chat.clone);
    let ev = g.calls_finish(&mut c, &chat, &["x"], None).await;
    assert_eq!(end_state(&ev)["state"], "finished", "{ev:#?}");
    let (links, rest): (Vec<_>, Vec<_>) = agrees(&g, &chat, "every change")
        .into_iter()
        .partition(|(path, _)| path == TURNED);
    assert!(turned || links.is_empty(), "{links:?}");
    assert_eq!(rest, want);
    assert!(g.w.victim.join("v.txt").exists());
    let _ = std::fs::remove_dir(chat.clone.join("joined"));
}

/// U2-37: a changed file another program holds open is listed when it can be read; when it can't, either it is in no list and no commit, or the task stays open until it is let go.
#[tokio::test]
async fn u37_a_file_held_open() {
    const SHARE_READ: u32 = 1;
    let g = G::new("u37h");
    let mut c = g.d.client().await;
    let held = ("held.txt".to_owned(), "added".to_owned());
    let hold = |chat: &Chat, share: u32| {
        put(&chat.clone, "held.txt", "held\n");
        put(&chat.clone, "free.txt", "free\n");
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(share)
            .open(chat.clone.join("held.txt"))
            .expect("hold")
    };

    let chat = g.chat(&mut c).await;
    let file = hold(&chat, SHARE_READ);
    g.calls_finish(&mut c, &chat, &["x"], None).await;
    assert!(agrees(&g, &chat, "read shared").contains(&held));
    drop(file);

    let chat = g.chat(&mut c).await;
    let file = hold(&chat, 0);
    g.d.tt.route(|request| {
        let calls = request["contents"].as_array().map_or(0, Vec::len);
        let result = last_text(request).is_empty() && calls > 1;
        Some(if result { say("it failed") } else { fin("x") })
    });
    g.go(&mut c, &chat).await;
    idle(&mut c, &chat.id).await;
    let closed = !recs(&g.d, &chat.id, "taskFinished").is_empty();
    if closed {
        assert!(!agrees(&g, &chat, "nothing shared").contains(&held));
    }
    drop(file);
    g.go(&mut c, &chat).await;
    idle(&mut c, &chat.id).await;
    let seen = recs(&g.d, &chat.id, "taskFinished").len();
    assert_eq!(seen, 1 + usize::from(closed));
    assert!(agrees(&g, &chat, "let go").contains(&held));
}

/// U2-38: each way of closing a task that commits lists its files, a check's own change included.
#[tokio::test]
async fn u38_every_way_of_closing() {
    let g = G::new("u38");
    let mut c = g.d.client().await;
    let made = ("made.txt".to_owned(), "added".to_owned());
    let edited = ("src/a.txt".to_owned(), "modified".to_owned());
    let edit = || calls(&[ed("src/a.txt", "a2", "A2")]);
    unreminded(&g);
    let makes = ck("makes", "echo made > made.txt");
    for way in [
        "finish_task",
        "a passed gate",
        "task.markDone",
        "during a gate",
        "anyway",
        "task.close",
        "auto",
    ] {
        let chat = g.chat(&mut c).await;
        let config = match way {
            "a passed gate" => cfg(vec![makes.clone()], vec![]),
            "during a gate" => cfg(vec![makes.clone(), g.wait("w")], vec![]),
            "anyway" => allowing(0, cfg(vec![makes.clone(), fail("lint")], vec![])),
            _ => cfg(vec![], vec![]),
        };
        g.set(&mut c, &chat, &config).await;
        if way == "auto" {
            g.mode(&mut c, &chat, "auto").await;
        }
        let id = json!({ "chatId": chat.id });
        match way {
            "task.markDone" | "task.close" => {
                g.d.tt.push_all([edit(), say("ok")]);
                g.go(&mut c, &chat).await;
                let r = sent(&mut c, way, &id).await;
                assert!(r.get("result").is_some(), "{way}: {r}");
            }
            "during a gate" => {
                g.begin(&mut c, &chat, vec![edit(), fin("x")]).await;
                g.started(&mut c, &chat, "w").await;
                let r = act(&mut c, "markDone", &chat.id).await;
                assert!(r.get("result").is_some(), "{way}: {r}");
            }
            "anyway" => {
                g.task(&mut c, &chat, []).await;
                let r = g.answer_card(&mut c, &chat, "markDone").await;
                assert!(r.get("result").is_some(), "{way}: {r}");
            }
            _ => {
                let ev = g.task(&mut c, &chat, []).await;
                assert_eq!(end_state(&ev)["state"], "finished", "{way}");
            }
        }
        let shown = agrees(&g, &chat, way);
        let checked = matches!(way, "a passed gate" | "during a gate" | "anyway");
        let want = if checked {
            vec![made.clone(), edited.clone()]
        } else {
            vec![edited.clone()]
        };
        assert_eq!(shown, want, "{way}");
        idle(&mut c, &chat.id).await;
    }
}

/// U2-38: a task whose changes net to nothing, and one in a chat that can only read, have no list.
#[tokio::test]
async fn u38_nothing_to_list() {
    let g = G::new("u38n");
    let mut c = g.d.client().await;
    unreminded(&g);
    let chat = g.chat(&mut c).await;
    g.d.tt.push_all([
        calls(&[ed("src/a.txt", "a2", "A2")]),
        calls(&[ed("src/a.txt", "A2", "a2")]),
        fin("x"),
    ]);
    g.go(&mut c, &chat).await;
    assert_eq!(agrees(&g, &chat, "back as it was"), []);
    assert_eq!(g.task_finished(&chat).get("files"), None);

    let (id, project) = new_chat(&mut c, &g.w.plain).await;
    assert_eq!(clone_of(&g.d, &id).await, None);
    let clone = g.w.plain.clone();
    let chat = Chat { id, project, clone };
    g.d.tt.push_all([calls(&[rd("a.txt")]), fin("x")]);
    g.go(&mut c, &chat).await;
    let done = g.task_finished(&chat);
    assert_eq!(done.get("files"), None, "{done}");
    assert_eq!(done.get("filesMore"), None, "{done}");
    assert_eq!(done["filesChanged"], 0, "{done}");
}

/// U2-39: a crash right after `taskFinished` keeps the event's list, and repair writes the full one, as before, into the task's record.
#[tokio::test]
async fn u39_a_crash_after_the_commit_point() {
    let g = G::with("u39", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    for rel in files(MOST + 1) {
        put(&chat.clone, &rel, "new\n");
    }
    g.calls_finish(&mut c, &chat, &["x"], None).await;
    agrees(&g, &chat, "live");
    g.settled(&chat).await;
    let event = g.task_finished(&chat);
    let record = trecs(&g.d, &chat.id, "finished").pop().expect("finished");
    drop(c);
    let at = event["seq"].as_u64().expect("seq");
    let g = g.restart(|home| cut_after(home, &chat.id, at)).await;
    assert_eq!(g.task_finished(&chat), event);
    let repaired = trecs(&g.d, &chat.id, "finished");
    assert_eq!(repaired, [record]);
    assert_eq!(listed(&repaired[0]).len(), MOST + 1);
    agrees(&g, &chat, "repaired");
}
