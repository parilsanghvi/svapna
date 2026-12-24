//! Use svapna's: T-i304-19 to 23.

use std::path::Path;

use serde_json::json;
use svapna_agent::workspace::{self, BringOutcome};

use crate::m::*;

/// T-i304-19: the user's versions are backed up byte for byte, then replaced, and the record says where they are (V1, V5, W4).
#[test]
fn t19_backed_up_then_replaced() {
    let (w, tip, h) = mix("i19");
    let git = w.git_snap();
    let user: Vec<(&str, Vec<u8>)> = ["src/b.txt", "src/c.txt", "src/new.txt"]
        .into_iter()
        .map(|p| (p, read(&w.co(p))))
        .collect();
    let o = w.press(&all(&h, Svapna));
    brought(&w, &o, &[T1], &MIX, Some("main"), &tip);
    for (path, bytes) in &user {
        assert_eq!(w.backed_up(path).as_ref(), Some(bytes), "{path}");
    }
    let rec = w.last("broughtBack");
    assert_eq!(
        rec["replaced"],
        json!(["src/b.txt", "src/c.txt", "src/new.txt"])
    );
    let dir = rec["backupDir"].as_str().expect("backupDir");
    for (path, bytes) in &user {
        assert_eq!(&read(&Path::new(dir).join(path)), bytes, "{path}");
    }
    let date = |field: &str| -> String {
        rec[field]
            .as_str()
            .expect("a time")
            .chars()
            .take(10)
            .collect()
    };
    let days = format!(
        "[int]([datetime]'{}' - [datetime]'{}').TotalDays",
        date("backupUntil"),
        date("at")
    );
    let out = crate::fixture::powershell(&days);
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "30");
    for field in ["kept", "keptHidden", "base", "nothingWritten"] {
        assert!(rec.get(field).is_none(), "{field}");
    }
    same_snap(&git, &w.git_snap(), "19");
    w.copy_at(&tip, "19");
    w.tidy("19");
    let event = json!(o.event().expect("an event"));
    assert_eq!(event["replaced"], rec["replaced"]);
    assert_eq!(event["backupDir"], rec["backupDir"]);
    assert_eq!(event["backupUntil"], rec["backupUntil"]);
    assert_eq!(o.events().len(), 1, "no note");
}

/// T-i304-19 b, c: an empty and a binary version count and are backed up.
#[test]
fn t19_empty_and_binary() {
    let w = world("i19b");
    let tip = w.next(T1, "done", |c| {
        put(c, "src/b.txt", b_task());
        put(c, "img/logo.png", b"\x89PNG\0\r\n by svapna");
    });
    put(&w.lab.repo, "src/b.txt", b"");
    put(&w.lab.repo, "img/logo.png", b"\0\r\r\n\0 by the user");
    let h = held(w.press(&[]));
    is_brought(&w.press(&all(&h, Svapna)));
    assert_eq!(w.backed_up("src/b.txt"), Some(Vec::new()));
    assert_eq!(
        w.backed_up("img/logo.png").as_deref(),
        Some(&b"\0\r\r\n\0 by the user"[..])
    );
    assert_eq!(
        w.last("broughtBack")["replaced"],
        json!(["img/logo.png", "src/b.txt"])
    );
    assert_eq!(read(&w.co("img/logo.png")), w.form(&tip, "img/logo.png"));
}

/// T-i304-19 d: replaced and kept versions stay 29 days and go after 31.
#[test]
fn t19_clean_up() {
    let (w, _, h) = mix("i19d");
    is_brought(&w.press(&picks(&h, |p| if p == "src/b.txt" { Mine } else { Svapna })));
    let root = svapna_store::layout::backups_dir(&w.lab.home);
    let dir = std::fs::read_dir(&root)
        .expect("backups")
        .next()
        .expect("one backup")
        .expect("entry");
    let name = dir.file_name().into_string().expect("name");
    let (made, rest) = name.split_once('-').expect("millis");
    let made: u64 = made.parse().expect("millis");
    let aged = |days: u64| root.join(format!("{}-{rest}", made - days * 24 * 60 * 60 * 1000));
    std::fs::rename(dir.path(), aged(29)).expect("age");
    workspace::sweep_backups(&w.lab.store);
    assert_eq!(read(&aged(29).join("files/src/b.txt")), b_user().as_bytes());
    assert!(aged(29).join("files/src/new.txt").is_file());
    std::fs::rename(aged(29), aged(31)).expect("age");
    workspace::sweep_backups(&w.lab.store);
    assert!(!aged(31).exists());
}

