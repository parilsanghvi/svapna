//! `list` (P1.4 A8, R1, R2, G7, G8, H17, H18, H22 to H24, H36):
//! T-P1.4-91 to 101.

use serde_json::json;

use crate::fixture::{Root, git, unique};
use crate::support::{T, context, listed, obj};

fn list_in(root: &Root, folder: &str, args: &serde_json::Value) -> Vec<String> {
    let home = Root::new("list-home");
    let ctx = context(&root.path.join(folder), &home.path, None);
    listed(&svapna_agent::tools::run(&ctx, "list", &obj(args)))
}

/// T-P1.4-91 (H24): recursive, folder-relative, forward slashes, folders
/// with `/`, sorted component by component with case folding.
#[test]
fn t91_format_and_sort() {
    let root = Root::new("t91");
    for rel in [
        "f/b.txt",
        "f/A.txt",
        "f/C/x.txt",
        "f/a/y.txt",
        "f/日本語.txt",
        "f/with space.md",
        "f/Émile.md",
    ] {
        root.write(rel, "x");
    }
    let got = list_in(&root, "f", &json!({}));
    assert_eq!(
        got,
        [
            "a/",
            "a/y.txt",
            "A.txt",
            "b.txt",
            "C/",
            "C/x.txt",
            "with space.md",
            "Émile.md",
            "日本語.txt"
        ]
    );
}

/// T-P1.4-92 (H36): `path` lists below a folder, folder-relative; a file
/// is an error.
#[test]
fn t92_path_argument() {
    let t = T::new("t92");
    assert_eq!(
        listed(&t.list(&json!({ "path": "src" }))),
        ["src/lib.rs", "src/main.rs"]
    );
    let file = t.list(&json!({ "path": "README.md" }));
    assert!(
        !file.ok && file.model_text.contains("is a file"),
        "{}",
        file.model_text
    );
}

/// T-P1.4-93 (H23): `glob` shows matching files and their ancestor folders.
#[test]
fn t93_glob() {
    let t = T::new("t93");
    assert_eq!(
        listed(&t.list(&json!({ "glob": "*.RS" }))),
        ["src/", "src/lib.rs", "src/main.rs"]
    );
    assert_eq!(
        listed(&t.list(&json!({ "glob": "src/**/*.rs" }))),
        ["src/", "src/lib.rs", "src/main.rs"]
    );
    assert_eq!(
        listed(&t.list(&json!({ "glob": "**/ci.yml" }))),
        [".github/", ".github/workflows/", ".github/workflows/ci.yml"]
    );
    // R1 does not say what an odd glob does; it must not panic, and if it
    // is accepted it must not list everything.
    let odd = t.list(&json!({ "glob": "[" }));
    assert!(
        !odd.ok || crate::support::listed(&odd).is_empty(),
        "{}",
        odd.model_text
    );
}

/// T-P1.4-94 (H23): `maxEntries`, the cap note, folders counted.
#[test]
fn t94_max_entries() {
    let root = Root::new("t94");
    for n in 0..600 {
        root.write(&format!("many/f{n:04}.txt"), "x");
    }
    let home = Root::new("t94-home");
    let ctx = context(&root.path.join("many"), &home.path, None);
    let run = |args: serde_json::Value| svapna_agent::tools::run(&ctx, "list", &obj(&args));
    let r = run(json!({}));
    assert_eq!(listed(&r).len(), 500);
    assert_eq!(listed(&r)[499], "f0499.txt");
    assert!(
        r.model_text.contains("stopped at maxEntries = 500")
            && r.model_text.contains("Narrow path or glob"),
        "{}",
        r.model_text
    );
    assert_eq!(listed(&run(json!({ "maxEntries": 1 }))), ["f0000.txt"]);
    assert_eq!(listed(&run(json!({ "maxEntries": 2000 }))).len(), 600);
    let dirs = Root::new("t94b");
    for d in ["d1", "d2", "d3"] {
        dirs.write(&format!("x/{d}/a"), "x");
        dirs.write(&format!("x/{d}/b"), "x");
    }
    assert_eq!(
        list_in(&dirs, "x", &json!({ "maxEntries": 4 })),
        ["d1/", "d1/a", "d1/b", "d2/"]
    );
}

fn git_fixture(label: &str) -> T {
    let t = T::new(label);
    git(&t.f.repo, &["init", "-q"]);
    t.f.write(".gitignore", "*.log\nbuild/\n!keep.log\n");
    t.f.write("sub/.gitignore", "local.txt\n");
    t.f.write(".git/info/exclude", "excluded.txt\n");
    for rel in [
        "a.log",
        "keep.log",
        "build/out.o",
        "sub/local.txt",
        "sub/kept.txt",
        "excluded.txt",
    ] {
        t.f.write(rel, "IGNORED-OR-NOT");
    }
    git(&t.f.repo, &["add", "-A"]);
    git(&t.f.repo, &["commit", "-q", "-m", "init"]);
    t
}

