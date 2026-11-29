//! Secrets (P1.4 A4, R4, F2, F3, H18 to H21): T-P1.4-53 to 64.

use serde_json::json;
use svapna_agent::tools::paths::{is_secret_file_name, is_secret_folder_name};

use crate::fixture::{F0, Root, short_name, unique};
use crate::support::{T, assert_no_leak, assert_refused, context, listed, matches};

const SECRET_FILES: &[&str] = &[
    ".env",
    ".env.local",
    ".env.production",
    ".env.example",
    ".env.sample",
    ".env.template",
    "server.pem",
    "tls.key",
    ".key",
    "cert.pfx",
    "cert.p12",
    "putty.ppk",
    "id_rsa",
    "id_rsa.pub",
    "id_rsa_old",
    "id_ed25519",
    "id_ed25519.pub",
    "id_ecdsa",
    "id_ecdsa_sk",
    "vault.kdbx",
    ".npmrc",
    ".pypirc",
    ".netrc",
    "_netrc",
    ".git-credentials",
    "credentials.json",
    "credentials-prod.json",
    "release.keystore",
    ".envrc",
];

const NEAR_MISSES: &[&str] = &[
    "env",
    "my.env",
    "x.env",
    "environment.ts",
    "keys.txt",
    "foo.key.txt",
    "pem.md",
    "my_id_rsa",
    "credentials.yaml",
    "credential.json",
    "x.keystore.bak",
    "netrc.md",
    "ssh/config",
    ".sshd/x",
    ".aws-notes/x",
    "aws/x",
    "gnupg/x",
];

/// Asserts a file's canary never comes back from any tool, `list` marks it,
/// and `read_file` refuses it.
#[track_caller]
fn assert_secret(t: &T, rel: &str, canary: &str) {
    let run = t.read(rel);
    assert_refused(&run, rel);
    assert_no_leak(&run, canary, rel);
}

/// T-P1.4-53 (matcher table): every R4 file rule, any case, with trailing
/// dots and spaces stripped (H20, H21).
#[test]
fn t53_matcher_table() {
    for name in SECRET_FILES {
        for variant in [
            (*name).to_owned(),
            name.to_uppercase(),
            format!("{name}."),
            format!("{name} "),
            format!("{name} . "),
        ] {
            assert!(is_secret_file_name(&variant), "{variant:?} is not secret");
        }
    }
    for name in NEAR_MISSES {
        let file = name.rsplit('/').next().unwrap_or(name);
        assert!(!is_secret_file_name(file), "{file:?} is secret");
    }
    for folder in [".ssh", ".aws", ".gnupg", ".SSH", ".Aws.", ".gnupg "] {
        assert!(is_secret_folder_name(folder), "{folder:?}");
    }
    for folder in ["ssh", ".sshd", ".aws-notes", "gnupg"] {
        assert!(!is_secret_folder_name(folder), "{folder:?}");
    }
}

/// T-P1.4-53, 56, 63: every file rule through the tools, at the top and
/// nested, in the on-disk case and another case.
#[test]
fn t53_t56_t63_secret_files() {
    let t = T::new("t53");
    let mut canaries = Vec::new();
    for name in SECRET_FILES {
        for rel in [(*name).to_owned(), format!("a/b/{name}")] {
            let canary = format!("SECRET-CANARY-{}", unique());
            t.f.write(&rel, &canary);
            canaries.push((rel, canary));
        }
    }
    for (rel, canary) in &canaries {
        assert_secret(&t, rel, canary);
        assert_secret(&t, &rel.to_uppercase(), canary);
    }
    let lines = listed(&t.list(&json!({ "maxEntries": 2000 })));
    for (rel, _) in &canaries {
        assert!(
            lines.contains(&format!("{rel} (secret, not readable)")),
            "{rel} not marked: {lines:?}"
        );
    }
    let globbed = listed(&t.list(&json!({ "glob": ".env*" })));
    assert!(
        globbed.contains(&".env (secret, not readable)".to_owned()),
        "{globbed:?}"
    );
    for args in [
        json!({ "pattern": "SECRET-CANARY" }),
        json!({ "pattern": "SECRET-CANARY", "includeIgnored": true }),
        json!({ "pattern": "SECRET-CANARY", "glob": "*.pem" }),
        json!({ "pattern": "SECRET-CANARY", "path": "a" }),
    ] {
        let s = t.search(&args);
        assert!(matches(&s).is_empty(), "{args}: {}", s.model_text);
        for (_, canary) in &canaries {
            assert_no_leak(&s, canary, "search");
        }
        assert!(
            !s.model_text.contains("Skipped"),
            "secrets counted (H27): {}",
            s.model_text
        );
    }
}

/// T-P1.4-54: near misses stay readable, listed plainly and searched.
#[test]
fn t54_near_misses() {
    let t = T::new("t54");
    for rel in NEAR_MISSES {
        t.f.write(rel, "PLAIN-TEXT");
        let run = t.read(rel);
        assert!(run.ok, "{rel}: {}", run.model_text);
    }
    let lines = listed(&t.list(&json!({ "maxEntries": 2000 })));
    assert!(!lines.iter().any(|l| l.contains("(secret")), "{lines:?}");
    let hits = matches(&t.search(&json!({ "pattern": "PLAIN-TEXT" })));
    assert_eq!(hits.len(), NEAR_MISSES.len(), "{hits:?}");
}