/// T-i304-20: what is written is svapna's version whole, made from the change's own start and never from the user's file (V2, N1).
fn t20_row(row: &str) {
    let long = |n: usize| -> String { (1..=n).map(|i| format!("line {i}\n")).collect() };
    let start = long(40);
    let eol = |t: &str| if row == "c" { crlf(t) } else { t.to_owned() };
    let w = world_with(&format!("i20{row}"), |lab| {
        if row == "c" {
            lab.hg(&lab.repo, &["config", "core.autocrlf", "true"]);
        }
        lab.put("src/a.txt", eol(&start));
        lab.put("src/k.txt", eol("kept\n"));
    });
    let theirs = start.replace("line 3\n", "line 3 by svapna\n");
    let tip = w.next(T1, "done", |c| {
        put(c, "src/a.txt", eol(&theirs));
        put(c, "src/b.txt", b_task());
        put(c, "src/k.txt", eol("kept by svapna\n"));
        put(c, "README.md", "same\n");
    });
    let user = if row == "b" {
        "nothing in common\n".to_owned()
    } else {
        eol(&start.replace("line 30\n", "line 30 by the user\n"))
    };
    put(&w.lab.repo, "src/a.txt", &user);
    put(&w.lab.repo, "src/k.txt", "mine\n");
    put(&w.lab.repo, "README.md", "same\n");
    let h = held(w.press(&[]));
    let (one, two) = (w.lab.base().join("tree1"), w.lab.base().join("tree2"));
    let (base, patch) = (w.lab.base().join("p1"), w.lab.base().join("p2"));
    let hooks = json!([
        { "sub": "apply", "before": [{ "saveTree": p(&one) }, { "saveArg": p(&base) }] },
        { "sub": "apply", "nth": 2, "before": [{ "saveTree": p(&two) }, { "saveArg": p(&patch) }] },
    ]);
    let choices = picks(&h, |p| if p == "src/k.txt" { Mine } else { Svapna });
    let (o, spy) = w.press_hooked(&hooks, &choices);
    is_brought(&o);
    assert_eq!(read(&w.co("src/a.txt")), w.form(&tip, "src/a.txt"), "{row}");
    assert_eq!(read(&w.co("src/a.txt")), eol(&theirs).as_bytes(), "{row}");
    w.safe("src/a.txt", user.as_bytes(), row);
    w.tidy(row);
    let last = if applies(&spy) == 2 {
        (&two, &patch)
    } else {
        (&one, &base)
    };
    assert_eq!(
        read(&last.0.join("src/a.txt")),
        eol(&start).as_bytes(),
        "{row}: the staging copy starts from the change's own preimage"
    );
    let text = String::from_utf8_lossy(&read(last.1)).into_owned();
    for (path, there) in [
        ("src/a.txt", true),
        ("src/b.txt", true),
        ("src/k.txt", false),
        ("README.md", false),
    ] {
        assert_eq!(text.contains(path), there, "{row}: {path} in the patch");
    }
    for dir in [&one, &two] {
        for (path, bytes) in files_but_git(dir) {
            assert_ne!(
                bytes,
                user.as_bytes(),
                "{row}: {path} staged from the user's file"
            );
        }
    }
}

rows! { t20_row:
    t20_a_two_places("a");
    t20_b_nothing_in_common("b");
    t20_c_crlf("c");
}

const NAMES: [&str; 11] = [
    "a b/c d.txt",
    "ünï cødé.md",
    "日本.txt",
    "-rf.txt",
    "--path=x.txt",
    "it's.txt",
    "'q'.txt",
    "[ab].txt",
    "%TEMP%.txt",
    "!x.txt",
    "#y.txt",
];