/// T-P1.4-95 and 98 (R2): ignore rules in a git repo; `.git/` always
/// skipped; dotfiles shown; `includeIgnored` turns rules off.
#[test]
fn t95_t98_git_ignore_rules() {
    let t = git_fixture("t95");
    let lines = listed(&t.list(&json!({ "maxEntries": 2000 })));
    for hidden in [
        "a.log",
        "build/",
        "build/out.o",
        "sub/local.txt",
        "excluded.txt",
    ] {
        assert!(!lines.contains(&hidden.to_owned()), "{hidden}: {lines:?}");
    }
    for shown in [
        "keep.log",
        "sub/kept.txt",
        ".github/",
        ".editorconfig",
        ".gitignore",
    ] {
        assert!(lines.contains(&shown.to_owned()), "{shown}: {lines:?}");
    }
    assert!(!lines.iter().any(|l| l.starts_with(".git/")), "{lines:?}");
    let all = listed(&t.list(&json!({ "maxEntries": 2000, "includeIgnored": true })));
    for shown in ["a.log", "build/", "sub/local.txt", "excluded.txt"] {
        assert!(all.contains(&shown.to_owned()), "{shown}: {all:?}");
    }
    assert!(!all.iter().any(|l| l.starts_with(".git/")), "{all:?}");
    let hits = crate::support::matches(&t.search(&json!({ "pattern": "IGNORED-OR-NOT" })));
    assert_eq!(hits.len(), 2, "{hits:?}");
    let all_hits = crate::support::matches(
        &t.search(&json!({ "pattern": "IGNORED-OR-NOT", "includeIgnored": true })),
    );
    assert_eq!(all_hits.len(), 6, "{all_hits:?}");
}

/// T-P1.4-96 (H22): the global excludes file, given as an input.
#[test]
fn t96_global_excludes() {
    let mut t = git_fixture("t96");
    let excludes_dir = Root::new("t96-excludes");
    let canary = format!("EXCLUDES-CANARY-{}", unique());
    let excludes = excludes_dir.write("ignore", format!("# {canary}\n*.secretlog\n"));
    t.f.write("x.secretlog", "x");
    let plain = listed(&t.list(&json!({})));
    assert!(plain.contains(&"x.secretlog".to_owned()), "{plain:?}");
    t.refresh(Some(excludes));
    let run = t.list(&json!({}));
    assert!(
        !listed(&run).contains(&"x.secretlog".to_owned()),
        "{}",
        run.model_text
    );
    assert!(!run.model_text.contains(&canary));
    assert!(
        listed(&t.list(&json!({ "includeIgnored": true }))).contains(&"x.secretlog".to_owned())
    );
}

/// T-P1.4-97 and 107 (R2, G8): `.gitignore` alone outside git; a parent
/// repo's rules apply to a subfolder chat, and never reach the result.
#[test]
fn t97_t107_non_git_and_parent_rules() {
    let t = T::new("t97");
    t.f.write(".gitignore", "*.tmp\n");
    t.f.write("x.tmp", "x");
    let lines = listed(&t.list(&json!({})));
    assert!(!lines.contains(&"x.tmp".to_owned()), "{lines:?}");
    let repo = Root::new("t97b");
    git(&repo.path, &["init", "-q"]);
    let canary = format!("IGNORE-CANARY-{}", unique());
    repo.write(".gitignore", format!("# {canary}\n*.log\n"));
    repo.write(".git/info/exclude", format!("# {canary}\nexcl.txt\n"));
    repo.write("sub/a.log", "x");
    repo.write("sub/excl.txt", "x");
    repo.write("sub/b.txt", "x");
    let home = Root::new("t97b-home");
    let ctx = context(&repo.path.join("sub"), &home.path, None);
    let run = svapna_agent::tools::run(&ctx, "list", &obj(&json!({})));
    assert_eq!(listed(&run), ["b.txt"]);
    let s = svapna_agent::tools::run(&ctx, "search", &obj(&json!({ "pattern": "." })));
    for text in [&run.model_text, &run.full_text, &s.model_text, &s.full_text] {
        assert!(!text.contains(&canary));
    }
}

/// T-P1.4-100: an empty folder, a deep path past 260 characters, odd names.
#[test]
fn t100_odd_names_and_deep_paths() {
    let t = T::new("t100");
    t.f.root.dir("repo/empty");
    let deep: String = (0..12)
        .map(|i| format!("deep-folder-name-{i:02}/"))
        .collect();
    let deep_file = format!("{deep}leaf.txt");
    t.f.write(&deep_file, "DEEP-TEXT\n");
    assert!(t.f.at(&deep_file).display().to_string().len() > 260);
    for name in ["a#b.txt", "50%.txt", "[x].txt", "it's.txt", "😀.txt"] {
        t.f.write(name, "x");
    }
    let lines = listed(&t.list(&json!({ "maxEntries": 2000 })));
    for want in [
        "empty/",
        deep_file.as_str(),
        "a#b.txt",
        "50%.txt",
        "[x].txt",
        "it's.txt",
        "😀.txt",
    ] {
        assert!(lines.contains(&want.to_owned()), "{want}: {lines:?}");
    }
    let deep_read = t.read(&deep_file);
    assert!(
        deep_read.ok,
        "a path over 260 characters: {}",
        deep_read.model_text
    );
    let hits = crate::support::matches(&t.search(&json!({ "pattern": "DEEP-TEXT" })));
    assert_eq!(hits, [format!("{deep_file}:1: DEEP-TEXT")]);
}

/// T-P1.4-101: the 20,000-token cap on `list`.
#[test]
fn t101_list_cap() {
    let root = Root::new("t101");
    let long = "n".repeat(90);
    for n in 0..2000 {
        root.write(&format!("w/{long}{n:04}.txt"), "");
    }
    let home = Root::new("t101-home");
    let ctx = context(&root.path.join("w"), &home.path, None);
    let run = svapna_agent::tools::run(&ctx, "list", &obj(&json!({ "maxEntries": 2000 })));
    assert!(run.model_text.len().div_ceil(3) <= 20_000);
    assert!(
        run.model_text.contains("output capped at 20,000 tokens")
            && run.model_text.contains("Narrow path or glob"),
        "{}",
        &run.model_text[run.model_text.len() - 300..]
    );
    assert!(listed(&run).len() < 2000);
}
