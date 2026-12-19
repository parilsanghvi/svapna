//! Which ignored files are copied, and in what order: T-O2-08 to 11, 14, 15, 67, library half.

use serde_json::json;
use svapna_protocol::CopySkipReason;

use crate::w::*;

const MODULES: [&str; 2] = ["node_modules", "packages/a/node_modules"];

/// T-O2-08, 67: listed files arrive byte for byte, stay ignored and uncommitted, survive a discard, and the checkout is only read (I1, I2, I5, I11, N3, N11).
#[test]
fn t08_basic_copy() {
    let w = W::new("t08");
    let before = snap(&w.lab.repo);
    let done = w.copy(&[".env", "node_modules/", ".venv/**"]);
    let clone = done.clone();
    let items = [
        ".env",
        "config/.env",
        "node_modules",
        "packages/a/node_modules",
        ".venv",
    ];
    assert_eq!(done.items(), items);
    let report = done.ignored();
    assert_eq!((report.copied, &report.skipped), (75, &Vec::new()));
    assert_eq!((report.cap_skipped, report.more), (0, 0));
    assert!(!report.held && !report.timed_out && !report.list_failed);
    let (ours, theirs) = (files(&w.lab.repo), files(&clone));
    let copied = || theirs.keys().filter(|p| items.iter().any(|i| below(p, i)));
    assert_eq!(copied().count(), 75);
    for path in copied() {
        assert_eq!(theirs[path], ours[path], "{path}");
    }
    for item in items {
        w.lab
            .hg(&clone, &["check-ignore", "-q", "--no-index", item]);
    }
    assert_eq!(done.rec.baseline_commit, done.rec.base_commit);
    put(&clone, "src/app.js", "the agent\n");
    let start = done.rec.baseline_commit.as_deref();
    let task = w.lab.commit(&done.chat, start, "task").expect("commit");
    assert_eq!(task.flags, []);
    put(&clone, "src/app.js", "again\n");
    let commit = task.commit.as_deref();
    w.lab.discard(&done.chat, commit).expect("discard");
    w.no_secret_object(&clone);
    let after = files(&clone);
    for path in copied() {
        assert_eq!(after[path], ours[path], "{path} after a discard");
    }
    same_snap(&before, &snap(&w.lab.repo), "the checkout");
}

fn below(path: &str, item: &str) -> bool {
    let rest = path.strip_prefix(item);
    rest.is_some_and(|r| r.is_empty() || r.starts_with('/'))
}

/// T-O2-09, 10: what each kind of entry selects among git's listed entries; a wholly ignored folder only when the entry covers all of it (I2, I3, SQ1, the PR1 rulings).
#[test]
fn t10_selected_items() {
    let w = W::new("t10");
    w.lab.put("node_modules/foo/a.js", "a\n");
    w.lab.put("node_modules/foo/deep/b.js", "b\n");
    w.lab.put("vendor/keep.txt", "keep\n");
    w.lab.hg(&w.lab.repo, &["add", "vendor/keep.txt"]);
    w.lab.hg(&w.lab.repo, &["commit", "-q", "-m", "vendor"]);
    w.lab.put("vendor/node_modules/x.js", "x\n");
    let vendor = "vendor/node_modules";
    let every = [MODULES[0], MODULES[1], vendor];
    for (globs, want) in [
        (&[".env"][..], &[".env", "config/.env"][..]),
        (&["NODE_MODULES/"], &every),
        (&["node_modules"], &every),
        (&["**/node_modules/**"], &every),
        (&["node_modules/**"], &every[..1]),
        (&["node_modules/*"], &every[..1]),
        (&["/node_modules"], &every[..1]),
        (
            &["scripts/local.sh", "edit.swp"],
            &["scripts/local.sh", "edit.swp"],
        ),
        (&["ignored-dir/"], &["ignored-dir"]),
        (&["**/ignored-dir/**"], &["ignored-dir"]),
        (
            &[
                "ignored-dir/x.txt",
                "node_modules/foo/**",
                "node_modules/*.js",
                "node_modules/*/",
                "node_modules/*/**",
                "nomatch/",
                "vendor/keep.txt",
            ],
            &[],
        ),
    ] {
        let done = w.copy(globs);
        assert_eq!(done.items(), want, "{globs:?}");
        assert!(done.ignored().skipped.is_empty(), "{globs:?}");
        assert_eq!(w.file(&done.chat)["v"], 2, "{globs:?}");
    }
}

/// T-O2-10: `**`, `**/` and a lone `*` take every ignored entry, files at the root included, and never a `.git` folder of any spelling (I2, N2, AGY 6).
#[test]
fn t10_everything() {
    let w = W::new("t10all");
    w.lab
        .put("ignored-dir/sub/.git/HEAD", "ref: refs/heads/x\n");
    w.lab.put("ignored-dir/sub/in.txt", "nested\n");
    w.lab
        .put("ignored-dir/data/.Git/HEAD", "ref: refs/heads/y\n");
    w.lab.put("ignored-dir/data/d.txt", "d\n");
    let shape_of = |done: &Done| {
        let git = snap(&done.clone().join(".git"));
        let names = git.into_keys().filter(|k| !k.starts_with("objects"));
        let names = names.map(|k| k.replace(done.chat.short(), "short"));
        names.collect::<Vec<_>>()
    };
    let plain = shape_of(&w.copy(&["nomatch/"]));
    for glob in ["**", "**/", "*"] {
        let done = w.copy(&[glob]);
        let items = [
            ".env",
            ".npmrc",
            ".ssh",
            ".venv",
            "config",
            "debug.log",
            "edit.swp",
            "ignored-dir",
            "key.pem",
            "node_modules",
            "packages",
            "scripts/local.sh",
        ];
        assert_eq!(done.items(), items, "{glob}");
        assert_eq!(
            done.skips(),
            [
                ("ignored-dir/data", CopySkipReason::NestedRepo),
                ("ignored-dir/sub", CopySkipReason::NestedRepo),
            ]
        );
        let inner = snap(&done.clone().join("ignored-dir"));
        let names: Vec<&String> = inner.keys().collect();
        assert_eq!(names, [".env", "x.txt"], "{glob}");
        assert_eq!(shape_of(&done), plain, "{glob}: the clone's .git");
    }
}