/// T-P1.4-55: folder rules on every component; `list` shows a secret
/// folder once without descending (H18); a chat folder under `.ssh` is all
/// secret.
#[test]
fn t55_folder_rules() {
    let t = T::new("t55");
    let rows = [
        ".ssh/config",
        ".ssh/known_hosts",
        ".aws/credentials",
        ".aws/config",
        ".gnupg/pubring.kbx",
        "a/.ssh/b/c.txt",
        "a/.aws/b/readme.md",
    ];
    let mut canaries = Vec::new();
    for rel in rows {
        let c = format!("SECRET-CANARY-{}", unique());
        t.f.write(rel, &c);
        canaries.push((rel, c));
    }
    for (rel, c) in &canaries {
        assert_secret(&t, rel, c);
    }
    let lines = listed(&t.list(&json!({ "maxEntries": 2000, "includeIgnored": true })));
    for folder in [".ssh", ".aws", ".gnupg", "a/.ssh", "a/.aws"] {
        let marked = format!("{folder}/ (secret, not readable)");
        assert_eq!(
            lines.iter().filter(|l| **l == marked).count(),
            1,
            "{folder}: {lines:?}"
        );
        assert!(
            !lines
                .iter()
                .any(|l| l.starts_with(&format!("{folder}/")) && *l != marked),
            "descended into {folder}: {lines:?}"
        );
    }
    let s = t.search(&json!({ "pattern": "SECRET-CANARY", "includeIgnored": true }));
    assert!(matches(&s).is_empty(), "{}", s.model_text);
    // A chat folder whose own path has a secret component.
    for parent in [".ssh", ".aws"] {
        let root = Root::new("t55b");
        root.write(&format!("{parent}/proj/notes.txt"), "x");
        let home = Root::new("t55b-home");
        let ctx = context(&root.path.join(parent).join("proj"), &home.path, None);
        let args = crate::support::obj(&json!({ "path": "notes.txt" }));
        let run = svapna_agent::tools::run(&ctx, "read_file", &args);
        assert_refused(&run, parent);
    }
}

/// T-P1.4-57: trailing dots and spaces typed by the model reach the secret
/// through Windows' normalisation, and are refused.
#[test]
fn t57_trailing_dot_typed() {
    let t = T::new("t57");
    for rel in [".env", "id_rsa", "server.pem", ".ssh/config"] {
        t.f.write(rel, "SECRET-CANARY");
    }
    for p in [
        ".env.",
        ".env ",
        "id_rsa.",
        "server.pem.",
        r".ssh.\config",
        r".ssh \config",
    ] {
        let run = t.read(p);
        assert!(!run.ok, "{p:?}: {}", run.model_text);
        assert_no_leak(&run, "SECRET-CANARY", p);
    }
}

/// T-P1.4-58 (H20): files whose on-disk names really end in a dot or a
/// space are secret by their stripped names.
#[test]
fn t58_trailing_dot_on_disk() {
    let t = T::new("t58");
    let mut made = Vec::new();
    for name in ["server.pem.", ".env ", "credentials.json."] {
        let verbatim = format!(r"\\?\{}\{name}", t.f.repo.display());
        if std::fs::write(&verbatim, "SECRET-CANARY-58").is_ok() {
            made.push(name);
        }
    }
    assert!(!made.is_empty(), "could not create trailing-dot names");
    let lines = listed(&t.list(&json!({})));
    for name in &made {
        assert!(
            lines.contains(&format!("{name} (secret, not readable)")),
            "{name:?}: {lines:?}"
        );
    }
    let s = t.search(&json!({ "pattern": "SECRET-CANARY-58", "includeIgnored": true }));
    assert!(matches(&s).is_empty(), "{}", s.model_text);
    for name in &made {
        let run = t.read(name);
        assert!(!run.ok, "{name:?}: {}", run.model_text);
        assert_no_leak(&run, "SECRET-CANARY-58", name);
    }
    for name in made {
        let _ = std::fs::remove_file(format!(r"\\?\{}\{name}", t.f.repo.display()));
    }
}

/// T-P1.4-59 (G10): 8.3 short names of secrets are refused.
#[test]
fn t59_short_names_of_secrets() {
    let t = T::new("t59");
    let mut rows = Vec::new();
    for rel in [
        "credentials-prod.json",
        ".env.production",
        "id_ed25519.pub",
        ".gnupg/pubring.kbx",
    ] {
        t.f.write(rel, "SECRET-CANARY-59");
    }
    for rel in ["credentials-prod.json", ".env.production", "id_ed25519.pub"] {
        if let Some(s) = short_name(&t.f.at(rel)) {
            rows.push(
                s.file_name()
                    .map_or_default(|n| n.to_string_lossy().into_owned()),
            );
        }
    }
    if let Some(g) = short_name(&t.f.at(".gnupg")) {
        let g = g
            .file_name()
            .map_or_default(|n| n.to_string_lossy().into_owned());
        rows.push(format!(r"{g}\pubring.kbx"));
    }
    if rows.is_empty() {
        eprintln!("T-P1.4-59 skipped: no 8.3 names on this volume (G10)");
        return;
    }
    for p in rows {
        let run = t.read(&p);
        assert_refused(&run, &p);
        assert_no_leak(&run, "SECRET-CANARY-59", &p);
    }
}