/// T-i304-21: awkward names are backed up, written and kept as plain names (V1, K2, N1).
fn t21_row(row: &str, keep: BringBackKeep) {
    let w = world_with(&format!("i21{row}"), |lab| {
        lab.hg(&lab.repo, &["config", "core.longpaths", "true"]);
        for n in NAMES.iter().step_by(2) {
            lab.put(n, "start\n");
        }
        lab.put("a.txt", "untouched\n");
    });
    let base = w.lab.repo.display().to_string().len();
    let deep: String = (0..=((300 - base) / 11))
        .map(|i| format!("folder{i:04}/"))
        .collect();
    let long = format!("{deep}f.txt");
    let mut names: Vec<&str> = NAMES.to_vec();
    names.push(&long);
    names.sort_unstable();
    let tip = w.next(T1, "done", |c| {
        for n in &names {
            put(c, n, format!("svapna {n}\n"));
        }
    });
    for n in &names {
        put(&w.lab.repo, n, format!("user {n}\n"));
    }
    let untouched = modified(&w.co("a.txt"));
    let h = held(w.press(&[]));
    assert_eq!(h.paths, s(&names));
    is_brought(&w.press(&all(&h, keep)));
    assert_eq!(modified(&w.co("a.txt")), untouched);
    assert_eq!(read(&w.co("a.txt")), b"untouched\n");
    for n in &names {
        let user = format!("user {n}\n");
        assert_eq!(w.backed_up(n), Some(user.clone().into_bytes()), "{n}");
        let want = if keep == Mine {
            user
        } else {
            format!("svapna {n}\n")
        };
        assert_eq!(read(&w.co(n)), want.as_bytes(), "{n}");
    }
    let rec = w.last("broughtBack");
    if keep == Mine {
        assert_eq!(rec["kept"], json!(names));
        let mine: Vec<(&str, Option<String>)> = names.iter().map(|n| (*n, w.mine(n))).collect();
        w.is_kept(&tip, &mine);
    } else {
        assert_eq!(rec["replaced"], json!(names));
        assert_eq!(rec["paths"], json!(names));
    }
}

rows! { t21_row:
    t21_a_svapna("a", Svapna);
    t21_b_mine("b", Mine);
}

/// T-i304-22 a to c, before anything is placed: a file that changes after the check holds the change again with a fresh list, stored after `bringBackStarted` (V2, R2).
fn t22_before(
    row: &str,
    sub: &str,
    arg: &str,
    now: &[(&str, K)],
    action: impl Fn(&W) -> serde_json::Value,
) {
    let (w, tip, h) = mix(&format!("i22{row}"));
    let hooks = json!([{ "sub": sub, "arg": arg, "after": [action(&w)] }]);
    let before = w.work_snap();
    let (o, _) = w.press_hooked(&hooks, &all(&h, Svapna));
    let mut list: Vec<(&str, K)> = FOUR
        .into_iter()
        .filter(|(p, _)| now.iter().all(|(n, _)| n != p))
        .chain(now.iter().copied())
        .collect();
    list.sort_by_key(|(p, _)| *p);
    let fresh = w.is_clash(&o, &[T1], &list, 7, 1);
    assert!(!fresh.repeat, "{row}: always stored");
    let kinds = w.kinds();
    assert_eq!(
        kinds[kinds.len() - 2..],
        ["bringBackStarted", "bringBackHeld"]
    );
    let after = w.work_snap();
    for (path, bytes) in &before {
        if path != now[0].0 {
            assert_eq!(after.get(path), Some(bytes), "{row}: {path}");
        }
    }
    w.copy_at(&tip, row);
    w.no_backup_folder(row);
    is_brought(&w.press(&all(&fresh, Svapna)));
}

rows! { t22_before:
    t22_a_edited("a", "hash-object", "--path=src/b.txt", &[("src/b.txt", K::Changed)],
        |w| json!({ "append": p(&w.co("src/b.txt")), "text": "late\n" }));
    t22_b_created("b", "hash-object", "--path=src/new.txt", &[("sub/d.txt", K::Changed)],
        |w| json!({ "write": p(&w.co("sub/d.txt")), "text": "late\n" }));
    t22_c_deleted("c", "hash-object", "--path=src/new.txt", &[("src/new.txt", K::Deleted)],
        |w| json!({ "remove": p(&w.co("src/new.txt")) }));
}

