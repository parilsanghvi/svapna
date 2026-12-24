//! The order of a press and its failures: T-i304-37 to 39.

use std::path::PathBuf;

use serde_json::{Value, json};
use svapna_protocol::WorkspaceState;

use crate::m::*;

fn two_and_two(path: &str) -> BringBackKeep {
    if matches!(path, "src/b.txt" | "sub/d.txt") {
        Mine
    } else {
        Svapna
    }
}

/// T-i304-37: everything is ready and stored before the write, the copy moves after it, and `broughtBack` comes last (R1).
#[test]
fn t37_order() {
    let (w, tip, h) = mix("i37");
    let user = [
        ("src/b.txt", b_user()),
        ("src/new.txt", "new by the user\n".to_owned()),
    ];
    let at = |name: &str| w.lab.base().join(name);
    let tasks = svapna_store::layout::tasks_path(&w.lab.home, &w.chat);
    let backups = svapna_store::layout::backups_dir(&w.lab.home);
    let refs = w.clone.join(".git/refs");
    let save = |n: &str| {
        json!([
            { "copy": [p(&tasks), p(&at(&format!("tasks-{n}")))] },
            { "copyTree": [p(&refs), p(&at(&format!("refs-{n}")))] },
            { "copyTree": [p(&backups), p(&at(&format!("backups-{n}")))] },
            { "copyTree": [p(&w.co("src")), p(&at(&format!("src-{n}")))] },
        ])
    };
    let hooks = json!([
        { "sub": "apply", "before": save("write") },
        { "sub": "update-ref", "arg": "refs/heads/", "before": save("move") },
    ]);
    let choices = picks(&h, two_and_two);
    let (o, _) = w.press_hooked(&hooks, &choices);
    is_brought(&o);
    let last = |n: &str| -> Value {
        std::fs::read_to_string(at(&format!("tasks-{n}")))
            .expect("tasks")
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .next_back()
            .expect("a record")
    };
    let started = last("write");
    assert_eq!(started["type"], json!("bringBackStarted"));
    assert_eq!(
        started["paths"],
        json!(["src/a.txt", "src/c.txt", "src/new.txt"])
    );
    let done: Vec<Value> = started["done"]
        .as_array()
        .expect("done")
        .iter()
        .map(|c| c["path"].clone())
        .collect();
    assert_eq!(done, [json!("README.md"), json!("img/logo.png")]);
    assert_eq!(started["choices"], json!(choices));
    let kept = started["keptCommit"]
        .as_str()
        .expect("the kept commit")
        .to_owned();
    let backup = PathBuf::from(started["backup"].as_str().expect("backup"));
    let saved = files_but_git(&at("backups-write").join(backup.file_name().expect("name")));
    for (path, bytes) in user {
        assert_eq!(
            saved.get(&format!("files/{path}")).map(Vec::as_slice),
            Some(bytes.as_bytes()),
            "{path} is backed up before the write"
        );
    }
    for n in ["write", "move"] {
        let refs = files_but_git(&at(&format!("refs-{n}")));
        let own: Vec<String> = refs
            .iter()
            .filter(|(k, _)| !k.starts_with("heads/"))
            .map(|(_, v)| String::from_utf8_lossy(v).trim().to_owned())
            .collect();
        assert_eq!(own, [kept.as_str()], "{n}: one ref of svapna's own");
        let branch: Vec<String> = refs
            .iter()
            .filter(|(k, _)| k.starts_with("heads/"))
            .map(|(_, v)| String::from_utf8_lossy(v).trim().to_owned())
            .collect();
        assert_eq!(
            branch,
            [tip.as_str()],
            "{n}: the branch is at the task commit"
        );
    }
    assert_eq!(last("move")["type"], json!("bringBackStarted"));
    let src = files_but_git(&at("src-move"));
    assert_eq!(src["a.txt"], a_task().as_bytes());
    assert_eq!(src["new.txt"], b"new by svapna\n");
    assert!(!src.contains_key("c.txt"));
    let base = w.is_kept(
        &tip,
        &[("src/b.txt", w.mine("src/b.txt")), ("sub/d.txt", None)],
    );
    assert_eq!(base, kept);
    let kinds = w.kinds();
    assert_eq!(
        kinds[kinds.len() - 2..],
        ["bringBackStarted", "broughtBack"]
    );
}