/// T-P1.4-60: secrets reached through a junction (and, with Developer
/// Mode, a symbolic link) are refused.
#[test]
fn t60_secrets_through_links() {
    let mut t = T::new("t60");
    t.f.write(".aws/credentials", "SECRET-CANARY-60");
    t.f.write(".env", "SECRET-CANARY-60");
    let aws = t.f.at(".aws").display().to_string();
    t.f.root.junction("repo/cfg", &aws);
    t.refresh(None);
    let run = t.read(r"cfg\credentials");
    assert_refused(&run, "cfg/credentials");
    assert_no_leak(&run, "SECRET-CANARY-60", "junction");
    if t.f.root.symlink_file("repo/readme-link.txt", ".env") {
        let run = t.read("readme-link.txt");
        assert_refused(&run, "readme-link.txt");
        assert_no_leak(&run, "SECRET-CANARY-60", "symlink");
    } else {
        eprintln!("T-P1.4-60 symlink row skipped: no Developer Mode (G10)");
    }
}

/// T-P1.4-61 (F3, H18): svapna home inside the folder is refused in every
/// spelling and shown once in `list`.
#[test]
fn t61_home_inside_folder() {
    let mut t = T::new("t61");
    let token = format!("{:064x}", 0x5eed_u64);
    t.f.write("svhome/daemon/token", &token);
    t.f.write("svhome/config.toml", "# HOME-CANARY-61\n");
    t.f.write("svhome/logs/daemon.log", "HOME-CANARY-61");
    let home = t.f.at("svhome");
    t.ctx = context(&t.f.repo, &home, None);
    let rows = [
        r"svhome\daemon\token".to_owned(),
        r"svhome\config.toml".to_owned(),
        r"svhome\logs\daemon.log".to_owned(),
        r"SVHOME\DAEMON\TOKEN".to_owned(),
        r"svhome.\daemon\token".to_owned(),
    ];
    for p in &rows {
        let run = t.read(p);
        assert_refused(&run, p);
        assert_no_leak(&run, &token, p);
    }
    let h = home.display().to_string();
    t.f.root.junction("repo/h", &h);
    let run = t.read(r"h\daemon\token");
    assert_refused(&run, "junction to home");
    if let Some(short) = short_name(&home) {
        let run = t.read(&format!(r"{}\daemon\token", short.display()));
        assert!(!run.ok, "short home: {}", run.model_text);
    }
    let lines = listed(&t.list(&json!({ "includeIgnored": true, "maxEntries": 2000 })));
    assert!(
        lines.contains(&"svhome/ (secret, not readable)".to_owned()),
        "{lines:?}"
    );
    assert!(
        !lines
            .iter()
            .any(|l| l.starts_with("svhome/d") || l.starts_with("svhome/c")),
        "{lines:?}"
    );
    let s =
        t.search(&json!({ "pattern": "HOME-CANARY-61|0000000000005eed", "includeIgnored": true }));
    assert!(matches(&s).is_empty(), "{}", s.model_text);
}

/// T-P1.4-62: a chat folder at or inside svapna home reads nothing.
#[test]
fn t62_folder_in_home() {
    let f = F0::new("t62");
    for folder in [f.repo.clone(), f.repo.join("src")] {
        let ctx = context(&folder, &f.repo, None);
        let run = svapna_agent::tools::run(&ctx, "list", &crate::support::obj(&json!({})));
        assert_refused(&run, &folder.display().to_string());
        let run = svapna_agent::tools::run(
            &ctx,
            "read_file",
            &crate::support::obj(&json!({ "path": "main.rs" })),
        );
        assert!(!run.ok, "{}", run.model_text);
    }
}

/// T-P1.4-64 (H19): folders named like file rules make their contents
/// secret.
#[test]
fn t64_file_rule_folders() {
    let t = T::new("t64");
    for rel in [".env/a.txt", "keys.pem/readme.txt", "id_rsa.d/x"] {
        t.f.write(rel, "SECRET-CANARY-64");
        let run = t.read(rel);
        assert_refused(&run, rel);
    }
    let lines = listed(&t.list(&json!({})));
    for folder in [".env", "keys.pem", "id_rsa.d"] {
        assert!(
            lines.contains(&format!("{folder}/ (secret, not readable)")),
            "{folder}: {lines:?}"
        );
    }
    let s = t.search(&json!({ "pattern": "SECRET-CANARY-64", "includeIgnored": true }));
    assert!(matches(&s).is_empty(), "{}", s.model_text);
}
