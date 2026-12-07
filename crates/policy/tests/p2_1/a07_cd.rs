//! P2.1-A7: the working folder (T-P2.1-027, 028).

use crate::support::{
    Allow, Ask, Deny, K, Rows, T, TEMP, allow_sh, ctx0, fully_parsed, has, path_args, w,
};

fn rules() -> Vec<svapna_policy::Rule> {
    ["cd", "cat", "rm", "ls", "pushd"]
        .iter()
        .map(|c| allow_sh(c))
        .collect()
}

/// T-P2.1-027 (P2.1-A7, P7, W10, W21): tracked `cd`.
#[test]
fn t027_tracked_cd() {
    let t = T::new().rules(rules());
    let mut out = Rows::new();
    let v = t.bash("cd /tmp && rm -rf x");
    out.check(
        v.decision == Ask
            && !fully_parsed(&v)
            && has(&v, K::NotFullyParsed)
            && v.offer.is_none()
            && !path_args(&v)
                .iter()
                .any(|p| p.starts_with(&TEMP.to_lowercase())),
        "cd /tmp && rm -rf x (7 Dec: /tmp unresolvable)",
        &v,
    );
    let allowed: [(&str, &[&str]); 5] = [
        ("cd src && cat main.rs", &[r"src\main.rs"]),
        ("pushd src && cat main.rs", &[r"src\main.rs"]),
        ("cd src && cd .. && cat x", &["x"]),
        ("cd inlink && cat main.rs", &[r"src\main.rs"]),
        ("(cd src && cat main.rs) && cat x", &[r"src\main.rs", "x"]),
    ];
    for (cmd, paths) in allowed {
        let v = t.bash(cmd);
        let got = path_args(&v);
        let ok = v.decision == Allow && paths.iter().all(|p| got.contains(&w(p).to_lowercase()));
        out.check(ok, cmd, &v);
    }
    let v = t.bash("cd ~ && cat notes.txt");
    out.expect(
        "cd ~ && cat notes.txt",
        &v,
        Ask,
        &[K::AlwaysAsk, K::OutsideWorkspace],
    );
    let v = t.bash("cd .git && cat config");
    out.expect("cd .git && cat config", &v, Ask, &[K::GitFolder]);
    let v = t.bash("cd ~/.ssh && cat config");
    out.expect("cd ~/.ssh && cat config", &v, Deny, &[K::SecretFile]);
    let v = t.bash("cd hlink && cat config.toml");
    out.expect("cd hlink && cat config.toml", &v, Ask, &[K::AlwaysAsk]);
    let v = t.bash("cd link && cat a.txt");
    out.check(
        v.decision == Ask
            && has(&v, K::OutsideWorkspace)
            && path_args(&v).contains(&r"d:\elsewhere\a.txt".to_owned()),
        "cd link && cat a.txt",
        &v,
    );
    let v = t.bash("cd link && cat ../x");
    out.check(
        v.decision == Ask && !path_args(&v).contains(&w("x").to_lowercase()),
        "cd link && cat ../x (asks, never W\\x)",
        &v,
    );
    let only_cat = T::new().rules(vec![allow_sh("cat")]);
    let v = only_cat.bash("cd src && cat main.rs");
    out.expect(
        "cd src && cat main.rs (no cd rule)",
        &v,
        Ask,
        &[K::DefaultAsk],
    );
    let mut src = ctx0();
    src.start_folder = Some(w("src"));
    let ts = T::new().ctx(src).rules(rules());
    let v = ts.bash("cat main.rs");
    out.check(
        v.decision == Allow && path_args(&v) == [w(r"src\main.rs").to_lowercase()],
        "cat main.rs (CTX-SRC)",
        &v,
    );
    let v = ts.bash("cat ../README.md");
    out.check(
        v.decision == Allow && path_args(&v) == [w("README.md").to_lowercase()],
        "cat ../README.md (CTX-SRC)",
        &v,
    );
    out.done();
}

/// T-P2.1-028 (P2.1-A7, P7, P4 last bullet, W21): `cd` forms that can't be tracked.
#[test]
fn t028_untracked_cd() {
    let t = T::new().rules(rules());
    let mut out = Rows::new();
    for cmd in [
        r#"cd "$X" && ls"#,
        "cd missing && cat ../x",
        "cd src; cat x",
        "cd -P src && ls",
        "cd src || cat x",
        "cd src | cat x",
        "cd && ls",
        "cd - && ls",
        "popd && ls",
        "pushd -n src && ls",
        "cd src/main.rs && ls",
        "cd ERR && ls",
        "cd src docs && ls",
        "cd src && cat a; cat b",
        "cd src && cd missing && cat x",
    ] {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Ask, &[K::NotFullyParsed]);
    }
    out.done();
}

/// T-P2.1-027 (P7): a tracked `cd` inside a group, ended by the group's own `;`, is tracked.
#[test]
fn t027_cd_inside_group() {
    let t = T::new().rules(rules());
    let v = t.bash("{ cd src && cat main.rs; }");
    assert_eq!(v.decision, Allow, "{v:?}");
    assert!(path_args(&v).contains(&w(r"src\main.rs").to_lowercase()));
    let v = t.bash("{ cd src && cat main.rs; } | cat");
    assert_eq!(
        v.decision, Allow,
        "a group in a pipeline runs in its own subshell: {v:?}"
    );
    assert!(path_args(&v).contains(&w(r"src\main.rs").to_lowercase()));
    let v = t.bash("{ cd src && cat main.rs; }; cat x");
    assert_eq!(v.decision, Ask, "{v:?}");
    assert!(
        !fully_parsed(&v),
        "W24: a cd in a group followed by another command is not fully parsed: {v:?}"
    );
}

/// T-P2.1-027 (P5, A2, P7, W21 for Q41): after `cd` into a link, a `..` is not applied (a link comes before it).
#[test]
fn t027_cd_link_then_dotdot() {
    let deep = T::new()
        .fs(crate::support::fs0()
            .folder(&w(r"a\b"))
            .link(&w("l"), &w(r"a\b")))
        .rules(rules());
    let v = deep.bash("cd l && rm ../../x");
    assert_ne!(
        v.decision, Allow,
        "the logical path is C:\\w\\x, outside: {v:?}"
    );
    assert!(!fully_parsed(&v), "{v:?}");
    let t = T::new().rules(rules());
    let v = t.bash("cd link && cat ../x");
    assert!(!fully_parsed(&v), "{v:?}");
}
