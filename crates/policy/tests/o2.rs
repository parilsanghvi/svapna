//! O2 repo glob list tests (T-O2-09, 11), written by the test agent from o2-install-copy-tests.md: which entry of the copy list selects a file or a wholly ignored folder.

use svapna_policy::{RepoGlobs, validate_repo_glob};

fn list(entries: &[&str]) -> RepoGlobs {
    let entries: Vec<String> = entries.iter().map(|e| (*e).to_owned()).collect();
    RepoGlobs::new(&entries).expect("a valid list")
}

fn file(entry: &str, path: &str) -> bool {
    list(&[entry]).first_match(path, false).is_some()
}

fn folder(entry: &str, path: &str) -> bool {
    list(&[entry]).first_match(path, true).is_some()
}

/// T-O2-09: a path matched as a file, whatever its letter case, anchored by a leading or middle slash (I3, AGY 5).
#[test]
fn t09_files() {
    for (entry, path, want) in [
        (".env", ".env", true),
        (".env", "config/.env", true),
        (".env", "A/B/.ENV", true),
        (".env", ".env.local", false),
        (".env", "x.env", false),
        ("/.env", ".env", true),
        ("/.env", "config/.env", false),
        ("node_modules/", "node_modules/a.js", true),
        ("node_modules/", "packages/a/node_modules/b/c.js", true),
        ("node_modules/", "node_modules", false),
        ("NODE_MODULES/", "node_modules/a.js", true),
        ("node_modules/**", "node_modules/a.js", true),
        ("node_modules/**", "packages/a/node_modules/b.js", false),
        ("**/node_modules/**", "node_modules/a.js", true),
        ("**/node_modules/**", "packages/a/node_modules/b.js", true),
        (
            r"packages\a\node_modules/",
            "packages/a/node_modules/b.js",
            true,
        ),
        (".venv/**", ".venv/bin/python", true),
        ("*", ".env", true),
        ("*", "config/.env", true),
        ("**", "config/.env", true),
        ("**/", ".env", true),
        ("**/", "config/.env", true),
    ] {
        assert_eq!(file(entry, path), want, "{entry} on {path}");
    }
}

/// T-O2-09: a folder is selected only by an entry that covers every path below it (I2, SQ1, the PR1 rulings).
#[test]
fn t09_folders() {
    for (entry, path, want) in [
        ("build", "build", true),
        ("build", "a/b/BUILD", true),
        ("build/", "build", true),
        ("build/**", "build", true),
        ("**/build/**", "build", true),
        ("**/build/**", "a/build", true),
        ("build/*", "build", true),
        ("build/*", "a/build", false),
        ("a/build/*", "a/build", true),
        ("**/build/*", "a/build", true),
        ("/build", "build", true),
        ("/build", "a/build", false),
        ("a/", "a/build", true),
        ("*", "build", true),
        ("*", "a/build", true),
        ("**", "a/build", true),
        ("**/", "a/build", true),
        ("build/*.txt", "build", false),
        ("build/*/", "build", false),
        ("build/*/**", "build", false),
        ("build/**/x", "build", false),
        ("build/x.txt", "build", false),
        ("build/foo/**", "build", false),
        ("build/?*", "build", false),
        ("build*", "builder", true),
        ("other/*", "build", false),
    ] {
        assert_eq!(folder(entry, path), want, "{entry} on the folder {path}");
    }
}

/// T-O2-11: the first matching entry decides, for a file and for a folder (I8).
#[test]
fn t11_first_entry() {
    let l = list(&["b/", "a/", "**/x/**", "*.pem"]);
    for (path, is_folder, want) in [
        ("b", true, Some(0)),
        ("a", true, Some(1)),
        ("a/x", true, Some(1)),
        ("b/a/x", true, Some(0)),
        ("c/x", true, Some(2)),
        ("c/x/k.pem", false, Some(2)),
        ("k.pem", false, Some(3)),
        ("c", true, None),
        ("k.txt", false, None),
    ] {
        assert_eq!(l.first_match(path, is_folder), want, "{path}");
    }
    assert_eq!(list(&[]).first_match("a", true), None);
}

/// T-O2-09: a path that leaves the clone, or is no plain repo path, matches nothing, not even `**`.
#[test]
fn t09_malformed_paths() {
    for path in ["", "../x", "a/../x", "/x", "C:/x", "a//b"] {
        for is_folder in [false, true] {
            let got = list(&["**", "*"]).first_match(path, is_folder);
            assert_eq!(got, None, "{path:?} folder {is_folder}");
        }
    }
}

/// T-O2-09: one refused entry fails the whole list and is named (O4 I2).
#[test]
fn t09_one_bad_entry() {
    for bad in ["../x", "C:foo", "!x", r"\\srv\x", "~/x", "", "a//b"] {
        assert!(!validate_repo_glob(bad), "{bad:?}");
        let entries = [".env".to_owned(), bad.to_owned()];
        let err = RepoGlobs::new(&entries).expect_err(bad);
        assert_eq!(err.entry, bad);
    }
}