/// T-i304-38: a failure before anything is stored leaves everything as it was, and the press answers with an error (R2).
fn t38_row(row: &str) {
    let (w, tip, h) = mix(&format!("i38{row}"));
    let choices = picks(&h, two_and_two);
    let (files, tasks, copy) = (w.work_snap(), w.tasks(), w.copy());
    let backups = svapna_store::layout::backups_dir(&w.lab.home);
    let records = svapna_store::layout::tasks_path(&w.lab.home, &w.chat);
    let set_read_only = |on: bool| {
        let mut perms = std::fs::metadata(&records).expect("meta").permissions();
        perms.set_readonly(on);
        std::fs::set_permissions(&records, perms).expect("attributes");
    };
    let mut hooks = json!([]);
    match row {
        "a" => hooks = json!([{ "sub": "commit-tree", "real": false, "exit": 1 }]),
        "b" => {
            let _ = std::fs::remove_dir(&backups);
            std::fs::write(&backups, "in the way").expect("a file there");
        }
        _ => set_read_only(true),
    }
    let spy = w.lab.spy(&json!({ "hooks": hooks }));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let got = w.press_with(&env, &choices);
    match row {
        "b" => rm(&backups),
        "c" => set_read_only(false),
        _ => {}
    }
    assert!(got.is_err(), "{row}: {got:?}");
    assert_eq!(w.tasks(), tasks, "{row}: nothing stored");
    assert_eq!(w.work_snap(), files, "{row}: NOWRITE");
    assert_eq!(w.copy(), copy, "{row}: the private copy");
    w.no_backup_folder(row);
    is_brought(&w.press(&choices));
    w.is_kept(
        &tip,
        &[("src/b.txt", w.mine("src/b.txt")), ("sub/d.txt", None)],
    );
}

rows! { t38_row:
    t38_a_no_commit("a");
    t38_b_no_backup_folder("b");
    t38_c_not_stored("c");
}

/// T-i304-39: a failure while the private copy moves puts the folder and the copy back; a copy that can't be put back is damaged (R2).
fn t39_row(row: &str) {
    let (w, tip, h) = mix(&format!("i39{row}"));
    let choices = picks(&h, two_and_two);
    let before = w.work_snap();
    let mut lock = None;
    let hooks = match row {
        "a" => json!([{ "sub": "update-ref", "arg": "refs/heads/", "real": false, "exit": 1 }]),
        "b" => json!([{ "sub": "checkout-index", "real": false, "exit": 1 }]),
        _ => {
            lock = Some(lock_writes(&w.clone.join("src/b.txt")));
            json!([])
        }
    };
    let (o, _) = w.press_hooked(&hooks, &choices);
    drop(lock);
    let h = held(o);
    assert_eq!((h.reason, h.saved_to), (R::ApplyFailed, None), "{row}");
    assert_eq!(w.work_snap(), before, "{row}: the folder is back");
    assert!(w.recs("broughtBack").is_empty());
    if row == "d" {
        assert_eq!(w.lab.record(&w.chat).state, WorkspaceState::Damaged);
        assert!(w.press_with(&w.lab.env, &choices).is_err());
        return;
    }
    w.copy_at(&tip, row);
    w.is_clash(&w.press(&[]), &[T1], &FOUR, 7, 1);
    is_brought(&w.press(&choices));
}

rows! { t39_row:
    t39_a_branch("a");
    t39_b_files("b");
    t39_d_not_put_back("d");
}