/// T-O2-11: the list's order, then byte order of the paths; an item two entries match is taken once, under the first; two runs are the same (I8, K2-5).
#[test]
fn t11_order() {
    let w = W::new("t11");
    for dir in [
        "t-b/x/1",
        "t-a/1",
        "t-B2/1",
        "t-\u{e9}/1",
        "t-z/1",
        "q/t-a/1",
    ] {
        w.lab.put(dir, "1\n");
    }
    let globs = ["t-z/", "t-b/", "t-a/", "**/t-*/**", "t-b/**"];
    let want = ["t-z", "t-b", "q/t-a", "t-a", "t-B2", "t-\u{e9}"];
    let (one, two) = (w.copy(&globs), w.copy(&globs));
    assert_eq!(one.items(), want);
    assert_eq!(one.rec.copied_items, two.rec.copied_items);
    assert_eq!(one.ignored(), two.ignored());
}

/// T-O2-14: listed secret-named files are copied without a `secret` skip; the same names untracked and not ignored stay out of the clone (I5, Q1).
#[test]
fn t14_listed_secrets() {
    let w = W::new("t14");
    w.lab.put(".env.local", "SECRET-LOCAL-1\n");
    w.lab.put("local.key", "SECRET-LOCAL-2\n");
    let globs = [
        ".env",
        ".npmrc",
        "*.pem",
        ".ssh/",
        ".env.local",
        "local.key",
    ];
    let done = w.copy(&globs);
    let clone = done.clone();
    let items = [".env", "config/.env", ".npmrc", "key.pem", ".ssh"];
    assert_eq!(done.items(), items);
    assert_eq!(done.ignored().skipped.len(), 0);
    let report = done.rec.report.as_ref().expect("report");
    let mut main: Vec<_> = report.skipped.iter().map(bare).collect();
    main.sort_unstable_by_key(|s| s.0);
    let secret = CopySkipReason::Secret;
    assert_eq!(main, [(".env.local", secret), ("local.key", secret)]);
    for name in [".env.local", "local.key"] {
        assert!(!clone.join(name).exists(), "{name}");
    }
    assert_eq!(read(&clone.join(".npmrc")), NPMRC.as_bytes());
    w.no_secret_object(&clone);
}

/// T-O2-15: a file the clone would not ignore is skipped; a folder ignored only by its own `.gitignore` is copied whole with it; one call per item (I6, O2-T1, SQ10).
#[test]
fn t15_not_ignored_in_the_clone() {
    let w = W::new("t15");
    let r = &w.lab.repo;
    let mut ignore = String::from_utf8(read(&r.join(".gitignore"))).expect("utf-8");
    ignore.push_str("sub/.gitignore\n");
    w.lab.put(".gitignore", ignore);
    w.lab.put("sub/a.txt", "a\n");
    w.lab.hg(r, &["add", "-A"]);
    w.lab.hg(r, &["commit", "-q", "-m", "sub"]);
    w.lab.put("sub/.gitignore", "gen.txt\ngen-dir/\n");
    w.lab.put("sub/gen.txt", "gen\n");
    w.fill("sub/gen-dir", 3, 1);
    w.lab
        .put(".pytest_cache/.gitignore", "# made by pytest\n*\n");
    w.lab.put(".pytest_cache/v/cache/x", "x\n");
    w.lab.put(".venv2/.gitignore", "*\n");
    w.lab.put(".venv2/lib/site.py", "s\n");
    w.lab.put(".half/.gitignore", "*\n!seen.txt\n");
    w.lab.put(".half/deep/y", "y\n");
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let done = w.copy_in(&env, &["sub/gen.txt", ".env", "sub/gen-dir/"]);
    assert_eq!(done.items(), [".env", "config/.env"]);
    let no = CopySkipReason::NotIgnored;
    let want = [
        ("sub/gen.txt", no),
        ("sub/gen-dir/00000", no),
        ("sub/gen-dir/00001", no),
        ("sub/gen-dir/00002", no),
    ];
    assert_eq!(done.skips(), want);
    assert!(!done.clone().join("sub/gen-dir").exists());
    let asked = calls(&spy, "check-ignore");
    assert_eq!(asked.len(), 4, "{asked:?}");
    assert!(asked.iter().all(|c| c.contains("--stdin")), "{asked:?}");
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let done = w.copy_in(
        &env,
        &[".pytest_cache/", ".venv2/", ".half/", "node_modules/"],
    );
    let items = [".pytest_cache", ".venv2", ".half", MODULES[0], MODULES[1]];
    assert_eq!(done.items(), items);
    assert_eq!(done.ignored().skipped.len(), 0);
    assert_eq!(calls(&spy, "check-ignore").len(), 5);
    put(&done.clone(), "src/app.js", "the agent\n");
    let start = done.rec.baseline_commit.as_deref();
    let task = w.lab.commit(&done.chat, start, "task").expect("commit");
    let changed: Vec<&str> = task.changed.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(changed, ["src/app.js"]);
}