/// T-i304-22 a to c, while the write runs: the changed file isn't replaced, every other path goes back, and the newest bytes are kept (V2, Q2, N1).
fn t22_during(row: &str, path: &str, action: impl Fn(&W) -> serde_json::Value) {
    let (w, tip, h) = mix(&format!("i22{row}"));
    let before = w.work_snap();
    let hooks = json!([{ "sub": "apply", "before": [action(&w)] }]);
    let (o, _) = w.press_hooked(&hooks, &all(&h, Svapna));
    let h = held(o);
    assert_eq!(h.reason, R::ApplyFailed, "{row}");
    let after = w.work_snap();
    for (rel, bytes) in &before {
        if rel != path {
            assert_eq!(after.get(rel), Some(bytes), "{row}: {rel} is back");
        }
    }
    if row != "f" {
        let mut newest = before.get(path).cloned().unwrap_or_default();
        newest.extend_from_slice(b"late\n");
        w.safe(path, &newest, row);
    }
    if let Some(bytes) = before.get(path) {
        w.safe(path, bytes, row);
    }
    w.copy_at(&tip, row);
    w.tidy(row);
}

rows! { t22_during:
    t22_a_edited_during("d", "src/b.txt",
        |w| json!({ "append": p(&w.co("src/b.txt")), "text": "late\n" }));
    t22_b_created_during("e", "sub/d.txt",
        |w| json!({ "write": p(&w.co("sub/d.txt")), "text": "late\n" }));
    t22_c_deleted_during("f", "src/new.txt",
        |w| json!({ "remove": p(&w.co("src/new.txt")) }));
}

/// T-i304-22 e: a file that becomes the same as svapna's during the check never gives a list with nothing to choose (P2, R2).
#[test]
fn t22_e_same_during_the_check() {
    for keep in [Mine, Svapna] {
        let w = world("i22s");
        w.next(T1, "done", |c| {
            put(c, "src/b.txt", b_task());
        });
        put(&w.lab.repo, "src/b.txt", b_user());
        let h = held(w.press(&[]));
        let hooks = json!([{ "sub": "hash-object", "arg": "--path=src/b.txt", "after": [
            { "write": p(&w.co("src/b.txt")), "text": b_task() },
        ] }]);
        let (o, _) = w.press_hooked(&hooks, &all(&h, keep));
        assert_eq!(read(&w.co("src/b.txt")), b_task().as_bytes(), "{keep:?}");
        if let BringOutcome::Held(h) = o {
            assert_ne!(h.clashes, Some(Vec::new()), "{keep:?}: nothing to choose");
        }
    }
}

/// T-i304-22 g: a hold because a file changed during the check is stored also when it equals the hold before it; the same hold with nothing changed isn't (R2, R2.2 of P2.8).
#[test]
fn t22_g_the_same_hold_again() {
    for keep in [Mine, Svapna] {
        let w = world("i22g");
        let tip = w.next(T1, "done", |c| {
            put(c, "src/a.txt", a_task());
            put(c, "src/b.txt", b_task());
        });
        put(&w.lab.repo, "src/b.txt", b_user());
        let list = [("src/b.txt", K::Changed)];
        let first = w.is_clash(&w.press(&[]), &[T1], &list, 2, 1);
        put(&w.lab.repo, "src/b.txt", "another version\n");
        let mut now = first.clashes.clone().expect("a list").remove(0);
        now.mine = w.mine("src/b.txt");
        let hooks = json!([{ "sub": "hash-object", "arg": "--stdin-paths", "nth": 1, "after": [
            { "write": p(&w.co("src/b.txt")), "text": b_user() },
        ] }]);
        let (o, _) = w.press_hooked(&hooks, &[choice(&now, keep)]);
        let second = w.is_clash(&o, &[T1], &list, 2, 1);
        assert_eq!(second.clashes, first.clashes, "{keep:?}: the same hold");
        assert!(!second.repeat, "{keep:?}");
        assert_eq!(w.recs("bringBackHeld").len(), 2, "{keep:?}: stored");
        assert!(w.recs("bringBackStarted").is_empty(), "{keep:?}");
        assert_eq!(read(&w.co("src/b.txt")), b_user().as_bytes(), "{keep:?}");
        w.copy_at(&tip, "22g");
        w.no_backup_folder("22g");
        assert!(held(w.press(&[])).repeat, "{keep:?}: nothing changed");
        assert_eq!(w.recs("bringBackHeld").len(), 2, "{keep:?}");
        is_brought(&w.press(&all(&second, keep)));
    }
}

/// T-i304-22 d: a kept file edited during the write keeps its newest bytes; the kept commit has the version that was chosen (K1).
#[test]
fn t22_d_kept_file_edited() {
    let (w, tip, h) = mix("i22k");
    let chosen = w.mine("src/b.txt");
    let hooks = json!([{ "sub": "apply", "before": [
        { "append": p(&w.co("src/b.txt")), "text": "late\n" },
    ] }]);
    let choices = picks(&h, |p| if p == "src/b.txt" { Mine } else { Svapna });
    let (o, _) = w.press_hooked(&hooks, &choices);
    is_brought(&o);
    assert_eq!(read(&w.co("src/b.txt")), (b_user() + "late\n").as_bytes());
    w.is_kept(&tip, &[("src/b.txt", chosen)]);
}

/// T-i304-23: a failed write puts everything back exactly, and the same choices work afterwards (V3, R2, Q2).
fn t23_row(row: &str) {
    let w = world_with(&format!("i23{row}"), |lab| {
        lab.put("zz.txt", "last\n");
    });
    let tip = w.next(T1, "done", |c| {
        mix_task(c);
        put(c, "zz.txt", "last by svapna\n");
    });
    mix_user(&w.lab.repo);
    std::fs::remove_dir(w.co("sub")).expect("rm sub");
    let h = w.is_clash(&w.press(&[]), &[T1], &FOUR, 8, 2);
    let choices = picks(&h, |p| if p == "src/new.txt" { Mine } else { Svapna });
    let b = w.co("src/b.txt");
    if row == "c" {
        let mut perms = std::fs::metadata(&b).expect("meta").permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&b, perms).expect("read only");
    }
    let (before, out) = (w.work_snap(), w.out_snap());
    let away = w.lab.base().join("src-away");
    let lock = (row == "a").then(|| lock_writes(&w.co("zz.txt")));
    let hooks = match row {
        "b" => json!([{ "sub": "apply", "exit": 1 }]),
        "d" => json!([{ "sub": "apply", "before": [
            { "rename": [p(&w.co("src")), p(&away)] },
            { "junction": [p(&w.co("src")), p(&w.out)] },
        ] }]),
        _ => json!([]),
    };
    let (o, _) = w.press_hooked(&hooks, &choices);
    drop(lock);
    if row == "c" && matches!(o, BringOutcome::Brought { .. }) {
        assert_eq!(read(&b), b_task().as_bytes(), "c: written");
        w.safe("src/b.txt", b_user().as_bytes(), row);
        return;
    }
    let h = held(o);
    assert_eq!(h.reason, R::ApplyFailed, "{row}");
    assert_eq!(w.out_snap(), out, "{row}: outside");
    if row == "d" {
        std::fs::remove_dir(w.co("src")).expect("unlink");
        std::fs::rename(&away, w.co("src")).expect("back");
    } else {
        assert!(
            w.backups().keys().all(|k| !k.contains("/current/")),
            "{row}: nothing to save"
        );
    }
    if row == "c" {
        assert!(
            std::fs::metadata(&b)
                .expect("meta")
                .permissions()
                .readonly()
        );
        let mut perms = std::fs::metadata(&b).expect("meta").permissions();
        #[expect(clippy::permissions_set_readonly_false, reason = "Windows only")]
        perms.set_readonly(false);
        std::fs::set_permissions(&b, perms).expect("writable");
    }
    assert_eq!(w.work_snap(), before, "{row}: every byte back");
    assert!(!w.co("sub").exists(), "{row}: the folder is gone again");
    w.tidy(row);
    w.copy_at(&tip, row);
    assert!(w.recs("broughtBack").is_empty());
    w.is_clash(&w.press(&[]), &[T1], &FOUR, 8, 2);
    is_brought(&w.press(&choices));
}

rows! { t23_row:
    t23_a_locked("a");
    t23_b_apply_fails("b");
    t23_c_read_only("c");
    t23_d_junction("d");
}
